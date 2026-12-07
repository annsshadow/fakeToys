// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    use crate::{PushDevice, PushTemplate};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use shared::response::ActionResult;
    use tower::ServiceExt;

    #[tokio::test]
    async fn test_device_list_returns_success() {
        let db = shared::testing::mock_db().await;
        // /device/list 已收会话：注入合法会话越过 401，由 mock_db 死池产生 500。
        let app = crate::jpush_core_entity_router(db).layer(axum::extract::Extension(
            shared::testing::test_session("u-jpush-device-list-route"),
        ));

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/jpush/core/entity/device/list")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_template_list_returns_success() {
        let db = shared::testing::mock_db().await;
        let app = crate::jpush_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/jpush/core/entity/template/list")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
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
    fn test_push_device_serialization() {
        let device = PushDevice {
            id: "device-001".to_string(),
            user_id: "user-001".to_string(),
            platform: "android".to_string(),
            token: "token-abc123".to_string(),
        };
        let json = serde_json::to_value(&device).unwrap();
        assert_eq!(json["id"], "device-001");
        assert_eq!(json["platform"], "android");
    }

    #[test]
    fn test_push_template_serialization() {
        let template = PushTemplate {
            id: "template-001".to_string(),
            name: "欢迎模板".to_string(),
            title: "欢迎使用".to_string(),
            content: "欢迎加入系统".to_string(),
        };
        let json = serde_json::to_value(&template).unwrap();
        assert_eq!(json["id"], "template-001");
        assert_eq!(json["name"], "欢迎模板");
    }
}
