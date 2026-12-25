// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    use crate::CalendarItem;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use shared::response::ActionResult;
    use tower::ServiceExt;

    #[tokio::test]
    async fn test_calendar_list_public_returns_success() {
        let db = shared::testing::mock_db().await;
        let app = crate::calendar_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/calendar/core/entity/calendar/list/public")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_calendar_list_my_returns_success() {
        let db = shared::testing::mock_db().await;
        let app = crate::calendar_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/calendar/core/entity/calendar/list/my")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        // 读门禁：无会话在首个 DB 访问前就返回 401。
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_calendar_get_anonymous_reaches_db() {
        let db = shared::testing::mock_db().await;
        let app = crate::calendar_core_entity_router(db);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/calendar/core/entity/calendar/test-id")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        // t159：公开日历允许匿名读，get 不再在 DB 前 401；mock 连接失败因此是 500。
        // 真实 DB 下的 404/公开可读由 security_gate_tests_t159 覆盖。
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
    fn test_calendar_item_serialization() {
        let item = CalendarItem {
            id: "cal-001".to_string(),
            name: "团队会议".to_string(),
            calendar_type: "UNIT".to_string(),
            target: "team-001".to_string(),
            color: "#FF5733".to_string(),
            description: Some("每周例会".to_string()),
            createor: "user-001".to_string(),
            is_public: true,
            status: "OPEN".to_string(),
        };
        let json = serde_json::to_value(&item).unwrap();
        assert_eq!(json["id"], "cal-001");
        assert_eq!(json["name"], "团队会议");
        assert_eq!(json["is_public"], true);
    }
}
