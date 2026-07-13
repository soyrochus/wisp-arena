//! Operation lifecycle state machine (tech spec §9.3).
//!
//! Invariants:
//! - an operation begins in `Created`;
//! - `Completed`, `Cancelled`, and `Failed` are terminal;
//! - exactly one terminal transition is allowed;
//! - events after a terminal transition are rejected so callers can record
//!   them as diagnostics (`WISP-FR-OP-006`, `WISP-TS-COP-021`);
//! - terminating an operation invalidates pending approvals and input
//!   requests (enforced by the brokers, signalled from here).

use serde::{Deserialize, Serialize};

use crate::ids::{ApprovalId, InteractionId, OperationId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationState {
    Created,
    Starting,
    Running,
    WaitingForApproval(ApprovalId),
    WaitingForInput(InteractionId),
    Cancelling,
    Completed,
    Cancelled,
    Failed,
}

impl OperationState {
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled | Self::Failed)
    }

    /// True while the operation counts against the single-active-operation
    /// limit (`WISP-FR-OP-007`).
    #[must_use]
    pub fn is_active(&self) -> bool {
        !self.is_terminal()
    }

    /// Plain-language state label (`WISP-FR-OP-001`).
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::Created => "Queued",
            Self::Starting => "Starting",
            Self::Running => "Running",
            Self::WaitingForApproval(_) => "Waiting for approval",
            Self::WaitingForInput(_) => "Waiting for your input",
            Self::Cancelling => "Cancelling",
            Self::Completed => "Completed",
            Self::Cancelled => "Cancelled",
            Self::Failed => "Failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransitionError {
    /// The operation already reached a terminal state; the attempted
    /// transition must be discarded and logged as a diagnostic.
    #[error("operation {operation} is already terminal ({state:?}); late transition ignored")]
    AlreadyTerminal {
        operation: OperationId,
        state: OperationState,
    },
    /// The transition is not part of the state machine.
    #[error("invalid transition for operation {operation}: {from:?} -> {to:?}")]
    Invalid {
        operation: OperationId,
        from: OperationState,
        to: OperationState,
    },
}

/// An operation instance with enforced transition rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    pub id: OperationId,
    state: OperationState,
}

impl Operation {
    #[must_use]
    pub fn new(id: OperationId) -> Self {
        Self {
            id,
            state: OperationState::Created,
        }
    }

    #[must_use]
    pub fn state(&self) -> &OperationState {
        &self.state
    }

    /// Attempt a transition, enforcing the §9.3 invariants.
    ///
    /// Returns the previous state on success. A rejected transition leaves
    /// the operation untouched so late events cannot corrupt state.
    pub fn transition(&mut self, to: OperationState) -> Result<OperationState, TransitionError> {
        if self.state.is_terminal() {
            return Err(TransitionError::AlreadyTerminal {
                operation: self.id,
                state: self.state.clone(),
            });
        }
        if !Self::allowed(&self.state, &to) {
            return Err(TransitionError::Invalid {
                operation: self.id,
                from: self.state.clone(),
                to,
            });
        }
        Ok(std::mem::replace(&mut self.state, to))
    }

    fn allowed(from: &OperationState, to: &OperationState) -> bool {
        use OperationState as S;
        match (from, to) {
            // No self-loops or re-entry into Created.
            (_, S::Created) => false,
            // Forward progress.
            (S::Created, S::Starting | S::Running) => true,
            (S::Starting, S::Running) => true,
            (S::Running, S::WaitingForApproval(_) | S::WaitingForInput(_)) => true,
            (S::WaitingForApproval(_) | S::WaitingForInput(_), S::Running) => true,
            // A waiting operation may move to a different pending request.
            (S::WaitingForApproval(_), S::WaitingForApproval(_)) => true,
            (S::WaitingForInput(_), S::WaitingForInput(_)) => true,
            (S::WaitingForApproval(_), S::WaitingForInput(_)) => true,
            (S::WaitingForInput(_), S::WaitingForApproval(_)) => true,
            // Cancellation can start from any non-terminal state.
            (
                S::Created | S::Starting | S::Running | S::WaitingForApproval(_)
                | S::WaitingForInput(_),
                S::Cancelling,
            ) => true,
            (S::Cancelling, S::Cancelling) => false,
            // Terminal transitions.
            (S::Cancelling, S::Cancelled | S::Failed) => true,
            // A cancel request may race completion; completion wins only from
            // Cancelling if the provider finished first.
            (S::Cancelling, S::Completed) => true,
            (
                S::Created | S::Starting | S::Running | S::WaitingForApproval(_)
                | S::WaitingForInput(_),
                S::Completed | S::Cancelled | S::Failed,
            ) => true,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op() -> Operation {
        Operation::new(OperationId::new())
    }

    #[test]
    fn begins_in_created() {
        assert_eq!(op().state(), &OperationState::Created);
    }

    #[test]
    fn ordinary_lifecycle_completes() {
        let mut o = op();
        o.transition(OperationState::Starting).unwrap();
        o.transition(OperationState::Running).unwrap();
        o.transition(OperationState::Completed).unwrap();
        assert!(o.state().is_terminal());
    }

    #[test]
    fn exactly_one_terminal_transition() {
        let mut o = op();
        o.transition(OperationState::Running).unwrap();
        o.transition(OperationState::Completed).unwrap();
        for late in [
            OperationState::Cancelled,
            OperationState::Failed,
            OperationState::Completed,
            OperationState::Running,
        ] {
            let err = o.transition(late).unwrap_err();
            assert!(matches!(err, TransitionError::AlreadyTerminal { .. }));
            assert_eq!(o.state(), &OperationState::Completed, "state must not move");
        }
    }

    #[test]
    fn late_event_after_cancellation_is_rejected_not_applied() {
        let mut o = op();
        o.transition(OperationState::Running).unwrap();
        o.transition(OperationState::Cancelling).unwrap();
        o.transition(OperationState::Cancelled).unwrap();
        let err = o.transition(OperationState::Running).unwrap_err();
        assert!(matches!(err, TransitionError::AlreadyTerminal { .. }));
        assert_eq!(o.state(), &OperationState::Cancelled);
    }

    #[test]
    fn waiting_states_round_trip() {
        let mut o = op();
        o.transition(OperationState::Running).unwrap();
        let approval = ApprovalId::new();
        o.transition(OperationState::WaitingForApproval(approval))
            .unwrap();
        o.transition(OperationState::Running).unwrap();
        let interaction = InteractionId::new();
        o.transition(OperationState::WaitingForInput(interaction))
            .unwrap();
        o.transition(OperationState::Running).unwrap();
        o.transition(OperationState::Completed).unwrap();
    }

    #[test]
    fn cancelling_reachable_from_waiting() {
        let mut o = op();
        o.transition(OperationState::Running).unwrap();
        o.transition(OperationState::WaitingForApproval(ApprovalId::new()))
            .unwrap();
        o.transition(OperationState::Cancelling).unwrap();
        o.transition(OperationState::Cancelled).unwrap();
    }

    #[test]
    fn cannot_reenter_created() {
        let mut o = op();
        o.transition(OperationState::Running).unwrap();
        assert!(o.transition(OperationState::Created).is_err());
    }

    #[test]
    fn provider_completion_wins_race_from_cancelling() {
        let mut o = op();
        o.transition(OperationState::Running).unwrap();
        o.transition(OperationState::Cancelling).unwrap();
        o.transition(OperationState::Completed).unwrap();
        assert!(o.state().is_terminal());
    }
}
