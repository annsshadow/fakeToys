// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2 收尾重试批次（U3，canonical 对齐缺口）的测试。
//!
//! 三层（与 tests_u2 一致）：
//!   1. 路由可达性：mock_pool 无法建连，命中路由后断言 ≠404/405，
//!      证明 canonical 路由已注册且动词正确；Router 构建本身校验路径唯一性。
//!   2. 门禁单元测试：写路径 IDOR 门禁在 DB 不可用时 fail-closed
//!      （require_admin → Forbidden；所有者门禁 → Internal）。
//!   3. 真库端到端（is_db_available 守卫）：batch 生命周期
//!      归一化查重、comment commend 往返、correlation upsert、review 搜索。

#[cfg(test)]
mod u3_tests {
    use crate::{
        categoryinfo_ext_content_save_u3, comment_commend_u3, correlation_create_u3,
        document_batch_delete_u3, document_batch_modify_u3, file_delete_u3,
        permission_save_manager_app_u3, review_v2_search_u3, script_post_nested_u3,
        u3_normalize_path_levels, viewrecord_unread_u3,
    };
    use axum::body::Body;
    use axum::extract::Extension;
    use axum::http::{Request, StatusCode};
    use serde_json::json;
    use shared::error::AppError;
    use shared::session::Session;
    use shared::testing::{is_db_available, mock_pool, test_pool};
    use tower::util::ServiceExt;

    const OWNER: &str = "person-u3";
    const STRANGER: &str = "u3-stranger";

    fn session(person: &str) -> Session {
        let now = chrono::Utc::now().naive_utc();
        Session {
            token: format!("u3-token-{person}"),
            person_unique: person.to_string(),
            created_at: now,
            expires_at: now + chrono::Duration::hours(2),
        }
    }

    // ── 1. 路由可达性（canonical 形状） ─────────────────────────

    async fn status_of(method: &str, uri: &str) -> StatusCode {
        status_with(method, uri, None).await
    }

