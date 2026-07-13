//! Activity journal service (task 2.8, `WISP-FR-ACT-*`, tech spec §22).
//!
//! Every entry passes the redaction layer, is forwarded to the UI, and —
//! when bound to a session — is appended durably to `activity.jsonl`.
//! Security-relevant events rely on that durability (`WISP-TS-OBS-003`).

use wisp_domain::{ActivityEntry, SessionId, WorkspaceId};
use wisp_persistence::SessionStore;

use crate::events::AppEvent;
use crate::ports::UiEventSender;
use crate::redaction::{redact_json, redact_text};

pub struct ActivityJournal {
    ui: UiEventSender,
    store: SessionStore,
}

impl ActivityJournal {
    #[must_use]
    pub fn new(ui: UiEventSender, store: SessionStore) -> Self {
        Self { ui, store }
    }

    /// Record one entry: redact, forward to the UI, and persist when the
    /// entry belongs to a session in a known workspace.
    pub fn record(&self, workspace: Option<WorkspaceId>, mut entry: ActivityEntry) {
        entry.summary = redact_text(&entry.summary);
        entry.details = entry.details.as_ref().map(redact_json);

        if let (Some(workspace), Some(session)) = (workspace, entry.session_id) {
            if let Err(error) = self.store.append_activity(workspace, session, &entry) {
                tracing::warn!(?error, "activity entry could not be persisted");
            }
        }
        tracing::info!(
            category = entry.category.label(),
            security = entry.security_relevant,
            "{}",
            entry.summary
        );
        self.ui.send(AppEvent::Activity(entry));
    }

    /// Load the persisted activity of a session (panel history).
    pub fn load(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
    ) -> (Vec<ActivityEntry>, Vec<String>) {
        match self.store.load_activity(workspace, session) {
            Ok(result) => result,
            Err(error) => (Vec::new(), vec![error.summary]),
        }
    }
}
