// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]
    use axum::body::Body;
    use axum::http::{Request, StatusCode};

    use tower::util::ServiceExt;

    #[tokio::test]
    async fn test_category_list() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/category/list")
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
                "category_list route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_category_get() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/category/test-id")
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
            assert!(!bytes.is_empty(), "category_get route should be registered");
        }
    }

    #[tokio::test]
    async fn test_category_create() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/category/create")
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
                "category_create route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_article_list() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/article/list")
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
            assert!(!bytes.is_empty(), "article_list route should be registered");
        }
    }

    #[tokio::test]
    async fn test_article_get() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/article/test-id")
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
            assert!(!bytes.is_empty(), "article_get route should be registered");
        }
    }

    #[tokio::test]
    async fn test_article_create() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/article/create")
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
                "article_create route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_column_list() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/column/list")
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
                "cms_entity_column_list route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_column_manager_list() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/column_manager/list")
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
                "cms_entity_column_manager_list route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_index_list() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/index/list")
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
                "cms_entity_index_list route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_module_list() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/module/list")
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
                "cms_entity_module_list route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_note_list() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/note/list")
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
                "cms_entity_note_list route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_column_create() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/column/create")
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
                "cms_entity_column_create route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_column_save() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/column/save/test-id")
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
                "cms_entity_column_save route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_column_delete() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/column/delete/test-id")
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
                "cms_entity_column_delete route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_column_manager_create() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/column_manager/create")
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
                "cms_entity_column_manager_create route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_column_manager_save() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/column_manager/save/test-id")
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
                "cms_entity_column_manager_save route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_column_manager_delete() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/column_manager/delete/test-id")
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
                "cms_entity_column_manager_delete route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_index_create() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/index/create")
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
                "cms_entity_index_create route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_index_save() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/index/save/test-id")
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
                "cms_entity_index_save route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_index_delete() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/index/delete/test-id")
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
                "cms_entity_index_delete route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_module_create() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/module/create")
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
                "cms_entity_module_create route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_module_save() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/module/save/test-id")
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
                "cms_entity_module_save route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_module_delete() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/module/delete/test-id")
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
                "cms_entity_module_delete route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_note_create() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/note/create")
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
                "cms_entity_note_create route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_note_save() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/note/save/test-id")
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
                "cms_entity_note_save route should be registered"
            );
        }
    }

    #[tokio::test]
    async fn test_cms_entity_note_delete() {
        let db = shared::testing::mock_db().await;
        let app = crate::router(db, shared::testing::mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/cms/core/entity/note/delete/test-id")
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
                "cms_entity_note_delete route should be registered"
            );
        }
    }
}
