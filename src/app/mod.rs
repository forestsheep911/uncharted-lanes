mod commands;
mod ui;

use std::io;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use anyhow::Result;
use crossterm::cursor::{MoveTo, Show};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use time::OffsetDateTime;

use self::commands::{CommandFlow, PostAction, complete_input, handle_command, suggestion_text};
use self::ui::render_screen;
use crate::game::{
    advance_time_quiet, ensure_runtime_content, new_game, quickstart_text, settle_offline_progress,
};
use crate::model::GameState;
use crate::storage::{SAVE_PATH, load_game, restore_primary_save, save_game};

type AppTerminal = Terminal<CrosstermBackend<io::Stdout>>;

#[derive(Default)]
struct InputState {
    buffer: String,
    history: Vec<String>,
    history_index: Option<usize>,
    draft: String,
}

pub fn run() -> Result<()> {
    let save_path = Path::new(SAVE_PATH);
    let mut terminal_guard = TerminalGuard::enter()?;
    let mut is_new_game = false;
    let mut session_log =
        vec!["欢迎进入舰桥终端。输入 `help` 查看命令，输入 `next` 看当前推荐。".to_string()];
    let mut state = match load_game(save_path) {
        Ok(outcome) => {
            let mut loaded = outcome.state;
            if let Some(report) = settle_offline_progress(&mut loaded) {
                push_log_entry(&mut session_log, "离线结算", report);
            }
            ensure_runtime_content(&mut loaded);
            if outcome.recovered_from_backup {
                push_log_entry(
                    &mut session_log,
                    "系统",
                    "主存档损坏，已自动从备份恢复。".to_string(),
                );
                restore_primary_save(save_path, &loaded)?;
            }
            push_log_entry(&mut session_log, "系统", "已载入存档。".to_string());
            loaded
        }
        Err(error) => {
            push_log_entry(
                &mut session_log,
                "系统",
                format!("未读取到可用存档：{error}\n已创建新游戏。"),
            );
            is_new_game = true;
            new_game()
        }
    };

    push_log_entry(
        &mut session_log,
        "舰桥",
        format!("欢迎回来，舰长。当前资金 {} cr。", state.player.credits),
    );
    if is_new_game {
        push_log_entry(&mut session_log, "新手引导", quickstart_text());
    }
    for update in advance_time_quiet(&mut state) {
        push_log_entry(&mut session_log, "时间推进", update);
    }

    let mut input = InputState::default();
    render_screen(
        terminal_guard.terminal_mut(),
        &state,
        &session_log,
        &input.buffer,
        suggestion_text(&input.buffer).as_deref(),
    )?;

    let post_action = loop {
        if event::poll(Duration::from_millis(100))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        state.last_exit_at = Some(OffsetDateTime::now_utc().unix_timestamp());
                        save_game(save_path, &state)?;
                        break PostAction::Exit;
                    }
                    KeyCode::Enter => {
                        let command_text = std::mem::take(&mut input.buffer);
                        let trimmed = command_text.trim();
                        if trimmed.is_empty() {
                            input.reset_navigation();
                            render_screen(
                                terminal_guard.terminal_mut(),
                                &state,
                                &session_log,
                                &input.buffer,
                                suggestion_text(&input.buffer).as_deref(),
                            )?;
                            continue;
                        }

                        input.commit_history(trimmed);
                        for update in advance_time_quiet(&mut state) {
                            push_log_entry(&mut session_log, "时间推进", update);
                        }
                        push_log_entry(&mut session_log, "> 指令", trimmed.to_string());

                        match handle_command(trimmed, &mut state, save_path)? {
                            CommandFlow::Continue(output) => match output {
                                Ok(message) => push_log_entry(&mut session_log, "系统", message),
                                Err(error) => {
                                    push_log_entry(&mut session_log, "错误", error.to_string())
                                }
                            },
                            CommandFlow::Restart => {
                                break PostAction::Restart;
                            }
                            CommandFlow::Exit => {
                                break PostAction::Exit;
                            }
                        }
                    }
                    KeyCode::Backspace => {
                        input.buffer.pop();
                        input.reset_navigation();
                    }
                    KeyCode::Esc => {
                        input.buffer.clear();
                        input.reset_navigation();
                    }
                    KeyCode::Up => {
                        input.history_up();
                    }
                    KeyCode::Down => {
                        input.history_down();
                    }
                    KeyCode::Tab => {
                        if let Some(completed) = complete_input(&input.buffer) {
                            input.buffer = completed;
                            input.reset_navigation();
                        }
                    }
                    KeyCode::Char(ch)
                        if !key.modifiers.contains(KeyModifiers::CONTROL)
                            && !key.modifiers.contains(KeyModifiers::ALT) =>
                    {
                        input.buffer.push(ch);
                        input.reset_navigation();
                    }
                    _ => {}
                },
                Event::Resize(_, _) => {}
                _ => {}
            }

            render_screen(
                terminal_guard.terminal_mut(),
                &state,
                &session_log,
                &input.buffer,
                suggestion_text(&input.buffer).as_deref(),
            )?;
        } else {
            let had_live_hud = has_live_hud(&state);
            let updates = advance_time_quiet(&mut state);
            let has_updates = !updates.is_empty();
            for update in updates {
                push_log_entry(&mut session_log, "时间推进", update);
            }
            if had_live_hud || has_updates {
                render_screen(
                    terminal_guard.terminal_mut(),
                    &state,
                    &session_log,
                    &input.buffer,
                    suggestion_text(&input.buffer).as_deref(),
                )?;
            }
        }
    };

    drop(terminal_guard);

    match post_action {
        PostAction::Exit => {
            println!("存档已保存，舰长下次见。");
        }
        PostAction::Restart => {
            println!("存档已保存，正在重启舰桥终端。");
            restart_current_process()?;
        }
    }

    Ok(())
}

