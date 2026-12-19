//! Contexta backend server library.

pub mod ai;
pub mod auth;
pub mod chats;
pub mod config;
pub mod contacts;
pub mod error;
pub mod messages;
pub mod search;
pub mod sms;
pub mod state;
pub mod storage;
pub mod twin;
pub mod twin_feedback;
pub mod users;
pub mod ws;

use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::state::AppState;

/// Health check response payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
}

async fn health_handler() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_owned(),
        service: "contexta-server".to_owned(),
    })
}

/// Builds the Axum HTTP/WebSocket application router.
pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/health", get(health_handler))
        .merge(auth::router())
        .merge(users::router())
        .merge(chats::router())
        .merge(contacts::router())
        .merge(twin::router())
        .merge(twin_feedback::router())
        .merge(messages::router())
        .merge(search::router())
        .merge(ws::router())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::body::Body;
    use axum::http::{header::AUTHORIZATION, Request, StatusCode};
    use http_body_util::BodyExt;
    use sqlx::postgres::PgPoolOptions;
    use tempfile::tempdir;
    use tower::ServiceExt;

    use super::*;
    use crate::config::JwtConfig;
    use crate::sms::ConsoleSmsProvider;
    use crate::storage::LocalDiskStorage;
    use crate::ws::WsHub;

    fn test_app() -> Router {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://contexta:contexta@localhost:5432/contexta")
            .expect("lazy pool");
        let dir = tempdir().expect("tempdir");
        let state = AppState::new(
            pool,
            Arc::new(ConsoleSmsProvider),
            Arc::new(LocalDiskStorage::new(dir.path())),
            WsHub::new(),
            JwtConfig::new("test-jwt-secret-0123456789", 3600).expect("jwt config"),
        );
        build_router(state)
    }

    #[tokio::test]
    async fn health_endpoint_returns_ok_without_db_connection() {
        let app = test_app();
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .expect("health response");

        assert_eq!(response.status(), StatusCode::OK);
        let body = response
            .into_body()
            .collect()
            .await
            .expect("read body")
            .to_bytes();
        let parsed: HealthResponse = serde_json::from_slice(&body).expect("parse health json");
        assert_eq!(parsed.status, "ok");
        assert_eq!(parsed.service, "contexta-server");
    }

    #[tokio::test]
    async fn protected_route_rejects_missing_and_invalid_bearer_tokens() {
        let app = test_app();
        let resp_missing = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/users/me")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .expect("missing auth response");
        assert_eq!(resp_missing.status(), StatusCode::UNAUTHORIZED);

        let resp_invalid = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/users/me")
                    .header(AUTHORIZATION, "Bearer invalid.jwt.token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .expect("invalid auth response");
        assert_eq!(resp_invalid.status(), StatusCode::UNAUTHORIZED);
    }
}
