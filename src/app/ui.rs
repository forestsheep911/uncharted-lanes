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
    background_rate_text, background_total_text, crew_total_skill, game_now_ts, mission_board_tier,
    mission_remaining_text, research_summary,
};
use crate::model::{BattleState, GameState, Mission, MissionStatus};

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
    if let Some(battle) = &state.active_battle {
        draw_battle_app(frame, state, battle, session_log, input_buffer, suggestion);
        return;
    }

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
                        " 无主航道 ",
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

fn draw_battle_app(
    frame: &mut Frame<'_>,
    state: &GameState,
    battle: &BattleState,
    session_log: &[String],
    input_buffer: &str,
    suggestion: Option<&str>,
) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(9),
            Constraint::Length(10),
            Constraint::Min(8),
            Constraint::Length(5),
        ])
        .split(area);

    let top_widget = Paragraph::new(Text::from(build_battle_header_lines(state, battle)))
        .block(
            Block::default().borders(Borders::ALL).title(Span::styled(
                " 战斗态势 ",
                Style::default()
                    .fg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
            )),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(top_widget, chunks[0]);

    let combat_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[1]);

    let player_panel = Paragraph::new(Text::from(build_ship_panel_lines(
        "我方旗舰",
        &battle.player.name,
        &battle.player.role,
        battle.player.hull,
        battle.player.max_hull,
        battle.player.shield,
        battle.player.max_shield,
        battle.player.armor,
        battle.player.maneuver,
        battle.player.weapon_power,
        battle.player.weapon_charge_ticks,
        battle.player.fire_interval_ticks,
        battle.player.retreat_threshold,
        build_effect_summary(&battle.player),
    )))
    .block(
        Block::default().borders(Borders::ALL).title(Span::styled(
            " 旗舰 ",
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )),
    )
    .wrap(Wrap { trim: false });
    frame.render_widget(player_panel, combat_chunks[0]);

    let enemy_panel = Paragraph::new(Text::from(build_ship_panel_lines(
        "敌方目标",
        &battle.enemy.name,
        &battle.enemy.role,
        battle.enemy.hull,
        battle.enemy.max_hull,
        battle.enemy.shield,
        battle.enemy.max_shield,
        battle.enemy.armor,
        battle.enemy.maneuver,
        battle.enemy.weapon_power,
        battle.enemy.weapon_charge_ticks,
        battle.enemy.fire_interval_ticks,
        battle.enemy.retreat_threshold,
        build_effect_summary(&battle.enemy),
    )))
    .block(
        Block::default().borders(Borders::ALL).title(Span::styled(
            " 敌舰 ",
            Style::default()
                .fg(Color::LightMagenta)
                .add_modifier(Modifier::BOLD),
        )),
    )
    .wrap(Wrap { trim: false });
    frame.render_widget(enemy_panel, combat_chunks[1]);

    let log_height = chunks[2].height.saturating_sub(2) as usize;
    let log_lines = recent_log_lines(session_log, log_height.max(1))
        .into_iter()
        .map(Line::from)
        .collect::<Vec<_>>();
    let battle_log = Paragraph::new(Text::from(log_lines))
        .block(
            Block::default().borders(Borders::ALL).title(Span::styled(
                " 战斗记录 ",
                Style::default()
                    .fg(Color::LightYellow)
                    .add_modifier(Modifier::BOLD),
            )),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(battle_log, chunks[2]);

    let input_help = Line::from(vec![
        Span::styled("> ", Style::default().fg(Color::LightYellow)),
        Span::raw(input_buffer),
    ]);
    let suggestion_line = Line::from(vec![Span::styled(
        suggestion.unwrap_or("建议: retreat"),
        Style::default().fg(Color::LightCyan),
    )]);
    let hint_line = Line::from(vec![
        Span::styled("战斗控制", Style::default().fg(Color::Gray)),
        Span::styled(
            " 自动交火中，输入 retreat 立即止损",
            Style::default().fg(Color::LightRed),
        ),
    ]);
    let input_widget = Paragraph::new(Text::from(vec![input_help, suggestion_line, hint_line]))
        .block(
            Block::default().borders(Borders::ALL).title(Span::styled(
                " 战斗输入 ",
                Style::default()
                    .fg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
            )),
        );
    frame.render_widget(input_widget, chunks[3]);
    frame.set_cursor_position((
        chunks[3].x + 3 + input_buffer.chars().count() as u16,
        chunks[3].y + 1,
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

fn build_battle_header_lines(state: &GameState, battle: &BattleState) -> Vec<Line<'static>> {
    vec![
        Line::from(vec![
            label_span("战斗 "),
            value_span(battle.kind.label(), Color::LightRed),
            Span::raw("    "),
            label_span("时间片 "),
            value_span(&battle.turn.to_string(), Color::LightYellow),
        ]),
        Line::from(vec![
            label_span("敌方意图 "),
            value_span(battle.enemy_intent.label(), Color::LightMagenta),
        ]),
        Line::from(vec![
            label_span("态势 "),
            value_span(&battle_momentum_text(battle), battle_momentum_color(battle)),
        ]),
        Line::from(vec![
            label_span("火控 "),
            value_span(
                battle.gunnery_officer.name.as_deref().unwrap_or("空缺"),
                Color::LightYellow,
            ),
            Span::raw("    "),
            label_span("工程 "),
            value_span(
                battle.engineering_officer.name.as_deref().unwrap_or("空缺"),
                Color::LightGreen,
            ),
            Span::raw("    "),
            label_span("电战 "),
            value_span(
                battle.ewar_officer.name.as_deref().unwrap_or("空缺"),
                Color::LightBlue,
            ),
        ]),
        Line::from(vec![
            label_span("舰船 "),
            value_span(&state.ship.name, Color::LightCyan),
            Span::raw("    "),
            label_span("配置 "),
            value_span(state.ship.loadout.label(), Color::LightCyan),
        ]),
        Line::from(vec![
            label_span("资源 "),
            metric_span(
                &format!(
                    "{} cr | fuel {} | supply {}",
                    state.player.credits, state.player.fuel, state.player.supplies
                ),
                Color::LightGreen,
            ),
        ]),
    ]
}

fn build_ship_panel_lines(
    label: &str,
    name: &str,
    role: &str,
    hull: i32,
    max_hull: i32,
    shield: i32,
    max_shield: i32,
    armor: i32,
    maneuver: i32,
    firepower: i32,
    weapon_charge_ticks: u32,
    fire_interval_ticks: u32,
    retreat_threshold: i32,
    effects: String,
) -> Vec<Line<'static>> {
    vec![
        Line::from(vec![label_span("目标 "), value_span(label, Color::Gray)]),
        Line::from(vec![value_span(name, Color::LightCyan)]),
        Line::from(vec![Span::styled(
            role.to_string(),
            Style::default().fg(Color::Gray),
        )]),
        Line::from(vec![
            label_span("Hull "),
            metric_span(&format!("{hull}/{max_hull}"), hp_color(hull, max_hull)),
            Span::raw("  "),
            Span::styled(
                hp_bar(hull, max_hull, 16),
                Style::default().fg(hp_color(hull, max_hull)),
            ),
        ]),
        Line::from(vec![
            label_span("Shield "),
            metric_span(
                &format!("{shield}/{max_shield}"),
                hp_color(shield.max(0), max_shield.max(1)),
            ),
            Span::raw("  "),
            Span::styled(
                hp_bar(shield.max(0), max_shield.max(1), 16),
                Style::default().fg(Color::LightBlue),
            ),
        ]),
        Line::from(vec![
            label_span("Armor "),
            metric_span(&armor.to_string(), Color::LightYellow),
            Span::raw("    "),
            label_span("Maneuver "),
            metric_span(&maneuver.to_string(), Color::LightYellow),
        ]),
        Line::from(vec![
            label_span("Fire "),
            metric_span(&firepower.to_string(), Color::LightRed),
            Span::raw("    "),
            label_span("Charge "),
            metric_span(
                &format!("{weapon_charge_ticks}/{}", fire_interval_ticks.max(1)),
                Color::LightMagenta,
            ),
        ]),
        Line::from(vec![
            label_span("Retreat "),
            metric_span(&format!("{retreat_threshold}%"), Color::LightYellow),
        ]),
        Line::from(vec![Span::styled(
            effects,
            Style::default().fg(Color::LightBlue),
        )]),
        Line::from(vec![Span::styled(
            charge_bar(weapon_charge_ticks, fire_interval_ticks.max(1), 16),
            Style::default().fg(Color::LightMagenta),
        )]),
    ]
}

fn build_effect_summary(ship: &crate::model::BattleShipState) -> String {
    let mut effects = Vec::new();
    if ship.accuracy_buff_ticks > 0 {
        effects.push(format!("锁定 {}t", ship.accuracy_buff_ticks));
    }
    if ship.damage_buff_ticks > 0 {
        effects.push(format!("火力窗 {}t", ship.damage_buff_ticks));
    }
    if ship.repair_ticks > 0 {
        effects.push(format!("抢修 {}t", ship.repair_ticks));
    }
    if ship.laser_immunity_ticks > 0 {
        effects.push(format!("抗激光 {}t", ship.laser_immunity_ticks));
    }
    if ship.accuracy_debuff_ticks > 0 {
        effects.push(format!("受干扰 {}t", ship.accuracy_debuff_ticks));
    }
    if effects.is_empty() {
        "状态：无".to_string()
    } else {
        format!("状态：{}", effects.join(" | "))
    }
}

fn charge_bar(current: u32, max: u32, width: usize) -> String {
    let ratio = current.min(max) as f32 / max.max(1) as f32;
    let filled = (ratio * width as f32).round() as usize;
    format!(
        "Weapon [{}{}]",
        "■".repeat(filled.min(width)),
        "·".repeat(width.saturating_sub(filled.min(width)))
    )
}

fn battle_momentum_text(battle: &BattleState) -> String {
    if battle.player.damage_buff_ticks > 0 || battle.player.accuracy_buff_ticks > 0 {
        return "我方爆发窗口开启".to_string();
    }
    if battle.player.repair_ticks > 0 {
        return "工程组持续抢修中".to_string();
    }
    if battle.player.laser_immunity_ticks > 0 {
        return "偏转帷幕生效".to_string();
    }
    if battle.enemy.accuracy_debuff_ticks > 0 {
        return "敌方火控受干扰".to_string();
    }
    if battle.player.hull * 100 <= battle.player.max_hull * 35 {
        return "我方船体告急".to_string();
    }
    if battle.enemy.hull * 100 <= battle.enemy.max_hull * 35 {
        return "敌舰接近崩溃".to_string();
    }
    "持续交火中".to_string()
}

fn battle_momentum_color(battle: &BattleState) -> Color {
    if battle.player.damage_buff_ticks > 0 || battle.player.accuracy_buff_ticks > 0 {
        Color::LightRed
    } else if battle.player.repair_ticks > 0 || battle.player.laser_immunity_ticks > 0 {
        Color::LightGreen
    } else if battle.enemy.accuracy_debuff_ticks > 0 {
        Color::LightBlue
    } else if battle.player.hull * 100 <= battle.player.max_hull * 35 {
        Color::LightRed
    } else if battle.enemy.hull * 100 <= battle.enemy.max_hull * 35 {
        Color::LightYellow
    } else {
        Color::LightCyan
    }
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

fn hp_color(current: i32, max: i32) -> Color {
    if current * 3 <= max {
        Color::LightRed
    } else if current * 2 <= max {
        Color::LightYellow
    } else {
        Color::LightGreen
    }
}

fn hp_bar(current: i32, max: i32, width: usize) -> String {
    let filled = ((current.max(0) as f32 / max.max(1) as f32) * width as f32).round() as usize;
    let filled = filled.min(width);
    format!(
        "[{}{}]",
        "█".repeat(filled),
        "·".repeat(width.saturating_sub(filled))
    )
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
            "{} | 速率 {} | 本次累计收益 {}",
            plan.kind.label(),
            background_rate_text(state, plan),
            background_total_text(plan),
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
