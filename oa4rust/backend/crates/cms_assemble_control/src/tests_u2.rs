// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2 新增端点（cms_assemble_control）的测试。
//!
//! 三层：
//!   1. 路由可达性：mock_pool 无法建连，请求命中路由后返回 500/415，
//!      断言 ≠404/405 即证明路由已注册且动词正确；Router 构建本身会
//!      校验路径唯一性——重复注册将直接 panic。
//!   2. 门禁单元测试：直接调用 handler，require_admin 类端点在 DB 不可用
//!      时 is_admin fail-closed 返回 false → Forbidden；所有者门禁类端点
//!      在取所有者前即失败 → Internal（同样拒绝放行）。
//!   3. 真库端到端：is_db_available 守卫（与既有 tests.rs 一致），验证
//!      create→publish→top→delete 生命周期、IDOR 403、以及派生资源经父
//!      资源所有者校验。

#[cfg(test)]
mod u2_tests {
    use crate::{
        appinfo_u2_create, document_u2_category_change, document_u2_delete, form_u2_create,
        form_u2_update, permission_u2_app_info, permission_u2_category_info,
        script_u2_list_manager, u2_body_i64, u2_body_str, u2_body_strs,
    };
    use axum::body::Body;
    use axum::extract::Extension;
    use axum::http::{Request, StatusCode};
    use serde_json::json;
    use shared::error::AppError;
    use shared::session::Session;
    use shared::testing::{is_db_available, mock_pool, test_pool};
    use tower::util::ServiceExt;

    const OWNER: &str = "person-u2";
    const STRANGER: &str = "u2-stranger";

    fn session(person: &str) -> Session {
        let now = chrono::Utc::now().naive_utc();
        Session {
            token: format!("u2-token-{person}"),
            person_unique: person.to_string(),
            created_at: now,
            expires_at: now + chrono::Duration::hours(2),
        }
    }

