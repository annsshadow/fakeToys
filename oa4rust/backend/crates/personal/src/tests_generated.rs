// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    use axum::body::Body;
    use axum::http::{Request, StatusCode};

    use tower::util::ServiceExt;

    // SKIPPED: get requires Session parameter
    // SKIPPED: upload requires Session parameter
    // SKIPPED: get_person requires Session parameter
    // SKIPPED: edit_person requires Session parameter
    // SKIPPED: change requires Session parameter
    #[tokio::test]
    async fn test_register() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/regist")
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
            assert!(!bytes.is_empty(), "register route should be registered");
        }
    }

    #[tokio::test]
    async fn test_check_name() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/regist/check/name/test-id")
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
            assert!(!bytes.is_empty(), "check_name route should be registered");
        }
    }

    #[tokio::test]
    async fn test_check_mobile() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/regist/check/mobile/test-id")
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
            assert!(!bytes.is_empty(), "check_mobile route should be registered");
        }
    }

    #[tokio::test]
    async fn test_check_email() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/person/regist/check/email/test-id")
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
            assert!(!bytes.is_empty(), "check_email route should be registered");
        }
    }

    #[tokio::test]
    async fn test_send_regist_code() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/person/regist/code")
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
                "send_regist_code route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_check_credential() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/reset/check/credential/test-id")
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
                "check_credential route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_check_password() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/reset/check/password")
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
                "check_password route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_send_code() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/reset/code/credential/test-id")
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
            assert!(!bytes.is_empty(), "send_code route should be registered");
        }
    }

    #[tokio::test]
    async fn test_reset_password() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/reset")
                    .method("PUT")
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
                "reset_password route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_reset_password_anonymous() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/reset/password/anonymous")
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
                "reset_password_anonymous route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_reset_password_mockputtopost() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/reset/mockputtopost")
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
                "reset_password_mockputtopost route should be registered"
            );
        }
    }

    // SKIPPED: list requires Session parameter
    // SKIPPED: delete requires Session parameter
    // SKIPPED: manager_list requires Session parameter
    // SKIPPED: set_icon_octet_stream requires Session parameter
    // SKIPPED: upload_multipart_alias requires Session parameter
    #[tokio::test]
    async fn test_regist_mode() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/regist/mode")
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
            assert!(!bytes.is_empty(), "regist_mode route should be registered");
        }
    }

    #[tokio::test]
    async fn test_regist_code_mobile() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/regist/code/mobile/test-id")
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
                "regist_code_mobile route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_regist_check_password() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/person/regist/check/password")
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
                "regist_check_password route should be registered"
            );
        }
    }

    // SKIPPED: custom_get requires Session parameter
    // SKIPPED: custom_edit requires Session parameter
    // SKIPPED: custom_delete requires Session parameter
    // SKIPPED: custom_manager_get requires Session parameter
    // SKIPPED: custom_manager_edit requires Session parameter
    // SKIPPED: definition_get requires Session parameter
    // SKIPPED: definition_edit requires Session parameter
    // SKIPPED: definition_delete requires Session parameter
    // SKIPPED: empower_list_next requires Session parameter
    // SKIPPED: empower_list_prev requires Session parameter
    // SKIPPED: empower_list_with_person requires Session parameter
    // SKIPPED: log_list_next requires Session parameter
    // SKIPPED: log_list_prev requires Session parameter
    // SKIPPED: log_currentperson_paging requires Session parameter
    // SKIPPED: log_to_currentperson_paging requires Session parameter
    // SKIPPED: log_manager_paging requires Session parameter
    // SKIPPED: log_delete requires Session parameter
    // SKIPPED: exmail_new_count requires Session parameter
    // SKIPPED: exmail_new_count_passive requires Session parameter
    // SKIPPED: exmail_list_title_passive requires Session parameter
    // SKIPPED: exmail_sso requires Session parameter
    #[tokio::test]
    async fn test_exmail_callback_get() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/exmail")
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
                "exmail_callback_get route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_exmail_callback_post() {
        let pool = shared::testing::test_pool();
        let app = crate::router(pool, shared::SessionManager::new());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/organization/assemble/personal/exmail")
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
                "exmail_callback_post route should be registered"
            );
        }
    }

    // SKIPPED: signature_list_person requires Session parameter
    // SKIPPED: issue not accessible
    // SKIPPED: verify_and_consume not accessible
    // SKIPPED: insert_expired not accessible
    // SKIPPED: get_my_icon requires Session parameter
}
