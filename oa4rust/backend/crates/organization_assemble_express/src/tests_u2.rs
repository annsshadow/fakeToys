// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2 新增端点测试。
//!
//! 路由可达性使用 mock_pool（无法建连）：GET 命中路由后 handler 返回 500；
//! POST 空 body 在 Json 提取层返回 400/415/422 —— 断言"非 404"即可证明
//! 路由已注册（404 = 未注册，405 不可能出现因为动词正确）。
//! Router 构建本身校验路径唯一性，重复注册会在构建时直接 panic。

#[cfg(test)]
mod u2_tests {
    use crate::endpoints::{ID_COUNT_LIMIT, capped, include_pii, string_list};
    use crate::router as express_router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use shared::response::ActionResult;
    use shared::testing::mock_pool;
    use tower::util::ServiceExt;

    async fn status_of(method: &str, uri: &str) -> StatusCode {
        let app = express_router(mock_pool());
        app.oneshot(
            Request::builder()
                .uri(uri)
                .method(method)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
        .status()
    }

    // ── 路由可达性：person ────────────────────────────────────────────

    #[tokio::test]
    async fn u2_person_get_endpoints_reachable() {
        assert_eq!(
            status_of("GET", "/person/auth/info/p1").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            status_of("GET", "/person/nick/name/p1").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            status_of("GET", "/person/mobile/p1").await,
            // t238：手机号是 PII，无会话在取库前就 401（原为落死池的 503）。
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("GET", "/person/list/all").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            status_of("GET", "/person/list/all/object").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[tokio::test]
    async fn u2_person_post_endpoints_registered() {
        for uri in [
            "/person/list",
            "/person/list/object",
            "/person/has/role",
            "/person/list/identity",
            "/person/list/group",
            "/person/list/role",
            "/person/list/filter/1/size/20",
        ] {
            assert_ne!(
                status_of("POST", uri).await,
                StatusCode::NOT_FOUND,
                "POST {uri}"
            );
        }
    }

    #[tokio::test]
    async fn u2_identity_endpoints_registered() {
        for uri in [
            "/identity/list",
            "/identity/list/object",
            "/identity/list/person",
            "/identity/list/unit/sub/direct",
            "/identity/list/unit/sub/nested",
        ] {
            assert_ne!(
                status_of("POST", uri).await,
                StatusCode::NOT_FOUND,
                "POST {uri}"
            );
        }
    }

    #[tokio::test]
    async fn u2_unit_get_and_post_endpoints_registered() {
        assert_eq!(
            status_of("GET", "/unit/list/all").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            status_of("GET", "/unit/list/all/object").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        for uri in [
            "/unit/list",
            "/unit/list/object",
            "/unit/list/unit/sub/direct",
            "/unit/list/unit/sub/nested",
            "/unit/list/unit/sup/direct",
            "/unit/list/unit/sup/nested",
            "/unit/check/unit/has/person",
        ] {
            assert_ne!(
                status_of("POST", uri).await,
                StatusCode::NOT_FOUND,
                "POST {uri}"
            );
        }
    }

    #[tokio::test]
    async fn u2_group_role_unitduty_endpoints_registered() {
        for uri in [
            "/group/list",
            "/group/list/object",
            "/group/list/person",
            "/role/list",
            "/role/list/person",
            "/unitduty/list/name",
            "/unitduty/list/name/unit",
        ] {
            assert_ne!(
                status_of("POST", uri).await,
                StatusCode::NOT_FOUND,
                "POST {uri}"
            );
        }
    }

    #[tokio::test]
    async fn u2_unregistered_legacy_path_still_missing() {
        // 未实现的路径必须仍是 404；person/detail 已注册为 POST，
        // 其 GET 变体返回 405（方法不匹配）而非 404
        assert_eq!(
            status_of("GET", "/person/detail/p1").await,
            StatusCode::METHOD_NOT_ALLOWED
        );
        assert_eq!(
            status_of("POST", "/person/no/such/legacy/action").await,
            StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn u2_router_builds_without_duplicate_paths() {
        let _ = express_router(mock_pool());
    }

    // ── 约定单元测试：批量上限 / PII 显式参数 / Wi 解析 ────────────────

    #[test]
    fn u2_batch_cap_rejects_over_100_ids() {
        let ids: Vec<String> = (0..=ID_COUNT_LIMIT).map(|i| i.to_string()).collect();
        assert_eq!(ids.len(), ID_COUNT_LIMIT + 1);
        assert!(capped(&ids).is_err(), ">100 IDs must be rejected");
    }

    #[test]
    fn u2_batch_cap_accepts_up_to_100_ids() {
        let ids: Vec<String> = (0..99).map(|i| i.to_string()).collect();
        assert!(capped(&ids).is_ok());
        assert!(capped(&[]).is_ok());
    }

    #[test]
    fn u2_pii_disabled_by_default_and_explicitly_enabled() {
        let body = serde_json::json!({"personList": ["a"]});
        assert!(!include_pii(&body), "PII must be excluded by default");
        let body = serde_json::json!({"includePii": true});
        assert!(include_pii(&body));
        let body = serde_json::json!({"includePii": false});
        assert!(!include_pii(&body));
    }

    #[test]
    fn u2_string_list_parses_wi_contract_and_ignores_non_strings() {
        let body = serde_json::json!({"personList": ["a", 1, null, true, "b"]});
        assert_eq!(
            string_list(&body, "personList"),
            vec!["a".to_string(), "b".to_string()]
        );
        assert!(string_list(&body, "missing").is_empty());
        assert!(string_list(&serde_json::json!({"x": "not-array"}), "x").is_empty());
    }

    #[test]
    fn u2_action_result_success_contract() {
        let result: ActionResult<Value> = ActionResult::success(serde_json::json!({"count": 0}));
        assert_eq!(result.r#type.as_deref(), Some("success"));
        assert!(result.data.is_some());
    }

    // group_list_object N+1→single-query fold: aggregation of LEFT JOIN rows
    // (ordered by group id) into group objects. Verifies the single-pass fold
    // preserves the pre-refactor shape without needing a live database.
    #[test]
    fn u2_fold_group_members_aggregates_members_per_group() {
        use crate::endpoints_org::{GroupMemberRow, fold_group_members};
        fn row(id: &str, person: Option<&str>) -> GroupMemberRow {
            GroupMemberRow {
                id: Some(id.to_string()),
                name: Some(format!("name-{id}")),
                type_: Some("custom".to_string()),
                unit_id: Some("u1".to_string()),
                person_id: person.map(str::to_string),
            }
        }
        // g1 has two members, g2 has none (LEFT JOIN yields one null-member row).
        let data = fold_group_members(vec![
            row("g1", Some("p1")),
            row("g1", Some("p2")),
            row("g2", None),
        ]);
        assert_eq!(data.len(), 2);
        assert_eq!(data[0]["id"], serde_json::json!("g1"));
        assert_eq!(data[0]["personList"], serde_json::json!(["p1", "p2"]));
        assert_eq!(data[0]["memberCount"], serde_json::json!(2));
        assert_eq!(data[1]["id"], serde_json::json!("g2"));
        assert_eq!(data[1]["personList"], serde_json::json!([]));
        assert_eq!(data[1]["memberCount"], serde_json::json!(0));
    }

    // Null optional columns are omitted (matches row_to_map's Some-only inserts),
    // while memberCount is always present even for an empty group.
    #[test]
    fn u2_fold_group_members_omits_null_cols_keeps_count() {
        use crate::endpoints_org::{GroupMemberRow, fold_group_members};
        let data = fold_group_members(vec![GroupMemberRow {
            id: Some("g9".to_string()),
            name: Some("g9".to_string()),
            type_: None,
            unit_id: None,
            person_id: None,
        }]);
        assert_eq!(data.len(), 1);
        let obj = data[0].as_object().unwrap();
        assert!(!obj.contains_key("type"));
        assert!(!obj.contains_key("unit_id"));
        assert_eq!(obj["memberCount"], serde_json::json!(0));
        assert_eq!(obj["personList"], serde_json::json!([]));
    }

    // attr_write_values N+1→UNNEST batch: the pure selection helper decides
    // which values still need inserting. set mode keeps all; append mode drops
    // case-insensitive matches of existing values.
    #[test]
    fn u2_attr_values_to_insert_set_vs_append() {
        use crate::endpoints_attr::attr_values_to_insert;
        let values = vec!["Red".to_string(), "green".to_string(), "BLUE".to_string()];
        let existing = vec!["red".to_string(), "Blue".to_string()];
        // set mode (append=false): existing ignored, all values selected.
        let set: Vec<&String> = attr_values_to_insert(&values, &existing, false);
        assert_eq!(set, vec![&values[0], &values[1], &values[2]]);
        // append mode: "Red" and "BLUE" match existing case-insensitively → only
        // "green" remains.
        let app: Vec<&String> = attr_values_to_insert(&values, &existing, true);
        assert_eq!(app, vec![&values[1]]);
        // append with no existing selects all.
        assert_eq!(attr_values_to_insert(&values, &[], true).len(), 3);
    }

    // person_detail_flag resolve+fetch merge (优化二轮 28): the merged single
    // query must resolve the person by BOTH id and name and return its row. Live
    // DB only (gated); the express router carries no auth middleware, so the
    // session is injected as an Extension layer (t114: the handler now requires it).
    #[tokio::test]
    async fn u2_person_detail_flag_resolves_by_id_and_name() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM x_org_person WHERE id = $1",
                &[&"r28-detail-p1"],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_org_person (id, name) VALUES ($1, $2)",
                &[&"r28-detail-p1", &"r28-detail-name"],
            )
            .await
            .unwrap();

        async fn detail(pool: &deadpool_postgres::Pool, flag: &str) -> Value {
            // t114：/person/detail 需会话；router 不挂中间件，直接注入 Session。
            let app = express_router(pool.clone()).layer(axum::extract::Extension(
                shared::testing::test_session("u2-detail-session"),
            ));
            let resp = app
                .oneshot(
                    Request::builder()
                        .method(axum::http::Method::POST)
                        .uri(format!("/person/detail/{flag}"))
                        .header("content-type", "application/json")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            serde_json::from_slice::<Value>(&bytes).unwrap()["data"].clone()
        }

        // resolve by id
        let by_id = detail(&pool, "r28-detail-p1").await;
        assert_eq!(by_id["id"], Value::String("r28-detail-p1".into()));
        assert_eq!(by_id["name"], Value::String("r28-detail-name".into()));
        assert_eq!(
            by_id["distinguishedName"],
            Value::String("r28-detail-p1".into())
        );
        // resolve by name → same person
        let by_name = detail(&pool, "r28-detail-name").await;
        assert_eq!(by_name["id"], Value::String("r28-detail-p1".into()));

        client
            .execute(
                "DELETE FROM x_org_person WHERE id = $1",
                &[&"r28-detail-p1"],
            )
            .await
            .unwrap();
    }
    // t46：person_detail 必须投影 mobile 与 unitName（人员详情页「部门/手机号」不再恒为
    // 破折号）。mobile 是库内真实列（person_cols(pii) 亦含该列），unitName 由
    // LEFT JOIN x_org_unit 取得；unit_id 保持原样以不破坏既有契约。真库门控同上。
    #[tokio::test]
    async fn u2_person_detail_projects_mobile_and_unit_name() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        for id in ["r46-detail-p1", "r46-detail-p2"] {
            client
                .execute("DELETE FROM x_org_person WHERE id = $1", &[&id])
                .await
                .unwrap();
        }
        client
            .execute("DELETE FROM x_org_unit WHERE id = $1", &[&"r46-detail-u1"])
            .await
            .unwrap();
        // 有 unit 的人：mobile + unit_id 都应投影出来，且 unitName 取 unit 的名字。
        client
            .execute(
                "INSERT INTO x_org_unit (id, name) VALUES ($1, $2)",
                &[&"r46-detail-u1", &"r46-dept"],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_org_person (id, name, mobile, unit_id) VALUES ($1, $2, $3, $4)",
                &[
                    &"r46-detail-p1",
                    &"r46-name-1",
                    &"r46-mobile",
                    &"r46-detail-u1",
                ],
            )
            .await
            .unwrap();
        // unit_id 是脏值（带空格、匹配不到 x_org_unit，形状同真机上那条 "R347 v2"）：
        // LEFT JOIN 落空，必须给空 unitName 且仍 200（不是 500），unit_id 原样回显。
        client
            .execute(
                "INSERT INTO x_org_person (id, name, unit_id) VALUES ($1, $2, $3)",
                &[&"r46-detail-p2", &"r46-name-2", &"r46 dirty v2"],
            )
            .await
            .unwrap();

        async fn detail(pool: &deadpool_postgres::Pool, flag: &str) -> Value {
            // t114：/person/detail 需会话；router 不挂中间件，直接注入 Session。
            let app = express_router(pool.clone()).layer(axum::extract::Extension(
                shared::testing::test_session("u2-detail-session"),
            ));
            let resp = app
                .oneshot(
                    Request::builder()
                        .method(axum::http::Method::POST)
                        .uri(format!("/person/detail/{flag}"))
                        .header("content-type", "application/json")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            serde_json::from_slice::<Value>(&bytes).unwrap()["data"].clone()
        }

        let with_unit = detail(&pool, "r46-detail-p1").await;
        assert_eq!(with_unit["mobile"], Value::String("r46-mobile".into()));
        // 前端读 detail.cell ?? detail.phone，故 cell 必须是同一个真实值。
        assert_eq!(with_unit["cell"], Value::String("r46-mobile".into()));
        assert_eq!(with_unit["unitName"], Value::String("r46-dept".into()));
        // 旧键保留：既有前端/测试可能仍依赖 unit_id。
        assert_eq!(with_unit["unit_id"], Value::String("r46-detail-u1".into()));

        let orphan = detail(&pool, "r46-detail-p2").await;
        assert_eq!(orphan["unitName"], Value::String(String::new()));
        assert_eq!(orphan["unit_id"], Value::String("r46 dirty v2".into()));
        // 无 mobile 时该键被省略（或空串），不得编造值。
        assert!(orphan.get("mobile").is_none_or(|v| v.as_str() == Some("")));

        for id in ["r46-detail-p1", "r46-detail-p2"] {
            client
                .execute("DELETE FROM x_org_person WHERE id = $1", &[&id])
                .await
                .unwrap();
        }
        client
            .execute("DELETE FROM x_org_unit WHERE id = $1", &[&"r46-detail-u1"])
            .await
            .unwrap();
    }

    use serde_json::Value;

    // 第四十九批（R7 收口）：org 属性写 / 授权日志写 5 把收会话门，
    // 无会话必须 401（门在 pool.get() 之前，dead pool 即证）。
    #[tokio::test]
    async fn b49_attr_writes_reject_without_session() {
        use axum::Json;
        use axum::extract::Extension;
        use deadpool_postgres::tokio_postgres::{Config, NoTls};
        use deadpool_postgres::{Manager, Pool};
        use serde_json::json;
        use shared::error::AppError;

        let mgr = Manager::new(Config::new(), NoTls);
        let pool = Pool::builder(mgr).build().unwrap();
        let ext = || Extension(pool.clone());
        let j = || Json(json!({ "personId": "p1", "attributeKey": "k", "attributeValue": "v" }));
        let je = || {
            Json(json!({
                "application": "a", "process": "p",
                "fromIdentity": "f", "toIdentity": "t"
            }))
        };
        let cases: Vec<(&str, Result<(), AppError>)> = vec![
            (
                "personattr_set_person_name",
                crate::endpoints_attr::personattr_set_person_name(ext(), None, j())
                    .await
                    .map(|_| ()),
            ),
            (
                "personattr_append_person_name",
                crate::endpoints_attr::personattr_append_person_name(ext(), None, j())
                    .await
                    .map(|_| ()),
            ),
            (
                "unitattr_set_unit_name",
                crate::endpoints_attr::unitattr_set_unit_name(ext(), None, j())
                    .await
                    .map(|_| ()),
            ),
            (
                "unitattr_append_unit_name",
                crate::endpoints_attr::unitattr_append_unit_name(ext(), None, j())
                    .await
                    .map(|_| ()),
            ),
            (
                "empowerlog_create",
                crate::endpoints_attr::empowerlog_create(ext(), None, je())
                    .await
                    .map(|_| ()),
            ),
        ];
        assert_eq!(cases.len(), 5, "本批 5 把必须逐把点名");
        let leaked: Vec<String> = cases
            .iter()
            .filter(|(_, r)| !matches!(r, Err(AppError::Unauthorized)))
            .map(|(k, r)| format!("{k} => {:?}", r.as_ref().err()))
            .collect();
        assert!(
            leaked.is_empty(),
            "无会话未回 401（出现 Internal 就是门插在读库之后）：{leaked:?}"
        );
    }

    // t114：/person/detail 与 /person/list(+object) 的 PII 面必须凭会话。
    // 匿名 detail 401；带会话 detail 仍投影 email/mobile；匿名 list 带 includePii 401；
    // 匿名 list 不带 includePii 仍 200 且响应体无 mobile/email 键；带会话 includePii 200 含 mobile。
    #[tokio::test]
    async fn t114_person_pii_requires_session() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        let pid = "r114-pii-p1";
        client
            .execute("DELETE FROM x_org_person WHERE id = $1", &[&pid])
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_org_person (id, name, mobile, email) VALUES ($1, $2, $3, $4)",
                &[&pid, &"r114-name", &"13900000114", &"r114@example.com"],
            )
            .await
            .unwrap();

        async fn post(app: axum::Router, uri: &str, body: &str) -> (StatusCode, Value) {
            let resp = app
                .oneshot(
                    Request::builder()
                        .method(axum::http::Method::POST)
                        .uri(uri)
                        .header("content-type", "application/json")
                        .body(Body::from(body.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            let status = resp.status();
            let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            (status, serde_json::from_slice::<Value>(&bytes).unwrap())
        }
        let authed = || {
            express_router(pool.clone()).layer(axum::extract::Extension(
                shared::testing::test_session("r114-session"),
            ))
        };
        let list_body = |pii: bool| format!(r#"{{"personList":["{pid}"],"includePii":{pii}}}"#);

        // 1) 匿名 detail → 401。
        let uri = format!("/person/detail/{pid}");
        let (s, _) = post(express_router(pool.clone()), &uri, "{}").await;
        assert_eq!(s, StatusCode::UNAUTHORIZED, "匿名 detail 必须 401");
        // 2) 带会话 detail → 200 且 email/mobile 有值（功能没被砍）。
        let (s, d) = post(authed(), &uri, "{}").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(d["data"]["email"], Value::String("r114@example.com".into()));
        assert_eq!(d["data"]["mobile"], Value::String("13900000114".into()));
        // 3) 匿名 list / list/object + includePii → 401。
        for uri in ["/person/list", "/person/list/object"] {
            let (s, _) = post(express_router(pool.clone()), uri, &list_body(true)).await;
            assert_eq!(
                s,
                StatusCode::UNAUTHORIZED,
                "匿名 {uri} includePii 必须 401"
            );
        }
        // 4) 匿名 list 不带 includePii → 200 且无 mobile/email 键。
        let (s, d) = post(
            express_router(pool.clone()),
            "/person/list",
            &list_body(false),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let row = &d["data"][0];
        assert_eq!(row["id"], Value::String(pid.into()));
        assert!(row.get("mobile").is_none(), "匿名响应不得含 mobile：{d}");
        assert!(row.get("email").is_none(), "匿名响应不得含 email：{d}");
        // 5) 带会话 + includePii → 200 且含 mobile。
        let (s, d) = post(authed(), "/person/list", &list_body(true)).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(d["data"][0]["mobile"], Value::String("13900000114".into()));

        client
            .execute("DELETE FROM x_org_person WHERE id = $1", &[&pid])
            .await
            .unwrap();
    }

    // t153：软删的组-角色链接不得再授权。现网代码只硬删链接，但历史导入/旧系统
    // 可能留下 deleted_at 非空的行；group_has_role 原先只过滤组和角色的软删。
    #[tokio::test]
    async fn group_has_role_ignores_soft_deleted_link() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        for id in ["t153-g1", "t153-g2"] {
            client
                .execute("DELETE FROM x_org_group WHERE id = $1", &[&id])
                .await
                .unwrap();
        }
        for id in ["t153-r1", "t153-r2"] {
            client
                .execute("DELETE FROM x_org_role WHERE id = $1", &[&id])
                .await
                .unwrap();
        }
        for (g, r) in [
            ("t153-g1", "t153-r1"),
            ("t153-g1", "t153-r2"),
            ("t153-g2", "t153-r1"),
        ] {
            client
                .execute(
                    "DELETE FROM x_org_group_role WHERE group_id = $1 AND role_id = $2",
                    &[&g, &r],
                )
                .await
                .unwrap();
        }
        for (id, name) in [("t153-g1", "t153-gn1"), ("t153-g2", "t153-gn2")] {
            client
                .execute(
                    "INSERT INTO x_org_group (id, name) VALUES ($1, $2)",
                    &[&id, &name],
                )
                .await
                .unwrap();
        }
        for (id, name) in [("t153-r1", "t153-rn1"), ("t153-r2", "t153-rn2")] {
            client
                .execute(
                    "INSERT INTO x_org_role (id, name) VALUES ($1, $2)",
                    &[&id, &name],
                )
                .await
                .unwrap();
        }
        // g1→r1 活跃；g1→r2 软删；g2→r1 软删。
        client
            .execute(
                "INSERT INTO x_org_group_role (group_id, role_id) VALUES ('t153-g1', 't153-r1')",
                &[],
            )
            .await
            .unwrap();
        for (g, r) in [("t153-g1", "t153-r2"), ("t153-g2", "t153-r1")] {
            client
                .execute(
                    "INSERT INTO x_org_group_role (group_id, role_id, deleted_at) \
                     VALUES ($1, $2, NOW())",
                    &[&g, &r],
                )
                .await
                .unwrap();
        }

        async fn has_role(pool: &deadpool_postgres::Pool, group: &str, roles: &[&str]) -> Value {
            let app = express_router(pool.clone()).layer(axum::extract::Extension(
                shared::testing::test_session("t153-session"),
            ));
            let body = serde_json::json!({"group": group, "roleList": roles});
            let resp = app
                .oneshot(
                    Request::builder()
                        .method(axum::http::Method::POST)
                        .uri("/group/has/role")
                        .header("content-type", "application/json")
                        .body(Body::from(body.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            serde_json::from_slice::<Value>(&bytes).unwrap()["data"].clone()
        }

        // 活跃链接 → true（按 id 与 name 均可）。
        assert_eq!(
            has_role(&pool, "t153-g1", &["t153-r1"]).await,
            serde_json::json!({"value": true})
        );
        assert_eq!(
            has_role(&pool, "t153-gn1", &["t153-rn1"]).await,
            serde_json::json!({"value": true})
        );
        // 软删链接 → false（改前 true），且不是 500。
        assert_eq!(
            has_role(&pool, "t153-g1", &["t153-r2"]).await,
            serde_json::json!({"value": false}),
            "组-角色链接软删后不得授权"
        );
        assert_eq!(
            has_role(&pool, "t153-g2", &["t153-r1"]).await,
            serde_json::json!({"value": false}),
            "组-角色链接软删后不得授权"
        );

        for (g, r) in [
            ("t153-g1", "t153-r1"),
            ("t153-g1", "t153-r2"),
            ("t153-g2", "t153-r1"),
        ] {
            client
                .execute(
                    "DELETE FROM x_org_group_role WHERE group_id = $1 AND role_id = $2",
                    &[&g, &r],
                )
                .await
                .unwrap();
        }
        for id in ["t153-g1", "t153-g2"] {
            client
                .execute("DELETE FROM x_org_group WHERE id = $1", &[&id])
                .await
                .unwrap();
        }
        for id in ["t153-r1", "t153-r2"] {
            client
                .execute("DELETE FROM x_org_role WHERE id = $1", &[&id])
                .await
                .unwrap();
        }
    }

    // t153：person_has_role 同样经 member/group_role 链路，软删的成员或链接行
    // 不得再返回该人。
    #[tokio::test]
    async fn person_has_role_ignores_soft_deleted_links() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        for (table, id) in [
            ("x_org_person", "t153p-p1"),
            ("x_org_group", "t153p-g1"),
            ("x_org_role", "t153p-r1"),
        ] {
            client
                .execute(&format!("DELETE FROM {table} WHERE id = $1"), &[&id])
                .await
                .unwrap();
        }
        client
            .execute(
                "DELETE FROM x_org_group_member WHERE group_id = 't153p-g1'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "DELETE FROM x_org_group_role WHERE group_id = 't153p-g1'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_org_person (id, name) VALUES ('t153p-p1', 't153p-pn1')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_org_group (id, name) VALUES ('t153p-g1', 't153p-gn1')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_org_role (id, name) VALUES ('t153p-r1', 't153p-rn1')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_org_group_member (group_id, person_id) VALUES ('t153p-g1', 't153p-p1')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_org_group_role (group_id, role_id) VALUES ('t153p-g1', 't153p-r1')",
                &[],
            )
            .await
            .unwrap();

        async fn has_role(pool: &deadpool_postgres::Pool) -> Value {
            let app = express_router(pool.clone()).layer(axum::extract::Extension(
                shared::testing::test_session("t153-session"),
            ));
            let resp = app
                .oneshot(
                    Request::builder()
                        .method(axum::http::Method::POST)
                        .uri("/person/has/role")
                        .header("content-type", "application/json")
                        .body(Body::from(
                            r#"{"personList":["t153p-p1"],"roleList":["t153p-r1"]}"#,
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
            let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            serde_json::from_slice::<Value>(&bytes).unwrap()["data"].clone()
        }

        // 活跃成员 + 活跃链接 → 返回该人。
        assert_eq!(
            has_role(&pool).await,
            serde_json::json!(["t153p-p1"]),
            "活跃链路必须返回该人"
        );
        // 成员行软删 → 空。
        client
            .execute(
                "UPDATE x_org_group_member SET deleted_at = NOW() \
                 WHERE group_id = 't153p-g1' AND person_id = 't153p-p1'",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(
            has_role(&pool).await,
            serde_json::json!([]),
            "软删成员行不得授权"
        );
        client
            .execute(
                "UPDATE x_org_group_member SET deleted_at = NULL \
                 WHERE group_id = 't153p-g1' AND person_id = 't153p-p1'",
                &[],
            )
            .await
            .unwrap();
        // 组-角色链接软删 → 空。
        client
            .execute(
                "UPDATE x_org_group_role SET deleted_at = NOW() \
                 WHERE group_id = 't153p-g1' AND role_id = 't153p-r1'",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(
            has_role(&pool).await,
            serde_json::json!([]),
            "软删组-角色链接不得授权"
        );

        for (table, id) in [
            ("x_org_person", "t153p-p1"),
            ("x_org_group", "t153p-g1"),
            ("x_org_role", "t153p-r1"),
        ] {
            client
                .execute(&format!("DELETE FROM {table} WHERE id = $1"), &[&id])
                .await
                .unwrap();
        }
        for table in ["x_org_group_member", "x_org_group_role"] {
            client
                .execute(
                    &format!("DELETE FROM {table} WHERE group_id = 't153p-g1'"),
                    &[],
                )
                .await
                .unwrap();
        }
    }

    // t238：/person/mobile/{flag} 是 PII 读端点，必须本人或管理员。
    #[tokio::test]
    async fn t238_person_mobile_requires_self_or_admin() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        for (id, name, mobile) in [
            ("t238-mobile-a", "t238 A", "t238-canary-a"),
            ("t238-mobile-b", "t238 B", "t238-canary-b"),
        ] {
            let _ = client
                .execute("DELETE FROM x_org_person WHERE id = $1", &[&id])
                .await;
            let unique = format!("{id}-u");
            client
                .execute(
                    "INSERT INTO x_org_person (id, name, mobile) VALUES ($1, $2, $3)",
                    &[&id, &name, &mobile],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ($1, $2, $3, 'x') \
                     ON CONFLICT (id) DO UPDATE SET unique_id = EXCLUDED.unique_id, name = EXCLUDED.name",
                    &[&id, &unique, &name],
                )
                .await
                .unwrap();
        }

        let request = |uri: &'static str, who: &'static str| {
            let app = express_router(pool.clone())
                .layer(axum::extract::Extension(shared::testing::test_session(who)));
            async move {
                app.oneshot(
                    Request::builder()
                        .method(axum::http::Method::GET)
                        .uri(uri)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap()
                .status()
            }
        };

        assert_eq!(
            request("/person/mobile/t238-mobile-a", "t238-mobile-a-u").await,
            StatusCode::OK,
            "本人可读自己的手机号"
        );
        assert_eq!(
            request("/person/mobile/t238-mobile-a", "t238-mobile-b-u").await,
            StatusCode::NOT_FOUND,
            "非本人非管理员不得读他人手机号，且不得以 403 确认其存在"
        );
        // t286：不存在与不可读必须同响应，否则 403/200 差异可枚举人员。
        assert_eq!(
            request("/person/mobile/t238-no-such-person", "t238-mobile-b-u").await,
            StatusCode::NOT_FOUND,
            "不存在的标识也必须 404，不得与不可读可区分"
        );

        for id in ["t238-mobile-a", "t238-mobile-b"] {
            let _ = client
                .execute("DELETE FROM x_org_person WHERE id = $1", &[&id])
                .await;
            let _ = client
                .execute("DELETE FROM auth_person WHERE id = $1", &[&id])
                .await;
        }
    }
}
