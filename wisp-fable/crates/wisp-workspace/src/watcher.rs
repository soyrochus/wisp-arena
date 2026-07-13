//! Workspace change detection (`WISP-FR-WS-012`) via the `notify` crate.
//!
//! Events are debounced into a single "something changed" signal; the
//! application refreshes affected tree directories on demand.

use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};

/// Debounce window for filesystem events.
const DEBOUNCE: Duration = Duration::from_millis(400);

/// Watches a workspace root and invokes the callback (from a background
/// thread) at most once per debounce window.
pub struct WorkspaceWatcher {
    // Kept alive for the lifetime of the watch; dropped on close.
    _watcher: RecommendedWatcher,
    stop: std::sync::mpsc::Sender<()>,
}

impl WorkspaceWatcher {
    pub fn new(
        root: &Path,
        on_change: impl Fn() + Send + 'static,
    ) -> Result<Self, notify::Error> {
        let (event_tx, event_rx) = std::sync::mpsc::channel::<()>();
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
            if result.is_ok() {
                let _ = event_tx.send(());
            }
        })?;
        watcher.watch(root, RecursiveMode::Recursive)?;

        std::thread::Builder::new()
            .name("wisp-workspace-watcher".into())
            .spawn(move || loop {
                if stop_rx.try_recv().is_ok() {
                    break;
                }
                match event_rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(()) => {
                        // Drain the debounce window, then signal once.
                        let deadline = std::time::Instant::now() + DEBOUNCE;
                        while std::time::Instant::now() < deadline {
                            match event_rx.recv_timeout(DEBOUNCE) {
                                Ok(()) => {}
                                Err(_) => break,
                            }
                        }
                        on_change();
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            })
            .expect("watcher thread spawn");

        Ok(Self {
            _watcher: watcher,
            stop: stop_tx,
        })
    }
}

impl Drop for WorkspaceWatcher {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}
