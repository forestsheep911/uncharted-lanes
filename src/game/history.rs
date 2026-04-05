use crate::model::{EventKind, GameState, HistoryEvent, ReputationChange};

pub(crate) fn push_history(
    state: &mut GameState,
    kind: EventKind,
    summary: String,
    credits_delta: i32,
    hull_delta: i32,
    fuel_delta: i32,
    supplies_delta: i32,
    reputation_changes: Vec<ReputationChange>,
) {
    state.history.push(HistoryEvent {
        timestamp: super::game_now_ts(state),
        kind,
        summary,
        credits_delta,
        hull_delta,
        fuel_delta,
        supplies_delta,
        reputation_changes,
    });
    if state.history.len() > 256 {
        let excess = state.history.len() - 256;
        state.history.drain(0..excess);
    }
}
