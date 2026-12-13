//! Shared Axum application state holding infrastructure dependencies behind trait boundaries.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::JwtConfig;
use crate::sms::SmsProvider;
use crate::storage::StorageProvider;
use crate::ws::WsHub;

/// Shared application state injected into Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub sms: Arc<dyn SmsProvider>,
    pub storage: Arc<dyn StorageProvider>,
    pub ws: WsHub,
    pub jwt: JwtConfig,
}

impl AppState {
    /// Constructs a new [`AppState`] from its infrastructure dependencies.
    pub fn new(
        db: PgPool,
        sms: Arc<dyn SmsProvider>,
        storage: Arc<dyn StorageProvider>,
        ws: WsHub,
        jwt: JwtConfig,
    ) -> Self {
        Self {
            db,
            sms,
            storage,
            ws,
            jwt,
        }
    }
}
