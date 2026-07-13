//! Boundary ports implemented by the composition root.

use std::path::PathBuf;

use crate::events::AppEvent;

/// Sends events to the UI thread and requests a repaint afterwards
/// (`WISP-TS-ARCH-014`). The channel is bounded; when the UI stalls, events
/// are dropped in favour of a diagnostic rather than growing memory
/// (`WISP-TS-ARCH-013` — deltas are additionally coalesced upstream).
#[derive(Clone)]
pub struct UiEventSender {
    sender: crossbeam_channel::Sender<AppEvent>,
    repaint: std::sync::Arc<dyn Fn() + Send + Sync>,
}

impl UiEventSender {
    #[must_use]
    pub fn new(
        sender: crossbeam_channel::Sender<AppEvent>,
        repaint: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self { sender, repaint }
    }

    pub fn send(&self, event: AppEvent) {
        match self.sender.try_send(event) {
            Ok(()) => (self.repaint)(),
            Err(crossbeam_channel::TrySendError::Full(event)) => {
                tracing::warn!(?event, "UI event channel full; event dropped");
                (self.repaint)();
            }
            Err(crossbeam_channel::TrySendError::Disconnected(_)) => {}
        }
    }
}

/// Native folder selection (rfd lives in the desktop crate).
#[async_trait::async_trait]
pub trait FolderPicker: Send + Sync {
    async fn pick_folder(&self) -> Option<PathBuf>;
}
