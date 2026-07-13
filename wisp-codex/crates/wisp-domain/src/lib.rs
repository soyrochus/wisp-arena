//! Provider-neutral WISP domain contracts.

pub mod activity;
pub mod approval;
pub mod artefact;
pub mod error;
pub mod event;
pub mod ids;
pub mod interaction;
pub mod operation;
pub mod provider;
pub mod resource;
pub mod session;
pub mod tool;

pub use activity::*;
pub use approval::*;
pub use artefact::*;
pub use error::*;
pub use event::*;
pub use ids::*;
pub use interaction::*;
pub use operation::*;
pub use provider::*;
pub use resource::*;
pub use session::*;
pub use tool::*;

pub const SCHEMA_VERSION: u32 = 1;
pub const APP_ID: &str = "com.wisp.wisp";
pub const APP_ORGANIZATION: &str = "WISP";
pub const APP_NAME: &str = "WISP";
