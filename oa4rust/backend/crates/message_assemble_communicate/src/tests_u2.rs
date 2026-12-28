// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2 新增端点的路由可达测试与单元测试。
//!
//! 路由测试使用 mock_pool（无法建连）：请求命中路由后 handler 返回 500
//! （带 Session 提取器的 handler 因未注入会话同样 500），断言 500/非 404
//! 即可证明路由已注册且动词正确；404=路径缺失，405=动词缺失。
//! Router 构建本身会校验路径唯一性——重复注册将直接 panic。
//!
//! IDOR 门禁（require_admin fail-closed）通过对 handler 的直接调用验证：
//! mock_pool 下 is_admin 必然返回 false，任何写操作必须先得到 Forbidden。

#[cfg(test)]
mod u2_tests {
    use crate::{
        MAX_IM_FILE_SIZE, instant_currentperson_consumed_put, mass_create, mass_id_mockdeletetoget,
        mass_target_list, parse_im_message, router as message_router, sanitize_filename,
        ws_count_person,
    };
    use axum::Json;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::json;
    use shared::error::AppError;
    use shared::session::Session;
    use shared::testing::mock_pool;
    use tower::util::ServiceExt;

    async fn status_of(method: &str, uri: &str) -> StatusCode {
        let app = message_router(mock_pool());
        app.oneshot(
            Request::builder()
                .uri(uri)
                .method(method)
                .header("content-type", "application/json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
        .status()
    }

    async fn status_of_json(method: &str, uri: &str, body: String) -> StatusCode {
        let app = message_router(mock_pool());
        app.oneshot(
            Request::builder()
                .uri(uri)
                .method(method)
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap()
        .status()
    }

    fn test_session() -> Session {
        Session {
            token: "u2-test-token".to_string(),
            person_unique: "person-u2".to_string(),
            created_at: chrono::Utc::now().naive_utc(),
            expires_at: chrono::Utc::now().naive_utc() + chrono::Duration::hours(2),
        }
    }

    // ── 路由可达性：完全缺失的家族 ─────────────────────────────

    #[tokio::test]
    async fn u2_connector_route_reachable() {
        let status = status_of_json(
            "POST",
            "/message/assemble/communicate/connector",
            json!({"type": "taskCreate", "person": "u1", "title": "t", "body": {"k": 1}})
                .to_string(),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn u2_ws_family_reachable() {
        assert_eq!(
            status_of_json(
                "POST",
                "/message/assemble/communicate/ws",
                r#"{"person":"u1"}"#.to_string()
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("GET", "/message/assemble/communicate/ws/count/person").await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of(
                "GET",
                "/message/assemble/communicate/ws/list/person/current/node"
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("GET", "/message/assemble/communicate/ws/list/person").await,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn u2_mass_family_routes_registered() {
        // POST /mass 与 DELETE /mass/{id}、GET enable/type、GET mockdeletetoget
        // 均带 Session 提取器：router 未注入会话 → 500（而非 404/405）
        assert_eq!(
            status_of("POST", "/message/assemble/communicate/mass").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of("DELETE", "/message/assemble/communicate/mass/m-1").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_ne!(
            status_of(
                "GET",
                "/message/assemble/communicate/mass/m-1/mockdeletetoget"
            )
            .await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of(
                "GET",
                "/message/assemble/communicate/mass/m-1/mockdeletetoget"
            )
            .await,
            StatusCode::METHOD_NOT_ALLOWED
        );
    }

    // ── 路由可达性：契约动词链式补齐（405 = 动词仍缺失）───────

    #[test]
    fn w10_im_message_parser_preserves_body_quote_and_file_reference() {
        let parsed = parse_im_message(&json!({
            "conversationId": "conv-1",
            "body": "{\"type\":\"image\",\"fileId\":\"file-1\"}",
            "quoteMessageId": "msg-0"
        }))
        .expect("valid rich message");
        assert_eq!(parsed.conversation_id, "conv-1");
        assert_eq!(parsed.body_file_id.as_deref(), Some("file-1"));
        assert_eq!(parsed.quote_message_id.as_deref(), Some("msg-0"));
        assert_eq!(parsed.msg_type, "image");
    }

    #[test]
    fn w10_im_message_parser_rejects_invalid_or_empty_payloads() {
        assert!(parse_im_message(&json!({"body": "{}"})).is_err());
        assert!(
            parse_im_message(&json!({"conversationId": "conv-1", "body": "not-json"})).is_err()
        );
        assert!(parse_im_message(&json!({"conversationId": "conv-1", "body": "{}"})).is_err());
    }

    #[test]
    fn w10_upload_limits_and_sanitizes_names() {
        assert_eq!(sanitize_filename("../voice.webm"), "voice.webm");
        assert_eq!(sanitize_filename("..\\video.mp4"), "video.mp4");
        assert_eq!(MAX_IM_FILE_SIZE, 50 * 1024 * 1024);
    }

    // ── IDOR 门禁：fail-closed 直接调用验证 ────────────────────

    #[tokio::test]
    async fn u2_mass_create_requires_admin_before_any_db_write() {
        // is_admin 对不可用 DB fail-closed 返回 false → Forbidden（先于参数校验与 INSERT）
        let r = mass_create(
            axum::extract::Extension(mock_pool()),
            axum::extract::Extension(test_session()),
            Json(json!({"personList": ["u1"], "body": "hello"})),
        )
        .await;
        match r {
            Err(AppError::Forbidden) => {}
            other => panic!("expected Forbidden, got {:?}", other.map(|_| "ok")),
        }
    }

    #[tokio::test]
    async fn u2_mass_delete_requires_admin_fail_closed() {
        let r = mass_id_mockdeletetoget(
            axum::extract::Extension(mock_pool()),
            axum::extract::Extension(test_session()),
            axum::extract::Path("m-1".to_string()),
        )
        .await;
        match r {
            Err(AppError::Forbidden) => {}
            other => panic!("expected Forbidden, got {:?}", other.map(|_| "ok")),
        }
    }

    #[tokio::test]
    async fn u2_instant_consumed_put_hits_db_with_session_person() {
        // PUT 语义是把当前人员的 instant 标记已消费：无 DB 时必须失败，
        // 而不是返回假成功
        let r = instant_currentperson_consumed_put(
            axum::extract::Extension(mock_pool()),
            axum::extract::Extension(test_session()),
        )
        .await;
        assert!(matches!(r, Err(AppError::Unavailable(_))));
    }

    #[tokio::test]
    async fn u2_ws_count_person_fails_internal_without_db() {
        let r = ws_count_person(
            axum::extract::Extension(mock_pool()),
            Some(axum::extract::Extension(test_session())),
        )
        .await;
        assert!(matches!(r, Err(AppError::Unavailable(_))));
    }

    // ── 业务规则纯单元测试：群发目标人群 ───────────────────────

    #[tokio::test]
    async fn u2_mass_target_list_merges_and_dedups() {
        // 业务规则：personList/identityList/groupList/unitList 合并去重，
        // 空串不算有效目标（对应 ExceptionEmptyTarget）
        let targets = mass_target_list(&json!({
            "personList": ["u1", "u2"],
            "identityList": ["i1"],
            "groupList": ["g1", ""],
            "unitList": ["u1"]
        }));
        assert_eq!(targets.len(), 4);
        assert!(targets.contains(&"u1".to_string()));
        assert!(targets.contains(&"u2".to_string()));
        assert!(targets.contains(&"i1".to_string()));
        assert!(targets.contains(&"g1".to_string()));
        assert_eq!(targets.iter().filter(|t| *t == "u1").count(), 1);
    }

    #[tokio::test]
    async fn u2_mass_target_list_empty_when_no_targets() {
        // 无任何目标人群时返回空列表 —— mass_create 据此拒绝群发
        assert!(mass_target_list(&json!({})).is_empty());
        assert!(mass_target_list(&json!({"personList": [], "unitList": [""]})).is_empty());
    }

    #[tokio::test]
    async fn u2_ws_create_reports_false_without_open_session_semantics() {
        // ws_create 在无在线连接时如实返回 value=false（既有契约同义）；
        // 无 DB 时连接查询失败 → Internal，绝不假成功
        let pool = mock_pool();
        let client_err = crate::ws_create(
            axum::extract::Extension(pool),
            Some(axum::extract::Extension(shared::testing::test_session(
                "u1",
            ))),
            Json(json!({"person": "u1", "body": "hi"})),
        )
        .await;
        assert!(matches!(client_err, Err(AppError::Unavailable(_))));
    }

    async fn get_json(app: axum::Router, uri: &str) -> (StatusCode, serde_json::Value) {
        let resp = app
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), 65536).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    async fn post_json(
        app: axum::Router,
        uri: &str,
        body: serde_json::Value,
    ) -> (StatusCode, serde_json::Value) {
        let resp = app
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), 65536).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    fn ids(j: &serde_json::Value) -> Vec<String> {
        j["data"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .map(|r| r["id"].as_str().unwrap_or_default().to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// t85：近期消息/未读读端按会话人过滤，count 是独立总数而不是当前页行数。
    #[tokio::test]
    async fn t85_currentperson_instant_reads_filter_by_session_person() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t85-owner@u2@P";
        let other = "t85-other@u2@P";
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_message_consume WHERE id LIKE 't85-%'", &[])
            .await
            .unwrap();
        for (id, consume, consumed, mtype, ts) in [
            (
                "t85-own-unread",
                owner,
                false,
                "text",
                "2026-04-01 00:00:01",
            ),
            ("t85-own-read", owner, true, "text", "2026-04-01 00:00:02"),
            ("t85-own-im", owner, false, "im", "2026-04-01 00:00:03"),
            (
                "t85-other-unread",
                other,
                false,
                "text",
                "2026-04-01 00:00:04",
            ),
            ("t85-other-read", other, true, "text", "2026-04-01 00:00:05"),
        ] {
            c.execute(
                "INSERT INTO x_message_consume (id, consume, content, sender, consumed, type, create_time, consume_time) \
                 VALUES ($1,$2,$3,'t85-sender',$4,$5,$6,$6)",
                &[&id, &consume, &format!("t85 {id}"), &consumed, &mtype, &ts],
            )
            .await
            .unwrap();
        }
        drop(c);

        let base = "/message/assemble/communicate/instant/list/currentperson";
        let owner_app = || {
            crate::router(pool.clone()).layer(axum::extract::Extension(
                shared::testing::test_session(owner),
            ))
        };
        let other_app = || {
            crate::router(pool.clone()).layer(axum::extract::Extension(
                shared::testing::test_session(other),
            ))
        };
        let admin_app = || {
            crate::router(pool.clone()).layer(axum::extract::Extension(
                shared::testing::test_session("admin"),
            ))
        };

        let cases: Vec<(String, usize, Vec<&str>)> = vec![
            (
                format!("{base}/count/100/asc"),
                3,
                vec!["t85-own-unread", "t85-own-read", "t85-own-im"],
            ),
            (
                format!("{base}/count/100/desc"),
                3,
                vec!["t85-own-im", "t85-own-read", "t85-own-unread"],
            ),
            (
                format!("{base}/consumed/count/100/asc"),
                1,
                vec!["t85-own-read"],
            ),
            (
                format!("{base}/consumed/count/100/desc"),
                1,
                vec!["t85-own-read"],
            ),
            (
                format!("{base}/noim/count/100/desc"),
                2,
                vec!["t85-own-read", "t85-own-unread"],
            ),
            (
                format!("{base}/not/consumed/count/100/asc"),
                2,
                vec!["t85-own-unread", "t85-own-im"],
            ),
            (
                format!("{base}/not/consumed/count/100/desc"),
                2,
                vec!["t85-own-im", "t85-own-unread"],
            ),
        ];
        for (uri, expected_count, expected_ids) in &cases {
            let (status, body) = get_json(owner_app(), uri).await;
            assert_eq!(status, StatusCode::OK, "{uri} {body}");
            let expected: Vec<String> = expected_ids.iter().map(|s| s.to_string()).collect();
            assert_eq!(ids(&body), expected, "{uri} {body}");
            assert_eq!(
                body["count"].as_i64(),
                Some(*expected_count as i64),
                "{uri} {body}"
            );
            assert!(
                !ids(&body).iter().any(|id| id.starts_with("t85-other")),
                "{uri} {body}"
            );
        }

        // count 独立于分页：LIMIT 1 时 data 只有 1 行，count 仍是本人总数 3。
        let (status, body) = get_json(owner_app(), &format!("{base}/count/1/asc")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids(&body).len(), 1, "{body}");
        assert_eq!(body["count"].as_i64(), Some(3), "count 必须是总数: {body}");

        // 双视角互换：他人只看到自己的行。
        let (status, body) = get_json(other_app(), &format!("{base}/count/100/asc")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids(&body),
            vec!["t85-other-unread", "t85-other-read"],
            "{body}"
        );
        assert_eq!(body["count"].as_i64(), Some(2), "{body}");
        let (status, body) =
            get_json(other_app(), &format!("{base}/not/consumed/count/100/asc")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids(&body), vec!["t85-other-unread"], "{body}");
        assert_eq!(body["count"].as_i64(), Some(1), "{body}");

        // admin 不特赦：只看自己 consume 的行，看不到 t85 种子。
        for uri in [
            format!("{base}/count/100/asc"),
            format!("{base}/consumed/count/100/desc"),
        ] {
            let (status, body) = get_json(admin_app(), &uri).await;
            assert_eq!(status, StatusCode::OK, "{uri} {body}");
            assert!(
                !ids(&body).iter().any(|id| id.starts_with("t85-")),
                "admin 不特赦: {uri} {body}"
            );
        }

        // 7 条路由无会话一律 401。
        for (uri, _, _) in &cases {
            let (status, _) = get_json(crate::router(pool.clone()), uri).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
        }

        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_message_consume WHERE id LIKE 't85-%'", &[])
            .await
            .unwrap();
    }

    /// t106：keyset 翻页族（instant/mass × next/prev）必须有会话门与归属谓词。
    ///
    /// 修复前三处失守（真机已复现）：无会话也能顺着任意 id 游标把全库消息翻出来。
    /// 本用例三类断言：
    ///   1. 本人会话只看到自己的行（instant 按 consume，mass 按 sender）；
    ///   2. 匿名（无会话）一律 401，并且在任何 DB 读之前就挡下；
    ///   3. 反向：mass 族对 admin 会话放开全量（MESSAGE_SENDER_OWNER_PREDICATE 语义），
    ///      instant 族**不特赦**——consume 是收件人列，管理员身份不构成读他人收件箱的理由。
    #[tokio::test]
    async fn t106_keyset_paging_requires_session_and_owner() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t106-owner@u2@P";
        let other = "t106-other";
        let admin = "t106-admin@u2@P";
        let c = pool.get().await.unwrap();

        // 清干净本轮夹具（含上一轮残留）
        for sql in [
            "DELETE FROM x_message WHERE id LIKE 't106-%'",
            "DELETE FROM x_message_consume WHERE id LIKE 't106-%'",
        ] {
            c.execute(sql, &[]).await.unwrap();
        }

        // x_message：本人 3 条（sender=owner）+ 他人 2 条（sender=t106-other），create_time 递增
        for (id, sender, ts) in [
            ("t106-m-own-1", owner, "2026-05-01 00:00:01"),
            ("t106-m-own-2", owner, "2026-05-01 00:00:02"),
            ("t106-m-own-3", owner, "2026-05-01 00:00:03"),
            ("t106-m-other-1", other, "2026-05-01 00:00:04"),
            ("t106-m-other-2", other, "2026-05-01 00:00:05"),
        ] {
            c.execute(
                "INSERT INTO x_message (id, mass_id, content, sender, create_time) VALUES ($1,'t106-mass',$1,$2,$3)",
                &[&id, &sender, &ts],
            )
            .await
            .unwrap();
        }

        // x_message_consume：本人 2 条（consume=owner）+ 他人 2 条（consume=other）
        for (id, consume, sender, ts) in [
            (
                "t106-c-own-1",
                owner,
                "t106-sender-a",
                "2026-05-02 00:00:01",
            ),
            (
                "t106-c-own-2",
                owner,
                "t106-sender-a",
                "2026-05-02 00:00:02",
            ),
            (
                "t106-c-other-1",
                other,
                "t106-sender-b",
                "2026-05-02 00:00:03",
            ),
            (
                "t106-c-other-2",
                other,
                "t106-sender-b",
                "2026-05-02 00:00:04",
            ),
        ] {
            c.execute(
                "INSERT INTO x_message_consume (id, consume, content, sender, consumed, type, create_time, consume_time) \
                 VALUES ($1,$2,$1,$3,false,'text',$4,$4)",
                &[&id, &consume, &sender, &ts],
            )
            .await
            .unwrap();
        }

        // admin 夹具：auth_role(admin) + auth_person(unique_id=admin) + auth_person_role
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&admin],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM auth_person WHERE id = $1", &[&admin])
            .await
            .unwrap();
        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('t106-role-admin', 'admin', false) \
             ON CONFLICT (id) DO UPDATE SET name = 'admin', disable = false",
            &[],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, admin, admin, "t106 admin").await;
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, 't106-role-admin', 't106-unit')",
            &[&admin],
        )
        .await
        .unwrap();
        drop(c);

        let app = |who: Option<&str>| {
            let base = crate::router(pool.clone());
            match who {
                Some(p) => base.layer(axum::extract::Extension(shared::testing::test_session(p))),
                None => base,
            }
        };
        let mass_next = "/message/assemble/communicate/mass/list/t106-m-own-1/next/10";
        let mass_prev = "/message/assemble/communicate/mass/list/t106-m-own-3/prev/10";
        let instant_next = "/message/assemble/communicate/instant/list/t106-c-own-1/next/10";
        let instant_prev = "/message/assemble/communicate/instant/list/t106-c-own-2/prev/10";

        // ── 匿名：四个端点一律 401 ──
        for uri in [mass_next, mass_prev, instant_next, instant_prev] {
            let (status, body) = get_json(app(None), uri).await;
            assert_eq!(
                status,
                StatusCode::UNAUTHORIZED,
                "无会话必须 401，不得顺游标读他人消息: {uri} {body}"
            );
        }

        // ── 本人会话：只看得到自己的行 ──
        let (status, body) = get_json(app(Some(owner)), mass_next).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let seen = ids(&body);
        assert!(
            seen.contains(&"t106-m-own-2".to_string())
                && seen.contains(&"t106-m-own-3".to_string()),
            "本人游标之后的消息必须可达: {body}"
        );
        assert!(
            !seen.iter().any(|id| id.contains("other")),
            "mass next 不得返回他人消息: {body}"
        );
        // count 语义保持「本批行数」，不是总数
        assert_eq!(body["count"].as_i64(), Some(seen.len() as i64), "{body}");

        let (status, body) = get_json(app(Some(owner)), mass_prev).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let seen = ids(&body);
        assert!(
            seen.contains(&"t106-m-own-1".to_string())
                && seen.contains(&"t106-m-own-2".to_string()),
            "本人游标之前的消息必须可达: {body}"
        );
        assert!(
            !seen.iter().any(|id| id.contains("other")),
            "mass prev 不得返回他人消息: {body}"
        );

        let (status, body) = get_json(app(Some(owner)), instant_next).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let seen = ids(&body);
        assert_eq!(
            seen,
            vec!["t106-c-own-2".to_string()],
            "instant next 只看本人 consume: {body}"
        );
        assert_eq!(body["count"].as_i64(), Some(1), "{body}");

        let (status, body) = get_json(app(Some(owner)), instant_prev).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids(&body),
            vec!["t106-c-own-1".to_string()],
            "instant prev 只看本人 consume: {body}"
        );

        // 他人会话视角互换：只看到他人自己的行，看不到 owner 的
        let (status, body) = get_json(app(Some(other)), instant_next).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let seen = ids(&body);
        assert_eq!(
            seen,
            vec!["t106-c-other-1".to_string(), "t106-c-other-2".to_string()],
            "他人会话沿同一游标只翻到自己的两行: {body}"
        );
        assert!(!seen.iter().any(|id| id.contains("own")), "{body}");

        // ── 反向：admin 在 mass 族读全量（sender-or-admin 语义），instant 族不特赦 ──
        let (status, body) = get_json(app(Some(admin)), mass_next).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(
            ids(&body).contains(&"t106-m-other-1".to_string()),
            "admin 在 mass 族应可读他人行（MESSAGE_SENDER_OWNER_PREDICATE 语义）: {body}"
        );

        let (status, body) = get_json(app(Some(admin)), instant_next).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(
            !ids(&body).iter().any(|id| id.starts_with("t106-")),
            "instant 族不特赦：管理员身份不构成读他人收件箱的理由: {body}"
        );

        // ── 清理 ──
        let c = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM x_message WHERE id LIKE 't106-%'",
            "DELETE FROM x_message_consume WHERE id LIKE 't106-%'",
        ] {
            c.execute(sql, &[]).await.unwrap();
        }
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&admin],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM auth_person WHERE id = $1", &[&admin])
            .await
            .unwrap();
        c.execute("DELETE FROM auth_role WHERE id = 't106-role-admin'", &[])
            .await
            .unwrap();
    }

    /// t119：收件箱 7 个读端点必须有会话门并按会话人收窄到本人 consume。
    ///
    /// 修复前（真机已复现）：GET /receive/{他人} 无会话门，任意登录用户可读他人未读消息。
    /// 本用例断言：本人可读自己的行；路径 consume 指向他人 → 403 且不返回他人行；
    /// 匿名 → 401；instant 两族与 consume/type 只回本人行；admin 也不特赦。
    #[tokio::test]
    async fn t119_inbox_reads_require_session_and_owner() {
        if !shared::testing::is_db_available().await {
            eprintln!(
                "skipping t119_inbox_reads_require_session_and_owner: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t119-owner@u2@P";
        let other = "t119-other@u2@P";
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_message_consume WHERE id LIKE 't119-%'", &[])
            .await
            .unwrap();
        for (id, consume, sender, consumed, mtype, ts) in [
            (
                "t119-own-unread",
                owner,
                "t119-s1",
                false,
                "text",
                "2026-06-01 00:00:01",
            ),
            (
                "t119-own-read",
                owner,
                "t119-s1",
                true,
                "text",
                "2026-06-01 00:00:02",
            ),
            (
                "t119-own-im",
                owner,
                "t119-s2",
                false,
                "im",
                "2026-06-01 00:00:03",
            ),
            (
                "t119-own-self",
                owner,
                owner,
                false,
                "text",
                "2026-06-01 00:00:07",
            ),
            (
                "t119-other-unread",
                other,
                "t119-s1",
                false,
                "text",
                "2026-06-01 00:00:04",
            ),
            (
                "t119-other-read",
                other,
                "t119-s1",
                true,
                "text",
                "2026-06-01 00:00:05",
            ),
            (
                "t119-other-im",
                other,
                "t119-s2",
                false,
                "im",
                "2026-06-01 00:00:06",
            ),
            (
                "t119-other-self",
                other,
                other,
                false,
                "text",
                "2026-06-01 00:00:08",
            ),
        ] {
            c.execute(
                "INSERT INTO x_message_consume (id, consume, content, sender, consumed, type, create_time, consume_time) \
                 VALUES ($1,$2,$1,$3,$4,$5,$6,$6)",
                &[&id, &consume, &sender, &consumed, &mtype, &ts],
            )
            .await
            .unwrap();
        }
        drop(c);

        let app = |who: Option<&str>| {
            let base = crate::router(pool.clone());
            match who {
                Some(p) => base.layer(axum::extract::Extension(shared::testing::test_session(p))),
                None => base,
            }
        };
        let base = "/message/assemble/communicate";
        let receive_own = format!("{base}/receive/{owner}");
        let receive_other = format!("{base}/receive/{other}");
        let list_own = format!("{base}/consume/list/{owner}/count/100");
        let list_other = format!("{base}/consume/list/{other}/count/100");
        let cur_own = format!("{base}/consume/list/{owner}/currentperson/count/100");
        let cur_other = format!("{base}/consume/list/{other}/currentperson/count/100");
        let person_own = format!("{base}/consume/list/{owner}/person/t119-s1/count/100");
        let person_other = format!("{base}/consume/list/{other}/person/t119-s1/count/100");
        let type_text = format!("{base}/consume/type/text");
        let instant = format!("{base}/instant/currentperson/consumed");
        let instant_all = format!("{base}/instant/currentperson/consumed/all");

        // ── 匿名：7 个端点一律 401（在 acquire 之前）──
        for uri in [
            &receive_own,
            &list_own,
            &cur_own,
            &person_own,
            &type_text,
            &instant,
            &instant_all,
        ] {
            let (status, body) = get_json(app(None), uri).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri} {body}");
        }

        // ── 本人会话：行形状与信封不变，且只回本人行 ──
        let (status, body) = get_json(app(Some(owner)), &receive_own).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids(&body),
            vec![
                "t119-own-unread".to_string(),
                "t119-own-im".to_string(),
                "t119-own-self".to_string()
            ],
            "{body}"
        );
        assert_eq!(body["count"].as_i64(), Some(3), "count 是本批行数: {body}");

        let (status, body) = get_json(app(Some(owner)), &list_own).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids(&body),
            vec![
                "t119-own-self".to_string(),
                "t119-own-im".to_string(),
                "t119-own-read".to_string(),
                "t119-own-unread".to_string()
            ],
            "{body}"
        );
        assert_eq!(body["count"].as_i64(), Some(4), "{body}");

        let (status, body) = get_json(app(Some(owner)), &cur_own).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids(&body), vec!["t119-own-self".to_string()], "{body}");

        let (status, body) = get_json(app(Some(owner)), &person_own).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids(&body),
            vec!["t119-own-read".to_string(), "t119-own-unread".to_string()],
            "{body}"
        );