    // ── 1. 路由可达性 ───────────────────────────────────────────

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
    async fn u2_document_read_routes_reachable() {
        // /document/{id} 现在带会话门：无会话在 handler 内 401，不再落到死池。
        assert_eq!(
            status_of("GET", "/document/d-1").await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("GET", "/document/d-1/document/data").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            status_of("GET", "/document/document/fields").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            status_of("GET", "/document/d-1/top").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of("GET", "/document/d-1/unTop").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2_document_write_routes_reachable() {
        // 带 Json 提取器的写端点：空 body → 415，仍 ≠404/405
        assert_ne!(status_of("POST", "/document").await, StatusCode::NOT_FOUND);
        assert_ne!(
            status_of("POST", "/document/d-1/update").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("PUT", "/document/category/change").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("POST", "/document/category/change/mockputtopost").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("POST", "/document/list/document").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("PUT", "/document/filter/count").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("POST", "/document/filter/count/mockputtopost").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("POST", "/document/publish/d-1/mockputtopost").await,
            StatusCode::NOT_FOUND
        );
        // DELETE / publish / cancel：会话缺失在 handler 前被拒（500），证明已注册
        assert_eq!(
            status_of("DELETE", "/document/d-1").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of("PUT", "/document/publish/d-1").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of("PUT", "/document/publish/d-1/cancel").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of("GET", "/document/d-1/commend").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of("GET", "/document/d-1/uncommend").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2_comment_routes_reachable() {
        assert_ne!(status_of("POST", "/comment").await, StatusCode::NOT_FOUND);
        assert_eq!(
            status_of("DELETE", "/comment/c-1").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        // 列表已带会话门（t417）：无会话在 handler 内 401，不再落到死池。
        assert_eq!(
            status_of("PUT", "/comment/list/1/size/10").await,
            StatusCode::UNAUTHORIZED
        );
        assert_ne!(
            status_of("POST", "/comment/list/1/size/10/mockputtopost").await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn u2_correlation_file_fileinfo_routes_reachable() {
        assert_ne!(
            status_of("POST", "/correlation/doc/doc-9/delete").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(status_of("POST", "/file").await, StatusCode::NOT_FOUND);
        assert_ne!(
            status_of("POST", "/file/f-1/mockputtopost").await,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            status_of("DELETE", "/fileinfo/fi-1").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_ne!(
            status_of("POST", "/fileinfo/list/filter").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("POST", "/fileinfo/copy/to/doc/doc-9").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("POST", "/fileinfo/replace/to/doc/doc-9").await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn u2_design_resource_routes_reachable() {
        for uri in [
            "/form",
            "/script",
            "/templateform",
            "/view",
            "/viewcategory",
            "/viewfieldconfig",
        ] {
            assert_ne!(
                status_of("POST", uri).await,
                StatusCode::NOT_FOUND,
                "POST {uri}"
            );
        }
        for (method, uri) in [
            ("PUT", "/form/f-1"),
            ("DELETE", "/form/f-1"),
            ("PUT", "/script/s-1"),
            ("DELETE", "/script/s-1"),
            ("DELETE", "/templateform/tf-1"),
            ("PUT", "/view/v-1"),
            ("DELETE", "/view/v-1"),
            ("DELETE", "/viewcategory/vc-1"),
            ("PUT", "/viewfieldconfig/vfc-1"),
            ("DELETE", "/viewfieldconfig/vfc-1"),
        ] {
            assert_ne!(
                status_of(method, uri).await,
                StatusCode::NOT_FOUND,
                "{method} {uri}"
            );
            assert_ne!(
                status_of(method, uri).await,
                StatusCode::METHOD_NOT_ALLOWED,
                "{method} {uri}"
            );
        }
        assert_eq!(
            status_of("POST", "/script/list/manager").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    // ── 2. 门禁单元测试（mock pool，fail-closed） ──────────────

    #[tokio::test]
    async fn u2_owner_gated_delete_fails_closed_without_db() {
        let r = document_u2_delete(
            Extension(mock_pool()),
            Extension(session(OWNER)),
            axum::extract::Path("d-1".to_string()),
        )
        .await;
        match r {
            Err(AppError::Internal) | Err(AppError::Unavailable(_)) => {}
            other => panic!(
                "expected Internal(fail closed), got {:?}",
                other.map(|_| "ok")
            ),
        }
    }

    #[tokio::test]
    async fn u2_document_category_change_requires_admin() {
        let r = document_u2_category_change(
            Extension(mock_pool()),
            Extension(session(STRANGER)),
            axum::extract::Json(json!({"categoryId": "c-1", "docIds": ["d-1"]})),
        )
        .await;
        match r {
            Err(AppError::Forbidden) => {}
            other => panic!("expected Forbidden, got {:?}", other.map(|_| "ok")),
        }
    }

    #[tokio::test]
    async fn u2_script_list_manager_requires_admin() {
        let r = script_u2_list_manager(Extension(mock_pool()), Extension(session(STRANGER))).await;
        match r {
            Err(AppError::Forbidden) => {}
            other => panic!("expected Forbidden, got {:?}", other.map(|_| "ok")),
        }
    }

    #[tokio::test]
    async fn u2_appinfo_create_requires_admin() {
        let r = appinfo_u2_create(
            Extension(mock_pool()),
            Extension(session(STRANGER)),
            axum::extract::Json(json!({"alias": "x"})),
        )
        .await;
        match r {
            Err(AppError::Forbidden) => {}
            other => panic!("expected Forbidden, got {:?}", other.map(|_| "ok")),
        }
    }

    #[tokio::test]
    async fn u2_permission_endpoints_require_admin() {
        let r = permission_u2_app_info(
            Extension(mock_pool()),
            Extension(session(STRANGER)),
            axum::extract::Path("a-1".to_string()),
            axum::extract::Json(json!({"roleType": "viewer", "personIds": ["p-1"]})),
        )
        .await;
        assert!(matches!(r, Err(AppError::Forbidden)));
        let r = permission_u2_category_info(
            Extension(mock_pool()),
            Extension(session(STRANGER)),
            axum::extract::Path("c-1".to_string()),
            axum::extract::Json(json!({"roleType": "manager", "personIds": ["p-1"]})),
        )
        .await;
        assert!(matches!(r, Err(AppError::Forbidden)));
    }

    // ── 纯单元测试 ─────────────────────────────────────────────

    #[test]
    fn u2_body_helpers_extract_values() {
        let body = json!({
            "title": "t",
            "ids": ["a", "b"],
            "size": 7,
            "empty": ""
        });
        assert_eq!(u2_body_str(&body, "title"), Some("t".to_string()));
        assert_eq!(u2_body_str(&body, "missing"), None);
        assert_eq!(u2_body_str(&body, "empty"), Some(String::new()));
        assert_eq!(
            u2_body_strs(&body, "ids"),
            vec!["a".to_string(), "b".to_string()]
        );
        assert!(u2_body_strs(&body, "missing").is_empty());
        assert_eq!(u2_body_i64(&body, "size"), Some(7));
        assert_eq!(u2_body_i64(&body, "title"), None);
    }

    #[tokio::test]
    async fn form_create_validates_body_before_database_access() {
        // W4 语义：全局表单设计器无应用上下文，缺省 appId 落 default 桶（不再是
        // "appId required"）。保持"body 校验先于数据库访问"意图——缺 definition
        // 在任何 DB 访问前即 400，mock_pool 不会因触库而 panic。
        let missing_definition = form_u2_create(
            Extension(mock_pool()),
            Some(Extension(session(OWNER))),
            axum::extract::Json(json!({"appId": "app-1"})),
        )
        .await;
        assert!(
            matches!(missing_definition, Err(AppError::BadRequest(message)) if message == "definition required")
        );

        let malformed_definition = form_u2_create(
            Extension(mock_pool()),
            Some(Extension(session(OWNER))),
            axum::extract::Json(json!({"appId": "app-1", "definition": "{broken"})),
        )
        .await;
        assert!(
            matches!(malformed_definition, Err(AppError::BadRequest(message)) if message.contains("valid JSON"))
        );
    }

    #[tokio::test]
    async fn form_update_rejects_malformed_definition_before_owner_gate() {
        let result = form_u2_update(
            Extension(mock_pool()),
            Extension(session(OWNER)),
            axum::extract::Path("form-1".to_string()),
            axum::extract::Json(json!({"definition": {"moduleList": []}})),
        )
        .await;
        assert!(
            matches!(result, Err(AppError::BadRequest(message)) if message.contains("moduleList"))
        );
    }

    // ── 3. 真库端到端 ──────────────────────────────────────────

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

    async fn cleanup(client: &deadpool_postgres::Client, sqls: &[&str]) {
        for sql in sqls {
            let _ = client.execute(*sql, &[]).await;
        }
    }

    #[tokio::test]
    async fn u2_document_lifecycle_real_db() {
        use shared::testing::test_pool as tp;
        if !is_db_available().await {
            eprintln!("skipping u2_document_lifecycle_real_db: db not reachable");
            return;
        }
        let doc_id = "u2test-doc-lifecycle";
        {
            let client = tp().get().await.unwrap();
            cleanup(
                &client,
                &[
                    "DELETE FROM x_cms_commend WHERE doc_id = 'u2test-doc-lifecycle'",
                    &format!("DELETE FROM x_cms_data_document WHERE id = '{doc_id}'"),
                ],
            )
            .await;
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, creator) VALUES ($1, 'U2 Lifecycle', $2)",
                    &[&doc_id, &OWNER],
                )
                .await
                .unwrap();
        }

        // 读：详情带归属门，所有者可读
        let (status, json) = call(
            "GET",
            &format!("/document/{doc_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["title"], "U2 Lifecycle");

        // 发布（所有者）：状态真实落库
        let (status, json) = call(
            "PUT",
            &format!("/document/publish/{doc_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "publish: {json}");
        assert_eq!(json["data"]["published"], true);

        let (_, json) = call(
            "GET",
            &format!("/document/{doc_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(json["data"]["status"], "published");

        // 过滤计数命中刚发布的文档（此时仍是 published）
        let (status, json) = call(
            "PUT",
            "/document/filter/count",
            Some(json!({"status": "published"})),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(json["data"]["total"].as_i64().unwrap() >= 1);

        // mockputtopost 别名与 PUT 共用同一发布语义：cancel 恢复草稿
        let (status, _) = call(
            "PUT",
            &format!("/document/publish/{doc_id}/cancel"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (_, json) = call(
            "GET",
            &format!("/document/{doc_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(json["data"]["status"], "draft");

        // top 标记真实落库
        let (status, json) = call(
            "GET",
            &format!("/document/{doc_id}/top"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "top: {json}");
        assert_eq!(json["data"]["isTop"], true);

        // 删除后再读 → 明确 not found 语义
        let (status, json) = call(
            "DELETE",
            &format!("/document/{doc_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "delete: {json}");
        let (status, json) = call(
            "GET",
            &format!("/document/{doc_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["type"], "error");
        assert_eq!(json["message"], "document not found");
    }

    #[tokio::test]
    async fn u2_document_idor_forbidden_real_db() {
        if !is_db_available().await {
            eprintln!("skipping u2_document_idor_forbidden_real_db: db not reachable");
            return;
        }
        let doc_id = "u2test-doc-idor";
        {
            let client = test_pool().get().await.unwrap();
            client
                .execute("DELETE FROM x_cms_data_document WHERE id = $1", &[&doc_id])
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, creator) VALUES ($1, 'U2 IDOR', $2)",
                    &[&doc_id, &OWNER],
                )
                .await
                .unwrap();
        }

        // 非所有者删除 → 403，且文档未被删除
        let (status, _) = call(
            "DELETE",
            &format!("/document/{doc_id}"),
            None,
            Some(session(STRANGER)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, json) = call(
            "GET",
            &format!("/document/{doc_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["type"], "success");

        // 所有者删除成功
        let (status, json) = call(
            "DELETE",
            &format!("/document/{doc_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "owner delete: {json}");
        assert_eq!(json["data"]["deleted"], true);
    }

    #[tokio::test]
    async fn u2_comment_create_paging_delete_real_db() {
        if !is_db_available().await {
            eprintln!("skipping u2_comment_create_paging_delete_real_db: db not reachable");
            return;
        }
        let doc_id = "u2test-doc-comment";
        {
            let client = test_pool().get().await.unwrap();
            cleanup(
                &client,
                &[
                    "DELETE FROM x_cms_comment WHERE doc_id = 'u2test-doc-comment'",
                    "DELETE FROM x_cms_data_document WHERE id = 'u2test-doc-comment'",
                ],
            )
            .await;
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, creator) VALUES ($1, 'U2 Comment', $2)",
                    &[&doc_id, &OWNER],
                )
                .await
                .unwrap();
        }

        let (status, json) = call(
            "POST",
            "/comment",
            Some(json!({"docId": doc_id, "content": "hello u2"})),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "comment create: {json}");
        assert_eq!(json["type"], "success");
        let comment_id = json["data"]["id"].as_str().unwrap().to_string();

        let (status, json) =
            call("PUT", "/comment/list/1/size/50", None, Some(session(OWNER))).await;
        assert_eq!(status, StatusCode::OK, "paging: {json}");
        assert!(json["data"]["count"].as_i64().unwrap() >= 1);
        assert_eq!(json["data"]["page"], 1);

        let (status, json) = call(
            "DELETE",
            &format!("/comment/{comment_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "comment delete: {json}");
        assert_eq!(json["data"]["deleted"], true);
    }

    #[tokio::test]
    async fn u2_form_contract_roundtrip_real_db() {
        if !is_db_available().await {
            eprintln!("skipping u2_form_contract_roundtrip_real_db: db not reachable");
            return;
        }
        let app_id = "u2test-form-contract-app";
        {
            let client = test_pool().get().await.unwrap();
            client
                .execute("DELETE FROM x_cms_form WHERE app_id = $1", &[&app_id])
                .await
                .unwrap();
            client
                .execute("DELETE FROM x_cms_appinfo WHERE id = $1", &[&app_id])
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_appinfo (id, alias, app_type, manager) \
                     VALUES ($1, 'FormContract', 'cms', $2)",
                    &[&app_id, &OWNER],
                )
                .await
                .unwrap();
        }

        let definition = json!({
            "pcData": {
                "json": {
                    "mode": "PC",
                    "moduleList": {"subject": {"type": "Textfield"}},
                    "actions": {"save": {"script": "save();"}},
                    "events": {"load": {"code": "load();"}},
                    "validation": {"subject": {"required": true}}
                },
                "html": "<div id=\"subject\"></div>"
            },
            "mobileData": {
                "json": {"mode": "Mobile", "moduleList": {"subjectM": {"type": "Textfield"}}},
                "html": "<div id=\"subjectM\"></div>"
            }
        });
        let (status, created) = call(
            "POST",
            "/form",
            Some(json!({
                "appId": app_id,
                "name": "Contract Form",
                "definition": definition,
                "status": "published"
            })),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "create: {created}");
        assert_eq!(created["data"]["definition"], definition);
        let form_id = created["data"]["id"].as_str().unwrap().to_string();

        let (_, fetched) = call("GET", &format!("/form/{form_id}"), None, None).await;
        assert_eq!(fetched["data"]["appId"], app_id);
        assert_eq!(fetched["data"]["definition"], definition);
        assert!(fetched["data"].get("app_id").is_none());

        // t573: /form/list/app/{appId} 已收口到 Session + creator/admin；匿名 401、属主可读。
        let (anon_status, _) = call("GET", &format!("/form/list/app/{app_id}"), None, None).await;
        assert_eq!(anon_status, StatusCode::UNAUTHORIZED);
        let (listed_status, listed) = call(
            "GET",
            &format!("/form/list/app/{app_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(listed_status, StatusCode::OK);
        let listed_form = listed["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|form| form["id"] == form_id)
            .unwrap();
        assert_eq!(listed_form["definition"], definition);

        // t607: /form/v2 运行时读口返回 x_cms_form.definition，需 Session + 属主/发布态门。
        let (anon_v2_status, _) = call("GET", &format!("/form/v2/{form_id}"), None, None).await;
        assert_eq!(anon_v2_status, StatusCode::UNAUTHORIZED);
        let (desktop_status, desktop) = call(
            "GET",
            &format!("/form/v2/{form_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(desktop_status, StatusCode::OK, "desktop: {desktop}");
        assert_eq!(desktop["data"]["form"]["definition"], definition);
        assert_eq!(desktop["data"]["form"]["hasMobile"], true);
        assert!(desktop["data"]["relatedFormMap"].is_object());
        assert!(desktop["data"]["relatedScriptMap"].is_object());
        let desktop_data: serde_json::Value =
            serde_json::from_str(desktop["data"]["form"]["data"].as_str().unwrap()).unwrap();
        assert_eq!(desktop_data, definition["pcData"]);

        let (anon_v2_mobile_status, _) =
            call("GET", &format!("/form/v2/{form_id}/mobile"), None, None).await;
        assert_eq!(anon_v2_mobile_status, StatusCode::UNAUTHORIZED);
        let (mobile_status, mobile) = call(
            "GET",
            &format!("/form/v2/{form_id}/mobile"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(mobile_status, StatusCode::OK, "mobile: {mobile}");
        let mobile_data: serde_json::Value =
            serde_json::from_str(mobile["data"]["form"]["data"].as_str().unwrap()).unwrap();
        assert_eq!(mobile_data, definition["mobileData"]);

        let updated_definition = json!({
            "moduleList": {"approved": {"type": "Checkbox"}},
            "actions": {"submit": {"script": "submit();"}},
            "events": {"change": {"code": "changed();"}},
            "validation": {"approved": {"required": true}}
        });
        let (status, updated) = call(
            "PUT",
            &format!("/form/{form_id}"),
            Some(json!({"definition": updated_definition})),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "update: {updated}");
        assert_eq!(updated["data"]["definition"], updated_definition);

        let client = test_pool().get().await.unwrap();
        client
            .execute("DELETE FROM x_cms_form WHERE id = $1", &[&form_id])
            .await
            .unwrap();
        client
            .execute("DELETE FROM x_cms_appinfo WHERE id = $1", &[&app_id])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u2_appconfig_roundtrip_real_db() {
        if !is_db_available().await {
            eprintln!("skipping u2_appconfig_roundtrip_real_db: db not reachable");
            return;
        }
        let app_id = "u2test-app-config";
        {
            let client = test_pool().get().await.unwrap();
            client
                .execute("DELETE FROM x_cms_appinfo WHERE id = $1", &[&app_id])
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_appinfo (id, alias, app_type, manager) VALUES ($1, 'U2Cfg', 'cms', $2)",
                    &[&app_id, &OWNER],
                )
                .await
                .unwrap();
        }

        // 非管理者写配置 → 403
        let (status, _) = call(
            "POST",
            &format!("/appconfig/{app_id}"),
            Some(json!({"maxDocs": 5})),
            Some(session(STRANGER)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        // 管理者写配置并回读
        let (status, json) = call(
            "POST",
            &format!("/appconfig/{app_id}"),
            Some(json!({"maxDocs": 5})),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "appconfig save: {json}");
        assert_eq!(json["data"]["saved"], true);

        let (status, json) = call("GET", &format!("/appconfig/{app_id}"), None, None).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "t397: 匿名读 appconfig 必须 401: {json}"
        );
        let (status, json) = call(
            "GET",
            &format!("/appconfig/{app_id}"),
            None,
            Some(session("person-admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "appconfig admin get: {json}");
        assert_eq!(json["data"]["maxDocs"], 5);

        let _ = test_pool()
            .get()
            .await
            .unwrap()
            .execute("DELETE FROM x_cms_appinfo WHERE id = $1", &[&app_id])
            .await;
    }

    #[tokio::test]
    async fn u2_viewfieldconfig_parent_gate_real_db() {
        if !is_db_available().await {
            eprintln!("skipping u2_viewfieldconfig_parent_gate_real_db: db not reachable");
            return;
        }
        let view_id = "u2test-view-gate";
        {
            let client = test_pool().get().await.unwrap();
            cleanup(
                &client,
                &[
                    "DELETE FROM x_cms_viewfieldconfig WHERE view_id = 'u2test-view-gate'",
                    "DELETE FROM x_cms_view WHERE id = 'u2test-view-gate'",
                ],
            )
            .await;
            client
                .execute(
                    "INSERT INTO x_cms_view (id, name, creator) VALUES ($1, 'gate view', $2)",
                    &[&view_id, &OWNER],
                )
                .await
                .unwrap();
        }

        // 视图非所有者不能挂字段配置 → 403
        let (status, _) = call(
            "POST",
            "/viewfieldconfig",
            Some(json!({"viewId": view_id, "fieldName": "f1"})),
            Some(session(STRANGER)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        // 所有者可以创建，随后按 id 更新与删除
        let (status, json) = call(
            "POST",
            "/viewfieldconfig",
            Some(json!({"viewId": view_id, "fieldName": "f1"})),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "vfc create: {json}");
        let vfc_id = json["data"]["id"].as_str().unwrap().to_string();

        let (status, json) = call(
            "PUT",
            &format!("/viewfieldconfig/{vfc_id}"),
            Some(json!({"sortOrder": 3})),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "vfc update: {json}");

        let (status, _) = call(
            "DELETE",
            &format!("/viewfieldconfig/{vfc_id}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn u2_fileinfo_copy_replace_real_db() {
        if !is_db_available().await {
            eprintln!("skipping u2_fileinfo_copy_replace_real_db: db not reachable");
            return;
        }
        let d1 = "u2test-doc-copy-src";
        let d2 = "u2test-doc-copy-dst";
        let fi = "u2test-fileinfo-copy";
        {
            let client = test_pool().get().await.unwrap();
            cleanup(
                &client,
                &[
                    &format!(
                        "DELETE FROM x_cms_fileinfo WHERE doc_id IN ('{d1}', '{d2}') OR id = '{fi}'"
                    ),
                    &format!("DELETE FROM x_cms_data_document WHERE id IN ('{d1}', '{d2}')"),
                ],
            )
            .await;
            for id in [d1, d2] {
                client
                    .execute(
                        "INSERT INTO x_cms_data_document (id, title, creator) VALUES ($1, 'U2 Copy', $2)",
                        &[&id, &OWNER],
                    )
                    .await
                    .unwrap();
            }
            client
                .execute(
                    "INSERT INTO x_cms_fileinfo (id, doc_id, original_name, upload_person) VALUES ($1, $2, 'a.pdf', $3)",
                    &[&fi, &d1, &OWNER],
                )
                .await
                .unwrap();
        }

        // 复制附件到目标文档
        let (status, json) = call(
            "POST",
            &format!("/fileinfo/copy/to/doc/{d2}"),
            Some(json!({"attachmentIds": [fi]})),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "copy: {json}");
        assert_eq!(json["data"]["copied"], 1);

        // 移动原附件到目标文档
        let (status, json) = call(
            "POST",
            &format!("/fileinfo/replace/to/doc/{d2}"),
            Some(json!({"attachmentIds": [fi]})),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "replace: {json}");
        assert_eq!(json["data"]["moved"], 1);

        // 数据库中原附件确实换了宿主文档
        let row = test_pool()
            .get()
            .await
            .unwrap()
            .query_one("SELECT doc_id FROM x_cms_fileinfo WHERE id = $1", &[&fi])
            .await
            .unwrap();
        let moved_doc: String = row.get("doc_id");
        assert_eq!(moved_doc, d2);

        cleanup(
            &test_pool().get().await.unwrap(),
            &[
                &format!("DELETE FROM x_cms_fileinfo WHERE doc_id IN ('{d1}', '{d2}')"),
                &format!("DELETE FROM x_cms_data_document WHERE id IN ('{d1}', '{d2}')"),
            ],
        )
        .await;
    }

    /// t88：POST /queryview/search 要真正覆盖文档 / 流程 / 组织三域。
    /// 信封只增不改 —— designList/viewList 保持既有形状，新增 docList/processList/personList。
    #[tokio::test]
    async fn u2_queryview_search_covers_document_process_person_real_db() {
        use shared::testing::test_pool as tp;
        if !is_db_available().await {
            eprintln!(
                "skipping u2_queryview_search_covers_document_process_person_real_db: db not reachable"
            );
            return;
        }
        // 唯一检索词，避免与库里既有数据互相干扰。
        const KEY: &str = "t88srch";
        let pub_doc = "t88srch-doc-published";
        let draft_doc = "t88srch-doc-draft";
        let dead_doc = "t88srch-doc-deleted";
        let proc_id = "t88srch-proc";
        let person_by_name = "t88srch-person-name";
        let person_by_mobile = "t88srch-person-mobile";
        // 只用于证明「mobile 参与匹配」，不属于任何真实号码段。
        let mobile_token = "t88srch-mobile-token";

        {
            let client = tp().get().await.unwrap();
            cleanup(
                &client,
                &[
                    "DELETE FROM x_cms_data_document WHERE id LIKE 't88srch-doc-%'",
                    "DELETE FROM x_process_definition WHERE id = 't88srch-proc'",
                    "DELETE FROM x_org_person WHERE id LIKE 't88srch-person-%'",
                ],
            )
            .await;
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, content, creator, status)                      VALUES ($1, $2, '', $3, 'published')",
                    &[&pub_doc, &"T88SRCH Published Doc", &OWNER],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, content, creator, status)                      VALUES ($1, $2, '', $3, 'draft')",
                    &[&draft_doc, &"T88SRCH Draft Doc", &OWNER],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, content, creator, status, deleted_at)                      VALUES ($1, $2, '', $3, 'published', NOW())",
                    &[&dead_doc, &"T88SRCH Deleted Doc", &OWNER],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_process_definition (id, name, category) VALUES ($1, $2, $3)",
                    &[&proc_id, &"T88SRCH Process", &"t88srch-cat"],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_org_person (id, name, mobile, unit_id) VALUES ($1, $2, $3, $4)",
                    &[
                        &person_by_name,
                        &"T88SRCH Person",
                        &"00000000000",
                        &"t88srch-unit",
                    ],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_org_person (id, name, mobile, unit_id) VALUES ($1, $2, $3, $4)",
                    &[
                        &person_by_mobile,
                        &"Ordinary Name",
                        &mobile_token,
                        &"t88srch-unit",
                    ],
                )
                .await
                .unwrap();
        }

        let search = |sess: Option<Session>| async move {
            call(
                "POST",
                "/queryview/search",
                Some(json!({ "key": KEY })),
                sess,
            )
            .await
        };
        let ids = |list: &serde_json::Value| -> Vec<String> {
            match list.as_array() {
                Some(rows) => rows
                    .iter()
                    .filter_map(|r| r.get("id").and_then(|v| v.as_str()).map(str::to_string))
                    .collect(),
                None => Vec::new(),
            }
        };

        // ── 属主视角：published + 自己的 draft 可见，软删文档不可见 ──
        let (status, json) = search(Some(session(OWNER))).await;
        assert_eq!(status, StatusCode::OK, "owner search: {json}");
        let data = &json["data"];
        assert!(data["docList"].is_array(), "docList must be an array");
        assert!(
            data["processList"].is_array(),
            "processList must be an array"
        );
        assert!(data["personList"].is_array(), "personList must be an array");
        // 信封只增不改：designList/viewList 仍是数组。
        assert!(data["designList"].is_array());
        assert!(data["viewList"].is_array());
        // 匿名与登录两种视角下 designList/viewList 必须逐字一致（既有行为不变）。
        let owner_design = data["designList"].clone();
        let owner_views = data["viewList"].clone();

        let own_docs = ids(&data["docList"]);
        assert!(
            own_docs.contains(&pub_doc.to_string()),
            "published doc: {json}"
        );
        assert!(
            own_docs.contains(&draft_doc.to_string()),
            "own draft doc: {json}"
        );
        assert!(
            !own_docs.contains(&dead_doc.to_string()),
            "soft-deleted doc must not match: {json}"
        );
        let pub_row = data["docList"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == pub_doc)
            .expect("published doc row");
        assert_eq!(pub_row["title"], "T88SRCH Published Doc");
        assert_eq!(pub_row["status"], "published");
        assert_eq!(pub_row["category"], "");
        assert!(
            pub_row.get("content").is_none(),
            "doc body must never be projected"
        );

        // ── 流程域：真实 category 列透出 ──
        let proc_row = data["processList"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == proc_id)
            .unwrap_or_else(|| panic!("process row missing: {json}"));
        assert_eq!(proc_row["name"], "T88SRCH Process");
        assert_eq!(proc_row["category"], "t88srch-cat");

        // ── 组织域：id/name/category/unitName 四键，绝不带 PII ──
        let person_rows = data["personList"].as_array().unwrap();
        let by_name_row = person_rows
            .iter()
            .find(|r| r["id"] == person_by_name)
            .unwrap_or_else(|| panic!("person row missing: {json}"));
        assert_eq!(by_name_row["name"], "T88SRCH Person");
        assert_eq!(by_name_row["category"], "t88srch-unit");
        let row_keys: Vec<&str> = by_name_row
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            row_keys.len(),
            4,
            "person row must only carry id/name/category/unitName: {by_name_row}"
        );
        assert!(
            row_keys.contains(&"unitName"),
            "unitName key required: {by_name_row}"
        );
        assert!(
            !row_keys.contains(&"mobile"),
            "personList must not leak mobile: {by_name_row}"
        );
        assert!(
            !row_keys.contains(&"email"),
            "personList must not leak email: {by_name_row}"
        );
        // mobile 参与匹配（只命中不投影）。
        assert!(
            person_rows.iter().any(|r| r["id"] == person_by_mobile),
            "mobile should participate in matching: {json}"
        );
        let serialized = data["personList"].to_string();
        assert!(
            !serialized.contains(mobile_token),
            "matched mobile value must never surface: {serialized}"
        );

        // ── 他人视角：draft 不可见，published 仍可见 ──
        let (status, json) = search(Some(session(STRANGER))).await;
        assert_eq!(status, StatusCode::OK, "stranger search: {json}");
        let stranger_docs = ids(&json["data"]["docList"]);
        assert!(
            stranger_docs.contains(&pub_doc.to_string()),
            "published doc visible to all: {json}"
        );
        assert!(
            !stranger_docs.contains(&draft_doc.to_string()),
            "draft doc must stay hidden from others: {json}"
        );

        // ── 匿名：三组空数组、不 500 不 403，designList/viewList 行为不变 ──
        let (anon_status, anon_json) = search(None).await;
        assert_eq!(anon_status, StatusCode::OK, "anonymous search: {anon_json}");
        assert_eq!(anon_json["type"], "success");
        for field in ["docList", "processList", "personList"] {
            assert_eq!(
                anon_json["data"][field].as_array().map(Vec::len),
                Some(0),
                "anonymous {field} must be empty: {anon_json}"
            );
        }
        assert_eq!(anon_json["data"]["designList"], owner_design);
        assert_eq!(anon_json["data"]["viewList"], owner_views);

        // ── 空 key：三组空数组，不因 %% 把全库搜出来 ──
        let (empty_key_status, empty_key_json) = call(
            "POST",
            "/queryview/search",
            Some(json!({ "key": "   " })),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(
            empty_key_status,
            StatusCode::OK,
            "empty key: {empty_key_json}"
        );
        for field in ["docList", "processList", "personList"] {
            assert_eq!(
                empty_key_json["data"][field].as_array().map(Vec::len),
                Some(0),
                "empty key must yield empty {field}: {empty_key_json}"
            );
        }

        cleanup(
            &tp().get().await.unwrap(),
            &[
                "DELETE FROM x_cms_data_document WHERE id LIKE 't88srch-doc-%'",
                "DELETE FROM x_process_definition WHERE id = 't88srch-proc'",
                "DELETE FROM x_org_person WHERE id LIKE 't88srch-person-%'",
            ],
        )
        .await;
    }

    /// t151：文档列表/详情的 category_name 由 x_cms_column 解析（LEFT JOIN + 软删），
    /// 解析不到给空串、绝不回退裸 category_id。
    #[tokio::test]
    async fn t151_document_category_name_projection_real_db() {
        if !is_db_available().await {
            eprintln!("skipping t151_document_category_name_projection_real_db: db not reachable");
            return;
        }
        const HIT: &str = "t151-doc-hit";
        const MISS: &str = "t151-doc-miss";
        const COL: &str = "t151-col";
        let cleanup_sqls = [
            "DELETE FROM x_cms_data_document WHERE id IN ('t151-doc-hit', 't151-doc-miss')",
            "DELETE FROM x_cms_column WHERE id = 't151-col'",
        ];
        {
            let client = test_pool().get().await.unwrap();
            cleanup(&client, &cleanup_sqls).await;
            client
                .execute(
                    "INSERT INTO x_cms_column (id, name, status) VALUES ($1, 't151 栏目', 'active')",
                    &[&COL],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, content, author_id, category_id, creator, status) \
                     VALUES ($1, 't151 hit', 't151 body', $3, $2, $3, 'draft'), ($4, 't151 miss', 't151 body', $3, '', $3, 'draft')",
                    &[&HIT, &COL, &OWNER, &MISS],
                )
                .await
                .unwrap();
        }

        // 列表：命中解析出栏目名；空 category_id 给空串；既有键原样保留。
        let (status, json) = call(
            "GET",
            "/document/list/mine?page=1&size=50",
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "list: {json}");
        let rows = json["data"].as_array().expect("list data array").clone();
        let find = |id: &str| {
            rows.iter()
                .find(|r| r["id"] == id)
                .cloned()
                .unwrap_or_else(|| panic!("row {id} not in list: {json}"))
        };
        let hit = find(HIT);
        assert_eq!(hit["category_name"], "t151 栏目");
        assert_eq!(
            hit["category_id"], COL,
            "category_id must stay the raw value"
        );
        assert_eq!(hit["title"], "t151 hit");
        assert_eq!(hit["status"], "draft");
        assert!(hit.get("create_time").is_some(), "create_time key kept");
        assert!(hit.get("publish_time").is_some(), "publish_time key kept");
        let miss = find(MISS);
        assert_eq!(miss["category_name"], "");
        assert_eq!(miss["category_id"], "");

        // 详情 /document/{id}：同样带 category_name，既有列都还在。
        let (status, json) = call(
            "GET",
            &format!("/document/{HIT}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "detail: {json}");
        assert_eq!(json["data"]["category_name"], "t151 栏目");
        assert_eq!(json["data"]["id"], HIT);
        assert_eq!(json["data"]["category_id"], COL);
        assert_eq!(json["data"]["title"], "t151 hit");
        assert_eq!(json["data"]["content"], "t151 body", "content key kept");
        assert_eq!(json["data"]["author_id"], OWNER, "author_id key kept");
        assert!(
            json["data"].get("create_time").is_some(),
            "create_time key kept"
        );

        // 栏目软删：LEFT JOIN 的 deleted_at 条件生效 → 变空串，绝不回退裸 id。
        test_pool()
            .get()
            .await
            .unwrap()
            .execute(
                "UPDATE x_cms_column SET deleted_at = NOW() WHERE id = $1",
                &[&COL],
            )
            .await
            .unwrap();
        let (_, json) = call(
            "GET",
            "/document/list/mine?page=1&size=50",
            None,
            Some(session(OWNER)),
        )
        .await;
        let rows = json["data"].as_array().unwrap().clone();
        let hit = rows
            .iter()
            .find(|r| r["id"] == HIT)
            .expect("hit row present");
        assert_eq!(
            hit["category_name"], "",
            "soft-deleted column must not resolve"
        );
        assert_eq!(hit["category_id"], COL, "raw id still returned");
        let (_, json) = call(
            "GET",
            &format!("/document/{HIT}"),
            None,
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(json["data"]["category_name"], "");

        cleanup(&test_pool().get().await.unwrap(), &cleanup_sqls).await;
    }

    /// t164：document/filter/list/{page}/size/{size}/manager 的每行带 category_name，
    /// 由 x_cms_column 批量解析（软删栏目与空 category_id 都为空串、绝不回退裸 id），
    /// 且只增键；同路径的非 manager 端点仍返回 SELECT * 原样行。
    #[tokio::test]
    async fn t164_document_filter_manager_projects_category_name_real_db() {
        if !is_db_available().await {
            eprintln!(
                "skipping t164_document_filter_manager_projects_category_name_real_db: db not reachable"
            );
            return;
        }
        const ADMIN: &str = "t164-admin";
        const HIT: &str = "t164-doc-hit";
        const GONE: &str = "t164-doc-gone";
        const EMPTY: &str = "t164-doc-empty";
        const COL: &str = "t164-col";
        const COL_GONE: &str = "t164-col-gone";
        let cleanup_sqls = [
            "DELETE FROM x_cms_data_document WHERE id IN ('t164-doc-hit', 't164-doc-gone', 't164-doc-empty')",
            "DELETE FROM x_cms_column WHERE id IN ('t164-col', 't164-col-gone')",
            "DELETE FROM auth_person_role WHERE person_id = 't164-admin'",
            "DELETE FROM auth_person WHERE id = 't164-admin'",
            "DELETE FROM auth_role WHERE id = 't164-admin-role'",
        ];
        {
            let client = test_pool().get().await.unwrap();
            cleanup(&client, &cleanup_sqls).await;
            // is_admin 依据 auth_person + auth_person_role + auth_role.name = 'admin'。
            client
                .execute(
                    "INSERT INTO auth_role (id, name) VALUES ('t164-admin-role', 'admin')",
                    &[],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                     VALUES ($1, $1, 'T164 Admin', 't164-fixture-noop')",
                    &[&ADMIN],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
                     VALUES ($1, 't164-admin-role', 't164-unit')",
                    &[&ADMIN],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_column (id, name, status) \
                     VALUES ($1, 't164 栏目', 'active'), ($2, 't164 已删栏目', 'active')",
                    &[&COL, &COL_GONE],
                )
                .await
                .unwrap();
            client
                .execute(
                    "UPDATE x_cms_column SET deleted_at = NOW() WHERE id = $1",
                    &[&COL_GONE],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, content, author_id, category_id, creator, status) \
                     VALUES ($1, 't164 hit', 't164 body', $4, $2, $4, 'draft'), \
                            ($5, 't164 gone', 't164 body', $4, $3, $4, 'draft'), \
                            ($6, 't164 empty', 't164 body', $4, '', $4, 'draft')",
                    &[&HIT, &COL, &COL_GONE, &ADMIN, &GONE, &EMPTY],
                )
                .await
                .unwrap();
        }

        // manager 筛选列表：每行都带 category_name，命中/软删/空串三种解析结果正确。
        let (status, json) = call(
            "POST",
            "/document/filter/list/1/size/50/manager",
            Some(json!({})),
            Some(session(ADMIN)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "manager filter: {json}");
        let rows = json["data"].as_array().expect("manager data array").clone();
        assert!(
            rows.iter().all(|r| r.get("category_name").is_some()),
            "every row must carry category_name: {json}"
        );
        let find = |id: &str| {
            rows.iter()
                .find(|r| r["id"] == id)
                .cloned()
                .unwrap_or_else(|| panic!("row {id} not in manager list: {json}"))
        };
        let hit = find(HIT);
        assert_eq!(hit["category_name"], "t164 栏目");
        assert_eq!(
            hit["category_id"], COL,
            "category_id must stay the raw value"
        );
        assert_eq!(hit["title"], "t164 hit");
        assert_eq!(hit["status"], "draft");
        assert!(hit.get("create_time").is_some(), "create_time key kept");
        let gone = find(GONE);
        assert_eq!(
            gone["category_name"], "",
            "soft-deleted column must not resolve"
        );
        assert_eq!(gone["category_id"], COL_GONE, "raw id still returned");
        let empty = find(EMPTY);
        assert_eq!(empty["category_name"], "");
        assert_eq!(empty["category_id"], "");

        // t664：非 manager 端点已加 Session 门 + 安全列投影（不再 SELECT *）。
        // 管理员会话仍可读 200，且只返回白名单列（content/deleted_at 不再出现）。
        let (status, json) = call(
            "PUT",
            "/document/filter/list/1/size/50",
            Some(json!({})),
            Some(session(ADMIN)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "plain filter: {json}");
        let plain = json["data"].as_array().expect("plain data array").clone();
        for id in [HIT, GONE, EMPTY] {
            let plain_row = plain
                .iter()
                .find(|r| r["id"] == id)
                .unwrap_or_else(|| panic!("row {id} not in plain list: {json}"));
            assert!(
                plain_row.get("category_name").is_none(),
                "plain document_filter_paging_u3 must not add category_name: {plain_row}"
            );
            assert!(
                plain_row.get("content").is_none() && plain_row.get("deleted_at").is_none(),
                "t664 plain list must use safe projection: {plain_row}"
            );
            let manager_row = find(id);
            for (key, value) in plain_row.as_object().unwrap() {
                assert_eq!(
                    manager_row.get(key),
                    Some(value),
                    "existing key {key} changed for {id}: {manager_row}"
                );
            }
        }
        // 无会话的旧口径（200）已收口：必须 401。
        let (status, _) = call(
            "PUT",
            "/document/filter/list/1/size/50",
            Some(json!({})),
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "t664 plain list requires session"
        );

        cleanup(&test_pool().get().await.unwrap(), &cleanup_sqls).await;
    }

    /// t188：全局搜索 POST /queryview/search 的 docList / personList 带可展示副标题来源：
    /// docList 追加 categoryName（x_cms_column.name，软删/空 id → 空串），
    /// personList 追加 unitName（x_org_unit.name，空 unit → 空串）；既有键逐字不变。
    #[tokio::test]
    async fn t188_search_subtitle_sources_real_db() {
        if !is_db_available().await {
            eprintln!("skipping t188_search_subtitle_sources_real_db: db not reachable");
            return;
        }
        const DOC_HIT: &str = "t188-doc-hit";
        const DOC_GONE: &str = "t188-doc-gone";
        const DOC_EMPTY: &str = "t188-doc-empty";
        const COL: &str = "t188-col";
        const COL_GONE: &str = "t188-col-gone";
        const PERSON_HIT: &str = "t188-person-hit";
        const PERSON_EMPTY: &str = "t188-person-empty";
        const UNIT: &str = "t188-unit";
        let cleanup_sqls = [
            "DELETE FROM x_cms_data_document WHERE id IN ('t188-doc-hit', 't188-doc-gone', 't188-doc-empty')",
            "DELETE FROM x_cms_column WHERE id IN ('t188-col', 't188-col-gone')",
            "DELETE FROM x_org_person WHERE id IN ('t188-person-hit', 't188-person-empty')",
            "DELETE FROM x_org_unit WHERE id = 't188-unit'",
        ];
        {
            let client = test_pool().get().await.unwrap();
            cleanup(&client, &cleanup_sqls).await;
            client
                .execute(
                    "INSERT INTO x_cms_column (id, name, status) VALUES ($1, 't188 栏目', 'active'), ($2, 't188 已删栏目', 'active')",
                    &[&COL, &COL_GONE],
                )
                .await
                .unwrap();
            client
                .execute(
                    "UPDATE x_cms_column SET deleted_at = NOW() WHERE id = $1",
                    &[&COL_GONE],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, content, author_id, category_id, creator, status) \
                     VALUES ($1, 't188 hit', 't188 body', $4, $2, $4, 'draft'), \
                            ($5, 't188 gone', 't188 body', $4, $3, $4, 'draft'), \
                            ($6, 't188 empty', 't188 body', $4, '', $4, 'draft')",
                    &[&DOC_HIT, &COL, &COL_GONE, &OWNER, &DOC_GONE, &DOC_EMPTY],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_org_unit (id, name) VALUES ($1, 't188 部门')",
                    &[&UNIT],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_org_person (id, name, unit_id) VALUES ($1, 't188 person hit', $3), ($2, 't188 person empty', NULL)",
                    &[&PERSON_HIT, &PERSON_EMPTY, &UNIT],
                )
                .await
                .unwrap();
        }

        let (status, json) = call(
            "POST",
            "/queryview/search",
            Some(json!({ "key": "t188" })),
            Some(session(OWNER)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "search: {json}");
        let docs = json["data"]["docList"]
            .as_array()
            .expect("docList array")
            .clone();
        let find_doc = |id: &str| {
            docs.iter()
                .find(|r| r["id"] == id)
                .cloned()
                .unwrap_or_else(|| panic!("doc {id} not in docList: {json}"))
        };
        let hit = find_doc(DOC_HIT);
        assert_eq!(hit["categoryName"], "t188 栏目");
        assert_eq!(
            hit["category"], "",
            "existing category key must stay empty string"
        );
        assert_eq!(hit["title"], "t188 hit");
        assert_eq!(hit["status"], "draft");
        assert_eq!(
            find_doc(DOC_GONE)["categoryName"],
            "",
            "soft-deleted column must not resolve"
        );
        assert_eq!(find_doc(DOC_EMPTY)["categoryName"], "");

        let persons = json["data"]["personList"]
            .as_array()
            .expect("personList array")
            .clone();
        let find_person = |id: &str| {
            persons
                .iter()
                .find(|r| r["id"] == id)
                .cloned()
                .unwrap_or_else(|| panic!("person {id} not in personList: {json}"))
        };
        let p = find_person(PERSON_HIT);
        assert_eq!(p["unitName"], "t188 部门");
        assert_eq!(
            p["category"], UNIT,
            "existing category key must stay the raw unit_id"
        );
        assert_eq!(p["name"], "t188 person hit");
        let pe = find_person(PERSON_EMPTY);
        assert_eq!(pe["unitName"], "");
        assert_eq!(pe["category"], "");

        // 匿名：三组仍是空数组且不报错（既有行为不得弱化）。
        let (status, json) = call(
            "POST",
            "/queryview/search",
            Some(json!({ "key": "t188" })),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "anonymous: {json}");
        for key in ["docList", "processList", "personList"] {
            assert_eq!(
                json["data"][key],
                json!([]),
                "anonymous {key} must stay empty: {json}"
            );
        }

        cleanup(&test_pool().get().await.unwrap(), &cleanup_sqls).await;
    }

    // ── t238：三个具名读端点必须过属主/读权限门（t237 证据）───────────
    const T238_OWNER: &str = "t238-owner";
    const T238_STRANGER: &str = "t238-stranger";

    #[tokio::test]
    async fn t238_named_read_endpoints_reject_cross_user() {
        if !is_db_available().await {
            eprintln!("skipping t238_named_read_endpoints_reject_cross_user: db not reachable");
            return;
        }
        {
            let client = test_pool().get().await.unwrap();
            cleanup(
                &client,
                &[
                    "DELETE FROM x_cms_data_document_field WHERE doc_id = 't238-doc'",
                    "DELETE FROM x_cms_data_document WHERE id = 't238-doc'",
                    "DELETE FROM x_cms_file WHERE app_id = 't238-app'",
                    "DELETE FROM x_cms_script WHERE app_id = 't238-sapp'",
                ],
            )
            .await;
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, creator) \
                     VALUES ('t238-doc', 't238 doc', $1)",
                    &[&T238_OWNER],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_data_document_field (id, doc_id, field_name, field_value) \
                     VALUES ('t238-field', 't238-doc', 'phone', 't238-canary')",
                    &[],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_file (id, app_id, name, size, content_type, content_base64, creator) \
                     VALUES ('t238-file', 't238-app', 'secret.txt', 6, 'text/plain', 'c2VjcmV0', $1)",
                    &[&T238_OWNER],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_script (id, app_id, name, unique_name, script_content, imported, creator) \
                     VALUES ('t238-script', 't238-sapp', 'secret', 't238-unique', 'console.log(1)', true, $1)",
                    &[&T238_OWNER],
                )
                .await
                .unwrap();
        }

        for (uri, what) in [
            (
                "/document/t238-doc/document/data".to_string(),
                "document data",
            ),
            (
                "/file/t238-app/appInfo/x/content".to_string(),
                "file content",
            ),
            (
                // t286：按路由声明的 {uniqueName}/app/{flag} 顺序传参。
                "/script/t238-unique/app/t238-sapp/imported".to_string(),
                "script imported",
            ),
        ] {
            let (status, json) = call("GET", &uri, None, Some(session(T238_OWNER))).await;
            assert_eq!(status, StatusCode::OK, "owner must read {what}: {uri}");
            assert_eq!(json["type"], "success", "owner envelope for {what}: {json}");
            let (status, _) = call("GET", &uri, None, Some(session(T238_STRANGER))).await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "stranger must not read {what}: {uri}"
            );
        }
    }

    /// t286 ⑤：无 creator 的历史 file/script 行策略 = 仅 admin（fail-closed）。
    /// 迁移后计数为 0（x_cms_file / x_cms_script 各 1 行 seed，均带 creator），
    /// 故不引入 app 级回退；此测试钉住该策略，防止未来静默放宽或收窄。
    #[tokio::test]
    async fn t286_script_without_creator_is_admin_only_real_db() {
        if !is_db_available().await {
            eprintln!(
                "skipping t286_script_without_creator_is_admin_only_real_db: db not reachable"
            );
            return;
        }
        const ADMIN: &str = "t286-admin";
        const USER: &str = "t286-user";
        const SCRIPT: &str = "t286-script-nocreator";
        let cleanup_sqls = [
            "DELETE FROM x_cms_script WHERE id = 't286-script-nocreator'",
            "DELETE FROM auth_person_role WHERE person_id = 't286-admin'",
            "DELETE FROM auth_person WHERE id = 't286-admin'",
            "DELETE FROM auth_role WHERE id = 't286-admin-role'",
        ];
        {
            let client = test_pool().get().await.unwrap();
            cleanup(&client, &cleanup_sqls).await;
            client
                .execute(
                    "INSERT INTO auth_role (id, name) VALUES ('t286-admin-role', 'admin')",
                    &[],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                     VALUES ($1, $1, 'T286 Admin', 't286-fixture-noop')",
                    &[&ADMIN],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
                     VALUES ($1, 't286-admin-role', 't286-unit')",
                    &[&ADMIN],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_cms_script \
                     (id, app_id, name, unique_name, script_content, imported, creator) \
                     VALUES ($1, 't286-app', 'nocreator', 't286-unique', 'console.log(1)', false, NULL)",
                    &[&SCRIPT],
                )
                .await
                .unwrap();
        }
        let uri = format!("/script/{SCRIPT}");
        let (status, _) = call("GET", &uri, None, Some(session(USER))).await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "无 creator 行对非 admin 必须 403"
        );
        let (status, _) = call("GET", &uri, None, None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "无 creator 行对匿名必须 403");
        let (status, json) = call("GET", &uri, None, Some(session(ADMIN))).await;
        assert_eq!(status, StatusCode::OK, "admin 可读无 creator 行: {json}");
        assert_eq!(json["type"], "success", "admin envelope: {json}");
        let client = test_pool().get().await.unwrap();
        cleanup(&client, &cleanup_sqls).await;
    }
}
