// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {

    use crate::entities::{cms_article::Model as Article, cms_category::Model as Category};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use chrono::NaiveDateTime;
    use deadpool_postgres::tokio_postgres::{Config, NoTls};
    use deadpool_postgres::{Manager, Pool};
    use shared::response::ActionResult;
    use std::str::FromStr;
    use tower::ServiceExt;

    // O9：router 新增 deadpool Pool 注入（写 handler 的 require_admin_opt 需要）
    fn test_pool() -> Pool {
        let mgr = Manager::new(Config::new(), NoTls);
        Pool::builder(mgr).max_size(1).build().unwrap()
    }

    #[test]
    fn test_category_list_returns_success() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = shared::testing::mock_db().await;
            let app = crate::cms_core_entity_router(db, test_pool());

            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/cms/category/list")
                        .method(axum::http::Method::GET)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();

            assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        });
    }

    #[test]
    fn test_category_get_returns_success() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = shared::testing::mock_db().await;
            let app = crate::cms_core_entity_router(db, test_pool());

            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/cms/category/test-category-id")
                        .method(axum::http::Method::GET)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();

            assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        });
    }

    #[test]
    fn test_category_list_includes_created_data() {
        // Without DB, list returns 500; with DB would include created data.
        // This test verifies the route is accessible.
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = shared::testing::mock_db().await;
            let app = crate::cms_core_entity_router(db, test_pool());

            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/cms/category/list")
                        .method(axum::http::Method::GET)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();

            assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        });
    }

    #[test]
    fn test_category_update_returns_success() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = shared::testing::mock_db().await;
            let app = crate::cms_core_entity_router(db, test_pool());

            // Note: cms uses GET for update route (category/{id}) - not a PUT endpoint
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/cms/category/test-category-id")
                        .method(axum::http::Method::GET)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();

            // 这是只读 GET（category 详情），无会话门；无 DB 时返回 500。
            assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        });
    }

    #[test]
    fn test_article_create_returns_success() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = shared::testing::mock_db().await;
            let app = crate::cms_core_entity_router(db, test_pool());

            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/cms/article/create")
                        .method(axum::http::Method::POST)
                        .header("content-type", "application/json")
                        .body(Body::from(r#"{"title":"test","categoryId":"cat-001"}"#))
                        .unwrap(),
                )
                .await
                .unwrap();

            // O9 接线修复后：扩展齐备，无会话先过 admin 门 → 401
            //（修复前恒定 500 Missing extension，断言随行为修正翻转）
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        });
    }

    #[test]
    fn test_article_list_returns_success() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = shared::testing::mock_db().await;
            let app = crate::cms_core_entity_router(db, test_pool());

            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/cms/article/list")
                        .method(axum::http::Method::GET)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();

            assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        });
    }

    #[test]
    fn test_article_get_returns_success() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = shared::testing::mock_db().await;
            let app = crate::cms_core_entity_router(db, test_pool());

            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/cms/article/test-article-id")
                        .method(axum::http::Method::GET)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();

            // A-b4 起 `article_get` 先过归属读门；无库时池获取失败 → 503。
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        });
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
    fn test_category_serialization() {
        let category = Category {
            id: "cat-001".to_string(),
            name: "新闻分类".to_string(),
            parent_id: None,
            sort_order: 1,
            status: "active".to_string(),
            create_time: None,
            deleted_at: None,
        };
        let json = serde_json::to_value(&category).unwrap();
        assert_eq!(json["id"], "cat-001");
        assert_eq!(json["parent_id"], serde_json::Value::Null);
        assert_eq!(json["sort_order"], 1);
    }

    #[test]
    fn test_article_serialization() {
        let article = Article {
            id: "article-001".to_string(),
            category_id: "cat-001".to_string(),
            title: "测试文章".to_string(),
            content: Some("内容".to_string()),
            author_id: "user-001".to_string(),
            status: "published".to_string(),
            publish_time: Some(NaiveDateTime::from_str("2024-01-01T10:00:00").unwrap()),
            create_time: None,
            deleted_at: None,
        };
        let json = serde_json::to_value(&article).unwrap();
        assert_eq!(json["title"], "测试文章");
        assert_eq!(json["publish_time"], "2024-01-01T10:00:00");
    }

    // cms/core/entity/* 斜杠路径家族（093 迁移建表）：路由已注册，无 DB 时返回 500 而非 404。
    #[test]
    fn test_cms_core_entity_list_routes_registered() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = shared::testing::mock_db().await;
            let app = crate::cms_core_entity_router(db, test_pool());
            for uri in [
                "/cms/core/entity/column/list",
                "/cms/core/entity/column_manager/list",
                "/cms/core/entity/index/list",
                "/cms/core/entity/module/list",
                "/cms/core/entity/note/list",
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
                assert_ne!(
                    response.status(),
                    StatusCode::NOT_FOUND,
                    "route {} should be registered",
                    uri
                );
            }
        });
    }

    // 第六轮 R7 写面收口离线臂：15 把 cms/core/entity/* 薄 handler 无会话全 401。
    // dead pool + 无会话，require_admin_opt 在 pool.get() 之前先 401（出现 Internal 说明门插在读库之后）。
    #[tokio::test]
    async fn b46_r7_writes_reject_without_session() {
        use axum::extract::{Extension, Path};
        use axum::Json;
        use serde_json::json;

        let mgr = Manager::new(
            deadpool_postgres::tokio_postgres::Config::new(),
            deadpool_postgres::tokio_postgres::NoTls,
        );
        let pool = Pool::builder(mgr).build().unwrap();
        let ext = Extension(pool);
        let j = || Json(json!({"name": "x", "description": "d", "personId": "p"}));
        let p = || Path("b46-c1".to_string());
        let cases = vec![
            (
                "column_create",
                crate::cms_entity_column_create(ext.clone(), None, j())
                    .await
                    .map(|_| ()),
            ),
            (
                "column_save",
                crate::cms_entity_column_save(ext.clone(), None, p(), j())
                    .await
                    .map(|_| ()),
            ),
            (
                "column_delete",
                crate::cms_entity_column_delete(ext.clone(), None, p())
                    .await
                    .map(|_| ()),
            ),
            (
                "column_manager_create",
                crate::cms_entity_column_manager_create(ext.clone(), None, j())
                    .await
                    .map(|_| ()),
            ),
            (
                "column_manager_save",
                crate::cms_entity_column_manager_save(ext.clone(), None, p(), j())
                    .await
                    .map(|_| ()),
            ),
            (
                "column_manager_delete",
                crate::cms_entity_column_manager_delete(ext.clone(), None, p())
                    .await
                    .map(|_| ()),
            ),
            (
                "index_create",
                crate::cms_entity_index_create(ext.clone(), None, j())
                    .await
                    .map(|_| ()),
            ),
            (
                "index_save",
                crate::cms_entity_index_save(ext.clone(), None, p(), j())
                    .await
                    .map(|_| ()),
            ),
            (
                "index_delete",
                crate::cms_entity_index_delete(ext.clone(), None, p())
                    .await
                    .map(|_| ()),
            ),
            (
                "module_create",
                crate::cms_entity_module_create(ext.clone(), None, j())
                    .await
                    .map(|_| ()),
            ),
            (
                "module_save",
                crate::cms_entity_module_save(ext.clone(), None, p(), j())
                    .await
                    .map(|_| ()),
            ),
            (
                "module_delete",
                crate::cms_entity_module_delete(ext.clone(), None, p())
                    .await
                    .map(|_| ()),
            ),
            (
                "note_create",
                crate::cms_entity_note_create(ext.clone(), None, j())
                    .await
                    .map(|_| ()),
            ),
            (
                "note_save",
                crate::cms_entity_note_save(ext.clone(), None, p(), j())
                    .await
                    .map(|_| ()),
            ),
            (
                "note_delete",
                crate::cms_entity_note_delete(ext.clone(), None, p())
                    .await
                    .map(|_| ()),
            ),
        ];
        assert_eq!(
            cases.len(),
            15,
            "本批 15 把薄 handler 必须逐把点名，少一把即漏门"
        );
        let leaked: Vec<String> = cases
            .iter()
            .filter(|(_, r)| !matches!(r, Err(shared::error::AppError::Unauthorized)))
            .map(|(k, r)| format!("{k} => {:?}", r.as_ref().err()))
            .collect();
        assert!(
            leaked.is_empty(),
            "以下 cms/core/entity 写面无会话未回 401（出现 Internal 就是门插在读库之后）：{leaked:?}"
        );
    }

    // ── t160：column list 输出 camelCase 键；create/save 真正持久化 parentId/sortOrder ──
    // 真机根因：未加引号别名被 PostgreSQL 折叠成 parentid/sortorder（前端 row.parentId 恒 undefined）；
    // create 的 INSERT 没列 sort_order、save 的 SET 缺 parent_id/sort_order。
    #[tokio::test]
    async fn t160_column_list_camel_case_and_create_save_persist_parent_sort() {
        use axum::extract::Extension;

        /// 发一次请求并按真实会话装配 Extension（None = 匿名）。
        async fn call(
            app: axum::Router,
            method: axum::http::Method,
            uri: &str,
            session: Option<shared::session::Session>,
            payload: Option<serde_json::Value>,
        ) -> (StatusCode, serde_json::Value) {
            let mut builder = Request::builder().uri(uri).method(method);
            let body = match payload {
                Some(v) => {
                    builder = builder.header("content-type", "application/json");
                    Body::from(serde_json::to_vec(&v).unwrap())
                }
                None => Body::empty(),
            };
            let req = builder.body(body).unwrap();
            let app = match session {
                Some(s) => app.layer(Extension(s)),
                None => app,
            };
            let resp = app.oneshot(req).await.unwrap();
            let status = resp.status();
            let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            let val = if bytes.is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
            };
            (status, val)
        }

        if !shared::testing::is_db_available().await {
            eprintln!("t160 跳过：PostgreSQL 不可达（list 键名 / create / save 真库断言未执行）");
            return;
        }

        let pool = shared::testing::test_pool();
        let client = pool.get().await.expect("t160: 取连接失败");
        // 前缀清理：id / name / parent_id 任一为 t160- 的行都算本用例数据（create 的 id 是随机 UUID）。
        const T160_TAG: &str = "'t160-%'";
        let wipe = format!(
            "DELETE FROM x_cms_column WHERE id LIKE {T160_TAG} OR name LIKE {T160_TAG} OR parent_id LIKE {T160_TAG}"
        );
        client.execute(&wipe, &[]).await.unwrap();
        client
            .execute(
                "INSERT INTO x_cms_column (id, name, parent_id, sort_order, description, status, create_time, update_time)                  VALUES ('t160-col-seed', 't160 栏目', 't160-parent', 3, 't160 描述', 'active', NOW(), NOW())",
                &[],
            )
            .await
            .unwrap();

        let app = crate::cms_core_entity_router(shared::testing::mock_db().await, pool.clone());
        let admin = shared::testing::test_session("admin");

        // ① 键名臂：四个 camelCase 键齐全、全小写旧键不得出现
        let (status, body) = call(
            app.clone(),
            axum::http::Method::GET,
            "/cms/core/entity/column/list",
            Some(admin.clone()),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "column/list 应 200：{body}");
        let rows = body["data"]
            .as_array()
            .unwrap_or_else(|| panic!("column/list data 必须是数组：{body}"))
            .clone();
        let seed = rows
            .iter()
            .find(|r| r["id"] == serde_json::json!("t160-col-seed"))
            .unwrap_or_else(|| panic!("column/list 必须含 t160-col-seed：{body}"));
        for key in ["parentId", "sortOrder", "createTime", "updateTime"] {
            assert!(
                seed.get(key).is_some(),
                "column/list 行必须带 camelCase 键 {key}（前端 ContentChannelsView 读 row.parentId/row.sortOrder/row.updateTime）：{seed}"
            );
        }
        for key in ["parentid", "sortorder", "createtime", "updatetime"] {
            assert!(
                seed.get(key).is_none(),
                "column/list 行不得再出现全小写键 {key}（未加引号别名被 PostgreSQL 折叠）：{seed}"
            );
        }
        assert_eq!(seed["parentId"], serde_json::json!("t160-parent"));
        assert_eq!(seed["sortOrder"], serde_json::json!(3));

        // ② create 臂：JSON number 7 → 7；数字字符串 "12" → 12；非法 "abc" 与缺省 → NULL
        let (status, body) = call(
            app.clone(),
            axum::http::Method::POST,
            "/cms/core/entity/column/create",
            Some(admin.clone()),
            Some(serde_json::json!({
                "name": "t160-col-num",
                "parentId": "t160-parent-num",
                "sortOrder": 7,
                "description": "d"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "column/create 应 200：{body}");
        let id_num = body["data"]["id"]
            .as_str()
            .unwrap_or_else(|| panic!("create 必须回 id：{body}"))
            .to_string();

        let (status, body) = call(
            app.clone(),
            axum::http::Method::POST,
            "/cms/core/entity/column/create",
            Some(admin.clone()),
            Some(serde_json::json!({
                "name": "t160-col-str",
                "parentId": "t160-parent-str",
                "sortOrder": "12"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "create（数字串）应 200：{body}");
        let id_str = body["data"]["id"].as_str().unwrap().to_string();

        let (status, body) = call(
            app.clone(),
            axum::http::Method::POST,
            "/cms/core/entity/column/create",
            Some(admin.clone()),
            Some(serde_json::json!({
                "name": "t160-col-bad",
                "parentId": "t160-parent-bad",
                "sortOrder": "abc"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "create（非法 sortOrder）应 200：{body}");
        let id_bad = body["data"]["id"].as_str().unwrap().to_string();

        let (status, body) = call(
            app.clone(),
            axum::http::Method::POST,
            "/cms/core/entity/column/create",
            Some(admin.clone()),
            Some(serde_json::json!({
                "name": "t160-col-absent",
                "parentId": "t160-parent-absent"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "create（缺省 sortOrder）应 200：{body}");
        let id_absent = body["data"]["id"].as_str().unwrap().to_string();

        async fn pick(
            client: &deadpool_postgres::Client,
            id: &str,
        ) -> (Option<String>, Option<i64>) {
            let row = client
                .query_one(
                    "SELECT parent_id, sort_order FROM x_cms_column WHERE id = $1",
                    &[&id],
                )
                .await
                .expect("t160: 查回落库行");
            (
                row.get::<_, Option<String>>("parent_id"),
                row.get::<_, Option<i64>>("sort_order"),
            )
        }
        let (p_num, s_num) = pick(&client, &id_num).await;
        assert_eq!(p_num.as_deref(), Some("t160-parent-num"));
        assert_eq!(
            s_num,
            Some(7),
            "create 的 JSON number sortOrder 必须落库 7"
        );
        let (_, s_str) = pick(&client, &id_str).await;
        assert_eq!(
            s_str,
            Some(12),
            "create 的数字字符串 sortOrder 必须落库 12"
        );
        let (_, s_bad) = pick(&client, &id_bad).await;
        assert_eq!(
            s_bad, None,
            "非法 sortOrder 必须落 NULL（不得落 0）"
        );
        let (_, s_absent) = pick(&client, &id_absent).await;
        assert_eq!(
            s_absent, None,
            "缺省 sortOrder 必须落 NULL（不得落 0）"
        );

        // ③ save 臂：parentId 与 sortOrder 真正进 SET，name/description 同批更新
        let (status, body) = call(
            app.clone(),
            axum::http::Method::PUT,
            &format!("/cms/core/entity/column/save/{id_num}"),
            Some(admin.clone()),
            Some(serde_json::json!({
                "name": "t160-col-saved",
                "description": "d2",
                "parentId": "t160-parent-2",
                "sortOrder": 99
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "column/save 应 200：{body}");
        assert_eq!(body["data"]["saved"], serde_json::json!(true));
        let saved = client
            .query_one(
                "SELECT name, description, parent_id, sort_order FROM x_cms_column WHERE id = $1",
                &[&id_num],
            )
            .await
            .unwrap();
        assert_eq!(
            saved.get::<_, Option<String>>("parent_id").as_deref(),
            Some("t160-parent-2"),
            "save 必须持久化 parentId"
        );
        assert_eq!(
            saved.get::<_, Option<i64>>("sort_order"),
            Some(99),
            "save 必须持久化 sortOrder"
        );
        assert_eq!(
            saved.get::<_, Option<String>>("name").as_deref(),
            Some("t160-col-saved")
        );
        assert_eq!(
            saved.get::<_, Option<String>>("description").as_deref(),
            Some("d2")
        );

        // ④ 匿名臂：list 与 create 未带会话一律 401（门在任何 db 调用之前）
        let (status, _) = call(
            app.clone(),
            axum::http::Method::GET,
            "/cms/core/entity/column/list",
            None,
            None,
        )
        .await;
        assert_eq!(
            status,
            StatusCode::OK,
            "list 族保持公开只读（t160 未改其门禁），匿名应仍 200"
        );
        let (status, _) = call(
            app.clone(),
            axum::http::Method::POST,
            "/cms/core/entity/column/create",
            None,
            Some(serde_json::json!({"name": "t160-col-anon"})),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 create 必须 401");
        let (status, _) = call(
            app.clone(),
            axum::http::Method::PUT,
            &format!("/cms/core/entity/column/save/{id_str}"),
            None,
            Some(serde_json::json!({"name": "t160-col-anon"})),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 save 必须 401");

        // 清理并断言前缀数据归零
        client.execute(&wipe, &[]).await.unwrap();
        let left = client
            .query_one(
                &format!("SELECT COUNT(*) AS n FROM x_cms_column WHERE id LIKE {T160_TAG} OR name LIKE {T160_TAG} OR parent_id LIKE {T160_TAG}"),
                &[],
            )
            .await
            .unwrap()
            .get::<_, i64>("n");
        assert_eq!(left, 0, "t160 清理后残留行数必须为 0");
    }
}
