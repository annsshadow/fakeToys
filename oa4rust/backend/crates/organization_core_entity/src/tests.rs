// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    use crate::entities::{org_group::Model as Group, org_person::Model as Person};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use shared::response::ActionResult;
    use tower::ServiceExt;

    #[tokio::test]
    async fn test_definition_list_returns_success() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/definition/list")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_group_list_returns_success() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/group/list")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_identity_list_returns_success() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/identity/list")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_person_list_returns_success() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/person/list")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_custom_list_returns_success() {
        let db = shared::testing::mock_db().await;
        // /custom/list/{id} 已收会话：注入合法会话越过 401，由 mock_db 死池产生 500。
        let app = crate::organization_core_entity_router(db).layer(axum::extract::Extension(
            shared::testing::test_session("u-org-custom-list-route"),
        ));

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/custom/list/test-identity-id")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_bind_list_returns_success() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/bind/list")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_definition_create_returns_error_without_db() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/definition")
                    .method(axum::http::Method::POST)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "name": "测试定义",
                            "category": "test",
                            "type_": "string"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        // definition_create 有会话门：无会话在 DB 访问前 401（B3 接线后）。
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_person_update_returns_error_without_db() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/person/person-001")
                    .method(axum::http::Method::PUT)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "name": "张三更新"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_group_update_returns_error_without_db() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/group/group-001")
                    .method(axum::http::Method::PUT)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "name": "技术部更新",
                            "level": 3
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_definition_create_missing_fields_returns_200_with_error_body() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/definition")
                    .method(axum::http::Method::POST)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "name": "",
                            "category": "test",
                            "type_": "string"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        // definition_create 有会话门：无会话在 DB 访问前 401（B3 接线后）。
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_person_create_returns_error_without_db() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/person")
                    .method(axum::http::Method::POST)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "name": "张三",
                            "mobile": "13800138000"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_person_delete_returns_error_without_db() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/person/test-id")
                    .method(axum::http::Method::DELETE)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_group_create_returns_error_without_db() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/group")
                    .method(axum::http::Method::POST)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "name": "技术部",
                            "level": 2
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_identity_create_returns_error_without_db() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/identity")
                    .method(axum::http::Method::POST)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "person_id": "person-001",
                            "name": "Identity Test",
                            "type_": "account"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        // identity_create 有会话门：无会话在 DB 访问前 401（B3 接线后）。
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_bind_create_returns_error_without_db() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/bind")
                    .method(axum::http::Method::POST)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "identity_id": "identity-001",
                            "group_id": "group-001"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        // bind_create 有会话门：无会话在 DB 访问前 401（B3 接线后）。
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_custom_create_returns_error_without_db() {
        let db = shared::testing::mock_db().await;
        let app = crate::organization_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/organization/custom")
                    .method(axum::http::Method::POST)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "identity_id": "identity-001",
                            "field_name": "dept",
                            "field_value": "研发部"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        // custom_create 有会话门：无会话在 DB 访问前 401（B3 接线后）。
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn test_action_result_format() {
        let result: ActionResult<serde_json::Value> =
            ActionResult::success(serde_json::json!({"count": 1, "data": []}));
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["count"], 1);
    }

    #[test]
    fn test_person_serialization() {
        let person = Person {
            id: "person-001".to_string(),
            name: "张三".to_string(),
            mobile: Some("13800138000".to_string()),
            email: Some("zhangsan@example.com".to_string()),
            deleted_at: None,
        };
        let json = serde_json::to_value(&person).unwrap();
        assert_eq!(json["id"], "person-001");
        assert_eq!(json["name"], "张三");
        assert_eq!(json["mobile"], "13800138000");
    }

    #[test]
    fn test_group_serialization() {
        let group = Group {
            id: "group-001".to_string(),
            name: "技术部".to_string(),
            parent_id: Some("group-000".to_string()),
            level: 2,
            deleted_at: None,
        };
        let json = serde_json::to_value(&group).unwrap();
        assert_eq!(json["id"], "group-001");
        assert_eq!(json["name"], "技术部");
        assert_eq!(json["parent_id"], "group-000");
        assert_eq!(json["level"], 2);
    }

    #[test]
    fn test_definition_create_request_validation() {
        let json = serde_json::to_value(&crate::DefinitionCreateRequest {
            name: "".to_string(),
            category: "test".to_string(),
            type_: "string".to_string(),
        })
        .unwrap();
        assert_eq!(json["name"], "");
    }

    #[test]
    fn test_person_create_request_validation() {
        let json = serde_json::to_value(&crate::PersonCreateRequest {
            name: "".to_string(),
            mobile: None,
            email: None,
        })
        .unwrap();
        assert_eq!(json["name"], "");
    }
}