impl InputState {
    fn reset_navigation(&mut self) {
        self.history_index = None;
        self.draft = self.buffer.clone();
    }

    fn commit_history(&mut self, entry: &str) {
        if self.history.last().is_none_or(|last| last != entry) {
            self.history.push(entry.to_string());
        }
        self.history_index = None;
        self.draft.clear();
    }

    fn history_up(&mut self) {
        if self.history.is_empty() {
            return;
        }

        let next_index = match self.history_index {
            Some(index) if index > 0 => index - 1,
            Some(0) => 0,
            None => {
                self.draft = self.buffer.clone();
                self.history.len() - 1
            }
            Some(index) => index,
        };
        self.history_index = Some(next_index);
        self.buffer = self.history[next_index].clone();
    }

    fn history_down(&mut self) {
        let Some(index) = self.history_index else {
            return;
        };

        if index + 1 < self.history.len() {
            let next_index = index + 1;
            self.history_index = Some(next_index);
            self.buffer = self.history[next_index].clone();
        } else {
            self.history_index = None;
            self.buffer = self.draft.clone();
        }
    }
}

struct TerminalGuard {
    terminal: AppTerminal,
}

impl TerminalGuard {
    fn enter() -> Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;
        terminal.hide_cursor()?;
        terminal.clear()?;
        Ok(Self { terminal })
    }

    fn terminal_mut(&mut self) -> &mut AppTerminal {
        &mut self.terminal
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = self.terminal.show_cursor();
        let _ = execute!(
            self.terminal.backend_mut(),
            LeaveAlternateScreen,
            Show,
            MoveTo(0, 0)
        );
        let _ = disable_raw_mode();
    }
}

fn restart_current_process() -> Result<()> {
    let exe = std::env::current_exe()?;
    let current_dir = std::env::current_dir()?;
    Command::new(exe).current_dir(current_dir).spawn()?;
    Ok(())
}

fn has_live_hud(state: &GameState) -> bool {
    state.active_plan.is_some()
        || state.missions.iter().any(|mission| {
            matches!(
                mission.status,
                crate::model::MissionStatus::Accepted | crate::model::MissionStatus::ReadyToTurnIn
            )
        })
}

fn push_log_entry(log: &mut Vec<String>, title: &str, body: String) {
    log.push(format!("[{title}]\n{body}"));
}

pub(crate) fn recent_log_lines(log: &[String], max_lines: usize) -> Vec<String> {
    let mut lines = Vec::new();

    for entry in log.iter().rev() {
        let entry_lines: Vec<String> = entry.lines().map(|line| line.to_string()).collect();
        if lines.len() + entry_lines.len() > max_lines && !lines.is_empty() {
            break;
        }
        for line in entry_lines.into_iter().rev() {
            lines.push(line);
        }
    }

    lines.reverse();
    lines
}
