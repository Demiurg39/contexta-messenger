use flutter_rust_bridge::frb;

pub use contexta_common::ContextaError;

pub mod auth;
pub mod chats;
pub mod client;
pub mod events;
pub mod messages;
pub mod search;
pub mod simple;
pub mod twin;

#[frb(mirror(ContextaError))]
pub enum _ContextaError {
    Validation(String),
    Unauthorized(String),
    NotFound(String),
    Conflict(String),
    RateLimited(String),
    Network(String),
    Internal(String),
}
