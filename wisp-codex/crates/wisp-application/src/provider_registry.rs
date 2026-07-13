use std::{collections::BTreeMap, sync::Arc};
use wisp_domain::{AgentProvider, ProviderId};

#[derive(Default)]
pub struct ProviderRegistry {
    providers: BTreeMap<ProviderId, Arc<dyn AgentProvider>>,
}
impl ProviderRegistry {
    pub fn register(&mut self, provider: Arc<dyn AgentProvider>) {
        self.providers.insert(provider.identity().id, provider);
    }
    pub fn get(&self, id: &ProviderId) -> Option<Arc<dyn AgentProvider>> {
        self.providers.get(id).cloned()
    }
    pub fn identities(&self) -> Vec<wisp_domain::ProviderIdentity> {
        self.providers
            .values()
            .map(|provider| provider.identity())
            .collect()
    }
}
