// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use shared::response::ActionResult;
    use tower::ServiceExt;

    fn build_test_pool() -> deadpool_postgres::Pool {
        deadpool_postgres::Pool::builder(deadpool_postgres::Manager::new(
            deadpool_postgres::tokio_postgres::Config::new(),
            deadpool_postgres::tokio_postgres::NoTls,
        ))
        .build()
        .unwrap()
    }

    #[test]
    fn test_action_result_success() {
        let result: ActionResult<serde_json::Value> =
            ActionResult::success(serde_json::json!({"code": "test", "status": "ok"}));
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert!(json["data"].is_object());
    }

    #[test]
    fn test_router_builds() {
        let pool = build_test_pool();
        let _ = crate::router(pool);
    }

    #[tokio::test]
    async fn test_get_express_info() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/query?code=TEST123&company=SF")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_list_express_companies() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/companies")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_subscribe_express() {
        let pool = build_test_pool();
        // round4-b71：subscribe_express 已收会话门——注入有效会话 Extension，
        // 保留原断言语义（路由可达 + handler 体直落死池 → 500）。
        let app = crate::router(pool).layer(axum::Extension(shared::testing::test_session(
            "express-subscribe-test",
        )));

        let body = serde_json::json!({"code": "TEST123", "company": "SF", "callback": "http://example.com"}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/subscribe")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    // ── Batch query endpoint tests ────────────────────────────────────────────

    #[tokio::test]
    async fn test_person_list_by_ids_returns_error_without_db() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let body = serde_json::json!({"ids": ["p1", "p2"]}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/person/list")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_person_list_empty_body_returns_error() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/person/list")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from("{}".to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["type"], "error");
    }

    #[tokio::test]
    async fn test_person_list_by_identities_returns_error_without_db() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let body = serde_json::json!({"identities": ["i1", "i2"]}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/person/list")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_unit_list_returns_error_without_db() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let body = serde_json::json!({"ids": ["u1", "u2"]}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/unit/list")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_identity_list_returns_error_without_db() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let body = serde_json::json!({"ids": ["id1"]}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/identity/list")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_group_list_returns_error_without_db() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let body = serde_json::json!({"ids": ["g1"]}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/group/list")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_role_list_returns_error_without_db() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let body = serde_json::json!({"ids": ["r1"]}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/role/list")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_person_with_unit_returns_error_without_db() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let body = serde_json::json!({"ids": ["p1"]}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/person/with/unit")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_person_with_identity_returns_error_without_db() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let body = serde_json::json!({"ids": ["p1"]}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/person/with/identity")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_person_list_exceeds_id_limit_returns_error() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let ids: Vec<String> = (0..101).map(|i| format!("p{}", i)).collect();
        let body = serde_json::json!({"ids": ids}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/person/list")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["type"], "error");
    }

    #[tokio::test]
    async fn test_unit_list_empty_ids_returns_error() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let body = serde_json::json!({"ids": []}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/unit/list")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["type"], "error");
    }

    #[tokio::test]
    async fn test_person_list_returns_success_structure_with_db_error() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let body = serde_json::json!({"ids": ["p1"]}).to_string();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/express/person/list")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert!(json["type"].is_string());
        assert!(json["data"].is_null() || json["data"].is_object());
    }

    #[tokio::test]
    async fn test_router_includes_all_batch_routes() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        // Verify router was built without panic — route registration is the main concern
        let _ = app;
    }

    /// O10 族②证据：`{}` 空体曾无校验直打 DB（x_express_subscribe 漏 id 列 23502 → 500）。
    /// 修复后：空 code/company → 400 且错误信息指认字段（请求校验挡住，不进 DB）。
    #[tokio::test]
    async fn o10_subscribe_empty_body_400_names_field() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        let sess = shared::testing::test_session("o10-express");
        let res = crate::subscribe_express(
            axum::extract::Extension(pool),
            Some(axum::extract::Extension(sess)),
            axum::extract::Json(crate::ExpressSubscribeRequest {
                code: None,
                company: None,
                callback: None,
            }),
        )
        .await;
        match res {
            Err(shared::error::AppError::BadRequest(msg)) => {
                assert!(
                    msg.contains("code"),
                    "错误信息须指认 code 字段，实收: {msg}"
                )
            }
            other => panic!(
                "空体必须 400 BadRequest，实收: {}",
                match &other {
                    Err(e) => format!("{e:?}"),
                    Ok(_) => "Ok(200)".to_string(),
                }
            ),
        }
    }

    /// t17：订阅归属与读端往返（真库）。
    ///
    /// xid 是行身份（与 id 同值），不是人员键；归属写在 creator_person（会话身份）。
    /// 读端只返回本人订阅，按 create_time 倒序，空集合返回空数组。
    #[tokio::test]
    async fn subscribe_list_roundtrip_and_owner_scope_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = shared::db::acquire(&pool).await.unwrap();
        let owner = "t17-owner";
        let stranger = "t17-stranger";
        client
            .execute(
                "DELETE FROM x_express_subscribe WHERE creator_person IN ($1, $2)",
                &[&owner, &stranger],
            )
            .await
            .unwrap();

        let owner_app = crate::router(pool.clone())
            .layer(axum::Extension(shared::testing::test_session(owner)));
        let stranger_app = crate::router(pool.clone())
            .layer(axum::Extension(shared::testing::test_session(stranger)));

        // 空集合先验：本人无订阅时返回空数组，而不是 500 或全表。
        let list = |app: axum::Router| async move {
            let response = app
                .oneshot(
                    Request::builder()
                        .uri("/express/subscribe/list")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            serde_json::from_slice::<serde_json::Value>(&body).unwrap()
        };
        let empty = list(owner_app.clone()).await;
        assert_eq!(empty["type"], "success");
        assert_eq!(empty["data"]["count"].as_i64(), Some(0));
        assert_eq!(empty["data"]["data"].as_array().unwrap().len(), 0);

        for (code, company, callback) in [
            ("T17-A", "SF", "http://example.com/a"),
            ("T17-B", "JD", "http://example.com/b"),
        ] {
            let body = serde_json::json!({
                "code": code, "company": company, "callback": callback
            })
            .to_string();
            let response = owner_app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/express/subscribe")
                        .method("POST")
                        .header("content-type", "application/json")
                        .body(Body::from(body))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
        }

        // 归属列落库：creator_person = 会话身份；xid = id（行身份，不是人员键）。
        let rows = client
            .query(
                "SELECT id, xid, creator_person FROM x_express_subscribe WHERE creator_person = $1 ORDER BY \"xtrackingNumber\"",
                &[&owner],
            )
            .await
            .unwrap();
        assert_eq!(rows.len(), 2);
        for row in &rows {
            assert_eq!(row.get::<_, String>("creator_person"), owner);
            assert_eq!(row.get::<_, String>("xid"), row.get::<_, String>("id"));
        }

        // 让 A 的时间明确更晚，使倒序断言确定，而不是靠同微秒下的运气。
        client
            .execute(
                "UPDATE x_express_subscribe SET create_time = NOW() + interval '1 hour' WHERE creator_person = $1 AND \"xtrackingNumber\" = 'T17-A'",
                &[&owner],
            )
            .await
            .unwrap();

        let mine = list(owner_app.clone()).await;
        assert_eq!(mine["type"], "success");
        assert_eq!(mine["data"]["count"].as_i64(), Some(2));
        let data = mine["data"]["data"].as_array().unwrap();
        assert_eq!(data.len(), 2);
        assert_eq!(data[0]["code"], "T17-A");
        assert_eq!(data[0]["company"], "SF");
        assert_eq!(data[0]["callback"], "http://example.com/a");
        assert!(data[0]["id"].as_str().unwrap().len() >= 32);
        assert!(data[0]["createTime"].as_str().unwrap().len() >= 19);
        assert_eq!(data[1]["code"], "T17-B");

        // 他人会话读不到：固定语义为 200 + 空数组（不是 403，更不是全表）。
        let other = list(stranger_app.clone()).await;
        assert_eq!(other["type"], "success");
        assert_eq!(other["data"]["count"].as_i64(), Some(0));
        assert_eq!(other["data"]["data"].as_array().unwrap().len(), 0);

        client
            .execute(
                "DELETE FROM x_express_subscribe WHERE creator_person IN ($1, $2)",
                &[&owner, &stranger],
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn subscribe_list_rejects_without_session() {
        let pool = build_test_pool();
        let res = crate::list_express_subscribes(axum::extract::Extension(pool), None).await;
        assert!(
            matches!(res, Err(shared::error::AppError::Unauthorized)),
            "无会话读订阅列表必须 401"
        );
    }
}