        let (status, body) = get_json(app(Some(owner)), &type_text).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids(&body),
            vec![
                "t119-own-self".to_string(),
                "t119-own-read".to_string(),
                "t119-own-unread".to_string()
            ],
            "{body}"
        );

        let (status, body) = get_json(app(Some(owner)), &instant).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids(&body), vec!["t119-own-read".to_string()], "{body}");

        let (status, body) = get_json(app(Some(owner)), &instant_all).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids(&body), vec!["t119-own-read".to_string()], "{body}");

        // 双视角：other 只看到自己的行。
        let (status, body) = get_json(app(Some(other)), &receive_other).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids(&body),
            vec![
                "t119-other-unread".to_string(),
                "t119-other-im".to_string(),
                "t119-other-self".to_string()
            ],
            "{body}"
        );
        let (status, body) = get_json(app(Some(other)), &instant).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids(&body), vec!["t119-other-read".to_string()], "{body}");

        // ── 越权：路径 consume 指向他人 → 403，且响应不携带他人行 ──
        for uri in [&receive_other, &list_other, &cur_other, &person_other] {
            let (status, body) = get_json(app(Some(owner)), uri).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{uri} {body}");
            assert!(
                !body.to_string().contains("t119-other"),
                "403 不得回带他人行: {uri} {body}"
            );
        }

        // ── admin 也不特赦：收件箱是私人面（同 t106 instant 族口径）──
        let (status, body) = get_json(app(Some("admin")), &receive_other).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

        // ── 清理 ──
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_message_consume WHERE id LIKE 't119-%'", &[])
            .await
            .unwrap();
    }

    /// t123：收件箱三端点的会话门必须早于任何数据库访问。
    /// mock_pool 无法建连：若没有会话门，handler 会先 acquire 失败返回 500；
    /// 实测 401 才证明 require_session 在 pool.get() 之前。
    #[tokio::test]
    async fn t123_inbox_routes_require_session_before_db() {
        let base = "/message/assemble/communicate/message/inbox";
        assert_eq!(
            status_of("GET", &format!("{base}/paging/1/size/10")).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("GET", &format!("{base}/unread/count")).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of_json("POST", &format!("{base}/read"), "{}".to_string()).await,
            StatusCode::UNAUTHORIZED
        );
    }

    /// t123（真库）：收件箱按会话成员可见；isRead / 未读计数来自 per-person
    /// 水位表 x_message_conversation_ext.last_read_time，不用全局 consumed 列。
    #[tokio::test]
    async fn t123_inbox_membership_and_read_watermark() {
        if !shared::testing::is_db_available().await {
            eprintln!(
                "skipping t123_inbox_membership_and_read_watermark: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = shared::testing::test_pool();
        let me = "t123-me@u2@P";
        let other = "t123-other@u2@P";
        let conv_a = "t123-conv-a";
        let conv_b = "t123-conv-b";
        let msg_a_other = "t123-msg-a-other";
        let msg_a_me = "t123-msg-a-me";
        let msg_b_other = "t123-msg-b-other";
        let cleanup = [
            "DELETE FROM x_message WHERE id LIKE 't123-%'",
            "DELETE FROM x_message_conversation_member WHERE conversation_id LIKE 't123-%'",
            "DELETE FROM x_message_conversation_ext WHERE conversation_id LIKE 't123-%'",
            "DELETE FROM x_message_conversation WHERE id LIKE 't123-%'",
        ];
        let c = pool.get().await.unwrap();
        for sql in cleanup {
            c.execute(sql, &[]).await.unwrap();
        }
        for (id, name) in [(conv_a, "t123 A"), (conv_b, "t123 B")] {
            c.execute(
                "INSERT INTO x_message_conversation (id, name, type, create_time) VALUES ($1, $2, 'group', NOW()::text)",
                &[&id, &name],
            )
            .await
            .unwrap();
        }
        // 会话 A：me 与 other 都是成员；会话 B：只有 other。
        for (id, conv, person) in [
            ("t123-mem-a-me", conv_a, me),
            ("t123-mem-a-other", conv_a, other),
            ("t123-mem-b-other", conv_b, other),
        ] {
            c.execute(
                "INSERT INTO x_message_conversation_member (id, conversation_id, person_id, create_time, join_time) VALUES ($1, $2, $3, NOW()::text, NOW()::text)",
                &[&id, &conv, &person],
            )
            .await
            .unwrap();
        }
        for (id, conv, content, sender, ts) in [
            (
                msg_a_other,
                conv_a,
                "t123 content a other",
                other,
                "2000-01-01 00:00:01",
            ),
            (
                msg_a_me,
                conv_a,
                "t123 content a me",
                me,
                "2000-01-01 00:00:02",
            ),
            (
                msg_b_other,
                conv_b,
                "t123 content b other",
                other,
                "2000-01-01 00:00:03",
            ),
        ] {
            c.execute(
                "INSERT INTO x_message (id, conversation_id, content, sender, type, create_time) VALUES ($1, $2, $3, $4, 'text', $5)",
                &[&id, &conv, &content, &sender, &ts],
            )
            .await
            .unwrap();
        }
        drop(c);

        let app = |who: Option<&str>| {
            let base = crate::router(pool.clone());
            match who {
                Some(p) => base.layer(axum::extract::Extension(shared::testing::test_session(p))),
                None => base,
            }
        };
        let base = "/message/assemble/communicate/message/inbox";
        let inbox = format!("{base}/paging/1/size/10");
        let unread = format!("{base}/unread/count");
        let read = format!("{base}/read");

        // ── 匿名：三端点一律 401（真库路由，不是 mock）──
        for uri in [&inbox, &unread] {
            let (status, body) = get_json(app(None), uri).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri} {body}");
        }
        let (status, body) = post_json(app(None), &read, json!({})).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");

        // ── 成员可见性：只回会话 A 的两条（B 只有 other，不是我的会话）──
        let (status, body) = get_json(app(Some(me)), &inbox).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids(&body),
            vec![msg_a_me.to_string(), msg_a_other.to_string()],
            "{body}"
        );
        assert_eq!(body["count"].as_i64(), Some(2), "{body}");
        assert!(!body.to_string().contains("t123 content b other"), "{body}");
        assert_eq!(
            body["data"][0]["conversationId"].as_str(),
            Some(conv_a),
            "{body}"
        );
        // t138 口径：data[0] 是我发的（恒已读），data[1] 是他人发的且无水位（未读）。
        assert_eq!(body["data"][0]["isRead"].as_bool(), Some(true), "{body}");
        assert_eq!(body["data"][1]["isRead"].as_bool(), Some(false), "{body}");

        // ── 未读：只算别人发的（other 在 A 发 1 条；我自己那条不算；B 不是我的会话）──
        let (status, body) = get_json(app(Some(me)), &unread).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["count"].as_i64(), Some(1), "{body}");
        assert_eq!(body["data"]["person"].as_str(), Some(me), "{body}");
        // other 的视角：A 里我发的那条是他未读，B 里自己发的不算 → 也是 1。
        let (status, body) = get_json(app(Some(other)), &unread).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["count"].as_i64(), Some(1), "{body}");

        // ── 非成员会话不得替它写水位 ──
        let (status, body) =
            post_json(app(Some(me)), &read, json!({"conversationId": conv_b})).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

        // ── 标记全部：只对我的会话（A）写一行水位 ──
        let (status, body) = post_json(app(Some(me)), &read, json!({})).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["updated"].as_i64(), Some(1), "{body}");
        assert_eq!(body["data"]["person"].as_str(), Some(me), "{body}");
        let c = pool.get().await.unwrap();
        let ext_rows: i64 = c
            .query_one(
                "SELECT COUNT(*) FROM x_message_conversation_ext WHERE conversation_id LIKE 't123-%' AND person = $1",
                &[&me],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(ext_rows, 1, "per-person 水位只应有一行（A）");

        // ── 标记后：未读归零、两条 isRead 均为 true ──
        let (status, body) = get_json(app(Some(me)), &unread).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["count"].as_i64(), Some(0), "{body}");
        let (status, body) = get_json(app(Some(me)), &inbox).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        for row in body["data"].as_array().unwrap() {
            assert_eq!(row["isRead"].as_bool(), Some(true), "{body}");
        }

        // ── 已存在水位行时走 UPDATE，不产生第二行 ──
        let (status, body) =
            post_json(app(Some(me)), &read, json!({"conversationId": conv_a})).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["updated"].as_i64(), Some(1), "{body}");
        let ext_rows: i64 = c
            .query_one(
                "SELECT COUNT(*) FROM x_message_conversation_ext WHERE conversation_id = $1 AND person = $2",
                &[&conv_a, &me],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(ext_rows, 1);

        // ── admin 不特赦：管理员不是成员就看不到 t123 的会话 ──
        let (status, body) = get_json(app(Some("admin")), &inbox).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(
            !ids(&body).iter().any(|id| id.starts_with("t123-")),
            "{body}"
        );

        // ── 清理 ──
        for sql in cleanup {
            c.execute(sql, &[]).await.unwrap();
        }
    }

    /// t138（真库）：列表 isRead 与未读计数必须同口径——自发消息恒为已读。
    ///
    /// 缺陷现场：会话没有 x_message_conversation_ext 水位行时，列表 is_read 只判水位，
    /// 把自己发的消息也标成未读，而 unread/count 有 sender<>actor 返回 0，同屏矛盾。
    /// 本用例断言三态：自发无水位 → isRead=true 且不计未读；他人无水位 → isRead=false
    /// 且计未读；匿名 → 401。
    /// t96（真库）：收件箱 keyset 游标在翻页期间顶部插入新消息时不跳条/不重复；
    /// 同 create_time 按 id 决胜；非法游标 400；旧 offset 分页保持兼容。
    #[tokio::test]
    async fn t96_inbox_cursor_paging_no_skip_on_new_message() {
        if !shared::testing::is_db_available().await {
            eprintln!(
                "skipping t96_inbox_cursor_paging_no_skip_on_new_message: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = shared::testing::test_pool();
        let me = "t96-cur-me@u2@P";
        let conv = "t96-cur-conv";
        let cleanup = [
            "DELETE FROM x_message WHERE id LIKE 't96-cur-%'",
            "DELETE FROM x_message_conversation_member WHERE conversation_id LIKE 't96-cur-%'",
            "DELETE FROM x_message_conversation_ext WHERE conversation_id LIKE 't96-cur-%'",
            "DELETE FROM x_message_conversation WHERE id LIKE 't96-cur-%'",
        ];
        let c = pool.get().await.unwrap();
        for sql in cleanup {
            c.execute(sql, &[]).await.unwrap();
        }
        c.execute(
            "INSERT INTO x_message_conversation (id, name, type, create_time) VALUES ($1, 't96 conv', 'group', NOW()::text)",
            &[&conv],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_message_conversation_member (id, conversation_id, person_id, create_time, join_time) VALUES ('t96-cur-mem', $1, $2, NOW()::text, NOW()::text)",
            &[&conv, &me],
        )
        .await
        .unwrap();
        for n in 1..=6 {
            let id = format!("t96-cur-m{n:02}");
            let ts = format!("2000-01-01 00:00:{n:02}");
            c.execute(
                "INSERT INTO x_message (id, conversation_id, content, sender, type, create_time) VALUES ($1, $2, 't96', 'other', 'text', $3)",
                &[&id, &conv, &ts],
            )
            .await
            .unwrap();
        }
        drop(c);

        let app = crate::router(pool.clone())
            .layer(axum::extract::Extension(shared::testing::test_session(me)));
        let base = "/message/assemble/communicate/message/inbox/paging";
        let (status, body) = get_json(app.clone(), &format!("{base}/1/size/3")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids(&body),
            vec!["t96-cur-m06", "t96-cur-m05", "t96-cur-m04"],
            "{body}"
        );
        let cursor = ids(&body).last().cloned().unwrap_or_default();
        assert!(!cursor.is_empty(), "满页必须给出末行 id 作为游标: {body}");

        // 顶部插入一条更新的消息：旧 offset 翻页会把 m04 再读一遍并跳过 m01。
        let c = pool.get().await.unwrap();
        c.execute(
            "INSERT INTO x_message (id, conversation_id, content, sender, type, create_time) VALUES ('t96-cur-m07', $1, 't96', 'other', 'text', '2000-01-01 00:00:07')",
            &[&conv],
        )
        .await
        .unwrap();
        drop(c);

        let (status, body2) =
            get_json(app.clone(), &format!("{base}/1/size/3?cursor={cursor}")).await;
        assert_eq!(status, StatusCode::OK, "{body2}");
        assert_eq!(
            ids(&body2),
            vec!["t96-cur-m03", "t96-cur-m02", "t96-cur-m01"],
            "顶部插入新消息后游标续页不得跳条/重复: {body2}"
        );
        let cursor2 = ids(&body2).last().cloned().unwrap_or_default();
        assert!(!cursor2.is_empty(), "续页仍满页必须给出下一游标: {body2}");
        let (status, body3) =
            get_json(app.clone(), &format!("{base}/1/size/3?cursor={cursor2}")).await;
        assert_eq!(status, StatusCode::OK, "{body3}");
        assert!(ids(&body3).is_empty(), "尾页应为空: {body3}");

        // 非法游标必须 400，不能静默退化成第一页。
        let (status, bad) =
            get_json(app.clone(), &format!("{base}/1/size/3?cursor=bad%20cursor")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");

        // 格式合法但行已不存在的游标：空页而非跳条/重行（与 shared::db::keyset 同口径）。
        let (status, missing) = get_json(
            app.clone(),
            &format!("{base}/1/size/3?cursor=t96-cur-nonexistent"),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{missing}");
        assert!(ids(&missing).is_empty(), "{missing}");

        // 同 create_time 的 ties 按 id DESC 稳定决胜，逐条游标不丢不重。
        let c = pool.get().await.unwrap();
        for id in ["t96-cur-tie-a", "t96-cur-tie-b"] {
            c.execute(
                "INSERT INTO x_message (id, conversation_id, content, sender, type, create_time) VALUES ($1, $2, 'tie', 'other', 'text', '2000-01-01 00:01:00')",
                &[&id, &conv],
            )
            .await
            .unwrap();
        }
        drop(c);
        let (status, tie1) = get_json(app.clone(), &format!("{base}/1/size/1")).await;
        assert_eq!(status, StatusCode::OK, "{tie1}");
        assert_eq!(
            ids(&tie1),
            vec!["t96-cur-tie-b"],
            "同时间戳按 id DESC 决胜: {tie1}"
        );
        let tie_cursor = ids(&tie1).last().cloned().unwrap_or_default();
        let (status, tie2) =
            get_json(app.clone(), &format!("{base}/1/size/1?cursor={tie_cursor}")).await;
        assert_eq!(status, StatusCode::OK, "{tie2}");
        assert_eq!(ids(&tie2), vec!["t96-cur-tie-a"], "同时间戳第二条: {tie2}");
        let tie_cursor2 = ids(&tie2).last().cloned().unwrap_or_default();
        let (status, tie3) = get_json(
            app.clone(),
            &format!("{base}/1/size/1?cursor={tie_cursor2}"),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{tie3}");
        assert_eq!(
            ids(&tie3),
            vec!["t96-cur-m07"],
            "并列之后回到次新消息: {tie3}"
        );

        // 旧 offset 分页兼容：page=2/size=3 仍可用且排序稳定。
        let (status, legacy) = get_json(app, &format!("{base}/2/size/3")).await;
        assert_eq!(status, StatusCode::OK, "{legacy}");
        assert_eq!(
            legacy["data"].as_array().map(|a| a.len()),
            Some(3),
            "{legacy}"
        );

        let c = pool.get().await.unwrap();
        for sql in cleanup {
            c.execute(sql, &[]).await.unwrap();
        }
    }

    /// t102（真库）：自包含复合游标在上一页末行被硬删后仍能续页，不重不跳；
    /// 旧 id 游标与非法游标口径不变。
    #[tokio::test]
    async fn t102_inbox_cursor_survives_hard_delete_of_cursor_row() {
        if !shared::testing::is_db_available().await {
            eprintln!(
                "skipping t102_inbox_cursor_survives_hard_delete_of_cursor_row: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = shared::testing::test_pool();
        let me = "t102-cur-me@u2@P";
        let conv = "t102-cur-conv";
        let cleanup = [
            "DELETE FROM x_message WHERE id LIKE 't102-cur-%'",
            "DELETE FROM x_message_conversation_member WHERE conversation_id LIKE 't102-cur-%'",
            "DELETE FROM x_message_conversation_ext WHERE conversation_id LIKE 't102-cur-%'",
            "DELETE FROM x_message_conversation WHERE id LIKE 't102-cur-%'",
        ];
        let c = pool.get().await.unwrap();
        for sql in cleanup {
            c.execute(sql, &[]).await.unwrap();
        }
        c.execute(
            "INSERT INTO x_message_conversation (id, name, type, create_time) VALUES ($1, 't102 conv', 'group', NOW()::text)",
            &[&conv],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_message_conversation_member (id, conversation_id, person_id, create_time, join_time) VALUES ('t102-cur-mem', $1, $2, NOW()::text, NOW()::text)",
            &[&conv, &me],
        )
        .await
        .unwrap();
        // 6 条：前 3 条同时间（验证 id DESC 决胜），后 3 条时间递增
        for (id, ts) in [
            ("t102-cur-m01", "2000-01-01 00:00:01"),
            ("t102-cur-m02", "2000-01-01 00:00:02"),
            ("t102-cur-m03", "2000-01-01 00:00:03"),
            ("t102-cur-m04", "2000-01-01 00:01:00"),
            ("t102-cur-m05", "2000-01-01 00:01:00"),
            ("t102-cur-m06", "2000-01-01 00:01:00"),
        ] {
            c.execute(
                "INSERT INTO x_message (id, conversation_id, content, sender, type, create_time) VALUES ($1, $2, 't102', 'other', 'text', $3)",
                &[&id, &conv, &ts],
            )
            .await
            .unwrap();
        }
        drop(c);

        let app = crate::router(pool.clone())
            .layer(axum::extract::Extension(shared::testing::test_session(me)));
        let base = "/message/assemble/communicate/message/inbox/paging";
        let (status, body) = get_json(app.clone(), &format!("{base}/1/size/3")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids(&body),
            vec!["t102-cur-m06", "t102-cur-m05", "t102-cur-m04"],
            "{body}"
        );
        let last = body["data"].as_array().unwrap().last().unwrap();
        let composite = format!(
            "c1_{}",
            base64::Engine::encode(
                &base64::engine::general_purpose::URL_SAFE_NO_PAD,
                format!(
                    "{}\0{}",
                    last["createTime"].as_str().unwrap(),
                    last["id"].as_str().unwrap()
                )
            )
        );

        // 硬删上一页末行（含同时间戳并列行），旧 id 游标子查询将 NULL → 空页；
        // 自包含复合游标必须仍能按 (create_time, id) 全序续页。
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_message WHERE id = 't102-cur-m04'", &[])
            .await
            .unwrap();
        c.execute("DELETE FROM x_message WHERE id = 't102-cur-m05'", &[])
            .await
            .unwrap();
        drop(c);

        let (status, page2) =
            get_json(app.clone(), &format!("{base}/1/size/3?cursor={composite}")).await;
        assert_eq!(status, StatusCode::OK, "{page2}");
        assert_eq!(
            ids(&page2),
            vec!["t102-cur-m03", "t102-cur-m02", "t102-cur-m01"],
            "硬删上一页末行后复合游标续页不得空页/跳条/重行: {page2}"
        );
        let last2 = page2["data"].as_array().unwrap().last().unwrap();
        let composite2 = format!(
            "c1_{}",
            base64::Engine::encode(
                &base64::engine::general_purpose::URL_SAFE_NO_PAD,
                format!(
                    "{}\0{}",
                    last2["createTime"].as_str().unwrap(),
                    last2["id"].as_str().unwrap()
                )
            )
        );
        let (status, page3) =
            get_json(app.clone(), &format!("{base}/1/size/3?cursor={composite2}")).await;
        assert_eq!(status, StatusCode::OK, "{page3}");
        assert!(ids(&page3).is_empty(), "尾页应为空: {page3}");

        // 旧 id 游标（未删除行）仍可用。
        let (status, legacy) =
            get_json(app.clone(), &format!("{base}/1/size/2?cursor=t102-cur-m06")).await;
        assert_eq!(status, StatusCode::OK, "{legacy}");
        assert_eq!(
            ids(&legacy),
            vec!["t102-cur-m03", "t102-cur-m02"],
            "旧 id 游标兼容: {legacy}"
        );
        // 非法复合游标（损坏 base64 / 缺分隔符）400。
        for bad in ["c1_!!!", "c1_YWJj", "c1_AAAA"] {
            let (status, resp) =
                get_json(app.clone(), &format!("{base}/1/size/3?cursor={bad}")).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "cursor={bad}: {resp}");
        }

        let c = pool.get().await.unwrap();
        for sql in cleanup {
            c.execute(sql, &[]).await.unwrap();
        }
    }

    /// t102：复合游标编解码向量与 mobile/src/utils/inboxCursor.ts 互操作，并钉住
    /// 排序键与复合谓词同形（防止 O33 类漏行/重行）。
    #[test]
    fn t102_inbox_cursor_codec_and_ordering_consistency() {
        assert_eq!(
            crate::INBOX_KEYSET.order_by(false),
            "COALESCE(m.create_time, '') DESC, COALESCE(m.id, '') DESC"
        );
        assert!(
            crate::INBOX_COMPOSITE_PREDICATE
                .contains("COALESCE(m.create_time, ''), COALESCE(m.id, '')")
        );
        let cursor = crate::encode_inbox_cursor("2000-01-01 00:01:00", "t102-cur-m04");
        assert_eq!(cursor, "c1_MjAwMC0wMS0wMSAwMDowMTowMAB0MTAyLWN1ci1tMDQ");
        assert_eq!(
            crate::decode_inbox_cursor(&cursor).unwrap(),
            (
                "2000-01-01 00:01:00".to_string(),
                "t102-cur-m04".to_string()
            )
        );
        for bad in [
            "c1_!!!",
            "c1_YWJj",
            "c1_AAAA",
            "c1_AAAAAAAA",
            "c1_",
            "c1_MQAAAQID",
        ] {
            assert!(
                crate::decode_inbox_cursor(bad).is_err(),
                "bad cursor: {bad}"
            );
        }
    }

    #[tokio::test]
    async fn t138_inbox_isread_matches_unread_count() {
        if !shared::testing::is_db_available().await {
            eprintln!(
                "skipping t138_inbox_isread_matches_unread_count: DATABASE_URL not reachable"
            );
            return;
        }
        let pool = shared::testing::test_pool();
        let me = "t138-me@u2@P";
        let other = "t138-other@u2@P";
        let conv = "t138-conv";
        let msg_me = "t138-msg-me";
        let msg_other = "t138-msg-other";
        let cleanup = [
            "DELETE FROM x_message WHERE id LIKE 't138-%'",
            "DELETE FROM x_message_conversation_member WHERE conversation_id LIKE 't138-%'",
            "DELETE FROM x_message_conversation_ext WHERE conversation_id LIKE 't138-%'",
            "DELETE FROM x_message_conversation WHERE id LIKE 't138-%'",
        ];
        let c = pool.get().await.unwrap();
        for sql in cleanup {
            c.execute(sql, &[]).await.unwrap();
        }
        c.execute(
            "INSERT INTO x_message_conversation (id, name, type, create_time) VALUES ($1, 't138 conv', 'group', NOW()::text)",
            &[&conv],
        )
        .await
        .unwrap();
        for (id, person) in [("t138-mem-me", me), ("t138-mem-other", other)] {
            c.execute(
                "INSERT INTO x_message_conversation_member (id, conversation_id, person_id, create_time, join_time) VALUES ($1, $2, $3, NOW()::text, NOW()::text)",
                &[&id, &conv, &person],
            )
            .await
            .unwrap();
        }
        // 刻意不写 x_message_conversation_ext：无水位行是本缺陷的现场条件。
        for (id, content, sender, ts) in [
            (msg_me, "t138 content me", me, "2000-01-01 00:00:01"),
            (
                msg_other,
                "t138 content other",
                other,
                "2000-01-01 00:00:02",
            ),
        ] {
            c.execute(
                "INSERT INTO x_message (id, conversation_id, content, sender, type, create_time) VALUES ($1, $2, $3, $4, 'text', $5)",
                &[&id, &conv, &content, &sender, &ts],
            )
            .await
            .unwrap();
        }
        let ext_rows: i64 = c
            .query_one(
                "SELECT COUNT(*) FROM x_message_conversation_ext WHERE conversation_id = $1 AND person = $2",
                &[&conv, &me],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(ext_rows, 0, "前置条件：会话无水位行");
        drop(c);

        let app = |who: Option<&str>| {
            let base = crate::router(pool.clone());
            match who {
                Some(p) => base.layer(axum::extract::Extension(shared::testing::test_session(p))),
                None => base,
            }
        };
        let base = "/message/assemble/communicate/message/inbox";
        let inbox = format!("{base}/paging/1/size/10");
        let unread = format!("{base}/unread/count");

        // ── 匿名：401 ──
        for uri in [&inbox, &unread] {
            let (status, body) = get_json(app(None), uri).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri} {body}");
        }

        // ── 自发无水位 = 已读；他人无水位 = 未读 ──
        let (status, body) = get_json(app(Some(me)), &inbox).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let row_of = |body: &serde_json::Value, id: &str| {
            body["data"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["id"].as_str() == Some(id))
                .cloned()
                .unwrap_or(serde_json::Value::Null)
        };
        assert_eq!(
            row_of(&body, msg_me)["isRead"].as_bool(),
            Some(true),
            "自发消息恒为已读: {body}"
        );
        assert_eq!(
            row_of(&body, msg_other)["isRead"].as_bool(),
            Some(false),
            "他人消息无水位应为未读: {body}"
        );
        // 行字段形状零变化：既有键都在。
        for key in [
            "id",
            "conversationId",
            "content",
            "sender",
            "type",
            "createTime",
            "isRead",
        ] {
            assert!(
                row_of(&body, msg_me).get(key).is_some(),
                "缺字段 {key}: {body}"
            );
        }
        let list_unread_rows = body["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["isRead"].as_bool() == Some(false))
            .count() as i64;

        // ── 未读计数：只算他人发的（self 不计）──
        let (status, body) = get_json(app(Some(me)), &unread).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let count = body["data"]["count"].as_i64().unwrap();
        assert_eq!(count, 1, "只应计他人那 1 条: {body}");
        assert_eq!(
            list_unread_rows, count,
            "顶部未读数必须等于列表里 isRead=false 的行数"
        );

        // ── 清理 ──
        let c = pool.get().await.unwrap();
        for sql in cleanup {
            c.execute(sql, &[]).await.unwrap();
        }
    }

    /// 审批自动化与 connector 的站内信落 x_message_instant，必须有当前人列表/未读/已读消费闭环。
    #[tokio::test]
    async fn instant_notice_paging_unread_and_read_close_the_loop() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t-instant-notice-owner";
        let other = "t-instant-notice-other";
        let c = pool.get().await.unwrap();
        c.execute(
            "DELETE FROM x_message_instant WHERE id LIKE 't-instant-notice-%'",
            &[],
        )
        .await
        .unwrap();
        for (id, person, consumed, title, ts) in [
            (
                "t-instant-notice-1",
                owner,
                false,
                "审批通过",
                "2026-12-01 10:00:01",
            ),
            (
                "t-instant-notice-2",
                owner,
                true,
                "已读通知",
                "2026-12-01 10:00:02",
            ),
            (
                "t-instant-notice-3",
                owner,
                false,
                "催办通知",
                "2026-12-01 10:00:03",
            ),
            (
                "t-instant-notice-4",
                other,
                false,
                "他人通知",
                "2026-12-01 10:00:04",
            ),
        ] {
            c.execute(
                "INSERT INTO x_message_instant (id, person, consumed, title, body, type, create_time) \
                 VALUES ($1, $2, $3, $4, $5, 'automation', $6)",
                &[&id, &person, &consumed, &title, &format!("body {id}"), &ts],
            )
            .await
            .unwrap();
        }
        let app = |who: Option<&str>| {
            let base = crate::router(pool.clone());
            match who {
                Some(p) => base.layer(axum::extract::Extension(shared::testing::test_session(p))),
                None => base,
            }
        };
        let base = "/message/assemble/communicate/instant/notice";
        for uri in [
            &format!("{base}/paging/1/size/10"),
            &format!("{base}/unread/count"),
        ] {
            let (status, _) = get_json(app(None), uri).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri} 必须 401");
        }
        let (status, body) = get_json(app(Some(owner)), &format!("{base}/paging/1/size/10")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let rows = body["data"].as_array().expect("data 数组");
        assert_eq!(rows.len(), 3, "只返回本人 3 条: {body}");
        assert_eq!(body["count"].as_i64(), Some(3));
        assert_eq!(rows[0]["id"].as_str(), Some("t-instant-notice-3"));
        assert_eq!(rows[0]["title"].as_str(), Some("催办通知"));
        assert_eq!(rows[0]["isRead"].as_bool(), Some(false));
        let (status, body) = get_json(app(Some(owner)), &format!("{base}/unread/count")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["count"].as_i64(), Some(2));
        // 跨用户已读不得修改他人通知
        let (status, body) = post_json(
            app(Some(other)),
            &format!("{base}/read"),
            json!({"id": "t-instant-notice-1"}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["updated"].as_i64(), Some(0));
        let (status, body) = post_json(
            app(Some(owner)),
            &format!("{base}/read"),
            json!({"id": "t-instant-notice-1"}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["updated"].as_i64(), Some(1));
        let (_, body) = get_json(app(Some(owner)), &format!("{base}/unread/count")).await;
        assert_eq!(body["data"]["count"].as_i64(), Some(1), "{body}");
        let (status, body) = post_json(app(Some(owner)), &format!("{base}/read"), json!({})).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["updated"].as_i64(), Some(1));
        let (_, body) = get_json(app(Some(owner)), &format!("{base}/unread/count")).await;
        assert_eq!(body["data"]["count"].as_i64(), Some(0), "{body}");
        c.execute(
            "DELETE FROM x_message_instant WHERE id LIKE 't-instant-notice-%'",
            &[],
        )
        .await
        .unwrap();
    }
}
