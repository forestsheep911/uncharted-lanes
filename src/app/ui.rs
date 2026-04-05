use std::io;

use anyhow::Result;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::{Frame, Terminal};

use crate::app::recent_log_lines;
use crate::game::{
    background_rate_text, background_total_text, crew_total_skill, format_duration, game_now_ts,
    mission_board_tier, mission_remaining_text, plan_next_tick_at, research_summary,
};
use crate::model::{GameState, Mission, MissionStatus};

type AppTerminal = Terminal<CrosstermBackend<io::Stdout>>;

pub(crate) fn render_screen(
    terminal: &mut AppTerminal,
    state: &GameState,
    session_log: &[String],
    input_buffer: &str,
    suggestion: Option<&str>,
) -> Result<()> {
    terminal.draw(|frame| draw_app(frame, state, session_log, input_buffer, suggestion))?;
    Ok(())
}

fn draw_app(
    frame: &mut Frame<'_>,
    state: &GameState,
    session_log: &[String],
    input_buffer: &str,
    suggestion: Option<&str>,
) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(11),
            Constraint::Min(8),
            Constraint::Length(5),
        ])
        .split(area);

    let hud_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(56), Constraint::Percentage(44)])
        .split(chunks[0]);

    let left_hud = Paragraph::new(Text::from(build_overview_lines(state)))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Line::from(vec![
                    Span::styled(
                        " 星际舰长 ",
                        Style::default()
                            .fg(Color::LightYellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" {} ", time_scale_label(state.time_scale)),
                        Style::default().fg(Color::Gray),
                    ),
                    if state.dev_mode {
                        Span::styled(
                            " DEV ",
                            Style::default()
                                .fg(Color::Black)
                                .bg(Color::LightRed)
                                .add_modifier(Modifier::BOLD),
                        )
                    } else {
                        Span::raw("")
                    },
                ])),
        )
        .wrap(Wrap { trim: false });

    let right_hud = Paragraph::new(Text::from(build_ops_lines(state)))
        .block(
            Block::default().borders(Borders::ALL).title(Span::styled(
                " 行动态势 ",
                Style::default()
                    .fg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD),
            )),
        )
        .wrap(Wrap { trim: false });

    frame.render_widget(left_hud, hud_chunks[0]);
    frame.render_widget(right_hud, hud_chunks[1]);

    let log_height = chunks[1].height.saturating_sub(2) as usize;
    let log_lines = recent_log_lines(session_log, log_height.max(1))
        .into_iter()
        .map(Line::from)
        .collect::<Vec<_>>();
    let log_widget = Paragraph::new(Text::from(log_lines))
        .block(
            Block::default().borders(Borders::ALL).title(Span::styled(
                " 日志 Flow ",
                Style::default()
                    .fg(Color::LightMagenta)
                    .add_modifier(Modifier::BOLD),
            )),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(log_widget, chunks[1]);

    let input_help = Line::from(vec![
        Span::styled("> ", Style::default().fg(Color::LightYellow)),
        Span::raw(input_buffer),
    ]);
    let suggestion_line = Line::from(vec![Span::styled(
        suggestion.unwrap_or(""),
        Style::default().fg(Color::LightCyan),
    )]);
    let hint_line = Line::from(vec![
        Span::styled("Up/Down", Style::default().fg(Color::Gray)),
        Span::styled(" 历史  ", Style::default().fg(Color::DarkGray)),
        Span::styled("Tab", Style::default().fg(Color::Gray)),
        Span::styled(" 补全  ", Style::default().fg(Color::DarkGray)),
        Span::styled("Esc", Style::default().fg(Color::Gray)),
        Span::styled(" 清空输入  ", Style::default().fg(Color::DarkGray)),
        Span::styled("Ctrl+C", Style::default().fg(Color::Gray)),
        Span::styled(" 退出  ", Style::default().fg(Color::DarkGray)),
    ]);
    let input_widget = Paragraph::new(Text::from(vec![input_help, suggestion_line, hint_line]))
        .block(
            Block::default().borders(Borders::ALL).title(Span::styled(
                " 命令 ",
                Style::default()
                    .fg(Color::LightGreen)
                    .add_modifier(Modifier::BOLD),
            )),
        );
    frame.render_widget(input_widget, chunks[2]);
    frame.set_cursor_position((
        chunks[2].x + 3 + input_buffer.chars().count() as u16,
        chunks[2].y + 1,
    ));
}

