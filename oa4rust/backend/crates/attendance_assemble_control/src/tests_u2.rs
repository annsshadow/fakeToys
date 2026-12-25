// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2 新增端点的路由可达测试与单元测试。
//!
//! 路由测试使用 mock_pool（无法建连）：请求命中路由后 handler 返回 500，
//! 断言 500（而非 404）即可证明路由已注册且可达。
//! Router 构建本身会校验路径唯一性——若存在重复注册将直接 panic。

#[cfg(test)]
mod u2_tests {
    use crate::attendance_assemble_control_router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use shared::response::ActionResult;
    use shared::testing::mock_pool;
    use tower::ServiceExt;

    async fn status_of(method: &str, uri: &str) -> StatusCode {
        let app = attendance_assemble_control_router(mock_pool());
        // 不发送 content-type：空 body + json 头会使 Option<Json> 提取返回 400，
        // 掩盖路由可达性断言（无头时 Option<Json> 解析为 None）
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

    // ── v2 config ──────────────────────────────────────────────

    #[tokio::test]
    async fn u2_v2_config_get_reachable() {
        assert_eq!(
            status_of("GET", "/attendance/assemble/control/v2/config").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[tokio::test]
    async fn u2_v2_config_post_chained_on_same_path() {
        assert_eq!(
            status_of("POST", "/attendance/assemble/control/v2/config").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2_v2_config_person_routes_reachable() {
        assert_eq!(
            status_of("GET", "/attendance/assemble/control/v2/config/person").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        // POST 已加 require_session：带合法 JSON body 的请求在 DB 访问前 401。
        let app = attendance_assemble_control_router(mock_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/attendance/assemble/control/v2/config/person")
                    .method(axum::http::Method::POST)
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    // ── v2 group ───────────────────────────────────────────────

    #[tokio::test]
    async fn u2_v2_group_create_and_list_reachable() {
        assert_eq!(
            status_of("POST", "/attendance/assemble/control/v2/group").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        // 路径含字面量段 size：/list/{page}/size/{size}
        assert_eq!(
            status_of(
                "POST",
                "/attendance/assemble/control/v2/group/list/1/size/20"
            )
            .await,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[tokio::test]
    async fn u2_v2_group_static_paths_win_over_param_id() {
        // {id} 与静态段 person 共存：person 路径不得落入 {id} 通配
        assert_eq!(
            status_of(
                "GET",
                "/attendance/assemble/control/v2/group/person/u001/date/2026-08-01"
            )
            .await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of(
                "GET",
                "/attendance/assemble/control/v2/group/some-id/delete"
            )
            .await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of(
                "GET",
                "/attendance/assemble/control/v2/group/some-id/refresh/participate"
            )
            .await,
            // 第二十一批：这把是 GET 动词别名上的写操作（刷考勤组参与人），收归属档并挡在
            // 读库之前，所以 mock_pool（无会话）的读数从 500 前移成 401。
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn u2_v2_group_get_by_id_reachable() {
        assert_eq!(
            status_of("GET", "/attendance/assemble/control/v2/group/some-id").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    // ── v2 shift ───────────────────────────────────────────────

    #[tokio::test]
    async fn u2_v2_shift_write_and_list_reachable() {
        for uri in [
            "/attendance/assemble/control/v2/shift/create",
            "/attendance/assemble/control/v2/shift/update",
            "/attendance/assemble/control/v2/shift/list/1/size/20",
        ] {
            // O2：死池下 503（取连失败）与 500（缺会话扩展）均证明路由可达
            assert!(
                matches!(
                    status_of("POST", uri).await,
                    StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
                ),
                "POST {uri} not routed"
            );
        }
    }

    #[tokio::test]
    async fn u2_v2_shift_read_and_delete_reachable() {
        assert_eq!(
            status_of("GET", "/attendance/assemble/control/v2/shift/abc").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        // 静态段 delete 优先于 {id} 参数段
        assert_eq!(
            status_of("GET", "/attendance/assemble/control/v2/shift/delete/abc").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    // ── v2 leave ───────────────────────────────────────────────

    #[tokio::test]
    async fn u2_v2_leave_routes_reachable() {
        assert_eq!(
            status_of("POST", "/attendance/assemble/control/v2/leave").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of("GET", "/attendance/assemble/control/v2/leave/delete/l-1").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of(
                "POST",
                "/attendance/assemble/control/v2/leave/list/1/size/20"
            )
            .await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2_v2_leave_import_and_result_reachable() {
        assert_eq!(
            status_of("POST", "/attendance/assemble/control/v2/leave/import").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of(
                "GET",
                "/attendance/assemble/control/v2/leave/import/result/flag/flag-x"
            )
            .await,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    // ── v2 record / detail / my ────────────────────────────────

    #[tokio::test]
    async fn u2_v2_record_routes_reachable() {
        // 读端点已要求会话：死池 503 / 缺会话 401 / 取连失败 500 均证明路由可达
        assert!(matches!(
            status_of("GET", "/attendance/assemble/control/v2/record/r-1").await,
            StatusCode::SERVICE_UNAVAILABLE
                | StatusCode::UNAUTHORIZED
                | StatusCode::INTERNAL_SERVER_ERROR
        ));
        // t109 起该读端点补了会话门：无会话先 401（仍在死池之前拦下），
        // 因此 401 与 503 都只证明路由已注册，两个都算通行。
        assert!(matches!(
            status_of(
                "POST",
                "/attendance/assemble/control/v2/record/list/1/size/20"
            )
            .await,
            StatusCode::SERVICE_UNAVAILABLE | StatusCode::UNAUTHORIZED
        ));
    }

    #[tokio::test]
    async fn u2_v2_detail_list_and_my_statistic_reachable() {
        // 读端点已收会话：补齐会话扩展让请求越过门禁抵达 mock_pool 的死池，
        // 503 证明「路由注册 + 会话放行 + 取连失败」链路完整（无会话只会被
        // 强制 Extension 提取器挡成 500，无法证明后续链路）。
        let app = attendance_assemble_control_router(mock_pool()).layer(axum::extract::Extension(
            shared::testing::test_session("u2-detail-list"),
        ));
        let status = app
            .oneshot(
                Request::builder()
                    .uri("/attendance/assemble/control/v2/detail/list/1/size/50")
                    .method("POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
            .status();
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            status_of("POST", "/attendance/assemble/control/v2/my/statistic").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    // ── legacy POST 创建 ───────────────────────────────────────

    #[tokio::test]
    async fn u2_legacy_post_creates_reachable() {
        for uri in [
            "/attendance/assemble/control/attendanceadmin",
            "/attendance/assemble/control/attendanceselfholiday",
            "/attendance/assemble/control/workplace",
            "/attendance/assemble/control/selfholidaysimple",
        ] {
            assert_eq!(
                status_of("POST", uri).await,
                StatusCode::INTERNAL_SERVER_ERROR
            );
        }
    }

    // ── legacy DELETE（链式注册到既有 GET 路径） ────────────────

    #[tokio::test]
    async fn u2_legacy_deletes_chained_on_existing_paths() {
        for uri in [
            "/attendance/assemble/control/attendanceadmin/a-1",
            "/attendance/assemble/control/attendancedetail/d-1",
            "/attendance/assemble/control/workplace/w-1",
            "/attendance/assemble/control/selfholidaysimple/docId/doc-1",
        ] {
            assert_eq!(
                status_of("DELETE", uri).await,
                StatusCode::INTERNAL_SERVER_ERROR
            );
        }
    }

    #[tokio::test]
    async fn u2_toggle_path_accepts_both_verbs_without_panic() {
        // 原代码对同一路径注册两次会导致 axum 构建 panic；合并后两个动词都应可达
        assert_ne!(
            status_of("POST", "/attendance/assemble/control/rule/r-1/toggle").await,
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            status_of("PUT", "/attendance/assemble/control/rule/r-1/toggle").await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn u2_router_sanity_known_legacy_route_still_works() {
        assert_eq!(
            status_of("GET", "/attendance/assemble/control/workplace/list/all").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[tokio::test]
    async fn u2_verb_chains_align_with_legacy_methods() {
        // 既有契约用 PUT 承载 filter 查询：链式注册后 PUT 可达（不再 405/404）。
        // F2 起该 handler 要求会话：无令牌先 401，仍证明路由命中。
        for (method, uri, expect) in [
            (
                "PUT",
                "/attendance/assemble/control/attendancedetail/filter/list",
                StatusCode::UNAUTHORIZED,
            ),
            (
                // t109 起 statisticshow 各族补会话门：无会话先 401，仍证明 PUT 链送达 handler
                "PUT",
                "/attendance/assemble/control/statisticshow/filter/unitDay/list/x/next/5",
                StatusCode::UNAUTHORIZED,
            ),
            (
                "GET",
                "/attendance/assemble/control/statistic/do",
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            (
                // 第二十一批：全员生效的开关，GET 档本批收 admin 门 → 无会话先 401
                "GET",
                "/attendance/assemble/control/attendancesetting/enable/type",
                StatusCode::UNAUTHORIZED,
            ),
            (
                "DELETE",
                "/attendance/assemble/control/attendancedetail/mobile/m-1",
                StatusCode::SERVICE_UNAVAILABLE,
            ),
        ] {
            let got = status_of(method, uri).await;
            assert!(
                got == expect
                    || (matches!(
                        expect,
                        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
                    ) && matches!(
                        got,
                        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
                    )),
                "{method} {uri} not routed: got {got}"
            );
        }
    }

    #[tokio::test]
    async fn u2_unregistered_route_is_404_so_401_proves_route_hit() {
        // 反证：同一个 status_of 对未注册路径必须 404。
        // 否则上面把 503 改成 401 的那条就可能是「无论路由在不在都通过」，无法证明路由存在。
        assert_eq!(
            status_of("PUT", "/attendance/assemble/control/__not_a_route__").await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn u2_session_present_keeps_db_unavailable_503() {
        // 反证：401 只是「无会话」的优先级，不是把依赖故障吞掉。
        // 注入会话后 handler 继续走 DB 路径，mock_pool 仍无法建连 → 必须还是 503。
        let app = attendance_assemble_control_router(mock_pool())
            .layer(axum::Extension(shared::testing::test_session("u1")));
        let got = app
            .oneshot(
                Request::builder()
                    .uri("/attendance/assemble/control/attendancedetail/filter/list")
                    .method("PUT")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
            .status();
        assert_eq!(got, StatusCode::SERVICE_UNAVAILABLE);
    }

    // ── 纯单元测试 ─────────────────────────────────────────────

    #[test]
    fn u2_month_prefix_from_unix_known_timestamps() {
        assert_eq!(crate::month_prefix_from_unix(0), "1970-01");
        // 2026-08-22 00:00:00 UTC
        assert_eq!(crate::month_prefix_from_unix(1_787_356_800), "2026-08");
        // 2024-02-29 leap day, 00:00:00 UTC
        assert_eq!(crate::month_prefix_from_unix(1_709_164_800), "2024-02");
    }

    #[test]
    fn u2_json_page_validates_bounds() {
        assert_eq!(crate::json_page(1, 20).unwrap(), (20, 0));
        assert_eq!(crate::json_page(3, 50).unwrap(), (50, 100));
        assert!(crate::json_page(0, 10).is_err());
        assert!(crate::json_page(1, 0).is_err());
        assert!(crate::json_page(1, 501).is_err());
    }

    #[test]
    fn u2_json_helpers_extract_fields() {
        let body = serde_json::json!({
            "name": "group-a",
            "unitList": ["u1", "u2"],
            "empty": null
        });
        assert_eq!(crate::json_str(&body, "name"), "group-a");
        assert_eq!(crate::json_str(&body, "missing"), "");
        assert_eq!(crate::json_join(&body, "unitList"), "u1,u2");
        assert_eq!(crate::json_join(&body, "missing"), "");
        assert_eq!(crate::json_opt_str(&body, "empty"), None);
    }

    #[test]
    fn u2_action_result_error_carries_message() {
        let r = ActionResult::<serde_json::Value>::error("attendance group not found");
        assert_eq!(r.r#type.as_deref(), Some("error"));
        assert_eq!(r.message.as_deref(), Some("attendance group not found"));
        assert!(r.data.is_none());
    }

    // ── t14：statistic_do 把明细投影到 x_attendance_statisticshow ──────────

    #[tokio::test]
    async fn t14_statistic_do_projects_details_into_statisticshow() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        use axum::extract::{Extension, Json, Path};

        const ADMIN: &str = "t14-stat-admin";
        const PERSON: &str = "t14-stat-person";
        let pool = shared::testing::test_pool();
        let c = pool.get().await.expect("db");
        let admin = ADMIN.to_string();
        let person = PERSON.to_string();

        // 先清后插：本用例可重复执行
        c.execute(
            "DELETE FROM x_attendance_statisticshow WHERE person_id = $1",
            &[&person],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_attendance_detail WHERE person_id = $1",
            &[&person],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&admin],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM auth_person WHERE id = $1", &[&admin])
            .await
            .unwrap();
        c.execute("DELETE FROM auth_role WHERE id = 't14-role-admin'", &[])
            .await
            .unwrap();

        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('t14-role-admin', 'admin', false)",
            &[],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, ADMIN, ADMIN, "t14 statistic admin").await;
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, 't14-role-admin', 't14-unit')",
            &[&admin],
        ).await.unwrap();
        c.execute(
            "INSERT INTO x_attendance_detail (id, person_id, date, status, unit_id, creator_person, creator, create_time, update_time) \
             VALUES ('t14-detail-1', $1, '2026-08-03', 'normal', NULL, $1, $1, NOW()::text, NOW()::text), \
                    ('t14-detail-2', $1, '2026-08-04', 'late', 't14-unit-x', $1, $1, NOW()::text, NOW()::text)",
            &[&person],
        ).await.unwrap();

        let res = crate::statistic_do(
            Extension(pool.clone()),
            Extension(shared::testing::test_session(ADMIN)),
            Some(Json(
                serde_json::json!({"personId": PERSON, "year": "2026", "month": "8"}),
            )),
        )
        .await
        .expect("statistic_do 必须成功");
        let data = res.0.data.as_ref().expect("data");
        assert_eq!(
            data["projected"].as_i64(),
            Some(2),
            "两条明细应投影成两行: {data}"
        );

        // 直读投影表：行数与字段值都来自明细
        let rows = c
            .query(
                "SELECT id, person_id, year, month, work_date, status, unit_id \
             FROM x_attendance_statisticshow WHERE person_id = $1 ORDER BY id",
                &[&person],
            )
            .await
            .unwrap();
        assert_eq!(rows.len(), 2, "投影行数必须等于明细行数");
        assert_eq!(
            rows[0].get::<_, Option<String>>("id").as_deref(),
            Some("sh-t14-detail-1")
        );
        assert_eq!(
            rows[0].get::<_, Option<String>>("year").as_deref(),
            Some("2026")
        );
        assert_eq!(
            rows[0].get::<_, Option<String>>("month").as_deref(),
            Some("8")
        );
        assert_eq!(
            rows[0].get::<_, Option<String>>("work_date").as_deref(),
            Some("2026-08-03")
        );
        assert_eq!(
            rows[0].get::<_, Option<String>>("status").as_deref(),
            Some("normal")
        );
        assert_eq!(rows[0].get::<_, Option<String>>("unit_id"), None);
        assert_eq!(
            rows[1].get::<_, Option<String>>("unit_id").as_deref(),
            Some("t14-unit-x")
        );

        // 读端 1：/statisticshow/person/{name}/{year}/{month}
        let read = crate::statisticshow_person_name_year_month(
            Extension(pool.clone()),
            // t109：读端补了会话门，此处用 admin 会话（scope=None＝全公司口径），
            // 否则跨人夹具在本人收窄下不可见。
            Some(Extension(shared::testing::test_session(ADMIN))),
            Path((person.clone(), "2026".to_string(), "8".to_string())),
        )
        .await
        .expect("读端必须成功");
        let read_data = read.0.data.as_ref().expect("read data");
        assert_eq!(read_data["personId"].as_str(), Some(PERSON));
        assert_eq!(read_data["year"].as_str(), Some("2026"));
        assert_eq!(read_data["month"].as_str(), Some("8"));
        assert!(
            read_data["status"].is_string(),
            "status 必须来自明细: {read_data}"
        );

        // 读端 2：/statisticshow/persons/unit/{name}/{year}/{month}（unit_id 非空行）
        let unit_read = crate::statisticshow_persons_unit_name_year_month(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(ADMIN))),
            Path((
                "t14-unit-x".to_string(),
                "2026".to_string(),
                "8".to_string(),
            )),
        )
        .await
        .expect("unit 读端必须成功");
        let unit_rows = unit_read
            .0
            .data
            .as_ref()
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        assert!(
            unit_rows
                .iter()
                .any(|r| r["personId"].as_str() == Some(PERSON)
                    && r["unitId"].as_str() == Some("t14-unit-x")),
            "unit 读端必须看到 unit_id 行: {unit_rows:?}"
        );

        // 幂等：再跑一次不重复投影
        let res2 = crate::statistic_do(
            Extension(pool.clone()),
            Extension(shared::testing::test_session(ADMIN)),
            Some(Json(
                serde_json::json!({"personId": PERSON, "year": "2026", "month": "8"}),
            )),
        )
        .await
        .expect("第二次 statistic_do 必须成功");
        assert_eq!(
            res2.0.data.as_ref().unwrap()["projected"].as_i64(),
            Some(0),
            "重跑不得重复投影"
        );

        // 清理
        c.execute(
            "DELETE FROM x_attendance_statisticshow WHERE person_id = $1",
            &[&person],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_attendance_detail WHERE person_id = $1",
            &[&person],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&admin],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM auth_person WHERE id = $1", &[&admin])
            .await
            .unwrap();
        c.execute("DELETE FROM auth_role WHERE id = 't14-role-admin'", &[])
            .await
            .unwrap();
    }

    // ── t31：unit 月表由日触发器按整月明细聚合（幂等） ──────────────

    #[tokio::test]
    async fn t31_unit_month_statistic_aggregates_details_idempotently() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        use axum::extract::{Extension, Path};

        const ADMIN: &str = "t31-stat-admin";
        const UNIT: &str = "t31-att-group";
        let pool = shared::testing::test_pool();
        let c = pool.get().await.expect("db");
        let admin = ADMIN.to_string();

        // 先清后插：本用例可重复执行
        c.execute(
            "DELETE FROM x_attendance_dingding_detail WHERE group_id = $1",
            &[&UNIT],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_attendance_statistic_dd_unit_day WHERE o2_unit = $1",
            &[&UNIT],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_attendance_statistic_dd_unit_month WHERE o2_unit = $1",
            &[&UNIT],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&admin],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM auth_person WHERE id = $1", &[&admin])
            .await
            .unwrap();
        c.execute("DELETE FROM auth_role WHERE id = 't31-role-admin'", &[])
            .await
            .unwrap();

        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('t31-role-admin', 'admin', false)",
            &[],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, ADMIN, ADMIN, "t31 statistic admin").await;
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, 't31-role-admin', 't31-unit')",
            &[&admin],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_attendance_dingding_detail (id, user_id, time, checkin_type, location_result, source_type, group_id, create_time, update_time) \
             VALUES ('t31-dd-1', 't31-user-1', '2026-08-03 09:00:00', '上班', 'Normal', 'dingtalk', $1, NOW()::text, NOW()::text), \
                    ('t31-dd-2', 't31-user-1', '2026-08-03 18:00:00', '下班', 'Normal', 'dingtalk', $1, NOW()::text, NOW()::text), \
                    ('t31-dd-3', 't31-user-2', '2026-08-04 09:10:00', '上班', 'SeriousLate', 'dingtalk', $1, NOW()::text, NOW()::text)",
            &[&UNIT],
        )
        .await
        .unwrap();

        // 日触发器同时负责月表：跑 08-03 一天，月行按整月 3 条明细聚合
        let res = crate::dingding_statistic_unit_day_trigger(
            Extension(pool.clone()),
            Extension(shared::testing::test_session(ADMIN)),
            Path(("2026".to_string(), "08".to_string(), "03".to_string())),
        )
        .await
        .expect("日触发器必须成功");
        let data = res.0.data.as_ref().expect("data");
        assert_eq!(
            data["monthRowsRecalculated"].as_i64(),
            Some(1),
            "月表应写入 1 行: {data}"
        );

        // 直读月表：业务列来自明细聚合，非常量
        let rows = c
            .query(
                "SELECT statistic_year, statistic_month, work_day_count, on_duty_times, \
                 off_duty_times, result_normal, late_times FROM x_attendance_statistic_dd_unit_month \
                 WHERE o2_unit = $1 ORDER BY id",
                &[&UNIT],
            )
            .await
            .unwrap();
        assert_eq!(rows.len(), 1, "同一 group 只能有一行月统计");
        assert_eq!(
            rows[0]
                .get::<_, Option<String>>("statistic_year")
                .as_deref(),
            Some("2026")
        );
        assert_eq!(
            rows[0]
                .get::<_, Option<String>>("statistic_month")
                .as_deref(),
            Some("8")
        );
        assert_eq!(
            rows[0].get::<_, Option<i64>>("work_day_count"),
            Some(2),
            "两个不同日期"
        );
        assert_eq!(rows[0].get::<_, Option<i64>>("on_duty_times"), Some(2));
        assert_eq!(rows[0].get::<_, Option<i64>>("off_duty_times"), Some(1));
        assert_eq!(rows[0].get::<_, Option<i64>>("result_normal"), Some(2));
        assert_eq!(rows[0].get::<_, Option<i64>>("late_times"), Some(1));

        // 月读端：前端用未补零月份（String(getMonth()+1)），必须能读到
        let read = crate::dingdingstatistic_unit(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(ADMIN))),
            Path((UNIT.to_string(), "2026".to_string(), "8".to_string())),
        )
        .await
        .expect("月读端必须成功");
        let read_rows = read
            .0
            .data
            .as_ref()
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        assert_eq!(read_rows.len(), 1, "月读端必须读到月表行: {read_rows:?}");
        assert_eq!(read_rows[0]["o2Unit"].as_str(), Some(UNIT));
        assert_eq!(read_rows[0]["statisticMonth"].as_str(), Some("8"));
        assert_eq!(read_rows[0]["workDayCount"].as_i64(), Some(2));
        assert_eq!(read_rows[0]["onDutyTimes"].as_i64(), Some(2));
        assert_eq!(read_rows[0]["lateTimes"].as_i64(), Some(1));

        // 幂等：同一天重跑 + 另一天再跑，月行不重复也不累加
        for day in ["03", "04"] {
            let _ = crate::dingding_statistic_unit_day_trigger(
                Extension(pool.clone()),
                Extension(shared::testing::test_session(ADMIN)),
                Path(("2026".to_string(), "08".to_string(), day.to_string())),
            )
            .await
            .expect("重复触发必须成功");
        }
        let rows2 = c
            .query(
                "SELECT COUNT(*) AS n, MAX(on_duty_times) AS on_duty FROM x_attendance_statistic_dd_unit_month WHERE o2_unit = $1",
                &[&UNIT],
            )
            .await
            .unwrap();
        assert_eq!(
            rows2[0].get::<_, Option<i64>>("n"),
            Some(1),
            "重跑不得新增月行"
        );
        assert_eq!(
            rows2[0].get::<_, Option<i64>>("on_duty"),
            Some(2),
            "重跑不得累加"
        );

        // 清理
        c.execute(
            "DELETE FROM x_attendance_dingding_detail WHERE group_id = $1",
            &[&UNIT],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_attendance_statistic_dd_unit_day WHERE o2_unit = $1",
            &[&UNIT],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_attendance_statistic_dd_unit_month WHERE o2_unit = $1",
            &[&UNIT],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&admin],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM auth_person WHERE id = $1", &[&admin])
            .await
            .unwrap();
        c.execute("DELETE FROM auth_role WHERE id = 't31-role-admin'", &[])
            .await
            .unwrap();
    }

    // ── t105：请假读族归属门（list/all、filter next/prev、selfholidaysimple）──────

    /// 真库自证四类视角：本人只看本人、他人不可见/不可恢复、匿名 401、admin 不特赦。
    ///
    /// 夹具刻意交错（本人 05-01/03/05，他人 05-02/04）：若有人把 `person_id = $n`
    /// 谓词去掉，游标翻页会立刻把他人行夹在中间翻出来，这条用例会红 —— 这是本单
    /// 最灵敏的反证。admin 夹具真给了 admin 角色，因此「admin 只看到自己 0 行」
    /// 不可能靠角色缺失蒙对（同 crate 的 owner_scope 会放行 admin，本合同要求不放行）。
    #[tokio::test]
    async fn t105_selfholiday_reads_are_scoped_to_session_person_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        use axum::extract::{Extension, Path};

        const OWNER: &str = "t105-owner";
        const OTHER: &str = "t105-other";
        const ADMIN: &str = "t105-admin";
        let pool = shared::testing::test_pool();
        let c = pool.get().await.expect("db");
        let owner = OWNER.to_string();
        let other = OTHER.to_string();
        let admin = ADMIN.to_string();

        fn ids_of(
            res: &axum::Json<shared::response::ActionResult<serde_json::Value>>,
        ) -> Vec<String> {
            res.0
                .data
                .as_ref()
                .and_then(|d| d.as_array())
                .map(|rows| {
                    rows.iter()
                        .filter_map(|r| r["id"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        }

        // 先清后插：本用例可重复执行
        c.execute(
            "DELETE FROM x_attendance_selfholiday WHERE id LIKE 't105-%'",
            &[],
        )
        .await
        .unwrap();
        for pid in [&owner, &other, &admin] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[pid])
                .await
                .unwrap();
        }
        c.execute("DELETE FROM auth_role WHERE id = 't105-role-admin'", &[])
            .await
            .unwrap();

        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('t105-role-admin', 'admin', false)",
            &[],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, ADMIN, ADMIN, "t105 admin").await;
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, 't105-role-admin', 't105-unit')",
            &[&admin],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_attendance_selfholiday (id, person_id, holiday_date, reason, doc_id, creator, create_time, update_time) \
             VALUES ('t105-owner-1', $1, '2026-05-01', 't105 reason 1', 't105-doc-owner-1', $1, NOW()::text, NOW()::text), \
                    ('t105-owner-2', $1, '2026-05-03', 't105 reason 2', 't105-doc-owner-2', $1, NOW()::text, NOW()::text), \
                    ('t105-owner-3', $1, '2026-05-05', 't105 reason 3', 't105-doc-owner-3', $1, NOW()::text, NOW()::text), \
                    ('t105-other-1', $2, '2026-05-02', 't105 other 1', 't105-doc-other-1', $2, NOW()::text, NOW()::text), \
                    ('t105-other-2', $2, '2026-05-04', 't105 other 2', 't105-doc-other-2', $2, NOW()::text, NOW()::text)",
            &[&owner, &other],
        )
        .await
        .unwrap();

        // ① 本人 list/all：只有本人 3 行，count 是本人总数（不是页长、更不是全库）
        let res = crate::attendanceselfholiday_list_all(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(OWNER))),
        )
        .await
        .expect("本人 list/all 必须成功");
        assert_eq!(
            ids_of(&res),
            vec![
                "t105-owner-3".to_string(),
                "t105-owner-2".to_string(),
                "t105-owner-1".to_string()
            ],
            "list/all 必须只回本人行（holiday_date DESC）: {:?}",
            ids_of(&res)
        );
        assert_eq!(res.0.count, Some(3), "count 必须是本人可见总行数");
        assert_eq!(res.0.r#type.as_deref(), Some("success"));

        // ② 匿名 list/all：无会话必须 401，不许回落成全库读
        let anon = match crate::attendanceselfholiday_list_all(Extension(pool.clone()), None).await
        {
            Ok(_) => panic!("无会话必须拒绝"),
            Err(e) => e,
        };
        assert!(
            matches!(anon, shared::error::AppError::Unauthorized),
            "无会话应为 401: {anon:?}"
        );

        // ③ next 游标：本人 05-01 之后是 05-03，绝不能把他人 05-02 翻出来
        let next = crate::attendanceselfholiday_filter_list_id_next_count(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(OWNER))),
            Path(("t105-owner-1".to_string(), 1i64)),
        )
        .await
        .expect("本人 next 必须成功");
        assert_eq!(
            ids_of(&next),
            vec!["t105-owner-2".to_string()],
            "next 必须跳过他人的 05-02: {:?}",
            ids_of(&next)
        );
        assert_eq!(next.0.count, Some(3), "next 的 count 是本人总数而非页长");

        // ④ prev 游标：本人 05-03 之前是 05-01，同样不能夹带他人 05-02
        let prev = crate::attendanceselfholiday_filter_list_id_prev_count(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(OWNER))),
            Path(("t105-owner-2".to_string(), 1i64)),
        )
        .await
        .expect("本人 prev 必须成功");
        assert_eq!(
            ids_of(&prev),
            vec!["t105-owner-1".to_string()],
            "prev 必须跳过他人的 05-02: {:?}",
            ids_of(&prev)
        );
        assert_eq!(prev.0.count, Some(3), "prev 的 count 是本人总数而非页长");

        // ⑤ 匿名 next / prev：同样 401
        let anon_next = match crate::attendanceselfholiday_filter_list_id_next_count(
            Extension(pool.clone()),
            None,
            Path(("t105-owner-1".to_string(), 20i64)),
        )
        .await
        {
            Ok(_) => panic!("匿名 next 必须拒绝"),
            Err(e) => e,
        };
        let anon_prev = match crate::attendanceselfholiday_filter_list_id_prev_count(
            Extension(pool.clone()),
            None,
            Path(("t105-owner-2".to_string(), 20i64)),
        )
        .await
        {
            Ok(_) => panic!("匿名 prev 必须拒绝"),
            Err(e) => e,
        };
        for err in [anon_next, anon_prev] {
            assert!(
                matches!(err, shared::error::AppError::Unauthorized),
                "匿名游标读应为 401: {err:?}"
            );
        }

        // ⑥ selfholidaysimple：本人 docId 可读，他人 docId 回 not found（不泄漏存在性）
        let own_doc = crate::selfholidaysimple_docId_docId(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(OWNER))),
            Path("t105-doc-owner-1".to_string()),
        )
        .await
        .expect("本人 docId 读必须成功");
        assert_eq!(
            own_doc
                .0
                .data
                .as_ref()
                .and_then(|d| d.get("id"))
                .and_then(|v| v.as_str()),
            Some("t105-owner-1")
        );
        let other_doc = crate::selfholidaysimple_docId_docId(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(OWNER))),
            Path("t105-doc-other-1".to_string()),
        )
        .await
        .expect("他人 docId 读走错误信封而不是 500");
        assert_eq!(other_doc.0.r#type.as_deref(), Some("error"));
        assert_eq!(
            other_doc.0.message.as_deref(),
            Some("self holiday not found")
        );
        assert!(other_doc.0.data.is_none());
        let anon_doc = match crate::selfholidaysimple_docId_docId(
            Extension(pool.clone()),
            None,
            Path("t105-doc-owner-1".to_string()),
        )
        .await
        {
            Ok(_) => panic!("匿名 docId 读必须拒绝"),
            Err(e) => e,
        };
        assert!(
            matches!(anon_doc, shared::error::AppError::Unauthorized),
            "匿名 docId 读应为 401: {anon_doc:?}"
        );

        // ⑦ admin 不特赦：真带 admin 角色，仍只看自己的行（本用例 admin 无请假行）
        let adm = crate::attendanceselfholiday_list_all(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(ADMIN))),
        )
        .await
        .expect("admin list/all 必须成功");
        assert!(
            ids_of(&adm).is_empty(),
            "admin 不得读全库（不特赦）: {:?}",
            ids_of(&adm)
        );
        assert_eq!(adm.0.count, Some(0), "admin 的 count 也只能是自己行数");
        let adm_doc = crate::selfholidaysimple_docId_docId(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(ADMIN))),
            Path("t105-doc-owner-1".to_string()),
        )
        .await
        .expect("admin 读他人 docId 走错误信封");
        assert_eq!(adm_doc.0.r#type.as_deref(), Some("error"));
        assert_eq!(adm_doc.0.message.as_deref(), Some("self holiday not found"));

        // 清理
        c.execute(
            "DELETE FROM x_attendance_selfholiday WHERE id LIKE 't105-%'",
            &[],
        )
        .await
        .unwrap();
        for pid in [&owner, &other, &admin] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[pid])
                .await
                .unwrap();
        }
    }

    // ── t109：6 个 PII 读族的会话门与本人/admin 两级收窄 ────────────────────────
    //
    // 四视角自证：本人只看本人、他人对话不可见（且不能用游标/业务键反向摸出来）、
    // 匿名 401、admin 仍看全公司（与 t105 的「admin 不特赦」相反：本合同明确复用
    // detail_person_scope 的二级口径）。夹具刻意交错 person_id 与排序键，若有人把
    // `($n::text IS NULL OR person_id = $n)` 谓词删掉，下面的反向断言立刻变红。
    #[tokio::test]
    async fn t109_pii_read_families_are_session_gated_and_person_scoped_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        use axum::extract::{Extension, Json, Path};

        const OWNER: &str = "t109-owner";
        const OTHER: &str = "t109-other";
        const ADMIN: &str = "t109-admin";
        let pool = shared::testing::test_pool();
        let c = pool.get().await.expect("db");
        let owner = OWNER.to_string();
        let other = OTHER.to_string();
        let admin = ADMIN.to_string();
        let owner_sess = || Some(Extension(shared::testing::test_session(OWNER)));
        let other_sess = || Some(Extension(shared::testing::test_session(OTHER)));
        let admin_sess = || Some(Extension(shared::testing::test_session(ADMIN)));

        fn ids_of(
            res: &axum::Json<shared::response::ActionResult<serde_json::Value>>,
        ) -> Vec<String> {
            res.0
                .data
                .as_ref()
                .and_then(|d| d.as_array())
                .map(|rows| {
                    rows.iter()
                        .filter_map(|r| r["id"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        }

        async fn expect_unauthorized<F, T>(fut: F, label: &str) -> shared::error::AppError
        where
            F: std::future::Future<Output = Result<T, shared::error::AppError>>,
        {
            match fut.await {
                Ok(_) => panic!("{label}: 无会话必须拒绝"),
                Err(e) => e,
            }
        }

        // 先清后插，保证用例可重复执行
        for stmt in [
            "DELETE FROM x_attendance_detail WHERE id LIKE 't109-%'",
            "DELETE FROM x_attendance_appeal_info WHERE id LIKE 't109-%'",
            "DELETE FROM x_attendance_statisticshow WHERE id LIKE 't109-%'",
            "DELETE FROM x_attendance_record WHERE id LIKE 't109-%'",
            "DELETE FROM x_attendance_workday_config WHERE id LIKE 't109-%'",
            "DELETE FROM x_attendance_admin WHERE id LIKE 't109-%'",
        ] {
            c.execute(stmt, &[]).await.unwrap();
        }
        for pid in [&owner, &other, &admin] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[pid])
                .await
                .unwrap();
        }
        c.execute("DELETE FROM auth_role WHERE id = 't109-role-admin'", &[])
            .await
            .unwrap();
        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('t109-role-admin', 'admin', false)",
            &[],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, ADMIN, ADMIN, "t109 admin").await;
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, 't109-role-admin', 't109-unit')",
            &[&admin],
        )
        .await
        .unwrap();
        // 非 admin 的两个人也要有 auth_person 行（is_admin 查库，缺行即 false，不会被误判为 admin）
        shared::testing::upsert_fixture_person(&c, OWNER, OWNER, "t109 owner").await;
        shared::testing::upsert_fixture_person(&c, OTHER, OTHER, "t109 other").await;

        // 考勤明细：本人 2 行（1 行 unit_id NULL、1 行非 NULL）+ 他人 2 行，日期交错
        c.execute(
            "INSERT INTO x_attendance_detail (id, person_id, date, status, unit_id, file_id, creator, create_time, update_time) \
             VALUES ('t109-detail-owner-1', $1, '2026-06-01', 'nonesign', NULL, 't109-file-owner', $1, NOW()::text, NOW()::text), \
                    ('t109-detail-owner-2', $1, '2026-06-02', 'signed', 't109-unit-owner', 't109-file-owner', $1, NOW()::text, NOW()::text), \
                    ('t109-detail-other-1', $2, '2026-06-03', 'nonesign', NULL, 't109-file-other', $2, NOW()::text, NOW()::text), \
                    ('t109-detail-other-2', $2, '2026-06-04', 'signed', 't109-unit-other', 't109-file-other', $2, NOW()::text, NOW()::text)",
            &[&owner, &other],
        )
        .await
        .unwrap();
        // 申诉：本人 1 行 + 他人 1 行，creator 刻意都写 'manager'，
        // 这样 manager/list 端点的 creator = 'manager' 过滤不会自己把行滤掉，
        // 能否看到别人的行只取决于 person_id 归属谓词。
        c.execute(
            "INSERT INTO x_attendance_appeal_info (id, person_id, appeal_status, creator, create_time, update_time) \
             VALUES ('t109-appeal-owner', $1, 'pending', 'manager', '2026-06-02 00:00:00', '2026-06-02 00:00:00'), \
                    ('t109-appeal-other', $2, 'pending', 'manager', '2026-06-03 00:00:00', '2026-06-03 00:00:00')",
            &[&owner, &other],
        )
        .await
        .unwrap();
        // 统计：本人 2 行（1 行 unit_id NULL 供 topUnit 族）+ 他人 1 行，同 unit/年月
        c.execute(
            "INSERT INTO x_attendance_statisticshow (id, person_id, year, month, status, unit_id, work_date, creator, create_time) \
             VALUES ('t109-stat-owner', $1, '2026', '6', 'normal', 't109-unit-stat', '2026-06-01', $1, NOW()::text), \
                    ('t109-stat-top', $1, '2026', '6', 'normal', NULL, '2026-06-03', $1, NOW()::text), \
                    ('t109-stat-other', $2, '2026', '6', 'normal', 't109-unit-stat', '2026-06-02', $2, NOW()::text)",
            &[&owner, &other],
        )
        .await
        .unwrap();
        // 打卡记录：本人 1 行 + 他人 1 行（列用 user_id，admin 保留 body.userId 过滤，其他人强制本人）
        c.execute(
            "INSERT INTO x_attendance_record (id, user_id, check_in_time, check_out_time, status, create_time) \
             VALUES ('t109-rec-owner', $1, '2026-06-01 09:00', '2026-06-01 18:00', 'normal', '2026-06-01 09:00'), \
                    ('t109-rec-other', $2, '2026-06-02 09:00', '2026-06-02 18:00', 'normal', '2026-06-02 09:00')",
            &[&owner, &other],
        )
        .await
        .unwrap();
        // 工作日配置（无 person 归属列）：只验证会话门
        c.execute(
            "INSERT INTO x_attendance_workday_config (id, work_date, is_workday, creator, create_time) \
             VALUES ('t109-wd-1', '2026-06-06', false, $1, NOW()::text)",
            &[&owner],
        )
        .await
        .unwrap();
        // 管理配置（无 person 归属语义）：只验证会话门
        c.execute(
            "INSERT INTO x_attendance_admin (id, person_id, unit_id, creator, create_time) \
             VALUES ('t109-admin-row-1', $1, 't109-unit', $1, NOW()::text)",
            &[&owner],
        )
        .await
        .unwrap();

        // ① 匿名 401 遍历：点名族每个端点无会话都必须 401，不许回落全表
        let e = expect_unauthorized(
            crate::list_statistics(Extension(pool.clone()), None),
            "list_statistics",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "list_statistics 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::attendanceadmin_list_all(Extension(pool.clone()), None),
            "attendanceadmin_list_all",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "attendanceadmin 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::attendancedetail_filter_list_topUnit(Extension(pool.clone()), None),
            "detail_filter_list_topUnit",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "topUnit 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::attendancedetail_filter_list_unit(Extension(pool.clone()), None),
            "detail_filter_list_unit",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "unit 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::attendancedetail_filter_list_user(Extension(pool.clone()), None),
            "detail_filter_list_user",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "user 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::attendancedetail_list_persons_nonesign(Extension(pool.clone()), None),
            "detail_list_persons_nonesign",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "nonesign 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::attendancedetail_list_file_id(
                Extension(pool.clone()),
                None,
                Path("t109-file-owner".to_string()),
            ),
            "detail_list_file_id",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "file_id 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::attendanceappealInfo_filter_list_id_next_count(
                Extension(pool.clone()),
                None,
                Path((String::new(), 20i64)),
            ),
            "appeal next",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "appeal next 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::attendanceappealInfo_filter_list_id_prev_count(
                Extension(pool.clone()),
                None,
                Path(("t109-appeal-owner".to_string(), 20i64)),
            ),
            "appeal prev",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "appeal prev 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::attendanceappealInfo_manager_list_id_next_count(
                Extension(pool.clone()),
                None,
                Path((String::new(), 20i64)),
            ),
            "appeal manager next",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "appeal manager 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::attendanceworkdayconfig_filter(
                Extension(pool.clone()),
                None,
                Json(serde_json::json!({"startDate": "2026-06-01", "endDate": "2026-06-30"})),
            ),
            "workdayconfig_filter",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "workdayconfig filter 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::attendanceworkdayconfig_list_all(Extension(pool.clone()), None),
            "workdayconfig_list_all",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "workdayconfig list 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::v2_record_list_page_size(
                Extension(pool.clone()),
                None,
                Path((1i64, 20i64)),
                None,
            ),
            "v2_record_list",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "v2 record 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::v2_my_rest_date_check(
                Extension(pool.clone()),
                None,
                Some(Json(serde_json::json!({"date": "2026-06-06"}))),
            ),
            "v2_my_rest_date_check",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "v2 rest 匿名: {e:?}"
        );
        // statisticshow：10 个 keyset 端 + 抽样业务键端，全部匿名 401
        let e = expect_unauthorized(
            crate::statisticshow_filter_personMonth_list_id_next_count(
                Extension(pool.clone()),
                None,
                Path((String::new(), 20i64)),
            ),
            "stat personMonth next",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "personMonth next 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_filter_personMonth_list_id_prev_count(
                Extension(pool.clone()),
                None,
                Path(("t109-stat-owner".to_string(), 20i64)),
            ),
            "stat personMonth prev",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "personMonth prev 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_filter_topUnitDay_list_id_next_count(
                Extension(pool.clone()),
                None,
                Path((String::new(), 20i64)),
            ),
            "stat topUnitDay next",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "topUnitDay next 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_filter_unitDay_list_id_next_count(
                Extension(pool.clone()),
                None,
                Path((String::new(), 20i64)),
            ),
            "stat unitDay next",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "unitDay next 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_filter_unitMonth_list_id_next_count(
                Extension(pool.clone()),
                None,
                Path((String::new(), 20i64)),
            ),
            "stat unitMonth next",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "unitMonth next 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_filter_topUnitMonth_list_id_next_count(
                Extension(pool.clone()),
                None,
                Path((String::new(), 20i64)),
            ),
            "stat topUnitMonth next",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "topUnitMonth next 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_person_name_year_month(
                Extension(pool.clone()),
                None,
                Path((owner.clone(), "2026".to_string(), "6".to_string())),
            ),
            "stat person_name_year_month",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "person_name 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_persons_unit_name_year_month(
                Extension(pool.clone()),
                None,
                Path((
                    "t109-unit-stat".to_string(),
                    "2026".to_string(),
                    "6".to_string(),
                )),
            ),
            "stat persons_unit",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "persons_unit 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_unit_day_name_date(
                Extension(pool.clone()),
                None,
                Path(("t109-unit-stat".to_string(), "2026-06-02".to_string())),
            ),
            "stat unit_day_name_date",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "unit_day_name_date 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_unit_sum_name_year_month(
                Extension(pool.clone()),
                None,
                Path((
                    "t109-unit-stat".to_string(),
                    "2026".to_string(),
                    "6".to_string(),
                )),
            ),
            "stat unit_sum",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "unit_sum 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_unit_name_year_month(
                Extension(pool.clone()),
                None,
                Path((
                    "t109-unit-stat".to_string(),
                    "2026".to_string(),
                    "6".to_string(),
                )),
            ),
            "stat unit_name_year_month",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "unit_name 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_unit_subnested_name_year_month(
                Extension(pool.clone()),
                None,
                Path((
                    "t109-unit-stat".to_string(),
                    "2026".to_string(),
                    "6".to_string(),
                )),
            ),
            "stat unit_subnested",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "unit_subnested 匿名: {e:?}"
        );
        let e = expect_unauthorized(
            crate::statisticshow_unit_topUnit_name_year_month(
                Extension(pool.clone()),
                None,
                Path((
                    "t109-unit-stat".to_string(),
                    "2026".to_string(),
                    "6".to_string(),
                )),
            ),
            "stat unit_topUnit",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "unit_topUnit 匿名: {e:?}"
        );

        // ② 考勤明细四族：本人只看本人，admin 看全公司
        let user_read =
            crate::attendancedetail_filter_list_user(Extension(pool.clone()), owner_sess())
                .await
                .expect("本人 user 列表必须成功");
        assert_eq!(
            ids_of(&user_read),
            vec![
                "t109-detail-owner-2".to_string(),
                "t109-detail-owner-1".to_string()
            ],
            "filter/list/user 只回本人行（date DESC）: {:?}",
            ids_of(&user_read)
        );
        assert_eq!(user_read.0.count, Some(2), "count 是本批行数");
        assert_eq!(user_read.0.r#type.as_deref(), Some("success"));

        let user_admin =
            crate::attendancedetail_filter_list_user(Extension(pool.clone()), admin_sess())
                .await
                .expect("admin user 列表必须成功");
        assert!(
            ids_of(&user_admin).contains(&"t109-detail-other-1".to_string()),
            "admin 必须能看到他人行: {:?}",
            ids_of(&user_admin)
        );
        // 真库里还有别的考勤行，admin 的 count 只能断言「不少于本用例 4 行」，
        // 不能写死等值（等值只在本人收窄下成立）。
        assert!(
            user_admin.0.count.unwrap_or(0) >= 4,
            "admin count 至少应含本用例 4 行: {:?}",
            user_admin.0.count
        );

        let top_owner =
            crate::attendancedetail_filter_list_topUnit(Extension(pool.clone()), owner_sess())
                .await
                .expect("本人 topUnit 列表必须成功");
        assert_eq!(
            ids_of(&top_owner),
            vec!["t109-detail-owner-1".to_string()],
            "topUnit（unit_id IS NULL）只回本人那行: {:?}",
            ids_of(&top_owner)
        );
        let unit_owner =
            crate::attendancedetail_filter_list_unit(Extension(pool.clone()), owner_sess())
                .await
                .expect("本人 unit 列表必须成功");
        assert_eq!(
            ids_of(&unit_owner),
            vec!["t109-detail-owner-2".to_string()],
            "unit（unit_id IS NOT NULL）只回本人那行: {:?}",
            ids_of(&unit_owner)
        );
        let nonsign_owner =
            crate::attendancedetail_list_persons_nonesign(Extension(pool.clone()), owner_sess())
                .await
                .expect("本人 nonesign 列表必须成功");
        assert_eq!(
            ids_of(&nonsign_owner),
            vec!["t109-detail-owner-1".to_string()],
            "nonesign 只回本人那行: {:?}",
            ids_of(&nonsign_owner)
        );
        let nonsign_admin =
            crate::attendancedetail_list_persons_nonesign(Extension(pool.clone()), admin_sess())
                .await
                .expect("admin nonesign 列表必须成功");
        assert!(
            ids_of(&nonsign_admin).contains(&"t109-detail-other-1".to_string()),
            "admin nonesign 必须能看到他人: {:?}",
            ids_of(&nonsign_admin)
        );

        // ③ file_id 维度：本人用他人 file_id 查必须空（反向断言），admin 能查到
        let file_owner = crate::attendancedetail_list_file_id(
            Extension(pool.clone()),
            owner_sess(),
            Path("t109-file-owner".to_string()),
        )
        .await
        .expect("本人 file 列表必须成功");
        assert_eq!(
            ids_of(&file_owner).len(),
            2,
            "本人 file 应回 2 行: {:?}",
            ids_of(&file_owner)
        );
        let file_cross = crate::attendancedetail_list_file_id(
            Extension(pool.clone()),
            owner_sess(),
            Path("t109-file-other".to_string()),
        )
        .await
        .expect("跨人 file 查询必须成功但为空");
        assert!(
            ids_of(&file_cross).is_empty(),
            "本人不得用 file_id 摸到他人行: {:?}",
            ids_of(&file_cross)
        );
        let file_admin = crate::attendancedetail_list_file_id(
            Extension(pool.clone()),
            admin_sess(),
            Path("t109-file-other".to_string()),
        )
        .await
        .expect("admin file 列表必须成功");
        assert_eq!(
            ids_of(&file_admin).len(),
            2,
            "admin 应能查到他人 file 2 行: {:?}",
            ids_of(&file_admin)
        );

        // ④ 考勤按日统计（聚合面）：本人 2 个日期组，admin 4 个
        let stat_owner = crate::list_statistics(Extension(pool.clone()), owner_sess())
            .await
            .expect("本人 list/statistics 必须成功");
        let owner_rows = stat_owner
            .0
            .data
            .as_ref()
            .and_then(|d| d.as_array())
            .cloned()
            .unwrap_or_default();
        assert_eq!(owner_rows.len(), 2, "本人应只有 2 个日期组: {owner_rows:?}");
        assert_eq!(
            stat_owner.0.count,
            Some(2),
            "count 应是本人日期组数（独立 COUNT(*)）"
        );
        let stat_admin = crate::list_statistics(Extension(pool.clone()), admin_sess())
            .await
            .expect("admin list/statistics 必须成功");
        assert!(
            stat_admin.0.count.unwrap_or(0) >= 4,
            "admin 应是全公司聚合（至少含本用例 4 个日期组）: {:?}",
            stat_admin.0.count
        );

        // ⑤ 申诉三族：本人只回本人；用他人 id 当游标也翻不出他人行
        let appeal_next = crate::attendanceappealInfo_filter_list_id_next_count(
            Extension(pool.clone()),
            owner_sess(),
            Path((String::new(), 20i64)),
        )
        .await
        .expect("本人 appeal next 必须成功");
        assert_eq!(
            ids_of(&appeal_next),
            vec!["t109-appeal-owner".to_string()],
            "appeal next 只回本人行: {:?}",
            ids_of(&appeal_next)
        );
        let appeal_prev_cross = crate::attendanceappealInfo_filter_list_id_prev_count(
            Extension(pool.clone()),
            owner_sess(),
            Path(("t109-appeal-other".to_string(), 20i64)),
        )
        .await
        .expect("跨人游标 prev 必须成功但只回本人行");
        assert!(
            !ids_of(&appeal_prev_cross).contains(&"t109-appeal-other".to_string()),
            "游标不得把他人行翻出来: {:?}",
            ids_of(&appeal_prev_cross)
        );
        let appeal_manager = crate::attendanceappealInfo_manager_list_id_next_count(
            Extension(pool.clone()),
            owner_sess(),
            Path((String::new(), 20i64)),
        )
        .await
        .expect("本人 manager next 必须成功");
        assert_eq!(
            ids_of(&appeal_manager),
            vec!["t109-appeal-owner".to_string()],
            "manager next 只回本人行（creator='manager' 不再豁免归属）: {:?}",
            ids_of(&appeal_manager)
        );
        let appeal_manager_admin = crate::attendanceappealInfo_manager_list_id_next_count(
            Extension(pool.clone()),
            admin_sess(),
            Path((String::new(), 20i64)),
        )
        .await
        .expect("admin manager next 必须成功");
        assert!(
            ids_of(&appeal_manager_admin).contains(&"t109-appeal-other".to_string()),
            "admin 必须能看到他人申诉: {:?}",
            ids_of(&appeal_manager_admin)
        );

        // ⑥ 统计六族：personMonth keyset + 业务键族抽样（same unit/year/month 交错，最容易漏谓词）
        let pm_next = crate::statisticshow_filter_personMonth_list_id_next_count(
            Extension(pool.clone()),
            owner_sess(),
            Path((String::new(), 50i64)),
        )
        .await
        .expect("本人 personMonth next 必须成功");
        let pm_ids = ids_of(&pm_next);
        assert!(
            !pm_ids.contains(&"t109-stat-other".to_string()),
            "personMonth 不得含他人行: {pm_ids:?}"
        );
        assert!(
            pm_ids.contains(&"t109-stat-owner".to_string()),
            "personMonth 必须含本人行: {pm_ids:?}"
        );
        let pm_admin = crate::statisticshow_filter_personMonth_list_id_next_count(
            Extension(pool.clone()),
            admin_sess(),
            Path((String::new(), 50i64)),
        )
        .await
        .expect("admin personMonth next 必须成功");
        assert!(
            ids_of(&pm_admin).contains(&"t109-stat-other".to_string()),
            "admin 必须能看到他人统计行: {:?}",
            ids_of(&pm_admin)
        );

        // 业务键端点用他人 name/person 反查：本人会话下必须查不到（红→绿的关键断言）
        let cross_person = crate::statisticshow_person_name_year_month(
            Extension(pool.clone()),
            owner_sess(),
            Path((other.clone(), "2026".to_string(), "6".to_string())),
        )
        .await
        .expect("跨人 person 查询走错误信封");
        assert_eq!(
            cross_person.0.r#type.as_deref(),
            Some("error"),
            "跨人 person 读必须查不到"
        );
        assert_eq!(
            cross_person.0.message.as_deref(),
            Some("statisticshow not found")
        );
        let cross_person_admin = crate::statisticshow_person_name_year_month(
            Extension(pool.clone()),
            admin_sess(),
            Path((other.clone(), "2026".to_string(), "6".to_string())),
        )
        .await
        .expect("admin person 查询必须成功");
        assert_eq!(
            cross_person_admin.0.r#type.as_deref(),
            Some("success"),
            "admin 应能读到他人统计行"
        );

        for (ids, label) in [
            (
                ids_of(
                    &crate::statisticshow_persons_unit_subnested_name_year_month(
                        Extension(pool.clone()),
                        owner_sess(),
                        Path((
                            "t109-unit-stat".to_string(),
                            "2026".to_string(),
                            "6".to_string(),
                        )),
                    )
                    .await
                    .expect("unit_subnested 本人查询"),
                ),
                "persons_unit_subnested",
            ),
            (
                ids_of(
                    &crate::statisticshow_persons_unit_name_year_month(
                        Extension(pool.clone()),
                        owner_sess(),
                        Path((
                            "t109-unit-stat".to_string(),
                            "2026".to_string(),
                            "6".to_string(),
                        )),
                    )
                    .await
                    .expect("persons_unit 本人查询"),
                ),
                "persons_unit",
            ),
            (
                ids_of(
                    &crate::statisticshow_unit_subnested_name_year_month(
                        Extension(pool.clone()),
                        owner_sess(),
                        Path((
                            "t109-unit-stat".to_string(),
                            "2026".to_string(),
                            "6".to_string(),
                        )),
                    )
                    .await
                    .expect("unit_subnested 本人查询"),
                ),
                "unit_subnested",
            ),
            (
                ids_of(
                    &crate::statisticshow_unit_day_name_year_month(
                        Extension(pool.clone()),
                        owner_sess(),
                        Path((
                            "t109-unit-stat".to_string(),
                            "2026".to_string(),
                            "6".to_string(),
                        )),
                    )
                    .await
                    .expect("unit_day_name_year_month 本人查询"),
                ),
                "unit_day_name_year_month",
            ),
            (
                ids_of(
                    &crate::statisticshow_unit_topUnit_name_year_month(
                        Extension(pool.clone()),
                        owner_sess(),
                        Path((
                            "t109-unit-stat".to_string(),
                            "2026".to_string(),
                            "6".to_string(),
                        )),
                    )
                    .await
                    .expect("unit_topUnit 本人查询"),
                ),
                "unit_topUnit",
            ),
            (
                ids_of(
                    &crate::statisticshow_unit_name_year_month(
                        Extension(pool.clone()),
                        owner_sess(),
                        Path((
                            "t109-unit-stat".to_string(),
                            "2026".to_string(),
                            "6".to_string(),
                        )),
                    )
                    .await
                    .expect("unit_name 本人查询"),
                ),
                "unit_name_year_month",
            ),
        ] {
            assert!(
                !ids.contains(&"t109-stat-other".to_string()),
                "{label} 本人会话下不得含他人行: {ids:?}"
            );
            assert!(
                ids.contains(&"t109-stat-owner".to_string()),
                "{label} 应含本人行: {ids:?}"
            );
        }
        // 他人 work_date 反查：本人会话下必须空（admin 才看得到）
        let cross_day = crate::statisticshow_unit_day_name_date(
            Extension(pool.clone()),
            owner_sess(),
            Path(("t109-unit-stat".to_string(), "2026-06-02".to_string())),
        )
        .await
        .expect("跨人 unit_day 查询必须成功但为空");
        assert!(
            ids_of(&cross_day).is_empty(),
            "本人不得按他人 work_date 摸到行: {:?}",
            ids_of(&cross_day)
        );
        let cross_day_admin = crate::statisticshow_unit_day_name_date(
            Extension(pool.clone()),
            admin_sess(),
            Path(("t109-unit-stat".to_string(), "2026-06-02".to_string())),
        )
        .await
        .expect("admin unit_day 查询必须成功");
        assert_eq!(
            ids_of(&cross_day_admin),
            vec!["t109-stat-other".to_string()],
            "admin 应查到他人那行: {:?}",
            ids_of(&cross_day_admin)
        );
        let sum_owner = crate::statisticshow_unit_sum_name_year_month(
            Extension(pool.clone()),
            owner_sess(),
            Path((
                "t109-unit-stat".to_string(),
                "2026".to_string(),
                "6".to_string(),
            )),
        )
        .await
        .expect("unit_sum 本人查询必须成功");
        assert_eq!(
            sum_owner.0.r#type.as_deref(),
            Some("success"),
            "unit_sum 应回信封"
        );
        assert_eq!(
            sum_owner
                .0
                .data
                .as_ref()
                .and_then(|d| d.get("id"))
                .and_then(|v| v.as_str()),
            Some("t109-stat-owner"),
            "unit_sum 命中行必须是自己那行: {:?}",
            sum_owner.0.data
        );

        // ⑦ 打卡记录：其他人被强制收窄到本人（body.userId 不生效），admin 保留 userId 过滤
        let rec_owner = crate::v2_record_list_page_size(
            Extension(pool.clone()),
            owner_sess(),
            Path((1i64, 20i64)),
            Some(Json(serde_json::json!({"userId": other.clone()}))),
        )
        .await
        .expect("本人 record 列表必须成功");
        assert_eq!(
            ids_of(&rec_owner),
            vec!["t109-rec-owner".to_string()],
            "非 admin 的 body.userId 必须被忽略，只回本人: {:?}",
            ids_of(&rec_owner)
        );
        assert_eq!(rec_owner.0.count, Some(1), "count 也必须按本人收窄");
        let rec_admin = crate::v2_record_list_page_size(
            Extension(pool.clone()),
            admin_sess(),
            Path((1i64, 20i64)),
            Some(Json(serde_json::json!({"userId": other.clone()}))),
        )
        .await
        .expect("admin record 列表必须成功");
        assert_eq!(
            ids_of(&rec_admin),
            vec!["t109-rec-other".to_string()],
            "admin 的 body.userId 过滤应生效: {:?}",
            ids_of(&rec_admin)
        );

        // ⑧ 配置类三端：只验会话门（无 person 归属列）
        let wd_all = crate::attendanceworkdayconfig_list_all(Extension(pool.clone()), owner_sess())
            .await
            .expect("workdayconfig list/all 必须成功");
        assert!(
            ids_of(&wd_all).contains(&"t109-wd-1".to_string()),
            "工作日配置列表应回配置行: {:?}",
            ids_of(&wd_all)
        );
        let wd_filter = crate::attendanceworkdayconfig_filter(
            Extension(pool.clone()),
            owner_sess(),
            Json(serde_json::json!({"startDate": "2026-06-01", "endDate": "2026-06-30"})),
        )
        .await
        .expect("workdayconfig filter 必须成功");
        assert!(
            ids_of(&wd_filter).contains(&"t109-wd-1".to_string()),
            "工作日配置过滤应回配置行: {:?}",
            ids_of(&wd_filter)
        );
        let rest = crate::v2_my_rest_date_check(
            Extension(pool.clone()),
            other_sess(),
            Some(Json(serde_json::json!({"date": "2026-06-06"}))),
        )
        .await
        .expect("v2/my/rest/date/check 必须成功");
        assert_eq!(
            rest.0
                .data
                .as_ref()
                .and_then(|d| d.get("restDay"))
                .and_then(|v| v.as_bool()),
            Some(true),
            "配置 2026-06-06 为休息日: {:?}",
            rest.0.data
        );
        let adm_rows = crate::attendanceadmin_list_all(Extension(pool.clone()), owner_sess())
            .await
            .expect("attendanceadmin list/all 必须成功");
        assert!(
            ids_of(&adm_rows).contains(&"t109-admin-row-1".to_string()),
            "管理配置列表应回配置行: {:?}",
            ids_of(&adm_rows)
        );

        // 清理
        for stmt in [
            "DELETE FROM x_attendance_detail WHERE id LIKE 't109-%'",
            "DELETE FROM x_attendance_appeal_info WHERE id LIKE 't109-%'",
            "DELETE FROM x_attendance_statisticshow WHERE id LIKE 't109-%'",
            "DELETE FROM x_attendance_record WHERE id LIKE 't109-%'",
            "DELETE FROM x_attendance_workday_config WHERE id LIKE 't109-%'",
            "DELETE FROM x_attendance_admin WHERE id LIKE 't109-%'",
        ] {
            c.execute(stmt, &[]).await.unwrap();
        }
        for pid in [&owner, &other, &admin] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[pid])
                .await
                .unwrap();
        }
        c.execute("DELETE FROM auth_role WHERE id = 't109-role-admin'", &[])
            .await
            .unwrap();
    }

    // ── t168：考勤明细列表回填 personName ────────────────────────────────────
    //
    // 命中链：auth_person.unique_id → x_org_person.id → 空串（绝不回退 person_id）。
    // 若有人删掉两级查询、或把「解析不到」实现成直出 person_id，下面的反向断言
    // （personName != personId）立刻变红；若有人改坏既有四键，前三段断言先红。
    #[tokio::test]
    async fn t168_attendancedetail_list_resolves_person_name_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        use axum::extract::Extension;

        const OWNER: &str = "t168-owner";
        const OTHER: &str = "t168-other";
        let pool = shared::testing::test_pool();
        let c = pool.get().await.expect("db");
        let owner = OWNER.to_string();
        let other = OTHER.to_string();
        let admin_sess = || Some(Extension(shared::testing::test_session("admin")));
        let owner_sess = || Some(Extension(shared::testing::test_session(OWNER)));
        // 同包用例并发共享一个库：把查询收窄到本用例独有的月份，
        // 否则别处刚插入的行会让 COUNT 与本页行数对不上（假失败）。
        let month_q = || {
            axum::extract::Query(std::collections::HashMap::from([(
                "month".to_string(),
                "2099-01".to_string(),
            )]))
        };

        fn ids_of(
            res: &axum::Json<shared::response::ActionResult<serde_json::Value>>,
        ) -> Vec<String> {
            res.0
                .data
                .as_ref()
                .and_then(|d| d.as_array())
                .map(|rows| {
                    rows.iter()
                        .map(|r| r["id"].as_str().unwrap_or_default().to_string())
                        .collect()
                })
                .unwrap_or_default()
        }

        async fn expect_unauthorized<F, T>(fut: F, label: &str) -> shared::error::AppError
        where
            F: std::future::Future<Output = Result<T, shared::error::AppError>>,
        {
            match fut.await {
                Ok(_) => panic!("{label}: 无会话必须拒绝"),
                Err(e) => e,
            }
        }

        // 先清后插，保证用例可重复执行
        c.execute(
            "DELETE FROM x_attendance_detail WHERE id LIKE 't168-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_org_person WHERE id LIKE 't168-%'", &[])
            .await
            .unwrap();
        for pid in [&owner, &other] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[pid])
                .await
                .unwrap();
        }
        shared::testing::upsert_fixture_person(&c, OWNER, OWNER, "t168 张三").await;
        shared::testing::upsert_fixture_person(&c, OTHER, OTHER, "t168 李四").await;
        // 兜底表只按 id 建一行：验证「auth_person 未命中 → x_org_person.id」这一级
        c.execute(
            "INSERT INTO x_org_person (id, name, creator, create_time)              VALUES ('t168-org-1', 't168 组织甲', 't168', NOW())",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_attendance_detail (id, person_id, date, status, creator, create_time, update_time)              VALUES ('t168-detail-owner', $1, '2099-01-11', 'normal', $1, NOW()::text, NOW()::text),                     ('t168-detail-other', $2, '2099-01-12', 'normal', $2, NOW()::text, NOW()::text),                     ('t168-detail-org', 't168-org-1', '2099-01-13', 'normal', 't168', NOW()::text, NOW()::text),                     ('t168-detail-miss', 't168-ghost-1', '2099-01-14', 'normal', 't168', NOW()::text, NOW()::text),                     ('t168-detail-admin', 'admin', '2099-01-15', 'normal', 'admin', NOW()::text, NOW()::text)",
            &[&owner, &other],
        )
        .await
        .unwrap();

        // ① admin 视角：既有四键逐字不变，只在末尾多一个 personName
        let res =
            crate::attendancedetail_filter_list(Extension(pool.clone()), admin_sess(), month_q())
                .await
                .expect("admin 明细列表必须成功");
        let all = res
            .0
            .data
            .as_ref()
            .and_then(|d| d.as_array())
            .expect("data 必须是数组");
        let pick = |id: &str| {
            all.iter()
                .find(|r| r["id"].as_str() == Some(id))
                .unwrap_or_else(|| panic!("明细列表必须含 {id}: {all:?}"))
        };

        let hit = pick("t168-detail-owner");
        assert_eq!(
            hit["id"],
            serde_json::json!("t168-detail-owner"),
            "id 键必须原样: {hit:?}"
        );
        assert_eq!(
            hit["personId"],
            serde_json::json!(OWNER),
            "personId 键必须原样: {hit:?}"
        );
        assert_eq!(
            hit["date"],
            serde_json::json!("2099-01-11"),
            "date 键必须原样: {hit:?}"
        );
        assert_eq!(
            hit["status"],
            serde_json::json!("normal"),
            "status 键必须原样: {hit:?}"
        );
        assert_eq!(
            hit.as_object().map(|o| o.len()),
            Some(8),
            "每行应是既有五键 + t208 的 checkInTime/checkOutTime/workHours 三个新键: {hit:?}"
        );
        assert!(
            hit.get("creator").is_none() && hit.get("unitId").is_none(),
            "不得顺带透出 creator/unitId 等未投影列: {hit:?}"
        );
        assert_eq!(
            hit["personName"],
            serde_json::json!("t168 张三"),
            "personName 必须由 auth_person.unique_id 解析出真实姓名: {hit:?}"
        );

        // ② 兜底表命中：auth_person 查不到的人走 x_org_person.id
        assert_eq!(
            pick("t168-detail-org")["personName"],
            serde_json::json!("t168 组织甲"),
            "personName 必须回退到 x_org_person.id 兜底: {:?}",
            pick("t168-detail-org")
        );

        // ③ 两级都未命中：空串，且绝不回退成 person_id
        let miss = pick("t168-detail-miss");
        assert_eq!(
            miss["personName"],
            serde_json::json!(""),
            "解析不到姓名必须是空串: {miss:?}"
        );
        assert_ne!(
            miss["personName"], miss["personId"],
            "解析不到姓名时不得把 person_id 当姓名直出: {miss:?}"
        );

        // ④ 真实数据行：person_id='admin' 必须解析成 auth_person 里的 'admin'
        assert_eq!(
            pick("t168-detail-admin")["personName"],
            serde_json::json!("admin"),
            "admin 行 personName 必须等于 auth_person.name: {:?}",
            pick("t168-detail-admin")
        );
        assert_eq!(
            res.0.count,
            Some(all.len() as i64),
            "count 语义不变，仍等于返回行数"
        );

        // ⑤ 本人视角：收窄语义不变，且收窄后的行同样带姓名
        let own =
            crate::attendancedetail_filter_list(Extension(pool.clone()), owner_sess(), month_q())
                .await
                .expect("本人明细列表必须成功");
        assert_eq!(
            ids_of(&own),
            vec!["t168-detail-owner".to_string()],
            "非 admin 仍只看本人: {:?}",
            ids_of(&own)
        );
        assert_eq!(
            own.0
                .data
                .as_ref()
                .and_then(|d| d.get(0))
                .map(|r| r["personName"].clone()),
            Some(serde_json::json!("t168 张三")),
            "收窄后的行也必须带 personName: {:?}",
            own.0.data
        );

        // ⑥ 匿名 401（门禁在任何 db 调用之前，语义不变）
        let e = expect_unauthorized(
            crate::attendancedetail_filter_list(
                Extension(pool.clone()),
                None,
                axum::extract::Query(std::collections::HashMap::new()),
            ),
            "attendancedetail_filter_list",
        )
        .await;
        assert!(
            matches!(e, shared::error::AppError::Unauthorized),
            "明细列表匿名必须 401: {e:?}"
        );

        // 清理：本用例数据全为 t168- 前缀
        let mut residual: i64 = 0;
        for stmt in [
            "DELETE FROM x_attendance_detail WHERE id LIKE 't168-%'",
            "DELETE FROM x_org_person WHERE id LIKE 't168-%'",
        ] {
            c.execute(stmt, &[]).await.unwrap();
        }
        for pid in [&owner, &other] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[pid])
                .await
                .unwrap();
        }
        for (table, col) in [
            ("x_attendance_detail", "id"),
            ("x_org_person", "id"),
            ("auth_person", "id"),
        ] {
            let sql = format!("SELECT COUNT(*) AS n FROM {table} WHERE {col} LIKE 't168-%'");
            let row = c.query_one(&sql, &[]).await.unwrap();
            residual += row.get::<_, i64>("n");
        }
        assert_eq!(residual, 0, "t168 清理后残留行数必须为 0");
    }

    // ── t200：考勤组编辑端点 + 刷新参与人真实重算 ─────────────────────
    //
    // 真机缺陷：考勤组只有 create/get/delete/refresh 四个端点，建成后无法修改任何
    // 配置；桌面「v2群组刷新参与」按钮调 refresh，旧实现只 UPDATE update_time 却恒
    // 回 participateRefreshed=true，成员名单一字未变，H5 打卡因此永远「未加入考勤组」。
    // 本用例走真实 router + 真库：编辑端点必须真写库且只写显式给出的键；刷新必须真
    // 把参与单位名册里能映射到登录账号的人写进 participate_list，并在展开不出成员时
    // 诚实返回 refreshed=false + 中文 reason，且不得清空既有名单。
    #[tokio::test]
    async fn t200_group_update_endpoint_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }

        const ADMIN: &str = "t200-upd-admin";
        const PLAIN: &str = "t200-upd-plain";
        let pool = shared::testing::test_pool();
        let c = pool.get().await.expect("db");

        // 先清后插：本用例可重复执行
        c.execute(
            "DELETE FROM x_attendance_v2_group WHERE id LIKE 't200-upd-%'",
            &[],
        )
        .await
        .unwrap();
        for pid in [ADMIN, PLAIN] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[&pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[&pid])
                .await
                .unwrap();
        }
        c.execute(
            "DELETE FROM auth_role WHERE id = 't200-upd-role-admin'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('t200-upd-role-admin', 'admin', false)",
            &[],
        ).await.unwrap();
        shared::testing::upsert_fixture_person(&c, ADMIN, ADMIN, "t200 admin").await;
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, 't200-upd-role-admin', 't200-upd-unit')",
            &[&ADMIN.to_string()],
        ).await.unwrap();
        shared::testing::upsert_fixture_person(&c, PLAIN, PLAIN, "t200 plain").await;
        c.execute(
            "INSERT INTO x_attendance_v2_group (id, group_name, participate_list, status, creator_person, create_time, update_time) \
             VALUES ('t200-upd-group-1', 't200 原名', 't200-upd-keep', 1, $1, NOW()::text, NOW()::text)",
            &[&ADMIN.to_string()],
        ).await.unwrap();

        let admin_app = || {
            crate::attendance_assemble_control_router(pool.clone())
                .layer(axum::Extension(shared::testing::test_session(ADMIN)))
        };
        let plain_app = || {
            crate::attendance_assemble_control_router(pool.clone())
                .layer(axum::Extension(shared::testing::test_session(PLAIN)))
        };
        let anon_app = || crate::attendance_assemble_control_router(pool.clone());

        async fn put(
            app: axum::Router,
            body: serde_json::Value,
        ) -> (StatusCode, serde_json::Value) {
            let response = app
                .oneshot(
                    Request::builder()
                        .uri("/attendance/assemble/control/v2/group")
                        .method(axum::http::Method::PUT)
                        .header("content-type", "application/json")
                        .body(Body::from(body.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            let status = response.status();
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            (
                status,
                serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
            )
        }

        // a) 管理员改 participateList / groupName / status：响应与库都一致
        let (status, body) = put(
            admin_app(),
            serde_json::json!({
                "id": "t200-upd-group-1",
                "groupName": "  t200 新名  ",
                "participateList": ["t200-a", "t200-b"],
                "status": 2
            }),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::OK,
            "PUT v2/group 必须已注册可用: {body}"
        );
        assert_eq!(body["type"], "success", "成功信封: {body}");
        for key in [
            "id",
            "groupName",
            "checkType",
            "unitList",
            "shiftId",
            "status",
            "participateList",
            "startDate",
            "endDate",
        ] {
            assert!(
                body["data"].get(key).is_some(),
                "返回必须与 v2_group_get 同形（缺 {key}）: {body}"
            );
        }
        assert_eq!(
            body["data"]["groupName"], "t200 新名",
            "groupName 必须 trim 后写: {body}"
        );
        assert_eq!(body["data"]["participateList"], "t200-a,t200-b", "{body}");
        assert_eq!(body["data"]["status"], 2, "{body}");
        let row = c
            .query_one(
                "SELECT group_name, participate_list, status FROM x_attendance_v2_group WHERE id = 't200-upd-group-1'",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(
            row.get::<_, Option<String>>("group_name")
                .unwrap_or_default(),
            "t200 新名"
        );
        assert_eq!(
            row.get::<_, Option<String>>("participate_list")
                .unwrap_or_default(),
            "t200-a,t200-b"
        );
        assert_eq!(row.get::<_, Option<i32>>("status").unwrap_or_default(), 2);

        // b) 只传 groupName：participateList 等未给出的键保持原值
        let (status, body) = put(
            admin_app(),
            serde_json::json!({ "id": "t200-upd-group-1", "groupName": "t200 只改名" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["groupName"], "t200 只改名");
        assert_eq!(
            body["data"]["participateList"], "t200-a,t200-b",
            "未给出的键不得被清空: {body}"
        );
        let row = c
            .query_one(
                "SELECT group_name, participate_list FROM x_attendance_v2_group WHERE id = 't200-upd-group-1'",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(
            row.get::<_, Option<String>>("group_name")
                .unwrap_or_default(),
            "t200 只改名"
        );
        assert_eq!(
            row.get::<_, Option<String>>("participate_list")
                .unwrap_or_default(),
            "t200-a,t200-b"
        );

        // c) 非管理员 403、匿名 401
        let (status, _) = put(
            plain_app(),
            serde_json::json!({ "id": "t200-upd-group-1", "groupName": "t200 越权" }),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "非管理员必须 403");
        let (status, _) = put(
            anon_app(),
            serde_json::json!({ "id": "t200-upd-group-1", "groupName": "t200 匿名" }),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名必须 401");

        // d) 行不存在 404；groupName 显式空串 400 且不写库
        let (status, _) = put(
            admin_app(),
            serde_json::json!({ "id": "t200-upd-missing", "groupName": "t200" }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "行不存在必须 404");
        let (status, _) = put(
            admin_app(),
            serde_json::json!({ "id": "t200-upd-group-1", "groupName": "   " }),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::BAD_REQUEST,
            "groupName 显式空串必须 400"
        );
        let row = c
            .query_one(
                "SELECT group_name FROM x_attendance_v2_group WHERE id = 't200-upd-group-1'",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(
            row.get::<_, Option<String>>("group_name")
                .unwrap_or_default(),
            "t200 只改名",
            "400 不得写库"
        );

        // 清理
        c.execute(
            "DELETE FROM x_attendance_v2_group WHERE id LIKE 't200-upd-%'",
            &[],
        )
        .await
        .unwrap();
        for pid in [ADMIN, PLAIN] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[&pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[&pid])
                .await
                .unwrap();
        }
        c.execute(
            "DELETE FROM auth_role WHERE id = 't200-upd-role-admin'",
            &[],
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn t200_group_refresh_recomputes_participate_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        use axum::extract::{Extension, Path};

        const OWNER: &str = "t200-ref-owner";
        const KEEP: &str = "t200-ref-keep";
        const ACCOUNT: &str = "t200-ref-account";
        let pool = shared::testing::test_pool();
        let c = pool.get().await.expect("db");

        // 先清后插：本用例可重复执行
        c.execute(
            "DELETE FROM x_attendance_v2_group WHERE id LIKE 't200-ref-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_org_person WHERE id LIKE 't200-ref-%'", &[])
            .await
            .unwrap();
        for pid in [OWNER, KEEP, ACCOUNT] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[&pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[&pid])
                .await
                .unwrap();
        }
        shared::testing::upsert_fixture_person(&c, OWNER, OWNER, "t200 owner").await;
        shared::testing::upsert_fixture_person(&c, KEEP, KEEP, "t200 keep").await;
        c.execute(
            "INSERT INTO x_attendance_v2_group (id, group_name, unit_list, participate_list, creator_person, update_time) \
             VALUES ('t200-ref-group', 't200 刷新组', 't200-ref-unit', $1, $2, 't200-ref-sentinel')",
            &[&KEEP.to_string(), &OWNER.to_string()],
        ).await.unwrap();
        // 名册里 unit_id 命中参与单位，但 person（登录账号）为空
        c.execute(
            "INSERT INTO x_org_person (id, name, unit_id, person, deleted_at) \
             VALUES ('t200-ref-roster-1', 't200 名册人', 't200-ref-unit', NULL, NULL)",
            &[],
        )
        .await
        .unwrap();

        // d) 展开不出登录账号：诚实 false + 中文 reason，既有名单不得被清空
        let res = crate::v2_group_refresh_participate(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(OWNER))),
            Path("t200-ref-group".to_string()),
        )
        .await
        .expect("刷新必须成功返回信封");
        let data = res.0.data.clone().expect("data");
        assert_eq!(data["id"], "t200-ref-group");
        assert_eq!(
            data["refreshed"], false,
            "无可映射账号时必须诚实回 false: {data}"
        );
        assert!(
            !data["reason"].as_str().unwrap_or("").is_empty(),
            "必须有中文 reason: {data}"
        );
        assert_eq!(data["matched"], 0, "{data}");
        assert_eq!(data["written"], 0, "{data}");
        assert!(
            data["unresolved"]
                .as_array()
                .map(|a| !a.is_empty())
                .unwrap_or(false),
            "名册里映射不出账号的人要计入 unresolved: {data}"
        );
        let plist: String = c
            .query_one(
                "SELECT participate_list FROM x_attendance_v2_group WHERE id = 't200-ref-group'",
                &[],
            )
            .await
            .unwrap()
            .get::<_, Option<String>>("participate_list")
            .unwrap_or_default();
        assert_eq!(plist, KEEP, "刷新失败不得清空既有名单");

        // e) 名册人绑定登录账号后：真实重算并写回
        c.execute(
            "UPDATE x_org_person SET person = $1 WHERE id = 't200-ref-roster-1'",
            &[&ACCOUNT.to_string()],
        )
        .await
        .unwrap();
        shared::testing::upsert_fixture_person(&c, ACCOUNT, ACCOUNT, "t200 account").await;
        let res = crate::v2_group_refresh_participate(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(OWNER))),
            Path("t200-ref-group".to_string()),
        )
        .await
        .expect("刷新必须成功返回信封");
        let data = res.0.data.clone().expect("data");
        assert_eq!(
            data["refreshed"], true,
            "映射到登录账号后必须回 true: {data}"
        );
        assert!(data["matched"].as_i64().unwrap_or(0) >= 1, "{data}");
        assert!(data["written"].as_i64().unwrap_or(0) >= 1, "{data}");
        assert_eq!(data["reason"], "", "{data}");
        let plist: String = c
            .query_one(
                "SELECT participate_list FROM x_attendance_v2_group WHERE id = 't200-ref-group'",
                &[],
            )
            .await
            .unwrap()
            .get::<_, Option<String>>("participate_list")
            .unwrap_or_default();
        let accounts: Vec<&str> = plist.split(',').collect();
        assert!(
            accounts.contains(&ACCOUNT),
            "participate_list 必须真的含 {ACCOUNT}: {plist}"
        );
        assert!(accounts.contains(&KEEP), "既有有效账号必须保留: {plist}");

        // 清理：名册 person 改回 NULL，删测试账号 / 组 / 名册
        c.execute(
            "UPDATE x_org_person SET person = NULL WHERE id LIKE 't200-ref-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_attendance_v2_group WHERE id LIKE 't200-ref-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM x_org_person WHERE id LIKE 't200-ref-%'", &[])
            .await
            .unwrap();
        for pid in [OWNER, KEEP, ACCOUNT] {
            c.execute("DELETE FROM auth_person_role WHERE person_id = $1", &[&pid])
                .await
                .unwrap();
            c.execute("DELETE FROM auth_person WHERE id = $1", &[&pid])
                .await
                .unwrap();
        }
    }

    // ── t208：考勤明细筛选/分页/打卡时间投影 + 重建真汇总 ─────────────
    //
    // 真机缺陷：桌面明细读 x_attendance_detail，而 H5 打卡写
    // x_attendance_v2_checkin_record，三处读端各读一张表；filter/list 还完全不接
    // month/page/size，月份选择器与分页控件都是装饰；rebuild 先删后无脑插 init。
    // 本用例走真实 router + 真库，覆盖 month 过滤、分页、打卡时间三键、匿名 401
    // 与非 admin 只看本人，以及 rebuild 的三态与无记录不写行。
    #[tokio::test]
    async fn t208_detail_list_filters_paginates_and_projects_checkin_times_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }

        const PERSON: &str = "t208-l-user";
        const OTHER: &str = "t208-l-other";
        let pool = shared::testing::test_pool();
        let c = pool.get().await.expect("db");

        // 先清后插：本用例可重复执行
        c.execute(
            "DELETE FROM x_attendance_detail WHERE id LIKE 't208-l-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_attendance_v2_checkin_record WHERE id LIKE 't208-l-%'",
            &[],
        )
        .await
        .unwrap();
        for row in [
            ("t208-l-d1", PERSON, "2026-01-05"),
            ("t208-l-d2", PERSON, "2026-01-20"),
            ("t208-l-d3", PERSON, "2026-01-10"),
            ("t208-l-d4", PERSON, "2026-02-02"),
            ("t208-l-dother", OTHER, "2026-01-07"),
        ] {
            c.execute(
                "INSERT INTO x_attendance_detail (id, person_id, date, status, creator, create_time, update_time) \
                 VALUES ($1, $2, $3, 'normal', $2, NOW()::text, NOW()::text)",
                &[&row.0, &row.1, &row.2],
            ).await.unwrap();
        }
        // 2026-01-20 的 H5 打卡：签到带微秒时区、签退带一位小数时区
        c.execute(
            "INSERT INTO x_attendance_v2_checkin_record (id, user_id, record_date_string, check_in_type, create_time) \
             VALUES ('t208-l-c1', $1, '2026-01-20', 'checkIn', '2026-01-20 03:58:30.28349+08'), \
                    ('t208-l-c2', $1, '2026-01-20', 'checkOut', '2026-01-20 12:01:05.1+08')",
            &[&PERSON],
        ).await.unwrap();

        let app = || {
            crate::attendance_assemble_control_router(pool.clone())
                .layer(axum::Extension(shared::testing::test_session(PERSON)))
        };
        async fn get_json(app: axum::Router, uri: &str) -> (StatusCode, serde_json::Value) {
            let response = app
                .oneshot(
                    Request::builder()
                        .uri(uri)
                        .method("GET")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            let status = response.status();
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            (
                status,
                serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
            )
        }
        fn ids(body: &serde_json::Value) -> Vec<String> {
            body["data"]
                .as_array()
                .map(|rows| {
                    rows.iter()
                        .map(|r| r["id"].as_str().unwrap_or_default().to_string())
                        .collect()
                })
                .unwrap_or_default()
        }
        fn row_by_id(body: &serde_json::Value, id: &str) -> serde_json::Value {
            body["data"]
                .as_array()
                .and_then(|rows| rows.iter().find(|r| r["id"] == id))
                .cloned()
                .unwrap_or(serde_json::Value::Null)
        }
        const BASE: &str = "/attendance/assemble/control/attendancedetail/filter/list";

        // a) month 过滤生效：只回 2026-01 的三行，count 是独立 COUNT(*)
        let (status, body) = get_json(app(), &format!("{BASE}?month=2026-01")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids(&body),
            vec!["t208-l-d2", "t208-l-d3", "t208-l-d1"],
            "month 过滤必须只回 2026-01 且按 date DESC: {body}"
        );
        assert_eq!(
            body["count"].as_i64(),
            Some(3),
            "count 必须来自独立 COUNT(*): {body}"
        );

        // b) 分页生效：size=2 第一页两行、count 仍 3；第二页一行
        let (_, page1) = get_json(app(), &format!("{BASE}?month=2026-01&size=2&page=1")).await;
        assert_eq!(ids(&page1), vec!["t208-l-d2", "t208-l-d3"], "{page1}");
        assert_eq!(
            page1["count"].as_i64(),
            Some(3),
            "count 不随分页变化: {page1}"
        );
        let (_, page2) = get_json(app(), &format!("{BASE}?month=2026-01&size=2&page=2")).await;
        assert_eq!(ids(&page2), vec!["t208-l-d1"], "{page2}");

        // c) checkInTime / checkOutTime / workHours：有记录的行给归一化时间与整数分钟
        let with_rec = row_by_id(&page1, "t208-l-d2");
        assert_eq!(with_rec["checkInTime"], "2026-01-20 03:58", "{with_rec}");
        assert_eq!(with_rec["checkOutTime"], "2026-01-20 12:01", "{with_rec}");
        assert_eq!(with_rec["workHours"].as_i64(), Some(483), "{with_rec}");
        let no_rec = row_by_id(&page1, "t208-l-d3");
        assert_eq!(no_rec["checkInTime"], "", "无记录不得伪造时间: {no_rec}");
        assert_eq!(no_rec["checkOutTime"], "", "{no_rec}");
        assert!(no_rec["workHours"].is_null(), "{no_rec}");

        // e) 匿名 401（会话门在任何 db 调用之前）
        let anon = crate::attendance_assemble_control_router(pool.clone());
        let response = anon
            .oneshot(
                Request::builder()
                    .uri(BASE)
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "匿名必须 401");

        // 清理
        c.execute(
            "DELETE FROM x_attendance_detail WHERE id LIKE 't208-l-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_attendance_v2_checkin_record WHERE id LIKE 't208-l-%'",
            &[],
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn t208_detail_rebuild_follows_checkin_records_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }

        const ADMIN: &str = "t208-r-admin";
        const PERSON: &str = "t208-r-user";
        const DATE: &str = "2026-12-11";
        let pool = shared::testing::test_pool();
        let c = pool.get().await.expect("db");

        // 先清后插：本用例可重复执行
        c.execute(
            "DELETE FROM x_attendance_detail WHERE person_id LIKE 't208-r-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_attendance_v2_checkin_record WHERE id LIKE 't208-r-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&ADMIN],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM auth_person WHERE id = $1", &[&ADMIN])
            .await
            .unwrap();
        c.execute("DELETE FROM auth_role WHERE id = 't208-r-role-admin'", &[])
            .await
            .unwrap();
        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('t208-r-role-admin', 'admin', false)",
            &[],
        ).await.unwrap();
        shared::testing::upsert_fixture_person(&c, ADMIN, ADMIN, "t208 admin").await;
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, 't208-r-role-admin', 't208-r-unit')",
            &[&ADMIN],
        ).await.unwrap();

        let app = || {
            crate::attendance_assemble_control_router(pool.clone())
                .layer(axum::Extension(shared::testing::test_session(ADMIN)))
        };
        async fn get_json(app: axum::Router, uri: &str) -> (StatusCode, serde_json::Value) {
            let response = app
                .oneshot(
                    Request::builder()
                        .uri(uri)
                        .method("GET")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            let status = response.status();
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            (
                status,
                serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
            )
        }
        let uri =
            format!("/attendance/assemble/control/v2/detail/rebuild/person/{PERSON}/date/{DATE}");
        let statuses = |rows: Vec<deadpool_postgres::tokio_postgres::Row>| -> Vec<String> {
            rows.iter()
                .map(|r| r.get::<_, Option<String>>("status").unwrap_or_default())
                .collect()
        };

        // ① 只有 checkIn → init
        c.execute(
            "INSERT INTO x_attendance_v2_checkin_record (id, user_id, record_date_string, check_in_type, create_time) \
             VALUES ('t208-r-c1', $1, $2, 'checkIn', '2026-12-11 03:58:30.28349+08')",
            &[&PERSON, &DATE],
        ).await.unwrap();
        let (status, body) = get_json(app(), &uri).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(
            body["data"]["detailId"].is_string(),
            "有记录必须写行: {body}"
        );
        let rows = c
            .query(
                "SELECT status FROM x_attendance_detail WHERE person_id = $1 AND date = $2",
                &[&PERSON, &DATE],
            )
            .await
            .unwrap();
        assert_eq!(statuses(rows), vec!["init"], "只有签到必须是 init");

        // ② checkIn + checkOut → normal，且先删后插只剩一行
        c.execute(
            "INSERT INTO x_attendance_v2_checkin_record (id, user_id, record_date_string, check_in_type, create_time) \
             VALUES ('t208-r-c2', $1, $2, 'checkOut', '2026-12-11 12:01:05.1+08')",
            &[&PERSON, &DATE],
        ).await.unwrap();
        let (_, body) = get_json(app(), &uri).await;
        assert!(body["data"]["detailId"].is_string(), "{body}");
        let rows = c
            .query(
                "SELECT status FROM x_attendance_detail WHERE person_id = $1 AND date = $2",
                &[&PERSON, &DATE],
            )
            .await
            .unwrap();
        assert_eq!(
            statuses(rows),
            vec!["normal"],
            "有出有入必须 normal 且不得累积多行"
        );

        // ③ 只有 checkOut（无签到）→ nonesign
        c.execute(
            "DELETE FROM x_attendance_v2_checkin_record WHERE id LIKE 't208-r-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_attendance_v2_checkin_record (id, user_id, record_date_string, check_in_type, create_time) \
             VALUES ('t208-r-c3', $1, $2, 'checkOut', '2026-12-11 12:01:05.1+08')",
            &[&PERSON, &DATE],
        ).await.unwrap();
        let (_, body) = get_json(app(), &uri).await;
        assert!(body["data"]["detailId"].is_string(), "{body}");
        let rows = c
            .query(
                "SELECT status FROM x_attendance_detail WHERE person_id = $1 AND date = $2",
                &[&PERSON, &DATE],
            )
            .await
            .unwrap();
        assert_eq!(statuses(rows), vec!["nonesign"], "无签到必须 nonesign");

        // ④ 无任何打卡记录 → 不写行、detailId 为 null、reason 非空
        c.execute(
            "DELETE FROM x_attendance_v2_checkin_record WHERE id LIKE 't208-r-%'",
            &[],
        )
        .await
        .unwrap();
        let (status, body) = get_json(app(), &uri).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(
            body["data"]["detailId"].is_null(),
            "无记录 detailId 必须 null: {body}"
        );
        assert!(
            !body["data"]["reason"].as_str().unwrap_or("").is_empty(),
            "无记录必须给 reason: {body}"
        );
        let rows = c
            .query(
                "SELECT id FROM x_attendance_detail WHERE person_id = $1 AND date = $2",
                &[&PERSON, &DATE],
            )
            .await
            .unwrap();
        assert!(rows.is_empty(), "无记录不得留下空行");

        // 清理
        c.execute(
            "DELETE FROM x_attendance_detail WHERE person_id LIKE 't208-r-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_attendance_v2_checkin_record WHERE id LIKE 't208-r-%'",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM auth_person_role WHERE person_id = $1",
            &[&ADMIN],
        )
        .await
        .unwrap();
        c.execute("DELETE FROM auth_person WHERE id = $1", &[&ADMIN])
            .await
            .unwrap();
        c.execute("DELETE FROM auth_role WHERE id = 't208-r-role-admin'", &[])
            .await
            .unwrap();
    }
}
