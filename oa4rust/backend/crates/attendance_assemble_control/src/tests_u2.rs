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
            status_of(
                "GET",
                "/attendance/assemble/control/v2/shift/delete/abc"
            )
            .await,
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
            status_of(
                "GET",
                "/attendance/assemble/control/v2/leave/delete/l-1"
            )
            .await,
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
        assert_eq!(
            status_of(
                "POST",
                "/attendance/assemble/control/v2/record/list/1/size/20"
            )
            .await,
            StatusCode::SERVICE_UNAVAILABLE
        );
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
        // o2server 端 PUT 承载 filter 查询：链式注册后 PUT 可达（不再 405/404）。
        // F2 起该 handler 要求会话：无令牌先 401，仍证明路由命中。
        for (method, uri, expect) in [
            (
                "PUT",
                "/attendance/assemble/control/attendancedetail/filter/list",
                StatusCode::UNAUTHORIZED,
            ),
            (
                "PUT",
                "/attendance/assemble/control/statisticshow/filter/unitDay/list/x/next/5",
                StatusCode::SERVICE_UNAVAILABLE,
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
        c.execute("DELETE FROM x_attendance_selfholiday WHERE id LIKE 't105-%'", &[])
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
            own_doc.0.data.as_ref().and_then(|d| d.get("id")).and_then(|v| v.as_str()),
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
        assert_eq!(other_doc.0.message.as_deref(), Some("self holiday not found"));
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
        c.execute("DELETE FROM x_attendance_selfholiday WHERE id LIKE 't105-%'", &[])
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
    }
}