fn build_overview_lines(state: &GameState) -> Vec<Line<'static>> {
    vec![
        Line::from(vec![
            label_span("舰船 "),
            value_span(&state.ship.name, Color::LightCyan),
            Span::raw("    "),
            label_span("配置 "),
            value_span(state.ship.loadout.label(), Color::LightCyan),
        ]),
        Line::from(vec![
            label_span("Hull "),
            metric_span(
                &format!("{}/{}", state.ship.hull, state.ship.max_hull),
                if state.ship.hull * 2 < state.ship.max_hull {
                    Color::LightRed
                } else if state.ship.hull < state.ship.max_hull {
                    Color::LightYellow
                } else {
                    Color::LightGreen
                },
            ),
            Span::raw("    "),
            label_span("Credits "),
            metric_span(
                &state.player.credits.to_string(),
                if state.player.credits >= 200 {
                    Color::LightGreen
                } else {
                    Color::LightCyan
                },
            ),
        ]),
        Line::from(vec![
            label_span("Fuel "),
            metric_span(
                &format!("{}/{}", state.player.fuel, max_fuel(state)),
                resource_color(state.player.fuel),
            ),
            Span::raw("    "),
            label_span("Supply "),
            metric_span(
                &format!("{}/{}", state.player.supplies, max_supplies(state)),
                resource_color(state.player.supplies),
            ),
        ]),
        Line::from(vec![
            label_span("Crew "),
            metric_span(&state.player.crew.len().to_string(), Color::LightGreen),
            Span::raw("    "),
            label_span("Skill "),
            metric_span(&crew_total_skill(state).to_string(), Color::LightYellow),
            Span::raw("    "),
            label_span("任务板 "),
            value_span(
                &format!("T{}", mission_board_tier(state)),
                Color::LightMagenta,
            ),
        ]),
        Line::from(vec![
            label_span("研发 "),
            value_span(&research_summary(state), Color::LightBlue),
        ]),
    ]
}

fn build_ops_lines(state: &GameState) -> Vec<Line<'static>> {
    let foreground = foreground_summary(state);
    let background = background_summary(state);
    let alerts = compact_alerts(state);

    vec![
        Line::from(vec![
            label_span("前台 "),
            Span::styled(
                foreground,
                Style::default().fg(if has_active_mission(state) {
                    Color::LightYellow
                } else {
                    Color::Gray
                }),
            ),
        ]),
        Line::from(vec![
            label_span("后台 "),
            Span::styled(
                background,
                Style::default().fg(if state.active_plan.is_some() {
                    Color::LightCyan
                } else {
                    Color::Gray
                }),
            ),
        ]),
        Line::from(build_alert_spans(&alerts)),
    ]
}

fn build_alert_spans(alerts: &[(String, Color)]) -> Vec<Span<'static>> {
    let mut spans = vec![label_span("提醒 ")];
    for (index, (text, color)) in alerts.iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled(" | ", Style::default().fg(Color::DarkGray)));
        }
        spans.push(Span::styled(text.clone(), Style::default().fg(*color)));
    }
    spans
}

fn label_span(text: &str) -> Span<'static> {
    Span::styled(text.to_string(), Style::default().fg(Color::Gray))
}

fn value_span(text: &str, color: Color) -> Span<'static> {
    Span::styled(
        text.to_string(),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    )
}

