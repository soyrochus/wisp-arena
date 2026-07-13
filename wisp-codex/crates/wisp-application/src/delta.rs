use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use wisp_domain::OperationId;

pub const DELTA_FLUSH_INTERVAL: Duration = Duration::from_millis(16);
pub const DELTA_FLUSH_BYTES: usize = 4 * 1024;

#[derive(Default)]
pub struct DeltaCoalescer {
    buffers: BTreeMap<OperationId, (String, Instant)>,
}
impl DeltaCoalescer {
    pub fn push(&mut self, operation: OperationId, text: &str) -> Option<String> {
        let entry = self
            .buffers
            .entry(operation)
            .or_insert_with(|| (String::new(), Instant::now()));
        entry.0.push_str(text);
        if entry.0.len() >= DELTA_FLUSH_BYTES || entry.1.elapsed() >= DELTA_FLUSH_INTERVAL {
            self.flush(operation)
        } else {
            None
        }
    }
    pub fn flush(&mut self, operation: OperationId) -> Option<String> {
        self.buffers
            .remove(&operation)
            .map(|(text, _)| text)
            .filter(|text| !text.is_empty())
    }
    pub fn reconcile(
        &mut self,
        operation: OperationId,
        final_content: &str,
        accumulated_ui: &str,
    ) -> String {
        let pending = self.flush(operation).unwrap_or_default();
        let accumulated = format!("{accumulated_ui}{pending}");
        if final_content.is_empty() {
            accumulated
        } else {
            final_content.to_owned()
        }
    }
}