    async fn status_with(method: &str, uri: &str, body: Option<serde_json::Value>) -> StatusCode {
        let app = crate::router(mock_pool());
        let mut builder = Request::builder().method(method).uri(uri);
        if body.is_some() {
            builder = builder.header("content-type", "application/json");
        }
        let req = match body {
            Some(v) => builder.body(Body::from(v.to_string())).unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        app.oneshot(req).await.unwrap().status()
    }

    #[tokio::test]
    async fn u3_document_management_routes_reachable() {
        // 管理面 GET：无会话在提取器前被拒（500）或 DB 失败（500），均 ≠404/405
        for uri in [
            "/document/achive/d-1",
            "/document/batch/status",
            "/document/batch/b-1/status",
            "/document/batch/b-1/mockdeletetoget",
            "/document/cipher/c-1/permission/read/person/p-1",
            "/document/d-1/control",
            "/document/d-1/mockdeletetoget",
            "/document/d-1/permission/read",
            "/document/d-1/persons",
            "/document/d-1/view",
            "/document/d-1/view/count",
        ] {
            assert_ne!(
                status_of("GET", uri).await,
                StatusCode::NOT_FOUND,
                "GET {uri}"
            );
            assert_ne!(
                status_of("GET", uri).await,
                StatusCode::METHOD_NOT_ALLOWED,
                "GET {uri}"
            );
        }
        // 带 Json 提取器的写端点：空 body → 415，仍 ≠404/405
        assert_ne!(
            status_of("PUT", "/document/filter/list/i-1/next/10").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("POST", "/document/filter/list/i-1/next/10/mockputtopost").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("POST", "/document/filter/list/i-1/size/10/manager").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("PUT", "/document/publish/content").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("PUT", "/document/cipher/publish/content").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("POST", "/document/list/document/data").await,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            status_of("DELETE", "/document/batch/b-1").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u3_file_fileinfo_canonical_routes_reachable() {
        assert_eq!(
            status_of("PUT", "/file/f-1").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of("DELETE", "/file/f-1").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        for uri in [
            "/file/f-1/mockdeletetoget",
            "/file/f-1/content",
            "/file/f-1/download",
            "/file/f-1/appInfo/app-1",
            "/file/f-1/appInfo/app-1/content",
            "/file/f-1/appInfo/app-1/download",
            "/file/list/i-1/next/10",
            "/fileinfo/fi-1/online/info",
            "/fileinfo/fi-1/preview/pdf",
            "/fileinfo/fi-1/binary/base64/64",
            "/fileinfo/download/transfer/flag/x",
            "/fileinfo/download/document/d-1/stream",
        ] {
            assert_ne!(
                status_of("GET", uri).await,
                StatusCode::NOT_FOUND,
                "GET {uri}"
            );
        }
        assert_ne!(
            status_of("POST", "/file/f-1/upload").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("POST", "/fileinfo/upload/with/url").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("POST", "/fileinfo/update/c-1/content").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("PUT", "/fileinfo/edit/e-1/doc/d-1").await,
            StatusCode::NOT_FOUND
        );
    }

    // ── 2. 门禁单元测试（mock pool，fail-closed） ────────────────

    #[tokio::test]
    async fn u3_batch_modify_requires_admin() {
        let r = document_batch_modify_u3(
            Extension(mock_pool()),
            Extension(session(STRANGER)),
            axum::extract::Json(json!({"docIds": ["d-1"], "data": {"k": "v"}})),
        )
        .await;
        match r {
            Err(AppError::Forbidden) => {}
            other => panic!("expected Forbidden, got {:?}", other.map(|_| "ok")),
        }
    }

    #[tokio::test]
    async fn u3_batch_delete_requires_admin() {
        let r = document_batch_delete_u3(
            Extension(mock_pool()),
            Extension(session(STRANGER)),
            axum::extract::Path("b-1".to_string()),
        )
        .await;
        match r {
            Err(AppError::Forbidden) => {}
            other => panic!("expected Forbidden, got {:?}", other.map(|_| "ok")),
        }
    }

    #[tokio::test]
    async fn u3_permission_save_fails_closed_without_db() {
        // scope 管理员门禁：DB 不可用 → is_admin fail-closed=false，
        // 且 owner 查询失败 → Internal（同样拒绝放行）
        let r = permission_save_manager_app_u3(
            Extension(mock_pool()),
            Extension(session(OWNER)),
            axum::extract::Path("a-1".to_string()),
            axum::extract::Json(json!({"personIds": ["p-1"]})),
        )
        .await;
        match r {
            Err(AppError::Forbidden) | Err(AppError::Internal) | Err(AppError::Unavailable(_)) => {}
            other => panic!("expected gate denial, got {:?}", other.map(|_| "ok")),
        }
    }

    #[tokio::test]
    async fn u3_owner_gated_write_fails_closed_without_db() {
        let r = file_delete_u3(
            Extension(mock_pool()),
            Extension(session(OWNER)),
            axum::extract::Path("f-1".to_string()),
        )
        .await;
        match r {
            Err(AppError::Internal) | Err(AppError::Unavailable(_)) => {}
            other => panic!(
                "expected Internal(fail closed), got {:?}",
                other.map(|_| "ok")
            ),
        }
        let r = comment_commend_u3(
            Extension(mock_pool()),
            Some(Extension(session(OWNER))),
            axum::extract::Path("c-1".to_string()),
        )
        .await;
        // O2：死池取连失败 → Unavailable(503)
        assert!(matches!(r, Err(AppError::Unavailable(_))));
    }

    #[tokio::test]
    async fn u3_validation_rejects_empty_payloads_before_db() {
        // 参数校验先于 DB 访问：空 payload → BadRequest 而非 Internal
        let r = correlation_create_u3(
            Extension(mock_pool()),
            Some(Extension(session(OWNER))),
            axum::extract::Path("d-1".to_string()),
            axum::extract::Json(json!({})),
        )
        .await;
        // 收门后先判会话与管理员档：mock pool 不可用 → is_admin fail-closed → Forbidden
        match r {
            Err(AppError::Forbidden) => {}
            other => panic!("expected Forbidden, got {:?}", other.map(|_| "ok")),
        }
        let r = review_v2_search_u3(
            Extension(mock_pool()),
            axum::extract::Json(json!({"keyword": ""})),
        )
        .await;
        // 空 keyword 合法（全量搜索），DB 不可用 → Unavailable(503)
        assert!(matches!(r, Err(AppError::Unavailable(_))));
        let r = viewrecord_unread_u3(Extension(mock_pool()), Extension(session(OWNER))).await;
        // O2：死池取连失败 → Unavailable(503)
        assert!(matches!(r, Err(AppError::Unavailable(_))));
        let r = categoryinfo_ext_content_save_u3(
            Extension(mock_pool()),
            Extension(session(STRANGER)),
            axum::extract::Json(json!({"extContent": "x"})),
        )
        .await;
        match r {
            Err(AppError::BadRequest(_)) => {}
            other => panic!("expected BadRequest, got {:?}", other.map(|_| "ok")),
        }
    }

    #[tokio::test]
    async fn u3_script_nested_requires_scope_manager() {
        let r = script_post_nested_u3(
            Extension(mock_pool()),
            Extension(session(STRANGER)),
            axum::extract::Path(("s-1".to_string(), "app-1".to_string())),
            axum::extract::Json(json!({"importedScripts": [{"name": "n"}]})),
        )
        .await;
        // DB 不可用：owner 查询失败 → Unavailable(503) fail-closed（O2 起池取连失败 500→503）
        match r {
            Err(AppError::Internal) | Err(AppError::Forbidden) | Err(AppError::Unavailable(_)) => {}
            other => panic!("expected gate denial, got {:?}", other.map(|_| "ok")),
        }
    }

    #[tokio::test]
    async fn review_audit_endpoints_fail_closed_without_owner() {
        let r = crate::document_u2_publish_review(
            Extension(mock_pool()),
            Extension(session(STRANGER)),
            axum::extract::Path("d-1".to_string()),
            axum::extract::Json(json!({"opinion": "ok"})),
        )
        .await;
        assert!(
            matches!(r, Err(AppError::Unavailable(_)) | Err(AppError::Internal)),
            "non-owner review must not publish"
        );
        let r = crate::document_u2_publish_cancel_review(
            Extension(mock_pool()),
            Extension(session(STRANGER)),
            axum::extract::Path("d-1".to_string()),
            axum::extract::Json(json!({"opinion": "ok"})),
        )
        .await;
        assert!(
            matches!(r, Err(AppError::Unavailable(_)) | Err(AppError::Internal)),
            "non-owner cancel review must not write"
        );
    }

    #[tokio::test]
    async fn review_audit_read_requires_session() {
        let app = crate::router(mock_pool());
        let req = Request::builder()
            .method("GET")
            .uri("/document/d-1/review/audit")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn u3_normalize_path_levels_dedupes_shapes() {
        assert_eq!(u3_normalize_path_levels(&["b".into(), "a".into()]), "a/b");
        assert_eq!(
            u3_normalize_path_levels(&[" a ".into(), "".into(), "a".into()]),
            "a/a"
        );
        assert_eq!(u3_normalize_path_levels(&[]), "");
    }

    // ── 3. 真库端到端（守卫与既有 tests.rs 一致） ─────────────────

    async fn call(
        method: &str,
        uri: &str,
        body: Option<serde_json::Value>,
        sess: Option<Session>,
    ) -> (StatusCode, serde_json::Value) {
        let app = crate::router(test_pool());
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(s) = &sess {
            builder = builder.extension(s.clone());
        }
        let req = match body {
            Some(v) => builder
                .header("content-type", "application/json")
                .body(Body::from(v.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        let resp = app.oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), 1_048_576)
            .await
            .unwrap();
        let json = if bytes.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
        };
        (status, json)
    }

    #[tokio::test]
    async fn u3_batch_lifecycle_real_db() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.unwrap();
        let _ = client
            .execute(
                "DELETE FROM x_cms_data_document WHERE batch_name LIKE 'u3-batch-%' OR id LIKE 'u3-batch-%'",
                &[],
            )
            .await;

        for n in 0..2 {
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, creator, batch_name) \
                     VALUES ($1, 'u3 batch doc', 'person-u3', 'u3-batch-x')",
                    &[&format!("u3-batch-doc-{n}")],
                )
                .await
                .unwrap();
        }

        let (status, body) = call("GET", "/document/batch/u3-batch-x/status", None, None).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["count"], serde_json::json!(2));

        // 非管理员删除批次 → 403（IDOR 门禁）
        let (status, _) = call(
            "DELETE",
            "/document/batch/u3-batch-x",
            None,
            Some(session(STRANGER)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        // mockdeletetoget 只预览不删除
        let (status, body) = call(
            "GET",
            "/document/batch/u3-batch-x/mockdeletetoget",
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"]["wouldDelete"], serde_json::json!(2));

        // 管理员删除批次 → 数据软删
        if !shared::middleware::is_admin(&pool, "__admin__").await {
            return; // 测试库无管理员账号时跳过删除段（上方门禁段已覆盖语义）
        }
        let admin = Session {
            token: "u3-admin".to_string(),
            person_unique: "__admin__".to_string(),
            ..session(STRANGER)
        };
        let (status, body) = call("DELETE", "/document/batch/u3-batch-x", None, Some(admin)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"]["deleted"], serde_json::json!(2));

        let _ = client
            .execute(
                "DELETE FROM x_cms_data_document WHERE batch_name = 'u3-batch-x'",
                &[],
            )
            .await;
    }

    #[tokio::test]
    async fn u3_comment_commend_roundtrip_real_db() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.unwrap();
        let _ = client
            .execute("DELETE FROM x_cms_comment WHERE id = 'u3-cmt'", &[])
            .await;
        let _ = client
            .execute("DELETE FROM x_cms_commend WHERE doc_id = 'u3-doc'", &[])
            .await;
        // t479: commend/uncommend 现在校验目标文档读权限，补目标文档夹具。
        let _ = client
            .execute("DELETE FROM x_cms_data_document WHERE id = 'u3-doc'", &[])
            .await;
        client
            .execute(
                "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) \
                 VALUES ('u3-doc', 'u3-doc-title', 'u3-doc-content', $1, $1, 'published')",
                &[&OWNER],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_cms_comment (id, doc_id, person_id, content) VALUES ('u3-cmt', 'u3-doc', 'other', 'hi')",
                &[],
            )
            .await
            .unwrap();

        let (status, body) =
            call("GET", "/comment/u3-cmt/commend", None, Some(session(OWNER))).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["commended"], serde_json::json!(true));

        let (status, body) = call(
            "GET",
            "/comment/u3-cmt/uncommend",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["uncommended"], serde_json::json!(true));

        let _ = client
            .execute("DELETE FROM x_cms_comment WHERE id = 'u3-cmt'", &[])
            .await;
        let _ = client
            .execute("DELETE FROM x_cms_commend WHERE doc_id = 'u3-doc'", &[])
            .await;
        let _ = client
            .execute("DELETE FROM x_cms_data_document WHERE id = 'u3-doc'", &[])
            .await;
    }

    #[tokio::test]
    async fn u3_review_search_returns_published_only_real_db() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.unwrap();
        let _ = client
            .execute(
                "DELETE FROM x_cms_data_document WHERE id LIKE 'u3-review-%'",
                &[],
            )
            .await;
        client
            .execute(
                "INSERT INTO x_cms_data_document (id, title, content, creator, status) \
                 VALUES ('u3-review-pub', 'u3 needle title', 'c', 'p', 'published')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_cms_data_document (id, title, content, creator, status) \
                 VALUES ('u3-review-draft', 'u3 needle draft', 'c', 'p', 'draft')",
                &[],
            )
            .await
            .unwrap();

        let (status, body) = call(
            "POST",
            "/review/v2/search",
            Some(json!({"keyword": "needle"})),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        // legacy_success format: {"count":N,"data":[...]}
        let ids: Vec<&str> = body["data"]
            .as_array()
            .map(|a| a.iter().filter_map(|d| d["id"].as_str()).collect())
            .unwrap_or_default();
        assert!(ids.contains(&"u3-review-pub"), "{body}");
        assert!(!ids.contains(&"u3-review-draft"), "{body}");

        let _ = client
            .execute(
                "DELETE FROM x_cms_data_document WHERE id LIKE 'u3-review-%'",
                &[],
            )
            .await;
    }

    #[tokio::test]
    async fn u3_correlation_update_upsert_real_db() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        // correlation upsert 自 2026-10 安全审计起收「会话 + admin」双门（`u2_require_admin`）。
        // 测试库的初始化管理员来自迁移种子（002/007：person-admin / role-admin），doc 的
        // `u3_batch_delete_requires_admin` 那两支是「无管理员就跳过」，这里同一口径：
        // 没有种子就跑不到门后的真库往返，报明原因后跳过（不是把判据放松）。
        if !shared::middleware::is_admin(&pool, "person-admin").await {
            eprintln!("skipping u3_correlation_update_upsert_real_db: 测试库无 admin 种子");
            return;
        }
        let client = pool.get().await.unwrap();
        let _ = client
            .execute(
                "DELETE FROM x_cms_correlation WHERE doc_id = 'u3-cor-doc'",
                &[],
            )
            .await;
        let admin = Session {
            token: "u3-correlation-admin".to_string(),
            person_unique: "person-admin".to_string(),
            ..session(STRANGER)
        };

        let (status, body) = call(
            "POST",
            "/correlation/update/doc/u3-cor-doc",
            Some(json!({"relatedDocId": "u3-cor-target", "correlationType": "reference"})),
            Some(admin),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");

        let cnt = client
            .query_one(
                "SELECT COUNT(*)::bigint AS cnt FROM x_cms_correlation \
                 WHERE doc_id = 'u3-cor-doc' AND related_doc_id = 'u3-cor-target'",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(cnt.get::<_, i64>("cnt"), 1);

        let _ = client
            .execute(
                "DELETE FROM x_cms_correlation WHERE doc_id = 'u3-cor-doc'",
                &[],
            )
            .await;
    }

    // ── 4. 假门双向（cms 文档控制位 / 读权限） ───────────────────
    //
    // 判据双向：A 读 B 的 draft → 403，B 读 A 的 draft → 403；本人读自己 → 200。
    // 只验「A 读 B 被拒」会放过 admin 分支误放行或方向不对称的假修复。

    const FAKE_A: &str = "u3-fake-a";
    const FAKE_B: &str = "u3-fake-b";

    async fn seed_fake_doc(
        client: &deadpool_postgres::Client,
        id: &str,
        creator: &str,
        status: &str,
    ) {
        client
            .execute(
                "INSERT INTO x_cms_data_document (id, title, content, creator, author_id, status) \
                 VALUES ($1, 'u3 fake gate doc', 'c', $2, $2, $3)",
                &[&id, &creator, &status],
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u3_document_control_fake_gate_both_directions_real_db() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.unwrap();
        let doc_a = format!("u3-fg-a-{}", uuid::Uuid::new_v4());
        let doc_b = format!("u3-fg-b-{}", uuid::Uuid::new_v4());
        seed_fake_doc(&client, &doc_a, FAKE_A, "draft").await;
        seed_fake_doc(&client, &doc_b, FAKE_B, "draft").await;

        // A → B 与 B → A 两个方向都必须 403（draft 且非本人）
        for (who, target) in [(FAKE_A, doc_b.as_str()), (FAKE_B, doc_a.as_str())] {
            let (status, _) = call(
                "GET",
                &format!("/document/{target}/control"),
                None,
                Some(session(who)),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "{who} 读 {target} 的控制位必须 403"
            );
        }

        // 本人读自己 → 200，且管理位只对本人开放
        let (status, body) = call(
            "GET",
            &format!("/document/{doc_a}/control"),
            None,
            Some(session(FAKE_A)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["allowRead"], json!(true), "{body}");
        assert_eq!(body["data"]["allowManage"], json!(true), "{body}");
        assert_eq!(body["data"]["controller"], json!(FAKE_A), "{body}");

        // 已发布文档对他人可读，但不因此放开管理位
        client
            .execute(
                "UPDATE x_cms_data_document SET status = 'published' WHERE id = $1",
                &[&doc_b],
            )
            .await
            .unwrap();
        let (status, body) = call(
            "GET",
            &format!("/document/{doc_b}/control"),
            None,
            Some(session(FAKE_A)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["allowRead"], json!(true), "{body}");
        assert_eq!(body["data"]["allowManage"], json!(false), "{body}");

        for id in [&doc_a, &doc_b] {
            client
                .execute("DELETE FROM x_cms_data_document WHERE id = $1", &[id])
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn u3_document_permission_read_fake_gate_both_directions_real_db() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.unwrap();
        let doc_a = format!("u3-fr-a-{}", uuid::Uuid::new_v4());
        let doc_b = format!("u3-fr-b-{}", uuid::Uuid::new_v4());
        seed_fake_doc(&client, &doc_a, FAKE_A, "draft").await;
        seed_fake_doc(&client, &doc_b, FAKE_B, "draft").await;

        // 不可读必须是 403，不是 200 + readable=false（后者仍泄露文档存在）
        for (who, target) in [(FAKE_A, doc_b.as_str()), (FAKE_B, doc_a.as_str())] {
            let (status, _) = call(
                "GET",
                &format!("/document/{target}/permission/read"),
                None,
                Some(session(who)),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "{who} 读 {target} 的读权限必须 403"
            );
        }

        let (status, body) = call(
            "GET",
            &format!("/document/{doc_a}/permission/read"),
            None,
            Some(session(FAKE_A)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["readable"], json!(true), "{body}");

        for id in [&doc_a, &doc_b] {
            client
                .execute("DELETE FROM x_cms_data_document WHERE id = $1", &[id])
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn u3_document_cipher_permission_read_person_from_session_real_db() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.unwrap();
        let doc_a = format!("u3-fc-a-{}", uuid::Uuid::new_v4());
        seed_fake_doc(&client, &doc_a, FAKE_A, "draft").await;

        // 非管理员用路径参数冒充他人身份探测 → 403（主体只能取自会话）
        let (status, _) = call(
            "GET",
            &format!("/document/cipher/{doc_a}/permission/read/person/person-admin"),
            None,
            Some(session(FAKE_B)),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "路径 person 不得成为权限主体"
        );

        // 他人查「自己」能否读别人的 draft：文档本身不可读 → 403
        let (status, _) = call(
            "GET",
            &format!("/document/cipher/{doc_a}/permission/read/person/{FAKE_B}"),
            None,
            Some(session(FAKE_B)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "他人不得探测他人草稿");

        // 本人在自己的 draft 上查询 → 200，回显主体仍是会话本人
        let (status, body) = call(
            "GET",
            &format!("/document/cipher/{doc_a}/permission/read/person/{FAKE_A}"),
            None,
            Some(session(FAKE_A)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["readable"], json!(true), "{body}");
        assert_eq!(body["data"]["person"], json!(FAKE_A), "{body}");

        client
            .execute("DELETE FROM x_cms_data_document WHERE id = $1", &[&doc_a])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u3_review_audit_read_roundtrip_real_db() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.unwrap();
        let _ = client
            .execute(
                "DELETE FROM x_cms_review_audit WHERE document_id IN ('u3-audit-doc', 'u3-audit-doc2')",
                &[],
            )
            .await;
        let _ = client
            .execute(
                "DELETE FROM x_cms_data_document WHERE id IN ('u3-audit-doc', 'u3-audit-doc2')",
                &[],
            )
            .await;
        client
            .execute(
                "INSERT INTO x_cms_data_document (id, title, creator) VALUES ('u3-audit-doc', 'u3 audit doc', $1)",
                &[&OWNER],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_cms_data_document (id, title, creator) VALUES ('u3-audit-doc2', 'u3 audit doc2', $1)",
                &[&OWNER],
            )
            .await
            .unwrap();

        // 会话门：无会话 401
        let (status, _) = call("GET", "/document/u3-audit-doc/review/audit", None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);

        // 文档不存在 → 404
        let (status, _) = call(
            "GET",
            "/document/u3-audit-missing/review/audit",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        // 他人文档且无审计 → 403
        let (status, _) = call(
            "GET",
            "/document/u3-audit-doc/review/audit",
            None,
            Some(session(STRANGER)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        // 无审计 → 空数组 + success 信封（不是 404）
        let (status, body) = call(
            "GET",
            "/document/u3-audit-doc/review/audit",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["type"], json!("success"));
        assert_eq!(body["data"], json!([]));
        assert_eq!(body["count"], json!(0));

        // 发布写审计 → 读端能读到 action/opinion/operator
        let (status, body) = call(
            "PUT",
            "/document/publish/u3-audit-doc/review",
            Some(json!({"opinion": "ok-publish"})),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let (status, body) = call(
            "GET",
            "/document/u3-audit-doc/review/audit",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let rows = body["data"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{body}");
        assert_eq!(rows[0]["action"], json!("publish"));
        assert_eq!(rows[0]["opinion"], json!("ok-publish"));
        assert_eq!(rows[0]["operator"], json!(OWNER));
        // 无 auth_person 映射时 operatorName 回退 operator 原值
        assert_eq!(rows[0]["operatorName"], json!(OWNER));
        assert!(rows[0]["createTime"].as_str().unwrap().len() >= 19);

        // 撤回写第二条 → 读端两条且倒序（cancel 在前）
        let (status, body) = call(
            "PUT",
            "/document/publish/u3-audit-doc/cancel/review",
            Some(json!({"opinion": "no-cancel"})),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let (status, body) = call(
            "GET",
            "/document/u3-audit-doc/review/audit",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let rows = body["data"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "{body}");
        assert_eq!(rows[0]["action"], json!("cancel"));
        assert_eq!(rows[0]["opinion"], json!("no-cancel"));
        assert_eq!(rows[1]["action"], json!("publish"));

        // 分页：size=1 只回一条，count 仍是总数
        let (status, body) = call(
            "GET",
            "/document/u3-audit-doc/review/audit?page=1&size=1",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"].as_array().unwrap().len(), 1);
        assert_eq!(body["count"], json!(2));
        assert_eq!(body["size"], json!(1));

        // 参数校验：size 超过上限 → 400
        let (status, _) = call(
            "GET",
            "/document/u3-audit-doc/review/audit?size=201",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        // 审核人（非作者）凭该文档审计记录的 operator 身份可见
        client
            .execute(
                "INSERT INTO x_cms_review_audit (id, document_id, action, opinion, operator) \
                 VALUES ('u3-audit-row2', 'u3-audit-doc2', 'publish', 'auditor-only', $1)",
                &[&STRANGER],
            )
            .await
            .unwrap();
        let (status, body) = call(
            "GET",
            "/document/u3-audit-doc2/review/audit",
            None,
            Some(session(STRANGER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"].as_array().unwrap().len(), 1);
        assert_eq!(body["data"][0]["operator"], json!(STRANGER));

        let _ = client
            .execute(
                "DELETE FROM x_cms_review_audit WHERE document_id IN ('u3-audit-doc', 'u3-audit-doc2')",
                &[],
            )
            .await;
        let _ = client
            .execute(
                "DELETE FROM x_cms_data_document WHERE id IN ('u3-audit-doc', 'u3-audit-doc2')",
                &[],
            )
            .await;
    }
    // ── t22：文档分页列表与详情归属门 ─────────────────────────

    const T22_ADMIN: &str = "u3-t22-admin";

    async fn seed_t22_admin(pool: &deadpool_postgres::Pool) {
        let client = pool.get().await.unwrap();
        client
            .execute(
                "INSERT INTO auth_role (id, name) VALUES ('u3-t22-admin-role','admin') ON CONFLICT (id) DO NOTHING",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                 VALUES ($1,$1,'U3 T22 Admin','u3-fixture-noop') \
                 ON CONFLICT (id) DO UPDATE SET unique_id = EXCLUDED.unique_id",
                &[&T22_ADMIN],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
                 VALUES ($1,'u3-t22-admin-role','u3-unit') ON CONFLICT DO NOTHING",
                &[&T22_ADMIN],
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn document_list_mine_and_detail_require_session() {
        for uri in ["/document/list/mine", "/document/any-id"] {
            let (status, _) = call("GET", uri, None, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "GET {uri}");
        }
    }

    #[tokio::test]
    async fn u3_document_list_mine_and_detail_scope_real_db() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.unwrap();
        let _ = client
            .execute(
                "DELETE FROM x_cms_data_document WHERE id LIKE 'u3-t22-%'",
                &[],
            )
            .await;
        seed_t22_admin(&pool).await;

        let docs = [
            (
                "u3-t22-owner-draft",
                "u3-t22 alpha draft",
                OWNER,
                OWNER,
                "draft",
            ),
            (
                "u3-t22-owner-pub",
                "u3-t22 beta published",
                OWNER,
                OWNER,
                "published",
            ),
            (
                "u3-t22-stranger-draft",
                "u3-t22 gamma draft",
                STRANGER,
                STRANGER,
                "draft",
            ),
            (
                "u3-t22-stranger-pub",
                "u3-t22 delta published",
                STRANGER,
                STRANGER,
                "published",
            ),
            (
                "u3-t22-author-draft",
                "u3-t22 epsilon author",
                STRANGER,
                OWNER,
                "draft",
            ),
        ];
        for (id, title, creator, author, status) in docs {
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, creator, author_id, status) \
                     VALUES ($1,$2,$3,$4,$5)",
                    &[&id, &title, &creator, &author, &status],
                )
                .await
                .unwrap();
        }

        let list_ids = |body: &serde_json::Value| -> Vec<String> {
            body["data"]
                .as_array()
                .map(|rows| {
                    rows.iter()
                        .filter_map(|r| r["id"].as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };

        // 本人视角：自己的草稿/已发布 + 他人已发布 + 自己是 author 的草稿；他人草稿不可见。
        let (status, body) = call(
            "GET",
            "/document/list/mine?size=100",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"], json!("success"));
        let ids = list_ids(&body);
        assert!(ids.contains(&"u3-t22-owner-draft".to_string()), "{ids:?}");
        assert!(ids.contains(&"u3-t22-owner-pub".to_string()), "{ids:?}");
        assert!(ids.contains(&"u3-t22-stranger-pub".to_string()), "{ids:?}");
        assert!(ids.contains(&"u3-t22-author-draft".to_string()), "{ids:?}");
        assert!(
            !ids.contains(&"u3-t22-stranger-draft".to_string()),
            "{ids:?}"
        );

        // 他人视角：看不到我的草稿。
        let (_, body) = call(
            "GET",
            "/document/list/mine?size=100",
            None,
            Some(session(STRANGER)),
        )
        .await;
        let ids = list_ids(&body);
        assert!(
            ids.contains(&"u3-t22-stranger-draft".to_string()),
            "{ids:?}"
        );
        assert!(!ids.contains(&"u3-t22-owner-draft".to_string()), "{ids:?}");

        // 管理员：全部可见（含他人草稿）。
        let (_, body) = call(
            "GET",
            "/document/list/mine?size=100",
            None,
            Some(session(T22_ADMIN)),
        )
        .await;
        let ids = list_ids(&body);
        assert!(
            ids.contains(&"u3-t22-stranger-draft".to_string()),
            "{ids:?}"
        );
        assert!(ids.contains(&"u3-t22-owner-draft".to_string()), "{ids:?}");

        // keyword 与 status 过滤（限定本人 u3-t22 前缀，避免与其他并发测试的数据互相干扰）。
        let (_, body) = call(
            "GET",
            "/document/list/mine?keyword=alpha",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(
            list_ids(&body),
            vec!["u3-t22-owner-draft".to_string()],
            "{body}"
        );
        let (_, kw) = call(
            "GET",
            "/document/list/mine?keyword=u3-t22&size=100",
            None,
            Some(session(OWNER)),
        )
        .await;
        let (_, all) = call(
            "GET",
            "/document/list/mine?keyword=u3-t22&status=all&size=100",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(list_ids(&all), list_ids(&kw));
        let (_, published) = call(
            "GET",
            "/document/list/mine?keyword=u3-t22&status=published&size=100",
            None,
            Some(session(OWNER)),
        )
        .await;
        let published_ids = list_ids(&published);
        assert_eq!(published_ids.len(), 2, "{published}");
        assert!(published_ids.contains(&"u3-t22-owner-pub".to_string()));
        assert!(published_ids.contains(&"u3-t22-stranger-pub".to_string()));

        // 真分页：同一过滤下 count 不随分页变化，两页返回不同行。
        let (_, p1) = call(
            "GET",
            "/document/list/mine?keyword=u3-t22&page=1&size=1",
            None,
            Some(session(OWNER)),
        )
        .await;
        let (_, p2) = call(
            "GET",
            "/document/list/mine?keyword=u3-t22&page=2&size=1",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(p1["count"], json!(4), "{p1}");
        assert_eq!(p2["count"], json!(4), "{p2}");
        assert_eq!(p1["size"], json!(1));
        assert_eq!(list_ids(&p1).len(), 1);
        assert_eq!(list_ids(&p2).len(), 1);
        assert_ne!(list_ids(&p1), list_ids(&p2));

        // size 上限 100。
        let (status, _) = call(
            "GET",
            "/document/list/mine?size=101",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        // 详情归属门：他人草稿 403；本人草稿 / 已发布 / 本人为 author 200；不存在保持 type=error。
        let (status, _) = call(
            "GET",
            "/document/u3-t22-stranger-draft",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, body) = call(
            "GET",
            "/document/u3-t22-owner-draft",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"], json!("success"));
        assert_eq!(body["data"]["id"], json!("u3-t22-owner-draft"));
        let (status, _) = call(
            "GET",
            "/document/u3-t22-stranger-pub",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = call(
            "GET",
            "/document/u3-t22-author-draft",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (status, body) = call(
            "GET",
            "/document/u3-t22-missing",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["type"], json!("error"));
        // 管理员分支保留：可读他人草稿。
        let (status, _) = call(
            "GET",
            "/document/u3-t22-stranger-draft",
            None,
            Some(session(T22_ADMIN)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        let _ = client
            .execute(
                "DELETE FROM x_cms_data_document WHERE id LIKE 'u3-t22-%'",
                &[],
            )
            .await;
        let _ = client
            .execute(
                "DELETE FROM auth_person_role WHERE person_id = $1",
                &[&T22_ADMIN],
            )
            .await;
        let _ = client
            .execute("DELETE FROM auth_person WHERE id = $1", &[&T22_ADMIN])
            .await;
    }

    // ── 文档写操作审计：x_cms_log 生产端 → /log/list 消费端闭环 ─────────────

    #[tokio::test]
    async fn u3_document_writes_leave_audit_log_readable_via_log_list_real_db() {
        if !is_db_available().await {
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.unwrap();

        // /log/list 现要求 admin 会话（C4 越权读收口）：本用例要读 x_cms_log 审计面，
        // 必须先准备一个管理员身份；结束处清理。
        for sql in [
            "DELETE FROM auth_person_role WHERE person_id LIKE 'u3-log-admin%'",
            "DELETE FROM auth_person WHERE id LIKE 'u3-log-admin%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
        client
            .execute(
                "INSERT INTO auth_role (id, name) VALUES ('u3-log-role', 'admin') ON CONFLICT (name) DO NOTHING",
                &[],
            )
            .await
            .ok();
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('u3-log-admin', 'u3-log-admin', 'adm', 'x')",
                &[],
            )
            .await
            .unwrap();
        let role_id: String = client
            .query_one(
                "SELECT id FROM auth_role WHERE name = 'admin' ORDER BY id LIMIT 1",
                &[],
            )
            .await
            .unwrap()
            .get("id");
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('u3-log-admin', $1, '')",
                &[&role_id],
            )
            .await
            .unwrap();
        let admin = session("u3-log-admin");

        // create 走真实写端点，doc id 由后端生成；带 appId/categoryId 才能验证日志列。
        let app_id = "u3-log-app";
        let category_id = "u3-log-cat";
        let (status, body) = call(
            "POST",
            "/document",
            Some(json!({
                "title": "u3 log doc",
                "appId": app_id,
                "categoryId": category_id,
            })),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"], json!("success"), "{body}");
        let doc_id = body["data"]["id"].as_str().unwrap().to_string();

        // 读端：/log/list 是 x_cms_log 的只读消费面，信封 shape 不变。
        let (status, logs) = call("GET", "/log/list", None, Some(admin.clone())).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(logs["type"], json!("success"));
        let pick = |rows: &[serde_json::Value], ty: &str| -> Vec<serde_json::Value> {
            rows.iter()
                .filter(|r| r["doc_id"] == json!(doc_id) && r["operation_type"] == json!(ty))
                .cloned()
                .collect()
        };
        let rows = logs["data"].as_array().unwrap();
        let created = pick(rows, "create");
        assert_eq!(created.len(), 1, "{logs}");
        assert_eq!(created[0]["person_id"], json!(OWNER));
        assert_eq!(created[0]["operation_level"], json!("info"));
        assert!(
            created[0]["create_time"].is_string(),
            "create_time must stay raw: {logs}"
        );
        // app_id/category_id 由 doc_id 从文档表带回；ip_address 当前链路取不到，必须保持空。
        assert_eq!(
            created[0]["app_id"],
            json!(app_id),
            "create log app_id must match document: {logs}"
        );
        assert_eq!(created[0]["category_id"], json!(category_id), "{logs}");
        assert!(
            created[0].get("ip_address").is_none() || created[0]["ip_address"].is_null(),
            "ip_address must stay empty (no client IP is reliably available): {logs}"
        );

        // update
        let (status, body) = call(
            "POST",
            &format!("/document/{doc_id}/update"),
            Some(json!({"title": "u3 log doc v2"})),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");

        // publish
        let (status, body) = call(
            "PUT",
            &format!("/document/publish/{doc_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let (_, logs) = call("GET", "/log/list", None, Some(admin.clone())).await;
        let rows = logs["data"].as_array().unwrap();
        let published = pick(rows, "publish");
        assert_eq!(
            published.len(),
            1,
            "publish must add exactly one row: {logs}"
        );
        assert_eq!(published[0]["app_id"], json!(app_id), "{logs}");

        // review（带审核意见）
        let (status, body) = call(
            "PUT",
            &format!("/document/publish/{doc_id}/review"),
            Some(json!({"opinion": "ok-review"})),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");

        // cancel
        let (status, body) = call(
            "PUT",
            &format!("/document/publish/{doc_id}/cancel"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");

        // notify 也是 x_cms_log 的写路径，必须统一走 write_operation_log。
        let (status, body) = call(
            "POST",
            &format!("/document/{doc_id}/notify"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");

        // delete（软删，审计 level 必须是 warn）
        let (status, body) = call(
            "DELETE",
            &format!("/document/{doc_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");

        let (_, logs) = call("GET", "/log/list", None, Some(admin.clone())).await;
        let rows = logs["data"].as_array().unwrap();
        assert_eq!(pick(rows, "update").len(), 1, "{logs}");
        assert_eq!(pick(rows, "publish_cancel").len(), 1, "{logs}");
        let reviews = pick(rows, "review");
        assert_eq!(reviews.len(), 1, "{logs}");
        assert_eq!(reviews[0]["operation_level"], json!("warn"));
        assert!(
            reviews[0]["operation_detail"]
                .as_str()
                .unwrap()
                .contains("ok-review")
        );
        let deletes = pick(rows, "delete");
        assert_eq!(deletes.len(), 1, "{logs}");
        assert_eq!(deletes[0]["operation_level"], json!("warn"));
        assert_eq!(deletes[0]["person_id"], json!(OWNER));

        // 每条文档写路径都必须带上文档的 app_id/category_id，不能只覆盖一部分。
        for ty in [
            "create",
            "update",
            "publish",
            "publish_cancel",
            "review",
            "delete",
            "notify",
        ] {
            let rows_of = pick(rows, ty);
            assert_eq!(rows_of.len(), 1, "{ty} rows: {logs}");
            assert_eq!(rows_of[0]["app_id"], json!(app_id), "{ty}: {logs}");
            assert_eq!(
                rows_of[0]["category_id"],
                json!(category_id),
                "{ty}: {logs}"
            );
        }

        // 清理：审计日志、审核留痕与文档本身（delete 是软删，测试用硬删）。
        let _ = client
            .execute("DELETE FROM x_cms_log WHERE doc_id = $1", &[&doc_id])
            .await;
        let _ = client
            .execute(
                "DELETE FROM x_cms_review_audit WHERE document_id = $1",
                &[&doc_id],
            )
            .await;
        let _ = client
            .execute("DELETE FROM x_cms_data_document WHERE id = $1", &[&doc_id])
            .await;
        let _ = client
            .execute(
                "DELETE FROM auth_person_role WHERE person_id LIKE 'u3-log-admin%'",
                &[],
            )
            .await;
        let _ = client
            .execute("DELETE FROM auth_person WHERE id LIKE 'u3-log-admin%'", &[])
            .await;
    }
}
