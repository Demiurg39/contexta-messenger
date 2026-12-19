//! Shared domain models, real-time events, and error types for Contexta.

pub mod error;
pub mod events;
pub mod models;

pub use error::ContextaError;
pub use events::{ClientEvent, ConnectionState, ServerEvent};
pub use models::*;
