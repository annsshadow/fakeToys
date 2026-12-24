// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2 legacy 族闭合端点的路由可达测试与单元测试。
//!
//! 路由测试使用 mock_pool（无法建连）：请求命中路由后 handler 返回 500，
//! 断言「进到 handler」（500 或门禁挡下的 401，而非 404/405）即可证明路由已注册且可达。
//! Router 构建本身会校验路径唯一性——若存在重复注册将直接 panic。

#[cfg(test)]
mod u2_legacy_tests {
    use crate::attendance_assemble_control_router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use shared::testing::mock_pool;
    use tower::ServiceExt;

    async fn status_of(method: &str, uri: &str) -> StatusCode {
        let app = attendance_assemble_control_router(mock_pool());
        // 不发送 content-type：空 body + json 头会使 Json/Option<Json> 提取失败，
        // 掩盖路由可达性断言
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

    const BASE: &str = "/attendance/assemble/control";

    // ── dingding / qywx 路由可达 ───────────────────────────────

    #[tokio::test]
    async fn u2l_dingding_core_routes_reachable() {
        // 第二十一批：`/dingding/sync/*/start` 是 GET 面写操作（往 `x_attendance_sync_record`
        // 插同步记录），已收 admin 档并挡在读库之前，所以 mock_pool 下读数从 500 变成 401；
        // 逐格钉死两种读数，免得「路由丢失」与「门被摘掉」都读成绿。
        // t595：`/dingding/sync/list` 与 `/dingding/attendance/list/{id}/next/{count}` 同样
        // 在读库之前先过会话/管理员档，mock_pool 下无会话读数也从 500 变成 401。
        for (method, uri, expect) in [
            ("DELETE", "/dingding/all", StatusCode::INTERNAL_SERVER_ERROR),
            (
                "GET",
                "/dingding/sync/from/2026-08-01/to/2026-08-07/start",
                StatusCode::UNAUTHORIZED,
            ),
            ("GET", "/dingding/sync/list", StatusCode::UNAUTHORIZED),
            (
                "PUT",
                "/dingding/attendance/list/x/next/20",
                StatusCode::UNAUTHORIZED,
            ),
        ] {
            let got = status_of(method, &format!("{}{}", BASE, uri)).await;
            assert!(
                got == expect
                    || (matches!(
                        expect,
                        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
                    ) && matches!(
                        got,
                        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
                    )),
                "{} {} not routed: got {got}",
                method,
                uri
            );
        }
    }

    #[tokio::test]
    async fn u2l_dingding_statistic_triggers_reachable() {
        assert_eq!(
            status_of(
                "GET",
                &format!("{}/dingding/statistic/person/year/2026/month/08", BASE)
            )
            .await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of(
                "GET",
                &format!("{}/dingding/statistic/unit/year/2026/month/08/day/22", BASE)
            )
            .await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2l_dingdingstatistic_queries_reachable() {
        for uri in [
            "/dingdingstatistic/person/p1/2026/08",
            "/dingdingstatistic/person/unit/u1/2026/08",
            "/dingdingstatistic/unit/u1/2026/08",
        ] {
            // t563：月度统计改由 Session 门把守，匿名 401 证明路由可达且已加门
            assert_eq!(
                status_of("GET", &format!("{}{}", BASE, uri)).await,
                StatusCode::UNAUTHORIZED,
                "{} not gated/routed",
                uri
            );
        }
    }

    #[tokio::test]
    async fn u2l_qywx_routes_reachable() {
        // 同上：`/qywx/sync/*/start` 本批收 admin 档，无会话时门先于读库落下 → 401。
        // t595：`/qywx/sync/list` 与 `/qywx/attendance/list/{id}/next/{count}` 同口径，
        // mock_pool 下无会话读数从 500 变成 401。
        for (method, uri, expect) in [
            ("DELETE", "/qywx/all", StatusCode::INTERNAL_SERVER_ERROR),
            (
                "GET",
                "/qywx/sync/from/2026-08-01/to/2026-08-07/start",
                StatusCode::UNAUTHORIZED,
            ),
            ("GET", "/qywx/sync/list", StatusCode::UNAUTHORIZED),
            (
                "PUT",
                "/qywx/attendance/list/x/next/20",
                StatusCode::UNAUTHORIZED,
            ),
            (
                "GET",
                "/qywx/statistic/person/year/2026/month/08",
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            (
                "GET",
                "/qywx/statistic/unit/year/2026/month/08/day/22",
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
            (
                "GET",
                "/qywxstatistic/person/p1/2026/08",
                StatusCode::UNAUTHORIZED,
            ),
            (
                "GET",
                "/qywxstatistic/person/unit/u1/2026/08",
                StatusCode::UNAUTHORIZED,
            ),
            (
                "GET",
                "/qywxstatistic/unit/u1/2026/08",
                StatusCode::UNAUTHORIZED,
            ),
        ] {
            let got = status_of(method, &format!("{}{}", BASE, uri)).await;
            assert!(
                got == expect
                    || (matches!(
                        expect,
                        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
                    ) && matches!(
                        got,
                        StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
                    )),
                "{} {} not routed: got {got}",
                method,
                uri
            );
        }
    }

    // ── v2 appeal / detail / group 路由可达 ────────────────────

    #[tokio::test]
    async fn u2l_v2_appeal_routes_reachable() {
        for (method, uri) in [
            ("POST", "/v2/appeal/list/1/size/20"),
            ("POST", "/v2/appeal/list/manager/1/size/20"),
            ("GET", "/v2/appeal/ap-1"),
            ("GET", "/v2/appeal/ap-1/manager/status"),
            ("GET", "/v2/appeal/ap-1/start/check"),
            ("GET", "/v2/appeal/ap-1/reset/status"),
        ] {
            // O2：死池下 503（取连失败）、500（缺会话扩展）与 401（读端点要求会话）均证明路由可达
            assert!(
                matches!(
                    status_of(method, &format!("{}{}", BASE, uri)).await,
                    StatusCode::INTERNAL_SERVER_ERROR
                        | StatusCode::SERVICE_UNAVAILABLE
                        | StatusCode::UNAUTHORIZED
                ),
                "{} {} not routed",
                method,
                uri
            );
        }
    }

    #[tokio::test]
    async fn u2l_v2_detail_and_group_rebuild_reachable() {
        for (method, uri) in [
            ("GET", "/v2/detail/rebuild/person/p1/date/2026-08-22"),
            ("GET", "/v2/detail/statistic/d-1/list/record"),
            ("POST", "/v2/detail/statistic/filter"),
            ("POST", "/v2/detail/statistic/export/filter"),
            ("GET", "/v2/group/rebuild/detail/group/g-1/date/2026-08-22"),
        ] {
            // O2：死池下 503（取连失败）与 500（缺会话扩展）均证明路由可达
            assert!(
                matches!(
                    status_of(method, &format!("{}{}", BASE, uri)).await,
                    StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
                ),
                "{} {} not routed",
                method,
                uri
            );
        }
    }

    #[tokio::test]
    async fn u2l_v2_groupschedule_static_paths_win_over_params() {
        // config/list 静态段不得被 {id} 或其他参数段吞掉
        for (method, uri) in [
            ("POST", "/v2/groupschedule"),
            ("POST", "/v2/groupschedule/list/filter"),
            ("GET", "/v2/groupschedule/config/group/g-1"),
            ("GET", "/v2/groupschedule/list/group/g-1/month/2026-08"),
        ] {
            // O2：死池下 503（取连失败）与 500（缺会话扩展）均证明路由可达
            // B-b14：`list/filter` 先收会话门，无会话 401 同样证明可达
            assert!(
                matches!(
                    status_of(method, &format!("{}{}", BASE, uri)).await,
                    StatusCode::INTERNAL_SERVER_ERROR
                        | StatusCode::SERVICE_UNAVAILABLE
                        | StatusCode::UNAUTHORIZED
                ),
                "{} {} not routed",
                method,
                uri
            );
        }
    }

    // ── v2 mobile（含空格路径）路由可达 ──────────────────

    #[tokio::test]
    async fn u2l_v2_mobile_check_space_path_both_encodings_routed() {
        // 路径注解("check/ from/out")：线上请求以 %20 编码传输（裸空格是非法 Uri 字符），
        // %20 形态注册必须可达；handler 因缺 Session 扩展返回 500 而非 404
        assert_eq!(
            status_of("POST", &format!("{}/v2/mobile/check/%20from/out", BASE)).await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2l_v2_mobile_precheck_routed() {
        assert_eq!(
            status_of("GET", &format!("{}/v2/mobile/check/pre", BASE)).await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            status_of("POST", &format!("{}/v2/mobile/check", BASE)).await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    // ── v2 my / record / workplace / leave template 路由可达 ───

    #[tokio::test]
    async fn u2l_v2_my_routes_reachable() {
        // version 为纯静态契约（无提取器）：200 即证明已路由
        assert_eq!(
            status_of("GET", &format!("{}/v2/my/version", BASE)).await,
            StatusCode::OK
        );
        for (method, uri) in [("GET", "/v2/my/controls"), ("POST", "/v2/my/detail/list")] {
            // O2：死池下 503（取连失败）与 500（缺会话扩展）均证明路由可达
            assert!(
                matches!(
                    status_of(method, &format!("{}{}", BASE, uri)).await,
                    StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
                ),
                "{} {} not routed",
                method,
                uri
            );
        }
        // rest/date/check 缺 body 时 handler 校验日期返回 400（≠404 证明路由命中）
        // 会话门在日期/body 校验之前（t109：先鉴权后处理），无会话因此先得 401；
        // 两者都只证明路由已注册，故都接受。
        assert!(matches!(
            status_of("POST", &format!("{}/v2/my/rest/date/check", BASE)).await,
            StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED
        ));
    }

    #[tokio::test]
    async fn u2l_v2_record_and_leave_template_routes_reachable() {
        for (method, uri) in [
            ("GET", "/v2/record/delete/people/p1/date/2026-08-22"),
            ("POST", "/v2/record/import"),
            ("POST", "/v2/record/import/daily"),
        ] {
            // O2：死池下 503（取连失败）与 500（缺会话扩展）均证明路由可达
            assert!(
                matches!(
                    status_of(method, &format!("{}{}", BASE, uri)).await,
                    StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
                ),
                "{} {} not routed",
                method,
                uri
            );
        }
        // template 端点为纯静态契约（无提取器）：200 即证明已路由
        assert_eq!(
            status_of("GET", &format!("{}/v2/record/template", BASE)).await,
            StatusCode::OK
        );
        assert_eq!(
            status_of("GET", &format!("{}/v2/leave/template", BASE)).await,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn u2l_v2_workplace_routes_reachable() {
        for (method, uri) in [
            ("POST", "/v2/workplace"),
            ("DELETE", "/v2/workplace/w-1"),
            ("GET", "/v2/workplace/list/all"),
        ] {
            // O2：死池下 503（取连失败）与 500（缺会话扩展）均证明路由可达
            assert!(
                matches!(
                    status_of(method, &format!("{}{}", BASE, uri)).await,
                    StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
                ),
                "{} {} not routed",
                method,
                uri
            );
        }
        // list/ids 要求 JSON body：无 content-type 时提取器拒绝 415（≠404 证明路由命中）
        assert_eq!(
            status_of("POST", &format!("{}/v2/workplace/list/ids", BASE)).await,
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
    }

    // ── legacy 动词链补齐可达 ─────────────────────────────────

    #[tokio::test]
    async fn u2l_legacy_verb_chains_now_routed() {
        // 上轮缺口：GET mobile/my、GET mobilepreview、PUT mobile filter
        // my/mobilepreview 要求 JSON body：GET 无 content-type → 415（≠404 证明路由命中）
        assert_eq!(
            status_of("GET", &format!("{}/attendancedetail/mobile/my", BASE)).await,
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
        assert_eq!(
            status_of(
                "GET",
                &format!("{}/attendancedetail/mobile/mobilepreview", BASE)
            )
            .await,
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
        // F2 起 mobile filter list 要求会话：无令牌先 401，仍证明路由命中。
        assert_eq!(
            status_of(
                "PUT",
                &format!(
                    "{}/attendancedetail/mobile/filter/list/page/1/count/20",
                    BASE
                )
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn u2l_unregistered_route_is_404_so_401_proves_route_hit() {
        // 反证：同一个 status_of 对未注册路径必须 404，
        // 证明上面 401 不是「路由不存在也照样通过」的假绿。
        assert_eq!(
            status_of("PUT", &format!("{}/__not_a_route__", BASE)).await,
            StatusCode::NOT_FOUND
        );
    }

    // ── 纯单元测试 ─────────────────────────────────────────────

    #[test]
    fn u2l_date_string_from_unix_known_timestamps() {
        assert_eq!(crate::date_string_from_unix(0), "1970-01-01");
        // 2026-08-22 00:00:00 UTC
        assert_eq!(crate::date_string_from_unix(1_787_356_800), "2026-08-22");
        // 2024-02-29 leap day
        assert_eq!(crate::date_string_from_unix(1_709_164_800), "2024-02-29");
        assert_eq!(crate::date_string_from_unix(86_399), "1970-01-01");
        // 次日边界：86400 秒
        assert_eq!(crate::date_string_from_unix(86_400), "1970-01-02");
    }

    #[test]
    fn u2l_normalize_key_trims_and_folds_case() {
        // 归一化查重的基础函数：trim + lowercase
        assert_eq!(crate::normalize_key("  Zhang San \n"), "zhang san");
        assert_eq!(crate::normalize_key("U1@X"), "u1@x");
        assert_eq!(crate::normalize_key(""), "");
        // 归一化等价性：不同书写形式映射到同一键
        let a = crate::normalize_key(" PersonA ");
        let b = crate::normalize_key("persona");
        assert_eq!(a, b);
    }

    #[test]
    fn u2l_leave_template_shape_matches_legacy_columns() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let resp = rt.block_on(crate::v2_leave_template()).unwrap();
        let body = resp.0;
        assert_eq!(body.r#type.as_deref(), Some("success"));
        let data = body.data.expect("template data");
        let columns = data["columns"].as_array().expect("columns array");
        assert!(columns.contains(&serde_json::json!("person")));
        assert!(columns.contains(&serde_json::json!("leaveType")));
        assert_eq!(data["fileName"], "请假导入模板.xlsx");
    }

    #[test]
    fn u2l_record_template_and_version_contract() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let resp = rt.block_on(crate::v2_record_template()).unwrap();
        let data = resp.0.data.expect("record template data");
        assert!(data["columns"].as_array().expect("columns").len() >= 5);

        let resp = rt.block_on(crate::v2_my_version()).unwrap();
        let data = resp.0.data.expect("version data");
        // 对齐 ActionVersion.Wo.version = "2"
        assert_eq!(data["version"], "2");
    }
}
