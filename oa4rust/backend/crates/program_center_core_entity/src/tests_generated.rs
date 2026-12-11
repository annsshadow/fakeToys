// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    use axum::body::Body;
    use axum::http::{Request, StatusCode};

    use tower::util::ServiceExt;

    #[tokio::test]
    async fn test_collect_list() {
        let pool = shared::testing::test_pool();
        let app = crate::test_router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/program/collect/list")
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
            assert!(!bytes.is_empty(), "collect_list route should be registered");
        }
    }

    #[tokio::test]
    async fn test_collect_delete() {
        let pool = shared::testing::test_pool();
        let app = crate::test_router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/program/collect/delete/test-id")
                    .method("DELETE")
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
                "collect_delete route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_collect_create() {
        let pool = shared::testing::test_pool();
        let app = crate::test_router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/program/collect")
                    .method("POST")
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
                "collect_create route should be registered"
            );
        }
    }

    // SKIPPED: agent_list not accessible
    // SKIPPED: agent_create requires Session parameter
    // SKIPPED: agent_update requires Session parameter
    // SKIPPED: agent_delete requires Session parameter
    // SKIPPED: application_list not accessible
    // SKIPPED: application_create requires Session parameter
    // SKIPPED: application_update requires Session parameter
    // SKIPPED: application_delete requires Session parameter
    // SKIPPED: invoke_list not accessible
    // SKIPPED: invoke_create requires Session parameter
    // SKIPPED: invoke_update requires Session parameter
    // SKIPPED: invoke_delete requires Session parameter
    // SKIPPED: script_list not accessible
    // SKIPPED: script_create requires Session parameter
    // SKIPPED: script_update requires Session parameter
    // SKIPPED: script_delete requires Session parameter
    // SKIPPED: structure_list not accessible
    // SKIPPED: structure_create requires Session parameter
    // SKIPPED: structure_update requires Session parameter
    // SKIPPED: structure_delete requires Session parameter
}
