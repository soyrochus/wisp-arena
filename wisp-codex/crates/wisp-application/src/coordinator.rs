use crate::{AppEvent, AppEventSender};
use std::sync::Mutex;
use time::Duration;
use tokio::time::timeout;
use wisp_domain::{AgentSession, Operation, OperationId, OperationState, WispError, WispErrorKind};

#[derive(Default)]
pub struct OperationGuard {
    active: Mutex<Option<Operation>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShutdownPhase {
    StopWork,
    CancelActive,
    InvalidatePending,
    FlushState,
    DisconnectSessions,
    DisconnectProviders,
    FlushLogs,
    ReadyToClose,
}

pub const ORDERED_SHUTDOWN: [ShutdownPhase; 8] = [
    ShutdownPhase::StopWork,
    ShutdownPhase::CancelActive,
    ShutdownPhase::InvalidatePending,
    ShutdownPhase::FlushState,
    ShutdownPhase::DisconnectSessions,
    ShutdownPhase::DisconnectProviders,
    ShutdownPhase::FlushLogs,
    ShutdownPhase::ReadyToClose,
];

#[derive(Default)]
pub struct ShutdownSequence {
    completed: usize,
}

impl ShutdownSequence {
    pub fn advance(&mut self, phase: ShutdownPhase) -> Result<(), &'static str> {
        if ORDERED_SHUTDOWN.get(self.completed) != Some(&phase) {
            return Err("shutdown phase is out of order");
        }
        self.completed += 1;
        Ok(())
    }

    pub fn is_ready(&self) -> bool {
        self.completed == ORDERED_SHUTDOWN.len()
    }
}
impl OperationGuard {
    pub fn begin(&self, operation_id: OperationId) -> Result<(), WispError> {
        let mut active = self.active.lock().expect("operation guard poisoned");
        if active.is_some() {
            return Err(WispError::safe(
                WispErrorKind::UnsupportedCapability,
                "Another request is already running. Cancel or finish it before sending a new request.",
                "one-active-operation",
            ));
        }
        *active = Some(Operation::new(operation_id));
        Ok(())
    }
    pub fn transition(&self, next: OperationState) -> Result<Operation, WispError> {
        let mut active = self.active.lock().expect("operation guard poisoned");
        let operation = active.as_mut().ok_or_else(|| {
            WispError::safe(
                WispErrorKind::Internal,
                "No active request was found.",
                "missing-operation",
            )
        })?;
        operation.transition(next).map_err(|_| {
            WispError::safe(
                WispErrorKind::InvalidProviderEvent,
                "The provider sent an event after the request ended.",
                "late-event",
            )
        })?;
        let result = operation.clone();
        if result.state.is_terminal() {
            *active = None;
        }
        Ok(result)
    }
    pub fn active(&self) -> Option<Operation> {
        self.active
            .lock()
            .expect("operation guard poisoned")
            .clone()
    }
}

pub async fn cancel_local_first(
    guard: &OperationGuard,
    session: &dyn AgentSession,
    events: &AppEventSender,
) -> Result<(), WispError> {
    guard.active().ok_or_else(|| {
        WispError::safe(
            WispErrorKind::Cancelled,
            "There is no active request to cancel.",
            "nothing-to-cancel",
        )
    })?;
    let operation = guard.transition(OperationState::Cancelling)?;
    let _ = events.send_control(AppEvent::OperationStateChanged {
        operation_id: operation.id,
        state: operation.state,
    });
    let _ = timeout(
        Duration::seconds(5).unsigned_abs(),
        session.cancel(operation.id),
    )
    .await;
    let operation = guard.transition(OperationState::Cancelled)?;
    let _ = events.send_control(AppEvent::OperationStateChanged {
        operation_id: operation.id,
        state: operation.state,
    });
    Ok(())
}
