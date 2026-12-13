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
            ActionResult::success(serde_json::json!({"count": 0, "data": []}));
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
    async fn test_consume_list() {
        let pool = build_test_pool();
        // F7：consume_list 现在要求当前登录人会话（与生产 auth_middleware 注入一致）。
        let app =
            crate::router(pool).layer(axum::Extension(shared::testing::test_session("testuser")));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/message/consume/list/testuser/count/10")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_custom_create() {
        let pool = build_test_pool();
        let app = crate::router(pool);

        let body = serde_json::json!({"title": "test", "body": "test", "type": "info", "consumer": "test"}).to_string();
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/message/custom/create")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn test_mark_read() {
        let pool = build_test_pool();
        // round4-b73：mark_read 已收会话门——注入有效会话 Extension，
        // 保留原断言语义（路由可达 + handler 体直落死池 → 500）。
        let app = crate::router(pool).layer(axum::Extension(shared::testing::test_session(
            "message-mark-read-test",
        )));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/message/mark_read/test-id")
                    .method("POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_unread_count() {
        let pool = build_test_pool();
        // F7：unread_count 同样要求当前登录人会话。
        let app =
            crate::router(pool).layer(axum::Extension(shared::testing::test_session("testuser")));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/message/unread/count/testuser")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    // R317 M2: custom_create 的 INSERT 必须写 xconsumer（consume_list/unread_count 的读列），
    // 且与规范列 consumer 同值绑定；否则新系统消息对任何 consumer 都不可见。
    #[test]
    fn test_custom_create_insert_writes_xconsumer_column() {
        let src = include_str!("lib.rs");
        let start = src
            .find("pub async fn custom_create")
            .expect("custom_create must exist");
        let end = src[start..]
            .find("\npub async fn ")
            .map(|i| start + i)
            .unwrap_or(src.len());
        let func = &src[start..end];
        assert!(
            func.contains("INSERT INTO x_msg_message"),
            "custom_create must INSERT into x_msg_message"
        );
        let cols_start = func
            .find("(id, title, body, type, consumer")
            .expect("INSERT column list must start with canonical columns");
        let cols_end = func[cols_start..]
            .find(')')
            .map(|i| cols_start + i)
            .unwrap();
        let cols = &func[cols_start..cols_end];
        assert!(
            cols.contains("xconsumer"),
            "INSERT column list must include xconsumer so consume_list/unread_count (WHERE xconsumer=$1) can see new messages; got: {}",
            cols
        );
    }

    #[test]
    fn test_custom_create_xconsumer_reuses_consumer_placeholder() {
        let src = include_str!("lib.rs");
        let start = src
            .find("pub async fn custom_create")
            .expect("custom_create must exist");
        let end = src[start..]
            .find("\npub async fn ")
            .map(|i| start + i)
            .unwrap_or(src.len());
        let func = &src[start..end];
        let cols_start = func
            .find("(id, title, body, type, consumer")
            .expect("INSERT column list");
        let cols_end = func[cols_start..]
            .find(')')
            .map(|i| cols_start + i)
            .unwrap();
        let cols = func[cols_start..cols_end].trim_matches(|c| c == '(' || c == ')');
        let values_start = func.find("VALUES (").expect("VALUES clause");
        let values_end = func[values_start..]
            .find(')')
            .map(|i| values_start + i)
            .unwrap();
        let values = func[values_start..values_end]
            .trim_start_matches("VALUES ")
            .trim_matches(|c| c == '(' || c == ')');
        let col_names: Vec<&str> = cols.split(',').map(|s| s.trim()).collect();
        let val_parts: Vec<&str> = values.split(',').map(|s| s.trim()).collect();
        let ci = col_names
            .iter()
            .position(|&c| c == "consumer")
            .expect("consumer column");
        let xi = col_names
            .iter()
            .position(|&c| c == "xconsumer")
            .expect("xconsumer column");
        assert_eq!(
            val_parts[xi], val_parts[ci],
            "xconsumer must bind the same placeholder as consumer (同值写入); consumer={} xconsumer={}",
            val_parts[ci], val_parts[xi]
        );
    }

    #[test]
    fn test_consume_list_xcreatetime_null_tolerant() {
        let src = include_str!("lib.rs");
        let start = src
            .find("pub async fn consume_list")
            .expect("consume_list must exist");
        let end = src[start..]
            .find("\npub async fn ")
            .map(|i| start + i)
            .unwrap_or(src.len());
        let func = &src[start..end];
        assert!(
            func.contains("get::<_, Option<String>>(\"xcreateTime\")"),
            "consume_list must read nullable xcreateTime as Option<String> to avoid deserialization panic; got prefix: {}",
            &func[..func.len().min(240)]
        );
    }
    // t122：xconsumer 可空。源码守卫（无库环境也生效）：mark_read 必须按 Option<String> 取归属，
    // 空归属回错误信封而不是送归属门（空串只会被 admin 分支放行）。
    #[test]
    fn t122_mark_read_reads_xconsumer_as_nullable() {
        let src = include_str!("lib.rs");
        let start = src
            .find("pub async fn mark_read")
            .expect("mark_read must exist");
        let end = src[start..]
            .find("\npub async fn ")
            .map(|i| start + i)
            .unwrap_or(src.len());
        let func = &src[start..end];
        assert!(
            func.contains("get::<_, Option<String>>(\"xconsumer\")"),
            "mark_read must read nullable xconsumer as Option<String>; got: {}",
            &func[..func.len().min(400)]
        );
        assert!(
            func.contains("ActionResult::error(\"consume not found\")"),
            "empty owner must return the honest error envelope, not a fake success or 403"
        );
    }

    // t122：真库回归。NULL 归属行不得 500/403，也不得被标记；本人行正常标记；他人行 403。
    #[tokio::test]
    async fn t122_mark_read_null_xconsumer_is_honest_200_not_500() {
        if !shared::testing::is_db_available().await {
            eprintln!("t122: 跳过真库用例（DATABASE_URL 不可达）");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.expect("t122 真库连接");
        client
            .batch_execute(
                "DELETE FROM x_msg_message WHERE id LIKE 't122-%'; \
                 INSERT INTO x_msg_message (id, title, body, type, consumer, xconsumer, is_read, xid, xconsumed) VALUES \
                 ('t122-null', 't', 'b', 'info', 'c', NULL, false, 't122-null-xid', false), \
                 ('t122-own', 't', 'b', 'info', 'c', 't122-self', false, 't122-own-xid', false), \
                 ('t122-other', 't', 'b', 'info', 'c', 't122-other', false, 't122-other-xid', false);",
            )
            .await
            .expect("t122 夹具");

        let call = |xid: &str| {
            let pool = pool.clone();
            let xid = xid.to_string();
            async move {
                crate::mark_read(
                    axum::Extension(pool),
                    Some(axum::Extension(shared::testing::test_session("t122-self"))),
                    axum::extract::Path(xid),
                )
                .await
            }
        };

        // NULL 归属：200 错误信封（旧实现此处 panic → 500），且库里不被误标。
        let null_resp = call("t122-null-xid")
            .await
            .expect("NULL 归属不得 500/403，必须回 200 信封");
        let null_json = serde_json::to_value(&null_resp.0).expect("信封序列化");
        assert_eq!(
            null_json["type"], "error",
            "NULL 归属必须回错误信封：{null_json}"
        );
        assert_eq!(null_json["message"], "consume not found");
        assert!(
            null_json.get("data").is_none(),
            "错误信封不得伪造 markedRead 成功：{null_json}"
        );
        let marked: bool = client
            .query_one(
                "SELECT xconsumed FROM x_msg_message WHERE id = 't122-null'",
                &[],
            )
            .await
            .expect("查 NULL 行")
            .get("xconsumed");
        assert!(!marked, "NULL 归属行不得被标记已读");

        // 本人归属：成功信封，data 键精确仍是 {id, markedRead}，且真置已读。
        let own = call("t122-own-xid").await.expect("本人操作必须成功");
        let own_json = serde_json::to_value(&own.0).expect("信封序列化");
        assert_eq!(
            own_json["data"]["markedRead"],
            serde_json::json!(true),
            "本人操作必须标记成功：{own_json}"
        );
        let keys: Vec<&String> = own_json["data"]
            .as_object()
            .expect("data 对象")
            .keys()
            .collect();
        assert_eq!(
            keys,
            vec!["id", "markedRead"],
            "成功回包键必须仍是 {{id, markedRead}}"
        );
        let marked: bool = client
            .query_one(
                "SELECT xconsumed FROM x_msg_message WHERE id = 't122-own'",
                &[],
            )
            .await
            .expect("查本人行")
            .get("xconsumed");
        assert!(marked, "本人归属行必须被标记已读");

        // 他人归属：403，且不误标。
        let other = call("t122-other-xid").await;
        assert!(
            matches!(other, Err(shared::error::AppError::Forbidden)),
            "他人消息必须 403，实际：{:?}",
            other.map(|r| r.0.message)
        );
        let marked: bool = client
            .query_one(
                "SELECT xconsumed FROM x_msg_message WHERE id = 't122-other'",
                &[],
            )
            .await
            .expect("查他人行")
            .get("xconsumed");
        assert!(!marked, "他人归属行不得被标记已读");

        client
            .batch_execute("DELETE FROM x_msg_message WHERE id LIKE 't122-%';")
            .await
            .expect("t122 清理");
    }
}
