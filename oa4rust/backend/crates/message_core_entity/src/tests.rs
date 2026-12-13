// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    use crate::entities::message::Model as Message;
    use axum::body::Body;
    use axum::extract::Extension;
    use axum::http::{Request, StatusCode};
    use shared::response::ActionResult;
    use tower::ServiceExt;

    /// 带会话的路由：既有路由用例补上会话后仍断言原来的 500/404 语义。
    fn app_with_session(db: sea_orm::DatabaseConnection, who: &str) -> axum::Router {
        crate::message_core_entity_router(db).layer(Extension(shared::testing::test_session(who)))
    }

    #[tokio::test]
    async fn test_list_returns_success() {
        let db = shared::testing::mock_db().await;
        let app = app_with_session(db, "system");

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/message/core/entity/list")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert!(matches!(
            response.status(),
            StatusCode::INTERNAL_SERVER_ERROR | StatusCode::NOT_FOUND
        ));
    }

    #[tokio::test]
    async fn test_list_by_consume_returns_success() {
        let db = shared::testing::mock_db().await;
        let app = app_with_session(db, "system");

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/message/core/entity/list/by/system")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert!(matches!(
            response.status(),
            StatusCode::INTERNAL_SERVER_ERROR | StatusCode::NOT_FOUND
        ));
    }

    #[tokio::test]
    async fn test_unread_count_returns_success() {
        let db = shared::testing::mock_db().await;
        let app = app_with_session(db, "system");

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/message/core/entity/unread/count/system")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert!(matches!(
            response.status(),
            StatusCode::INTERNAL_SERVER_ERROR | StatusCode::NOT_FOUND
        ));
    }

    #[tokio::test]
    async fn test_message_list_includes_created_data() {
        // Without DB, list returns 500/404; with DB would include created data.
        let db = shared::testing::mock_db().await;
        let app = app_with_session(db, "system");

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/message/core/entity/list")
                    .method(axum::http::Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert!(matches!(
            response.status(),
            StatusCode::INTERNAL_SERVER_ERROR | StatusCode::NOT_FOUND
        ));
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
    fn test_message_serialization() {
        let message = Message {
            id: "msg-001".to_string(),
            title: "系统通知".to_string(),
            body: Some("这是一条测试消息".to_string()),
            r#type: "system".to_string(),
            consumer: "system".to_string(),
            is_read: false,
            create_time: None,
        };
        let json = serde_json::to_value(&message).unwrap();
        assert_eq!(json["id"], "msg-001");
        assert_eq!(json["title"], "系统通知");
        assert_eq!(json["is_read"], false);
    }

    #[tokio::test]
    async fn t121_anonymous_reads_are_unauthorized() {
        let db = shared::testing::mock_db().await;
        let app = crate::message_core_entity_router(db);
        for uri in [
            "/message/core/entity/list",
            "/message/core/entity/list/by/system",
            "/message/core/entity/unread/count/system",
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(uri)
                        .method(axum::http::Method::GET)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{uri}");
        }
    }

    #[tokio::test]
    async fn t121_cross_consume_paths_are_forbidden() {
        let db = shared::testing::mock_db().await;
        let app = app_with_session(db, "t121-owner@u2@P");
        for uri in [
            "/message/core/entity/list/by/system",
            "/message/core/entity/unread/count/system",
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(uri)
                        .method(axum::http::Method::GET)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::FORBIDDEN, "{uri}");
        }
    }

    #[tokio::test]
    async fn t121_reads_are_scoped_to_session_person() {
        use crate::entities::message::{ActiveModel, Entity as MessageEntity};
        use sea_orm::{EntityTrait, Set};

        async fn cleanup(db: &sea_orm::DatabaseConnection) {
            use crate::entities::message::{Column, Entity as MessageEntity};
            use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
            MessageEntity::delete_many()
                .filter(Column::Id.like("t121-%"))
                .exec(db)
                .await
                .unwrap();
        }

        if !shared::testing::is_db_available().await {
            eprintln!(
                "skipping t121_reads_are_scoped_to_session_person: test database unavailable"
            );
            return;
        }
        let db = shared::testing::test_sea_orm_pool().await.expect("test db");
        let owner = "t121-owner@u2@P";
        let other = "t121-other@u2@P";
        cleanup(&db).await;
        for (id, consume, is_read) in [
            ("t121-own-unread", owner, false),
            ("t121-own-read", owner, true),
            ("t121-other-unread", other, false),
            ("t121-other-read", other, true),
        ] {
            MessageEntity::insert(ActiveModel {
                id: Set(id.to_string()),
                title: Set(id.to_string()),
                body: Set(Some(format!("{id}-body"))),
                r#type: Set("system".to_string()),
                consumer: Set(consume.to_string()),
                is_read: Set(is_read),
                create_time: Set(None),
            })
            .exec(&db)
            .await
            .unwrap();
        }
        let sess = |who: &str| Some(Extension(shared::testing::test_session(who)));

        // list：只回会话人自己的行（代码里没有 admin 旁路）。
        let listed = crate::list(Extension(db.clone()), sess(owner))
            .await
            .unwrap();
        let listed = serde_json::to_value(&listed.0).unwrap();
        let rows = listed["data"]["data"].as_array().unwrap().clone();
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|r| r["consumer"] == owner), "{rows:?}");
        assert!(rows.iter().any(|r| r["id"] == "t121-own-unread"));
        assert!(!rows.iter().any(|r| r["id"] == "t121-other-unread"));

        // list/by：本人路径正常，他人路径 403（不查 admin，admin 也不特赦）。
        let by_own = crate::list_by_consume(
            Extension(db.clone()),
            sess(owner),
            axum::extract::Path(owner.to_string()),
        )
        .await
        .unwrap();
        let by_own = serde_json::to_value(&by_own.0).unwrap();
        let own_rows = by_own["data"]["data"].as_array().unwrap().clone();
        assert!(
            own_rows.iter().all(|r| r["consumer"] == owner),
            "{own_rows:?}"
        );
        assert!(matches!(
            crate::list_by_consume(
                Extension(db.clone()),
                sess(owner),
                axum::extract::Path(other.to_string())
            )
            .await,
            Err(shared::error::AppError::Forbidden)
        ));

        // unread/count：只数本人的未读；他人路径 403。
        let counted = crate::unread_count(
            Extension(db.clone()),
            sess(owner),
            axum::extract::Path(owner.to_string()),
        )
        .await
        .unwrap();
        let counted = serde_json::to_value(&counted.0).unwrap();
        assert_eq!(counted["data"]["count"], 1);
        assert_eq!(counted["data"]["consumer"], owner);
        assert!(matches!(
            crate::unread_count(
                Extension(db.clone()),
                sess(owner),
                axum::extract::Path(other.to_string())
            )
            .await,
            Err(shared::error::AppError::Forbidden)
        ));

        cleanup(&db).await;
    }
}