fn metric_span(text: &str, color: Color) -> Span<'static> {
    Span::styled(
        text.to_string(),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    )
}

fn resource_color(value: i32) -> Color {
    if value <= 2 {
        Color::LightRed
    } else if value <= 5 {
        Color::LightYellow
    } else {
        Color::LightGreen
    }
}

fn foreground_summary(state: &GameState) -> String {
    let Some(mission) = state.missions.iter().find(|mission| {
        matches!(
            mission.status,
            MissionStatus::Accepted | MissionStatus::ReadyToTurnIn
        )
    }) else {
        return "空闲".to_string();
    };

    match mission.status {
        MissionStatus::ReadyToTurnIn => {
            format!(
                "#{} {} | {} | 待结算",
                mission.id,
                mission.title,
                mission.kind.label()
            )
        }
        MissionStatus::Accepted => format!(
            "#{} {} | {} | {} | 剩余 {}",
            mission.id,
            mission.title,
            mission.kind.label(),
            mission_phase_text(state, mission),
            mission_remaining_text(state, mission)
        ),
        _ => "空闲".to_string(),
    }
}

fn background_summary(state: &GameState) -> String {
    match &state.active_plan {
        Some(plan) => format!(
            "{} {} {} · {}",
            plan.kind.label(),
            background_rate_text(state, plan),
            background_total_text(plan),
            format_duration((plan_next_tick_at(plan) - game_now_ts(state)).max(0))
        ),
        None => "无挂机计划".to_string(),
    }
}

fn compact_alerts(state: &GameState) -> Vec<(String, Color)> {
    let available_count = state
        .missions
        .iter()
        .filter(|mission| mission.status == MissionStatus::Available)
        .count();
    let completed_count = state
        .missions
        .iter()
        .filter(|mission| {
            matches!(
                mission.status,
                MissionStatus::Completed | MissionStatus::Failed
            )
        })
        .count();

    let mut alerts = Vec::new();
    if state.ship.hull < state.ship.max_hull / 2 {
        alerts.push(("船体偏低".to_string(), Color::LightRed));
    }
    if state.player.fuel <= 2 {
        alerts.push(("燃料紧张".to_string(), Color::LightRed));
    }
    if state.player.supplies <= 2 {
        alerts.push(("补给紧张".to_string(), Color::LightRed));
    }
    if available_count > 0 {
        alerts.push(("有可接任务".to_string(), Color::LightYellow));
    }
    if completed_count > 0 {
        alerts.push(("有历史记录".to_string(), Color::LightCyan));
    }
    if alerts.is_empty() {
        alerts.push(("状态稳定".to_string(), Color::LightGreen));
    }
    alerts
}

fn mission_phase_text(state: &GameState, mission: &Mission) -> &'static str {
    let total = i64::from(mission.duration_hours) * 3600;
    let progress = match mission.accepted_at {
        Some(accepted_at) if total > 0 => {
            (((game_now_ts(state) - accepted_at).max(0) * 100) / total).clamp(0, 100)
        }
        _ => 0,
    };

    if progress < 25 {
        "已离港"
    } else if progress < 50 {
        "跃迁途中"
    } else if progress < 85 {
        "目标星区作业中"
    } else {
        "返航中"
    }
}

fn has_active_mission(state: &GameState) -> bool {
    state.missions.iter().any(|mission| {
        matches!(
            mission.status,
            MissionStatus::Accepted | MissionStatus::ReadyToTurnIn
        )
    })
}

fn max_fuel(state: &GameState) -> i32 {
    12 + state.ship.upgrade_tier as i32 * 4 + i32::from(state.research.propulsion) * 2
}

fn max_supplies(state: &GameState) -> i32 {
    10 + state.ship.upgrade_tier as i32 * 3 + i32::from(state.research.logistics) * 2
}

fn time_scale_label(scale: u32) -> String {
    format!("{scale}x")
}
