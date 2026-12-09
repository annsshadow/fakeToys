// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    use axum::body::Body;
    use axum::http::{Request, StatusCode};

    use tower::util::ServiceExt;

    #[tokio::test]
    async fn test_metrics_endpoint() {
        let pool = crate::testing::test_pool();
        let app = crate::router::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/metrics")
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        if response.status() == StatusCode::NOT_FOUND {
            // Route-presence probe: an unregistered path hits the axum fallback
            // (empty 404 body); a matched handler may legitimately answer 404
            // (e.g. NotFound for missing row) but always with a JSON envelope.
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap_or_default();
            assert!(
                !bytes.is_empty(),
                "metrics_endpoint route should be registered"
            );
        }
    }

    // SKIPPED: crud_create has unresolvable param
    // SKIPPED: crud_save has unresolvable param
    // SKIPPED: crud_delete has unresolvable param
    // SKIPPED: crud_save_owned has unresolvable param
    // SKIPPED: crud_delete_owned has unresolvable param
    // SKIPPED: crud_create_many not accessible
    // SKIPPED: create_pool_with_url not accessible
    // SKIPPED: create_pool not accessible
    // SKIPPED: acquire not accessible
    // SKIPPED: create_sea_orm_pool_with_url not accessible
    // SKIPPED: create_sea_orm_pool not accessible
    // SKIPPED: shutdown_signal not accessible
    // SKIPPED: is_admin not accessible
    // SKIPPED: require_owner not accessible
    // SKIPPED: authorize_middleware not accessible
    // SKIPPED: rate_limit_middleware not accessible
    // SKIPPED: trace_middleware not accessible
    // SKIPPED: security_headers_middleware not accessible
    // SKIPPED: error_handler not accessible
    // SKIPPED: csrf_middleware not accessible
    // SKIPPED: auth_middleware not accessible
    // SKIPPED: run_migrations not accessible
    // SKIPPED: applied_versions not accessible
    // SKIPPED: validate_target not accessible
    // SKIPPED: fetch_limited not accessible
    // SKIPPED: cleanup not accessible
    // SKIPPED: cleanup_in_memory not accessible
    // SKIPPED: check_rate_limit not accessible
    // SKIPPED: record_failure not accessible
    // SKIPPED: reset not accessible
    // SKIPPED: create_session not accessible
    // SKIPPED: check_token_threshold not accessible
    // SKIPPED: validate_session not accessible
    // SKIPPED: remove_session not accessible
    // SKIPPED: remove_sessions_by_person not accessible
    // SKIPPED: broadcast_logout not accessible
    // SKIPPED: cleanup_expired_sessions not accessible
    // SKIPPED: mock_db not accessible
    // SKIPPED: is_db_available not accessible
    // SKIPPED: upsert_fixture_person not accessible
    // SKIPPED: send not accessible
    // SKIPPED: send_request not accessible
}
