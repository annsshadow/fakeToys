// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2 鏂板绔偣鐨勮矾鐢卞彲杈炬祴璇曚笌濂戠害娴嬭瘯銆?
//!
//! 璺敱娴嬭瘯浣跨敤 mock_pool锛堟棤娉曞缓杩烇級锛氳姹傚懡涓矾鐢卞悗 handler 杩斿洖 500锛?
//! 鏂█ 500锛堣€岄潪 404锛夊嵆鍙瘉鏄庤矾鐢卞凡娉ㄥ唽涓斿彲杈俱€?
//! Router 鏋勫缓鏈韩浼氭牎楠岃矾寰勫敮涓€鎬р€斺€旇嫢瀛樺湪閲嶅娉ㄥ唽灏嗙洿鎺?panic銆?

#[cfg(test)]
mod u2_tests {
    use crate::router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use shared::response::ActionResult;
    use shared::testing::mock_pool;
    use tower::ServiceExt;

    async fn status_of(method: &str, uri: &str) -> StatusCode {
        let app = router(mock_pool());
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

    // 鈹€鈹€ snap 鍩?鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

    #[tokio::test]
    async fn u2_snap_get_reachable() {
        // t441/t460: snap read requires session first; anonymous request gets 401 before DB.
        assert_eq!(
            status_of("GET", "/processplatform/assemble/surface/snap/snap-1").await,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn u2_snap_delete_reachable() {
        assert_eq!(
            status_of("DELETE", "/processplatform/assemble/surface/snap/snap-1").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2_snap_restore_reachable() {
        assert_eq!(
            status_of(
                "GET",
                "/processplatform/assemble/surface/snap/snap-1/restore"
            )
            .await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2_snap_cursor_lists_reachable() {
        let base = "/processplatform/assemble/surface/snap/list";
        assert_eq!(
            status_of("GET", &format!("{}/snap-1/next/20", base)).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("GET", &format!("{}/snap-1/prev/20", base)).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("GET", &format!("{}/snap-1/next/20/manage", base)).await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2_snap_work_type_routes_reachable() {
        let base = "/processplatform/assemble/surface/snap";
        assert_eq!(
            status_of("GET", &format!("{}/work/work-1/type/snap", base)).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of(
                "GET",
                &format!("{}/workcompleted/wc-1/type/snapworkcompleted", base)
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
    }

    // 鈹€鈹€ attachment 鍩?鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

    #[tokio::test]
    async fn u2_attachment_list_routes_reachable() {
        let base = "/processplatform/assemble/surface/attachment/list";
        // t491 + t496：/work、/job、/workorworkcompleted 三族都先过会话门
        // （无会话 401，早于取库）。
        for (suffix, want) in [
            ("/job/job-1", StatusCode::UNAUTHORIZED),
            ("/work/work-1", StatusCode::UNAUTHORIZED),
            ("/workorworkcompleted/either-1", StatusCode::UNAUTHORIZED),
        ] {
            assert_eq!(
                status_of("GET", &format!("{}{}", base, suffix)).await,
                want,
                "route not reachable: {}{}",
                base,
                suffix
            );
        }
    }

    #[tokio::test]
    async fn u2_attachment_by_work_verbs_chained_on_same_path() {
        let uri = "/processplatform/assemble/surface/attachment/att-1/work/work-1";
        // t286：同路径 GET 读族先过会话门（无会话 401，早于取库）；DELETE 仍要求会话扩展。
        assert_eq!(status_of("GET", uri).await, StatusCode::UNAUTHORIZED);
        assert_eq!(
            status_of("DELETE", uri).await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2_attachment_text_and_available_reachable() {
        // t275/t286：文本与 available 读族都先过会话门（无会话 401，早于取库）。
        assert_eq!(
            status_of(
                "GET",
                "/processplatform/assemble/surface/attachment/att-1/work/work-1/text"
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of(
                "GET",
                "/processplatform/assemble/surface/attachment/att-1/available"
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
    }

    // 鈹€鈹€ 姝讳唬鐮佹帴绾匡紙宸插畾涔?handler 琛ヨ矾鐢憋級 鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

    #[tokio::test]
    async fn u2_unrouted_handlers_now_wired() {
        let base = "/processplatform/assemble/surface";
        for (method, path) in [
            ("GET", "/application/list"),
            ("GET", "/application/list/complex"),
            ("POST", "/application/list/range"),
            ("POST", "/mode/list"),
            ("POST", "/process/list/ids"),
            ("POST", "/read/count/filter"),
            ("POST", "/read/v2/list"),
            ("POST", "/review/v2/count"),
            ("PUT", "/route/list"),
            ("POST", "/task/count/filter"),
            ("POST", "/task/v2/list"),
            ("POST", "/taskcompleted/v2/list"),
            ("POST", "/work/v2/list"),
        ] {
            let status = status_of(method, &format!("{}{}", base, path)).await;
            assert!(
                matches!(
                    status,
                    StatusCode::UNAUTHORIZED | StatusCode::SERVICE_UNAVAILABLE
                ),
                "route not reachable: {} {} => {}",
                method,
                path,
                status
            );
        }
        // t102：计数端点先过会话门，无会话 401 同样证明路由已接线（mock pool 到不了）。
        for (method, path) in [
            ("GET", "/read/list/count/application"),
            ("GET", "/task/list/count/application"),
            ("GET", "/workcompleted/list/count/application"),
        ] {
            assert_eq!(
                status_of(method, &format!("{}{}", base, path)).await,
                StatusCode::UNAUTHORIZED,
                "route not reachable: {} {}",
                method,
                path
            );
        }
    }

    // 鈹€鈹€ 婕傜Щ璺緞淇锛圝ava 绮剧‘褰㈢姸娉ㄥ唽锛?鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

    #[tokio::test]
    async fn u2_legacy_exact_paths_take_priority_over_drifted_params() {
        let base = "/processplatform/assemble/surface";
        for (method, path) in [
            ("GET", "/anonymous/task/count/user@x"),
            ("GET", "/anonymous/read/count/user@x"),
            ("GET", "/task/count/user@x"),
            ("GET", "/read/count/user@x"),
            ("GET", "/readcompleted/count/user@x"),
            ("POST", "/review/count/person/user@x"),
            ("GET", "/application/list/key/someKey"),
            ("GET", "/application/list/terminal/pc"),
            ("GET", "/application/list/complex/manage/zhangsan@x"),
            ("GET", "/task/list/job/job-1"),
            ("POST", "/task/task-1/processing"),
            ("GET", "/task/v2/task-1/pause"),
            ("POST", "/task/v3/task-1/add"),
            ("GET", "/work/count/user@x/application/app-1"),
        ] {
            assert_ne!(
                status_of(method, &format!("{}{}", base, path)).await,
                StatusCode::NOT_FOUND,
                "legacy-exact route missing: {} {}",
                method,
                path
            );
        }
    }

    // 鈹€鈹€ ActionResult 9 瀛楁濂戠害 鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

    #[test]
    fn u2_action_result_contract_has_all_nine_fields() {
        let result: ActionResult<serde_json::Value> =
            ActionResult::success(serde_json::json!({ "id": "snap-1" }));
        let json = serde_json::to_value(&result).unwrap();
        // 契约对齐（11521a43）：成功信封恒携带 8 字段；prompt 仅出现在
        // 错误信封（异常类名），None 时整体省略——不得回退为恒输出 9 字段。
        for field in [
            "data", "type", "message", "date", "spent", "size", "count", "position",
        ] {
            assert!(
                json.get(field).is_some(),
                "ActionResult missing field: {}",
                field
            );
        }
        assert!(
            json.get("prompt").is_none(),
            "success envelope must omit prompt (parity)"
        );
        assert_eq!(json["type"], "success");
    }

    #[test]
    fn u2_error_result_carries_type_error_and_message() {
        let result: ActionResult<serde_json::Value> = ActionResult::error("snap not found");
        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "error");
        assert_eq!(json["message"], "snap not found");
        assert!(json["data"].is_null());
    }

    #[test]
    fn u2_snap_row_mapper_maps_all_columns_to_camel_case() {
        // 真契约：SnapRow 的 serde 键必须与 U2_SNAP_COLS 的列一一对应。
        // 旧测试只对一条手写 JSON 样例断言键存在，与 mapper 无关，永远不会红。
        use crate::dto::contract::{legacy_key, serialized_keys};
        use crate::dto::snap::SnapRow;
        use crate::snap::U2_SNAP_COLS;

        let mut fields = serialized_keys(&SnapRow::default());
        fields.sort();

        let mut expected: Vec<String> = U2_SNAP_COLS
            .split('"')
            .skip(1)
            .step_by(2)
            .map(legacy_key)
            .collect();
        expected.sort();

        assert_eq!(
            fields, expected,
            "SnapRow 的 serde 键必须与 U2_SNAP_COLS 一一对应（改名或漏字段都会红）"
        );
        assert_eq!(fields.len(), 18, "SnapRow 必须恰好 18 个字段");
    }

    // 鈺愨晲鈺愨晲鈺愨晲鈺愨晲鈺愨晲 plan002 U2 鎵归噺绗簩娉ㄥ唽锛堟紓绉昏矾鐢?+ 缂哄け绔偣琛ラ綈锛?鈺愨晲鈺愨晲鈺愨晲鈺愨晲鈺愨晲
    // 鏂█璇箟锛?04=璺敱鏈敞鍐岋紱400=璺緞鍙傛暟鎻愬彇澶辫触锛?00=璺敱鍙揪涓旀彁鍙栨垚鍔熴€丏B 杩炴帴澶辫触銆?
    // 鍥犳銆屾柇瑷€ 500銆嶅悓鏃惰瘉鏄庝簡锛氳矾鐢卞瓨鍦?+ 鍏冪粍鎻愬彇鍣ㄤ笌 璺緞褰㈢姸涓€鑷淬€?

    // t441/t460: snap-1/mockdeletetoget is gated by require_session (401), while the
    // remaining still-ungated list routes reach DB and assert 503 below.
    #[tokio::test]
    async fn u2r_phase_c_snap_routes_reachable() {
        let base = "/processplatform/assemble/surface/snap";
        assert_eq!(
            status_of("GET", &format!("{}/snap-1/mockdeletetoget", base)).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("GET", &format!("{}/list/my/paging/0/size/20", base)).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("POST", &format!("{}/list/my/filter/0/size/20", base)).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of(
                "GET",
                &format!("{}/list/snap-1/next/20/application/app-1", base)
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of(
                "GET",
                &format!("{}/list/snap-1/prev/20/application/app-1", base)
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("GET", &format!("{}/list/snap-1/next/20/process/pr-1", base)).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("GET", &format!("{}/list/snap-1/prev/20/process/pr-1", base)).await,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn u2r_phase_c_attachment_routes_reachable() {
        let base = "/processplatform/assemble/surface/attachment";
        assert_eq!(
            status_of("DELETE", &format!("{}/att-1", base)).await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        // t275/t286：读族先过会话门（无会话 401，早于取库）。
        assert_eq!(
            status_of("GET", &format!("{}/att-1/mockdeletetoget", base)).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of(
                "GET",
                &format!("{}/att-1/workorworkcompleted/either-1", base)
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
        // t496：列表也先过会话门（无会话 401，早于取库）。
        assert_eq!(
            status_of(
                "GET",
                &format!("{}/list/workorworkcompleted/either-1", base)
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn u2r_tuple_extraction_contract_paging_routes() {
        // 鑻?Path<(i64,i64)> 涓庤矾鐢?{page}/size/{size} 涓嶅尮閰嶏紝axum 浼氬洖 400 鑰岄潪 500
        let base = "/processplatform/assemble/surface";
        for (method, path) in [
            ("GET", "/task/list/my/paging/3/size/20"),
            ("POST", "/task/list/my/filter/3/size/20"),
            ("GET", "/read/list/my/paging/1/size/50"),
            ("POST", "/work/v2/list/paging/2/size/30"),
            ("GET", "/record/list/job/job-1/paging/2/size/10"),
            ("GET", "/documentversion/list/job/job-1/category/cat-1"),
            ("GET", "/correlation/list/job/job-1/site/site-1"),
            ("POST", "/handover/list/paging/0/size/10"),
            ("POST", "/serialnumber/list/paging/0/size/10"),
        ] {
            let status = status_of(method, &format!("{}{}", base, path)).await;
            // t13：部分路由已加会话门禁（无 session → 401），其余仍因 mock pool → 503。
            // 两者都证明路由可达；404/405 代表路由丢失/方法错配，必须失败。
            assert!(
                status == StatusCode::UNAUTHORIZED || status == StatusCode::SERVICE_UNAVAILABLE,
                "tuple route extraction failed: {} {} => {}",
                method,
                path,
                status
            );
        }
    }

    #[tokio::test]
    async fn u2r_tuple_extraction_contract_cursor_with_filter() {
        let base = "/processplatform/assemble/surface";
        for path in [
            "/read/list/r-1/next/20/application/app-1",
            "/read/list/r-1/prev/20/application/app-1",
            "/readcompleted/list/rc-1/next/20/process/pr-1",
            "/snap/list/s-1/next/20/application/app-1",
        ] {
            let status = status_of("GET", &format!("{}{}", base, path)).await;
            assert!(
                matches!(
                    status,
                    StatusCode::UNAUTHORIZED | StatusCode::SERVICE_UNAVAILABLE
                ),
                "cursor tuple route failed: {} => {}",
                path,
                status
            );
        }
    }

    #[tokio::test]
    async fn u2r_deep_pathn_extraction_contract() {
        // applicationdict 10 鍙傚厓缁勩€乨ata 璺緞瀵艰埅鏃忥細璇佹槑闀垮厓缁勬彁鍙栧櫒涓?褰㈢姸涓€鑷?
        let base = "/processplatform/assemble/surface";
        for (method, path) in [
            (
                "GET",
                "/applicationdict/d1/application/a1/p0/p1/p2/p3/p4/p5/p6/p7/data",
            ),
            ("GET", "/applicationdict/d1/application/a1/p0/data"),
            (
                "DELETE",
                "/applicationdict/d1/application/a1/p0/p1/p2/p3/p4/p5/p6/p7/data",
            ),
            ("POST", "/data/job/j-1/p0/mockputtopost"),
            ("GET", "/datarecord/get/job/j-1/path/p-1"),
        ] {
            assert_ne!(
                status_of(method, &format!("{}{}", base, path)).await,
                StatusCode::NOT_FOUND,
                "deep pathN route missing: {} {}",
                method,
                path
            );
        }
    }

    #[tokio::test]
    async fn u2r_same_path_multi_method_merging() {
        // 鍚屼竴 璺緞鐨?GET/PUT/POST 澶嶇敤鍚屼竴 handler锛屾柟娉曡矾鐢卞簲鍚堝苟涓斾簰涓嶈鐩?
        let uri = "/processplatform/assemble/surface/applicationdict/d1/application/a1/p0/data";
        // t309：path0 只保留 GET 读语义，PUT/POST/DELETE 假写别名已 405。
        let get_status = status_of("GET", uri).await;
        assert!(
            matches!(
                get_status,
                StatusCode::UNAUTHORIZED | StatusCode::SERVICE_UNAVAILABLE
            ),
            "method router merge broken: GET => {}",
            get_status
        );
        for method in ["PUT", "POST", "DELETE"] {
            assert_eq!(
                status_of(method, uri).await,
                StatusCode::METHOD_NOT_ALLOWED,
                "t309: applicationdict path0 假写别名必须 405: {}",
                method
            );
        }
    }

    #[tokio::test]
    async fn u2r_drifted_legacy_paths_now_registered_spot_checks() {
        let base = "/processplatform/assemble/surface";
        for (method, path) in [
            ("DELETE", "/application/app-1/false"),
            ("GET", "/application/app-1/icon"),
            ("GET", "/applicationdict/dict-1/application/app-1"),
            ("GET", "/attachment/att-1/workorworkcompleted/either-1"),
            ("GET", "/form/v2/form-1"),
            ("GET", "/sign/sj-1"),
            ("GET", "/route/route-1/selectconfig"),
            ("POST", "/touch/expire"),
            ("GET", "/handover/hv-1"),
            ("GET", "/datarecord/get/job/j-1/path/p-1"),
            ("GET", "/documentversion/dv-1"),
            ("GET", "/script/sc-1/application/app-1/imported"),
        ] {
            assert_ne!(
                status_of(method, &format!("{}{}", base, path)).await,
                StatusCode::NOT_FOUND,
                "legacy-exact route missing: {} {}",
                method,
                path
            );
        }
    }

    #[tokio::test]
    async fn u2r_snap_cursor_prev_filtered_routes_reachable() {
        let base = "/processplatform/assemble/surface/snap/list";
        for path in [
            "/snap-1/prev/20/application/app-1",
            "/snap-1/prev/20/process/pr-1",
            "/snap-1/next/20/application/app-1",
            "/snap-1/next/20/process/pr-1",
        ] {
            assert_eq!(
                status_of("GET", &format!("{}{}", base, path)).await,
                StatusCode::UNAUTHORIZED,
                "snap filtered cursor prev/next route failed: {}",
                path
            );
        }
    }

    #[tokio::test]
    async fn u2r_data_job_pathn_extraction_contract() {
        // data/job 璺緞瀵艰埅鏃忥細鍏冪粍鎻愬彇鍣ㄤ笌 {job}/{pathN} 褰㈢姸涓€鑷达紙鍚﹀垯 axum 鍥?400锛?
        let base = "/processplatform/assemble/surface/data/job";
        for (method, path) in [
            ("GET", "/j-1/p0"),
            ("GET", "/j-1/p0/p1/p2"),
            ("GET", "/j-1/p0/p1/p2/p3/p4/p5"),
            ("GET", "/j-1/p0/mockdeletetoget"),
        ] {
            let status = status_of(method, &format!("{}{}", base, path)).await;
            assert!(
                matches!(
                    status,
                    StatusCode::UNAUTHORIZED | StatusCode::SERVICE_UNAVAILABLE
                ),
                "data job pathN route failed: {} {} => {}",
                method,
                path,
                status
            );
        }
        // 第十一批口径：写档逐格点名期望码，不写「500 或 401 都算过」——那种放宽会让
        // 「别名档被漏注册」与「门被摘掉」两种红都读成绿。
        // POST 档路径带 `{job}` 段，是活的：加门后 401，且门在 `pool.get()` 之前，
        // 比 500 更强的「路由存在且可达」凭据。
        // GET `/job/mockputtopost` 档是死档：注册时把 `{job}` 写成字面量 `job`、又缺 `{id}` 段，
        // 路径零参数而 handler 取 `Path<String>`，axum 在进函数体前就抛
        // 「Wrong number of path arguments」（本批实测 500），SQL 永不执行。
        // 它落进 500 而非 401 不是「门失效」，而是「入口本就到不了」；一旦有人补上参数段，
        // 本格的期望就得跟着改成 401。
        for (method, path, want) in [
            ("POST", "/j-1/mockputtopost", StatusCode::UNAUTHORIZED),
            (
                "GET",
                "/job/mockputtopost",
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        ] {
            assert_eq!(
                status_of(method, &format!("{}{}", base, path)).await,
                want,
                "data job mockputtopost 写档读数不符: {} {}",
                method,
                path
            );
        }
    }

    #[tokio::test]
    async fn u2r_review_v2_and_task_v2_tuple_routes() {
        let base = "/processplatform/assemble/surface";
        for (method, path) in [
            ("POST", "/review/v2/list/paging/0/size/20"),
            ("POST", "/task/v2/list/paging/1/size/50"),
            ("POST", "/taskcompleted/v2/list/create/paging/2/size/10"),
            ("POST", "/readcompleted/v2/list/paging/0/size/20"),
        ] {
            let status = status_of(method, &format!("{}{}", base, path)).await;
            assert!(
                matches!(
                    status,
                    StatusCode::UNAUTHORIZED | StatusCode::SERVICE_UNAVAILABLE
                ),
                "v2 tuple route failed: {} {} => {}",
                method,
                path,
                status
            );
        }
        // /list/my 系列带会话门：无会话时门先于数据库，401 比死池 503 更强地证明可达且受门。
        assert_eq!(
            status_of(
                "GET",
                &format!("{}/taskcompleted/list/my/paging/0/size/30", base)
            )
            .await,
            StatusCode::UNAUTHORIZED,
            "taskcompleted list/my paging route must require session"
        );
    }
}

// 鈺愨晲鈺愨晲鈺愨晲鈺愨晲鈺愨晲鈺愨晲 plan002 U2-b锛歛ttachment 浜岃繘鍒舵棌 + data pathN 鍏冪粍鍖栧洖褰掍繚鎶?鈺愨晲鈺愨晲鈺愨晲鈺愨晲鈺愨晲鈺愨晲
#[cfg(test)]
mod u2b_tests {
    use crate::router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};

    use shared::storage::{BlobStorage, DbBlobStorage, FsBlobStorage};
    use shared::testing::mock_pool;
    use tower::ServiceExt;

    async fn respond(
        method: &str,
        uri: &str,
        headers: &[(&str, &str)],
        body: Body,
    ) -> (StatusCode, serde_json::Value) {
        let mut builder = Request::builder().uri(uri).method(method);
        for (k, v) in headers {
            builder = builder.header(*k, *v);
        }
        let response = router(shared::testing::mock_pool())
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json = if bytes.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
        };
        (status, json)
    }

    async fn respond_as(
        pool: deadpool_postgres::Pool,
        session: Option<shared::session::Session>,
        method: &str,
        uri: &str,
        headers: &[(&str, &str)],
        body: Body,
    ) -> (StatusCode, serde_json::Value) {
        let mut builder = Request::builder().uri(uri).method(method);
        for (k, v) in headers {
            builder = builder.header(*k, *v);
        }
        if let Some(session) = session {
            builder = builder.extension(session);
        }
        let response = router(pool)
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json = if bytes.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
        };
        (status, json)
    }

    async fn status_of(method: &str, uri: &str) -> StatusCode {
        respond(method, uri, &[], Body::empty()).await.0
    }

    fn multipart_body() -> Body {
        Body::from(
            "--xboundary\r\n\
             Content-Disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\n\
             Content-Type: text/plain\r\n\r\nhello\r\n--xboundary--\r\n",
        )
    }

    const MP: &[(&str, &str)] = &[("content-type", "multipart/form-data; boundary=xboundary")];
    const JSON: &[(&str, &str)] = &[("content-type", "application/json")];

    fn test_session() -> shared::session::Session {
        shared::session::Session {
            token: "u2b-test-token".to_string(),
            person_unique: "tester@u2b@P".to_string(),
            created_at: chrono::Utc::now().naive_utc(),
            expires_at: (chrono::Utc::now() + chrono::Duration::hours(1)).naive_utc(),
        }
    }

    // upload/with/url 已由 501 桩升级为真实现（shared::netguard SSRF 防护 +
    // u2_att_store_new 落盘）。契约：缺 url 400；私网/环回目标在发起请求前被拒 400。
    #[tokio::test]
    async fn u2b_upload_with_url_requires_url() {
        let response = router(mock_pool())
            .oneshot(
                Request::builder()
                    .uri("/processplatform/assemble/surface/attachment/upload/with/url")
                    .method("POST")
                    .header("content-type", "application/json")
                    .extension(test_session())
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn u2b_upload_with_url_rejects_private_target() {
        let response = router(mock_pool())
            .oneshot(
                Request::builder()
                    .uri("/processplatform/assemble/surface/attachment/upload/with/url")
                    .method("POST")
                    .header("content-type", "application/json")
                    .extension(test_session())
                    .body(Body::from(
                        r#"{"url":"http://169.254.169.254/latest/meta-data"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    // 鈹€鈹€ 杞崲/棰勮/鍙戠エ/URL/鎵撳寘鏃忥細鏃犲紩鎿?鈫?绮剧‘ 501锛堜笉瑙︾ DB 鍗冲彲鏂█锛?鈹€鈹€

    #[tokio::test]
    async fn u2b_engineless_endpoints_return_exact_501() {
        // 渲染族已全部真实现（docToWord/htmlToPdf/previewPdf/previewImage/
        // htmlToImage-ab_glyph 光栅化），无 engine-less 501 残留；保留用例骨架
        // 断言空列表恒过，作为「501 面清零」的显式契约。
        let cases: Vec<(&str, String)> = vec![];
        for (method, path) in cases {
            assert_eq!(
                status_of(method, &path).await,
                StatusCode::NOT_IMPLEMENTED,
                "engine-less endpoint must answer exact 501: {path}"
            );
        }
    }

    // invoice 族已由 capability 桩升级为真实现（62fdf48d：require_owner 门禁 +
    // x_general_invoice 查询），不再属于"精确 501"契约；仅断言路由可达
    // （无 DB/session 时为 500，但绝不能退回 404）。
    #[tokio::test]
    async fn u2b_invoice_endpoints_are_real_routes_not_stubs() {
        let b = "/processplatform/assemble/surface/attachment";
        let cases: Vec<(&str, String)> = vec![
            (
                "GET",
                format!("{b}/invoice/f-1/joborworkorworkcompleted/w-1"),
            ),
            (
                "GET",
                format!("{b}/download/invoice/f-1/joborworkorworkcompleted/w-1"),
            ),
        ];
        for (method, path) in cases {
            assert_ne!(
                status_of(method, &path).await,
                StatusCode::NOT_FOUND,
                "invoice route missing after stub replacement: {method} {path}"
            );
        }
    }

    // docToWord 已真实现（CFB 包 HTML → 附件落盘）：缺参数 fail loud 400
    #[tokio::test]
    async fn u2b_doc_to_word_requires_params() {
        let response = router(mock_pool())
            .oneshot(
                Request::builder()
                    .uri("/processplatform/assemble/surface/attachment/doc/to/word/work/w-1")
                    .method("POST")
                    .header("content-type", "application/json")
                    .extension(test_session())
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    // preview pdf：无 DB 时 handler 内查询失败 500，但绝不退回 404（可达性）
    #[tokio::test]
    async fn u2b_preview_pdf_is_real_route_not_stub() {
        let (status, _) = respond(
            "GET",
            "/processplatform/assemble/surface/attachment/att-1/preview/pdf",
            &[],
            Body::empty(),
        )
        .await;
        assert_ne!(status, StatusCode::NOT_FOUND);
    }

    // html/to/image 已真实现：可达性（无 DB 时 500，绝不退回 404）
    #[tokio::test]
    async fn u2b_html_to_image_is_real_route_not_stub() {
        let (status, _) = respond(
            "POST",
            "/processplatform/assemble/surface/attachment/html/to/image",
            &[],
            Body::empty(),
        )
        .await;
        assert_ne!(status, StatusCode::NOT_FOUND);
    }

    // 鈹€鈹€ 涓婁紶鏃忚矾鐢卞彲杈撅紙session extension 缂哄け 鈫?handler 鍐?pool/session 鎻愬彇澶辫触 鈫?500锛?鈹€鈹€

    #[tokio::test]
    async fn u2b_multipart_upload_routes_reachable() {
        let b = "/processplatform/assemble/surface/attachment";
        // 上传族写面已收会话门：无会话在 pool.get() 之前即 401（不再 500）。
        // batch/upload/manage 仍走 admin 门但 handler 在门后才触库，离线仍 500。
        for (method, path, want) in [
            (
                "POST",
                &format!("{b}/upload/work/w-1"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                "POST",
                &format!("{b}/upload/work/w-1/callback/cb-1"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                "POST",
                &format!("{b}/upload/workcompleted/wc-1"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                "PUT",
                &format!("{b}/upload/work/w-1/save/as/name.txt"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                "POST",
                &format!("{b}/upload/work/w-1/save/as/name.txt/mockputtopost"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                "POST",
                &format!("{b}/v2/upload/workorworkcompleted/either-1"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                "POST",
                &format!("{b}/batch/upload/manage"),
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        ] {
            assert_eq!(
                respond(method, path, MP, multipart_body()).await.0,
                want,
                "multipart upload route failed: {path}"
            );
        }
    }

    #[tokio::test]
    async fn u2b_base64_upload_route_reachable() {
        let path = "/processplatform/assemble/surface/attachment/v2/upload/workorworkcompleted/either-1/base64";
        let (status, _) = respond(
            "POST",
            path,
            JSON,
            Body::from(r#"{"fileName":"a.txt","fileBase64":"aGVsbG8="}"#),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "base64 upload route unreachable"
        );
    }

    // ── t227：附件上传族按 work/workCompleted 归属收门（跨用户越权反证） ──────

    #[tokio::test]
    async fn t227_attachment_upload_requires_work_actor() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        for t in ["PP_C_WORK", "PP_C_WORKCOMPLETED"] {
            client
                .execute(&format!("DELETE FROM {t} WHERE xid LIKE 't227-%'"), &[])
                .await
                .unwrap();
        }
        client
            .execute(
                "INSERT INTO PP_C_WORK (id, xid, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\") \
                 VALUES ('t227-w-a', 't227-w-a', 't227-owner@u2@P', '2026-06-01 00:00:00', '2026-06-01 00:00:00') \
                 ON CONFLICT (id) DO UPDATE SET \"xcreatorPerson\" = EXCLUDED.\"xcreatorPerson\"",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO PP_C_WORKCOMPLETED (id, xid, \"xcreatorPerson\", \"xupdateTime\") \
                 VALUES ('t227-wc-a', 't227-wc-a', 't227-owner@u2@P', '2026-06-01 00:00:00') \
                 ON CONFLICT (id) DO UPDATE SET \"xcreatorPerson\" = EXCLUDED.\"xcreatorPerson\"",
                &[],
            )
            .await
            .unwrap();
        drop(client);

        let client = pool.get().await.unwrap();
        client.execute("UPDATE PP_C_WORK SET \"xcreatorPerson\" = 't227-owner@u2@P' WHERE xid = 't227-w-a'", &[]).await.unwrap();
        client.execute("UPDATE PP_C_WORKCOMPLETED SET \"xcreatorPerson\" = 't227-owner@u2@P' WHERE xid = 't227-wc-a'", &[]).await.unwrap();
        drop(client);
        let owner = shared::testing::test_session("t227-owner@u2@P");
        let other = shared::testing::test_session("t227-other@u2@P");
        let b = "/processplatform/assemble/surface/attachment";
        let mp_cases = [
            ("POST", format!("{b}/upload/work/t227-w-a")),
            ("POST", format!("{b}/upload/work/t227-w-a/callback/cb-1")),
            ("POST", format!("{b}/upload/workcompleted/t227-wc-a")),
            ("PUT", format!("{b}/upload/work/t227-w-a/save/as/name.txt")),
            (
                "POST",
                format!("{b}/upload/work/t227-w-a/save/as/name.txt/mockputtopost"),
            ),
            (
                "POST",
                format!("{b}/v2/upload/workorworkcompleted/t227-w-a"),
            ),
        ];
        for (method, uri) in &mp_cases {
            let (status, _) = respond_as(
                pool.clone(),
                Some(other.clone()),
                method,
                uri,
                MP,
                multipart_body(),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "他人 work 必须 403：{method} {uri}"
            );
            let (status, _) = respond_as(
                pool.clone(),
                Some(owner.clone()),
                method,
                uri,
                MP,
                multipart_body(),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "属主应过门后正常落库：{method} {uri}"
            );
        }
        let b64 = format!("{b}/v2/upload/workorworkcompleted/t227-w-a/base64");
        let body = r#"{"fileName":"a.txt","fileBase64":"aGVsbG8="}"#;
        let (status, _) = respond_as(
            pool.clone(),
            Some(other.clone()),
            "POST",
            &b64,
            JSON,
            Body::from(body),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "他人 work 的 base64 上传必须 403"
        );
        let (status, _) = respond_as(
            pool.clone(),
            Some(owner.clone()),
            "POST",
            &b64,
            JSON,
            Body::from(body),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "属主 base64 上传应过门后正常落库");
        // 清理本用例写入的附件元数据。
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM \"pp_c_attachment\" WHERE xwork LIKE 't227-%'",
            "DELETE FROM \"pp_c_attachment\" WHERE \"xworkCompleted\" LIKE 't227-%'",
        ] {
            let _ = client.execute(sql, &[]).await;
        }
    }

    // ── t227 F4：旧 keylock 两臂取会话；写臂按持有者（xperson）判定 ───────────

    #[tokio::test]
    async fn t227_keylock_legacy_requires_session_and_holder() {
        if !shared::testing::is_db_available().await {
            return;
        }
        use axum::extract::Extension;
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM PP_C_KEYLOCK WHERE xid LIKE 't227-%'", &[])
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO PP_C_KEYLOCK (id, xid, xperson, create_time, update_time) \
                 VALUES ('t227-kl-own', 't227-kl-own', 't227-owner@u2@P', '2026-06-01 00:00:00', 't227-before') \
                 ON CONFLICT (id) DO UPDATE SET xperson = EXCLUDED.xperson, update_time = EXCLUDED.update_time",
                &[],
            )
            .await
            .unwrap();
        drop(client);

        let client = pool.get().await.unwrap();
        client
            .execute(
                "UPDATE PP_C_KEYLOCK SET xperson = 't227-owner@u2@P' WHERE xid = 't227-kl-own'",
                &[],
            )
            .await
            .unwrap();
        drop(client);
        let owner = shared::testing::test_session("t227-owner@u2@P");
        let id = "t227-kl-own".to_string();
        let res = crate::keylock::keylock_lock(
            Extension(pool.clone()),
            None,
            axum::extract::Path(id.clone()),
        )
        .await;
        assert!(
            matches!(res, Err(shared::error::AppError::Unauthorized)),
            "无会话读 keylock 必须 401"
        );
        let res = crate::keylock::keylock_lock_mockputtopost(
            Extension(pool.clone()),
            None,
            axum::extract::Path(id.clone()),
        )
        .await;
        assert!(
            matches!(res, Err(shared::error::AppError::Unauthorized)),
            "无会话写 keylock 必须 401"
        );
        let other = shared::testing::test_session("t227-other@u2@P");
        let res = crate::keylock::keylock_lock_mockputtopost(
            Extension(pool.clone()),
            Some(Extension(other)),
            axum::extract::Path(id.clone()),
        )
        .await;
        assert!(
            matches!(res, Err(shared::error::AppError::Forbidden)),
            "非持有者不得改锁时间"
        );
        let client = pool.get().await.unwrap();
        let untouched: String = client
            .query_one(
                "SELECT update_time FROM PP_C_KEYLOCK WHERE xid = 't227-kl-own'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        drop(client);
        assert_eq!(untouched, "t227-before", "403 之后 UPDATE 不得执行");
        let res = crate::keylock::keylock_lock_mockputtopost(
            Extension(pool.clone()),
            Some(Extension(owner)),
            axum::extract::Path(id),
        )
        .await;
        assert!(res.is_ok(), "持有者应能改锁时间");
    }

    // 鈹€鈹€ 涓嬭浇鏃忚矾鐢卞彲杈?鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

    #[tokio::test]
    async fn u2b_download_routes_reachable() {
        let b = "/processplatform/assemble/surface/attachment";
        // t275：下载/文本/元数据读族现在先过会话门（无会话 401，早于取库）。
        // 旧断言「死池下 503/500 均证明路由可达」恰好是无会话也能到达 blob 读取的反证。
        for path in [
            format!("{b}/download/att-1"),
            format!("{b}/download/att-1/stream"),
            format!("{b}/download/att-1/work/w-1"),
            format!("{b}/download/att-1/work/w-1/stream"),
            format!("{b}/download/att-1/workcompleted/wc-1"),
            format!("{b}/download/att-1/workcompleted/wc-1/stream"),
            format!("{b}/download/work/w-1/att/att-1"),
            format!("{b}/download/transfer/flag/either-1"),
        ] {
            assert_eq!(
                status_of("GET", &path).await,
                StatusCode::UNAUTHORIZED,
                "下载/读族无会话必须 401（先于取库）：{path}"
            );
        }
        // manage 族仍是 admin 档（必选会话扩展）：死池下 503/500 证明路由可达
        for path in [
            format!("{b}/download/att-1/manage"),
            format!("{b}/download/att-1/manage/stream"),
        ] {
            assert!(
                matches!(
                    status_of("GET", &path).await,
                    StatusCode::INTERNAL_SERVER_ERROR | StatusCode::UNAUTHORIZED
                ),
                "manage route failed: {path}"
            );
        }
    }

    #[tokio::test]
    async fn u2b_metadata_read_routes_require_session() {
        // t286：同族 P2 元数据读（available / mockdeletetoget / online info / by work|wc）
        // 必须与下载族同口径：无会话 401，且先于取库（死池不掩盖）。
        let b = "/processplatform/assemble/surface/attachment";
        for path in [
            format!("{b}/att-1/available"),
            format!("{b}/att-1/work/w-1"),
            format!("{b}/att-1/mockdeletetoget"),
            format!("{b}/att-1/online/info"),
            format!("{b}/att-1/work/w-1/mockdeletetoget"),
            format!("{b}/att-1/workcompleted/wc-1/mockdeletetoget"),
        ] {
            assert_eq!(
                status_of("GET", &path).await,
                StatusCode::UNAUTHORIZED,
                "元数据读族无会话必须 401（先于取库）：{path}"
            );
        }
    }

    // 鈹€鈹€ 鍏冩暟鎹鐞嗘棌璺敱鍙揪 鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

    #[tokio::test]
    async fn u2b_metadata_write_routes_reachable() {
        let b = "/processplatform/assemble/surface/attachment";
        for (method, path) in [
            ("DELETE", &format!("{b}/att-1/workcompleted/wc-1")),
            ("PUT", &format!("{b}/update/att-1/work/w-1")),
            ("POST", &format!("{b}/update/att-1/work/w-1")),
            ("POST", &format!("{b}/update/att-1/work/w-1/callback/cb-1")),
            ("POST", &format!("{b}/update/att-1/work/w-1/mockputtopost")),
            ("PUT", &format!("{b}/update/content/att-1/work/w-1")),
            (
                "POST",
                &format!("{b}/update/content/att-1/work/w-1/mockputtopost"),
            ),
            ("PUT", &format!("{b}/edit/att-1/work/w-1")),
            ("POST", &format!("{b}/edit/att-1/work/w-1/mockputtopost")),
            ("PUT", &format!("{b}/edit/att-1/work/w-1/text")),
            (
                "POST",
                &format!("{b}/edit/att-1/work/w-1/text/mockputtopost"),
            ),
            ("POST", &format!("{b}/copy/work/w-1")),
            ("POST", &format!("{b}/copy/work/w-1/soft")),
            ("POST", &format!("{b}/copy/workcompleted/wc-1")),
            ("POST", &format!("{b}/copy/workcompleted/wc-1/soft")),
            ("POST", &format!("{b}/batch/delete/manage")),
            ("POST", &format!("{b}/batch/update/manage")),
            ("GET", &format!("{b}/att-1/work/w-1/change/ordernumber/3")),
            ("GET", &format!("{b}/att-1/work/w-1/change/site/new-site")),
        ] {
            let needs_json = method == "PUT" || method == "POST";
            let (headers, body) = if needs_json {
                (JSON, Body::from("{}"))
            } else {
                (&[][..], Body::empty())
            };
            assert_eq!(
                respond(method, path, headers, body).await.0,
                StatusCode::INTERNAL_SERVER_ERROR,
                "metadata route failed: {path}"
            );
        }
    }

    #[tokio::test]
    async fn u2b_online_info_and_mockdelete_routes_reachable() {
        let b = "/processplatform/assemble/surface/attachment";
        for path in [
            format!("{b}/att-1/online/info"),
            format!("{b}/att-1/work/w-1/mockdeletetoget"),
            format!("{b}/att-1/workcompleted/wc-1/mockdeletetoget"),
        ] {
            assert_ne!(
                status_of("GET", &path).await,
                StatusCode::NOT_FOUND,
                "route missing: {path}"
            );
        }
    }

    // 鈹€鈹€ BlobStorage 鎺ュ叆鐐瑰崟鍏冪骇琛屼负锛欶S 鍥炶鎴愬姛 / DB 鍗犱綅 fail loud 鈹€鈹€鈹€鈹€鈹€鈹€

    fn fs_backend(tag: &str) -> FsBlobStorage {
        let dir = std::env::temp_dir().join(format!("oa4rust_u2b_{tag}_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        FsBlobStorage::new(dir)
    }

    #[tokio::test]
    async fn u2b_fs_backend_persists_upload_roundtrip() {
        let storage = fs_backend("ok");
        crate::u2_att_persist_verified(&storage, "attachment/a-1/f.bin", b"payload")
            .await
            .unwrap();
        assert_eq!(
            storage.get("attachment/a-1/f.bin").await.unwrap(),
            b"payload".to_vec(),
            "FS backend must persist uploaded bytes verbatim"
        );
    }

    #[tokio::test]
    async fn u2b_db_placeholder_backend_fails_loud_as_not_implemented() {
        // 绾㈢嚎锛欴bBlobStorage.put 鏄?no-op 鈥斺€?鑻ョ収甯?success 鍗?涓婁紶鍋囨垚鍔?銆?
        // 濂戠害锛氬洖璇绘牎楠屽繀椤绘妸杩欑鎯呭喌鏄犲皠涓烘樉寮?NotImplemented锛圚TTP 501锛夈€?
        let storage = DbBlobStorage;
        let err = crate::u2_att_persist_verified(&storage, "attachment/a-1/f.bin", b"x")
            .await
            .unwrap_err();
        assert!(
            matches!(err, shared::error::AppError::NotImplemented),
            "DB placeholder backend must fail loud with NotImplemented, got {err:?}"
        );
    }

    #[tokio::test]
    async fn u2b_blob_key_rejects_traversal_and_empty_names() {
        use crate::u2_att_blob_key;
        assert!(u2_att_blob_key("a-1", "../escape.txt").is_ok()); // 鍒嗛殧绗﹁鍓ョ涓?_
        let key = u2_att_blob_key("a-1", "../escape.txt").unwrap();
        assert!(
            !key.contains(".."),
            "key must not contain traversal components: {key}"
        );
        assert!(u2_att_blob_key("a-1", "").is_err());
        assert!(u2_att_blob_key("a-1", "   ").is_err());
        assert_eq!(
            u2_att_blob_key("a-1", "dir/nested.txt").unwrap(),
            "attachment/a-1/dir_nested.txt"
        );
    }

    // 鈹€鈹€ 鏃?2锛歞ata work/workcompleted pathN 褰㈢姸鍏冪粍鎻愬彇濂戠害 鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€鈹€

    #[tokio::test]
    async fn u2r_data_work_pathn_legacy_shape_extraction_contract() {
        // 鏂█ 500锛堣€岄潪 400/404锛夎瘉鏄庯細褰㈢姸璺敱瀛樺湪涓?N 鍏冪粍 Path 鎻愬彇鍣ㄥ尮閰嶃€?
        // 四轮 R4-10：本族 8 格里 5 格是 mock* 别名写，现已加归属门。
        // 门在 Path 提取之后、`pool.get()` 之前，所以「形状契约」仍成立，只是读数
        // 从 500（无库时触库失败）换成 401（无会话被门拦）——两者都排除 400/404。
        // t99：9 把只读 handler 也补了会话门，8 格现在全部被门拦在 `pool.get()` 之前，
        // 逐格点名期望码：别名格与只读格都必须 401。
        let base = "/processplatform/assemble/surface/data/work";
        for (method, path, expect) in [
            ("GET", &format!("{base}/w-1/p0"), StatusCode::UNAUTHORIZED),
            (
                "GET",
                &format!("{base}/w-1/p0/p1/p2/p3"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                "GET",
                &format!("{base}/w-1/p0/p1/p2/p3/p4/p5/p6/p7"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                "GET",
                &format!("{base}/w-1/p0/mockdeletetoget"),
                StatusCode::UNAUTHORIZED,
            ),
            ("PUT", &format!("{base}/w-1/p0"), StatusCode::UNAUTHORIZED),
            (
                "PUT",
                &format!("{base}/w-1/p0/p1/p2"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                "POST",
                &format!("{base}/w-1/p0/p1/mockputtopost"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                "DELETE",
                &format!("{base}/w-1/p0/p1/p2"),
                StatusCode::UNAUTHORIZED,
            ),
        ] {
            assert_eq!(
                status_of(method, path).await,
                expect,
                "work pathN tuple extraction failed: {path}"
            );
        }
    }

    #[tokio::test]
    async fn u2r_data_workcompleted_pathn_legacy_shape_extraction_contract() {
        let base = "/processplatform/assemble/surface/data/workcompleted";
        for (method, path) in [
            ("GET", &format!("{base}/wc-1/p0")),
            ("GET", &format!("{base}/wc-1/p0/p1/p2/p3/p4/p5/p6/p7")),
        ] {
            let status = status_of(method, path).await;
            assert!(
                matches!(
                    status,
                    StatusCode::UNAUTHORIZED | StatusCode::SERVICE_UNAVAILABLE
                ),
                "workcompleted pathN tuple extraction failed: {path} => {status}"
            );
        }
        // 第十一批：PUT 档与 POST 档都由同一把 `*_mockputtopost` handler 承担（routes.rs 把
        // `put(...)` 与 `post(...)` 双双注册到它），加门后这两档在读 SQL 之前就 401；
        // GET 形状别名 `/workcompleted/mockputtopost/{id}` 同属 csrf/`requires_admin` 双盲区，
        // 一并逐格点名，避免「路由丢失」与「门被摘掉」都读成绿。
        for (method, path) in [
            ("PUT", &format!("{base}/wc-1/p0/p1")),
            ("POST", &format!("{base}/wc-1/p0/mockputtopost")),
            ("GET", &format!("{base}/mockputtopost/wc-1")),
        ] {
            assert_eq!(
                status_of(method, path).await,
                StatusCode::UNAUTHORIZED,
                "workcompleted 写别名档应被会话门挡在 SQL 之前: {method} {path}"
            );
        }
    }

    #[tokio::test]
    async fn u2r_data_pathn_legacy_literal_routes_still_guarded() {
        // 鍥炲綊淇濇姢锛氭棫瀛楅潰閲忛鏍?URI 涓嶅洜鏂板 褰㈢姸璺敱鑰屾秷澶憋紙tests_generated 鍙ｅ緞 !=404锛?
        let base = "/processplatform/assemble/surface/data";
        for (method, path) in [
            ("GET", &format!("{base}/work/path0/test-id")),
            ("GET", &format!("{base}/work/path0/path1/test-id")),
            ("GET", &format!("{base}/workcompleted/path0/test-id")),
        ] {
            assert_ne!(
                status_of(method, path).await,
                StatusCode::NOT_FOUND,
                "legacy literal route lost: {path}"
            );
        }
    }
}

// ════════════ plan002 U2-c：POST filter 族真缺失闭合回归保护 ════════════
#[cfg(test)]
mod u2c_tests {
    use crate::router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    async fn status_of(method: &str, uri: &str) -> StatusCode {
        router(shared::testing::mock_pool())
            .oneshot(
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

    async fn status_json(method: &str, uri: &str, body: serde_json::Value) -> StatusCode {
        router(shared::testing::mock_pool())
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .method(method)
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap()
            .status()
    }

    const BASE: &str = "/processplatform/assemble/surface";

    // ── 路由可达性：500 = 路由存在 + 提取器匹配（session 缺失先于 DB 失败） ──

    #[tokio::test]
    async fn u2c_snap_manage_filter_routes_reachable() {
        for path in [
            "/snap/list/filter/1/size/20/manage",
            "/snap/list/paging/2/size/30/application/app-1/filter/manage",
            "/snap/list/snap-1/next/20/filter/manage",
            "/snap/list/snap-1/prev/20/filter/manage",
        ] {
            assert_eq!(
                status_of("POST", &format!("{}{}", BASE, path)).await,
                StatusCode::INTERNAL_SERVER_ERROR,
                "snap manage filter route failed: {}",
                path
            );
        }
    }

    #[tokio::test]
    async fn u2c_attribute_post_variants_reachable() {
        for path in [
            "/read/filter/attribute/filter",
            "/readcompleted/filter/attribute/filter",
            "/task/filter/attribute/filter",
            "/taskcompleted/filter/attribute/filter",
            "/review/filter/attribute",
        ] {
            assert_eq!(
                status_of("POST", &format!("{}{}", BASE, path)).await,
                StatusCode::INTERNAL_SERVER_ERROR,
                "attribute POST route failed: {}",
                path
            );
        }
    }

    #[tokio::test]
    async fn u2c_review_search_route_reachable() {
        assert_eq!(
            status_of("POST", &format!("{}/review/v2/search", BASE)).await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2c_review_create_entry_get_and_route_list_post_reachable() {
        // 契约精确形状：GET /review/filter/create/entry（此前仅漂移的 POST 绑定）
        let status = status_of("GET", &format!("{}/review/filter/create/entry", BASE)).await;
        assert_ne!(status, StatusCode::NOT_FOUND);
        assert_ne!(status, StatusCode::BAD_REQUEST);
        // 契约 POST /route/list/mockputtopost（此前仅有漂移的 GET 绑定）
        let status = status_of("POST", &format!("{}/route/list/mockputtopost", BASE)).await;
        assert_ne!(status, StatusCode::NOT_FOUND);
        assert_ne!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn u2c_draft_keylock_write_verb_routes_reachable() {
        // draft/keylock 写面已收会话门：带合法 JSON body（避免 Json 提取先于门而 415），
        // 无会话应 401（门在 pool.get() 之前，离线可证）。
        for (method, path) in [
            ("PUT", "/draft"),
            ("POST", "/draft/mockputtopost"),
            ("PUT", "/keylock/lock"),
            ("POST", "/keylock/lock/mockputtopost"),
        ] {
            assert_eq!(
                status_json(method, &format!("{}{}", BASE, path), serde_json::json!({})).await,
                StatusCode::UNAUTHORIZED,
                "write route failed: {} {}",
                method,
                path
            );
        }
    }

    #[tokio::test]
    async fn u2c_serialnumber_create_and_legacy_shape_generate_reachable() {
        assert_eq!(
            status_of("POST", &format!("{}/serialnumber", BASE)).await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        // 契约精确形状（此前 Rust 侧为漂移的字面量路径 /generate/process/name/name/serial/{id}）
        let status = status_of(
            "POST",
            &format!(
                "{}/serialnumber/generate/process/pr-1/name/serial-1/serial",
                BASE
            ),
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[tokio::test]
    async fn u2c_handover_post_openapi_get_reachable() {
        assert_eq!(
            status_of("POST", &format!("{}/handover", BASE)).await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        // openapi 不触 DB/session：应真实 200 并返回描述符
        assert_eq!(
            status_of("GET", &format!("{}/openapi", BASE)).await,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn u2c_work_v3_retract_and_shift_time_post_routes_reachable() {
        // work/v3/retract 已收会话门：带合法 JSON body（retractTaskList 缺省会 422），
        // 无会话应 401（门在 pool.get() 之前，离线可证）。
        assert_eq!(
            status_json(
                "POST",
                &format!("{}/work/v3/retract", BASE),
                serde_json::json!({"retractTaskList": []})
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of("POST", &format!("{}/workcompleted/shift/time", BASE)).await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn u2c_snap_upload_download_routes_reachable() {
        assert_eq!(
            status_of("POST", &format!("{}/snap/upload", BASE)).await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_ne!(
            status_of("GET", &format!("{}/snap/snap-1/download", BASE)).await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn u2c_attachment_ext_download_routes_reachable() {
        // 形状残差：{fileName}.{ext} 单段双参数受 matchit 限制，以 {fileName} 承载 name.ext
        for path in [
            "/attachment/download/att-1/work/work-1/stream/report.pdf",
            "/attachment/download/att-1/work/work-1/report.pdf",
            "/attachment/download/att-1/workcompleted/wc-1/stream/data.xlsx",
            "/attachment/download/att-1/workcompleted/wc-1/data.xlsx",
        ] {
            let status = status_of("GET", &format!("{}{}", BASE, path)).await;
            assert_ne!(status, StatusCode::NOT_FOUND, "route missing: {}", path);
            assert_ne!(
                status,
                StatusCode::BAD_REQUEST,
                "extractor mismatch: {}",
                path
            );
        }
    }

    #[tokio::test]
    async fn u2c_same_path_multi_method_merge_survives() {
        // 同一路径既有 GET 又新增 PUT/POST 的合并注册不得互相覆盖
        let cases: Vec<(&str, &str)> = vec![
            ("PUT", "/keylock/lock"),
            ("POST", "/keylock/lock/mockputtopost"),
            ("POST", "/work/v3/retract"),
            ("GET", "/review/filter/attribute"),
            ("POST", "/review/filter/attribute"),
        ];
        for (method, path) in cases {
            let status = status_of(method, &format!("{}{}", BASE, path)).await;
            assert_ne!(
                status,
                StatusCode::METHOD_NOT_ALLOWED,
                "method merge lost: {} {}",
                method,
                path
            );
        }
    }

    // ── 纯函数契约：注入防护 / 分页钳制 / 参数化构建器 ─────────────────────

    #[test]
    fn u2c_like_pattern_escapes_wildcard_injection() {
        use crate::u2_like_pattern;
        // 业务动机：% _ 是 LIKE 通配符、\ 是转义符——不转义则 '%%' 可拖库
        assert_eq!(u2_like_pattern("abc"), "%abc%");
        assert_eq!(u2_like_pattern("50%"), "%50\\%%");
        assert_eq!(u2_like_pattern("a_b"), "%a\\_b%");
        assert_eq!(u2_like_pattern("a\\b"), "%a\\\\b%");
        assert_eq!(u2_like_pattern("%_'\\x"), "%\\%\\_'\\\\x%");
    }

    #[test]
    fn u2c_paging_adjust_rejects_out_of_range_size() {
        use crate::{u2_adjust_page, u2_adjust_size};
        assert_eq!(u2_adjust_page(0), 1);
        assert_eq!(u2_adjust_page(-5), 1);
        assert_eq!(u2_adjust_page(3), 3);
        // O17 B1：超限不再静默钳位，直接 400
        assert!(u2_adjust_size(0).is_err());
        assert!(u2_adjust_size(999_999).is_err(), "超大 size 必须 400");
        assert!(u2_adjust_size(-1).is_err());
        assert_eq!(u2_adjust_size(200).unwrap(), 200);
    }

    #[test]
    fn u2c_filter_sql_builder_parameterizes_all_user_input() {
        use crate::U2FilterSql;
        let mut fs = U2FilterSql::default();
        fs.push_eq("xperson", "zhang@x");
        fs.push_in("xapplication", &["app-1".to_string(), "app-2".to_string()]);
        fs.push_key_ilike(&["xtitle", "xserial"], "100%_");
        // 所有用户值必须走占位符，不得内联进 SQL 文本
        let where_clause = fs.where_sql();
        assert_eq!(
            where_clause,
            "xperson = $1 AND \"xapplication\" IN ($2, $3) AND (xtitle ILIKE $4 OR xserial ILIKE $5)"
        );
        assert_eq!(fs.params.len(), 5);
        assert_eq!(fs.params[3], "%100\\%\\_%", "ILIKE pattern 需转义通配符");
        // 空条件退化为恒真（与既有 handler WHERE 1=1 惯例一致）
        let empty = U2FilterSql::default();
        assert_eq!(empty.where_sql(), "1=1");
    }

    #[test]
    fn u2c_paged_result_carries_total_in_action_result_count() {
        use crate::u2_paged_result;
        let data = vec![
            serde_json::json!({"id": "a"}),
            serde_json::json!({"id": "b"}),
        ];
        let result = u2_paged_result(data, 57);
        assert_eq!(
            result.0.count,
            Some(57),
            "分页 total 必须写入 ActionResult.count"
        );
        assert_eq!(result.0.r#type.as_deref(), Some("success"));
        let body = result.0.data.unwrap();
        assert_eq!(body["count"], 57, "data.count 与 total 一致");
        assert_eq!(body["data"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn u2c_normalized_registrations_have_no_duplicate_method_path() {
        // 防通配冲突守卫：routes.rs 中任意 (method, {x}→{} 归一化路径) 只允许出现一次，
        // 否则 axum Router 构建期会 panic（服务无法启动）。
        let src = include_str!("routes.rs");
        let mut seen = std::collections::HashSet::new();
        let mut duplicates = Vec::new();
        let marker = ".route(\"";
        let mut idx = 0usize;
        while let Some(rel) = src[idx..].find(marker) {
            let start = idx + rel + marker.len();
            let Some(end) = src[start..].find('"') else {
                break;
            };
            let raw_path = &src[start..start + end];
            let boundary = src[start..]
                .find(".route(")
                .map(|r| start + r)
                .unwrap_or(src.len());
            let window = &src[start..boundary];
            let method = ["get(", "post(", "put(", "delete("]
                .iter()
                .find_map(|t| window.contains(t).then_some(t.trim_end_matches('(')))
                .map(str::to_string);
            if let Some(m) = method {
                let normalized = raw_path
                    .split('/')
                    .map(|seg| {
                        if seg.starts_with('{') && seg.ends_with('}') {
                            "{}"
                        } else {
                            seg
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("/");
                let key = format!("{} {}", m.to_uppercase(), normalized);
                if !seen.insert(key.clone()) {
                    duplicates.push(key);
                }
            }
            idx = start;
        }
        assert!(
            duplicates.is_empty(),
            "归一化后重复注册（将导致路由 panic）: {:?}",
            duplicates
        );
    }

    #[tokio::test]
    async fn u2c_openapi_descriptor_reflects_real_registrations() {
        use crate::{openapi_get, u2_collect_routes};
        // 描述符必须来自 routes.rs 实际扫描而非硬编码清单
        let routes = u2_collect_routes(include_str!("routes.rs"));
        let upload = routes
            .get(&format!("{}/snap/upload", BASE))
            .expect("snap/upload must be listed");
        assert!(upload.contains(&"post".to_string()));
        assert!(routes.contains_key(&format!("{}/keylock/lock", BASE)));

        let response = openapi_get().await.unwrap().0;
        assert_eq!(response.r#type.as_deref(), Some("success"));
        let body = response.data.expect("openapi data required");
        assert_eq!(body["openapi"], "3.0.3");
        assert!(body["paths"][&format!("{}/review/v2/search", BASE)]["post"].is_object());
        assert!(body["paths"][&format!("{}/openapi", BASE)]["get"].is_object());
    }

    // 优化二轮 46：snap 列表分页 offset 原为 page*size（跳过首页）→ 修为 (page-1)*size。
    #[test]
    fn snap_limit_offset_is_one_based() {
        // page=1 必须 offset=0（修复前为 size，整页被跳过）
        assert_eq!(crate::u2_snap_limit_offset(1, 20), (20, 0));
        // page=2 → offset=一页
        assert_eq!(crate::u2_snap_limit_offset(2, 20), (20, 20));
        assert_eq!(crate::u2_snap_limit_offset(3, 50), (50, 100));
        // page<=0 兜底 offset=0
        assert_eq!(crate::u2_snap_limit_offset(0, 20), (20, 0));
        assert_eq!(crate::u2_snap_limit_offset(-5, 20), (20, 0));
        // size 夹到 1..=500
        assert_eq!(crate::u2_snap_limit_offset(2, 0), (1, 1));
        assert_eq!(crate::u2_snap_limit_offset(1, 9999), (500, 0));
    }

    // ── t54：服务端分页 count 必须是真实总数，不是当前页行数 ──────────────

    async fn call_json(
        pool: deadpool_postgres::Pool,
        method: &str,
        uri: &str,
        session: Option<shared::session::Session>,
    ) -> (StatusCode, serde_json::Value) {
        let mut app = router(pool);
        if let Some(sess) = session {
            app = app.layer(axum::extract::Extension(sess));
        }
        let response = app
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .method(method)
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

    async fn call_json_body(
        pool: deadpool_postgres::Pool,
        method: &str,
        uri: &str,
        session: Option<shared::session::Session>,
        body: serde_json::Value,
    ) -> (StatusCode, serde_json::Value) {
        let mut app = router(pool);
        if let Some(sess) = session {
            app = app.layer(axum::extract::Extension(sess));
        }
        let response = app
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .method(method)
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

    fn ids_of(body: &serde_json::Value) -> Vec<String> {
        body["data"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .map(|r| r["id"].as_str().unwrap_or_default().to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn assigned_work_is_consumed_by_todo_done_history_and_retract() {
        use axum::{Extension, Json, extract::Path};
        use processplatform_service_processing as processing;
        use serde_json::json;
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        let applicant = uuid::Uuid::new_v4().to_string();
        let reviewer = uuid::Uuid::new_v4().to_string();
        let base = "/processplatform/assemble/surface";
        let actor = |login: &str| Some(shared::testing::test_session(login));
        client.execute(
            "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) VALUES ($1, $1, $1, '', false)",
            &[&reviewer],
        ).await.unwrap();
        client
            .execute(
                "INSERT INTO x_process_definition (id, name, status) VALUES ($1, $1, 'enabled')",
                &[&applicant],
            )
            .await
            .unwrap();
        let started = processing::u2::work_create(Extension(pool.clone()), actor(&applicant).map(Extension),
            Json(json!({"process":applicant,"title":"审批流转验收","approver":reviewer,"formData":{"reason":"申请"}})),
        ).await.unwrap().0.data.unwrap();
        let task = started["taskId"].as_str().unwrap();
        let work = started["id"].as_str().unwrap();
        let todo = format!("{base}/task/list/my/paging/1/size/20");
        let (_, inbox) = call_json(pool.clone(), "GET", &todo, actor(&reviewer)).await;
        assert_eq!(ids_of(&inbox), vec![task]);
        let returned = processing::work_v2_id_rollback(
            Extension(pool.clone()),
            actor(&reviewer).map(Extension),
            Path(work.to_owned()),
            Some(Json(json!({"reason":"补充附件"}))),
        )
        .await
        .unwrap()
        .0
        .data
        .unwrap();
        let revision = returned["newTaskId"].as_str().unwrap();
        let (_, inbox) = call_json(pool.clone(), "GET", &todo, actor(&applicant)).await;
        assert_eq!(ids_of(&inbox), vec![revision]);
        let (_, done) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/taskcompleted/list/my/paging/1/size/20"),
            actor(&reviewer),
        )
        .await;
        assert_eq!(done["data"][0]["taskStatus"], "returned");
        assert_eq!(done["data"][0]["job"], work);
        let (_, result) = call_json_body(
            pool.clone(),
            "POST",
            &format!("{base}/work/v3/retract"),
            actor(&applicant),
            json!({"retractTaskList":[revision]}),
        )
        .await;
        assert_eq!(result["data"]["retracted"], 1);
        let (_, inbox) = call_json(pool.clone(), "GET", &todo, actor(&applicant)).await;
        assert_eq!(inbox["count"], 0);
        let (_, history) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/worklog/list/workorworkcompleted/{work}"),
            actor(&applicant),
        )
        .await;
        assert_eq!(history["data"][0]["action"], "撤回");
        assert_eq!(history["data"][1]["content"], "补充附件");
        assert_eq!(history["data"][2]["action"], "提交申请");
        let (_, mine) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/work/list/my/paging/1/size/20"),
            actor(&applicant),
        )
        .await;
        assert_eq!(mine["data"][0]["workStatus"], "retracted");
        for statement in [
            "DELETE FROM x_record WHERE work_id=$1",
            "DELETE FROM pp_c_taskcompleted WHERE xjob=$1",
            "DELETE FROM x_data WHERE scope='work' AND bundle=$1",
            "DELETE FROM x_task WHERE work=$1",
            "DELETE FROM x_work WHERE id=$1",
        ] {
            client.execute(statement, &[&work]).await.unwrap();
        }
        client
            .execute("DELETE FROM auth_person WHERE id=$1", &[&reviewer])
            .await
            .unwrap();
        client
            .execute(
                "DELETE FROM x_process_definition WHERE id=$1",
                &[&applicant],
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn task_my_paging_count_is_real_total_not_page_len_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let person = "t54-task-person@u2@P";
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM x_task WHERE id LIKE 't54-task-%'", &[])
            .await
            .unwrap();
        for i in 0..7i64 {
            client
                .execute(
                    "INSERT INTO x_task (id, work, title, person, task_status, create_time) \
                     VALUES ($1,$2,$3,$4,'active', NOW() - $5::text::interval)",
                    &[
                        &format!("t54-task-{i}"),
                        &format!("t54-work-{i}"),
                        &format!("t54 待办 {i}"),
                        &person,
                        &format!("{i} minutes"),
                    ],
                )
                .await
                .unwrap();
        }
        let expected: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM x_task WHERE deleted_at IS NULL \
                 AND task_status IN ('active','pending','processing') AND person = $1",
                &[&person],
            )
            .await
            .unwrap()
            .get(0);
        drop(client);
        assert!(expected >= 7, "expected {expected}");
        let base = "/processplatform/assemble/surface/task/list/my/paging";
        let (s1, b1) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/1/size/3"),
            Some(shared::testing::test_session(person)),
        )
        .await;
        assert_eq!(s1, StatusCode::OK, "{b1}");
        assert_eq!(b1["count"].as_i64(), Some(expected), "{b1}");
        assert_eq!(ids_of(&b1).len(), 3);
        let (s2, b2) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/2/size/3"),
            Some(shared::testing::test_session(person)),
        )
        .await;
        assert_eq!(s2, StatusCode::OK, "{b2}");
        assert_eq!(b2["count"].as_i64(), Some(expected), "{b2}");
        assert_eq!(ids_of(&b2).len(), 3);
        assert_ne!(ids_of(&b1), ids_of(&b2));
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM x_task WHERE id LIKE 't54-task-%'", &[])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn taskcompleted_my_paging_count_is_real_total_not_page_len_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM PP_C_TASKCOMPLETED WHERE \"xid\" LIKE 't54-done-%'",
                &[],
            )
            .await
            .unwrap();
        for i in 0..6i64 {
            client
                .execute(
                    "INSERT INTO PP_C_TASKCOMPLETED (\"xid\", \"xjob\", \"xtitle\", \"xcreateTime\", \"id\") \
                     VALUES ($1,$2,$3,$4,$5)",
                    &[
                        &format!("t54-done-{i}"),
                        &format!("t54-job-{i}"),
                        &format!("t54 已办 {i}"),
                        &format!("2026-01-01 00:00:0{i}"),
                        &format!("t54-done-row-{i}"),
                    ],
                )
                .await
                .unwrap();
        }
        client
            .execute(
                "UPDATE PP_C_TASKCOMPLETED SET xperson = 't62-done-owner' WHERE \"xid\" LIKE 't54-done-%'",
                &[],
            )
            .await
            .unwrap();
        let expected: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM PP_C_TASKCOMPLETED WHERE xperson = 't62-done-owner'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        drop(client);
        assert!(expected > 3, "expected {expected}");
        let base = "/processplatform/assemble/surface/taskcompleted/list/my/paging";
        let (s1, b1) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/1/size/3"),
            Some(shared::testing::test_session("t62-done-owner")),
        )
        .await;
        assert_eq!(s1, StatusCode::OK, "{b1}");
        assert_eq!(b1["count"].as_i64(), Some(expected), "{b1}");
        assert_eq!(ids_of(&b1).len(), 3);
        let (s2, b2) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/2/size/3"),
            Some(shared::testing::test_session("t62-done-owner")),
        )
        .await;
        assert_eq!(s2, StatusCode::OK, "{b2}");
        assert_eq!(b2["count"].as_i64(), Some(expected), "{b2}");
        assert_eq!(ids_of(&b2).len(), 3);
        assert_ne!(ids_of(&b1), ids_of(&b2));
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM PP_C_TASKCOMPLETED WHERE \"xid\" LIKE 't54-done-%'",
                &[],
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn work_my_paging_count_is_real_total_not_page_len_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM x_work WHERE id LIKE 't54-wk-%'", &[])
            .await
            .unwrap();
        for i in 0..6i64 {
            client
                .execute(
                    "INSERT INTO x_work (id, title, process, application, create_time) \
                     VALUES ($1,$2,'t54-process','t54-app', NOW() - $3::text::interval)",
                    &[
                        &format!("t54-wk-{i}"),
                        &format!("t54 发起 {i}"),
                        &format!("{i} minutes"),
                    ],
                )
                .await
                .unwrap();
        }
        client
            .execute(
                "UPDATE x_work SET creator = 't54-wk-owner' WHERE id LIKE 't54-wk-%'",
                &[],
            )
            .await
            .unwrap();
        let expected: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM x_work WHERE deleted_at IS NULL AND creator = 't54-wk-owner'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        drop(client);
        assert!(expected > 3, "expected {expected}");
        let base = "/processplatform/assemble/surface/work/list/my/paging";
        let (s1, b1) = call_json(
            pool.clone(),
            "POST",
            &format!("{base}/1/size/3"),
            Some(shared::testing::test_session("t54-wk-owner")),
        )
        .await;
        assert_eq!(s1, StatusCode::OK, "{b1}");
        assert_eq!(b1["count"].as_i64(), Some(expected), "{b1}");
        assert_eq!(ids_of(&b1).len(), 3);
        let (s2, b2) = call_json(
            pool.clone(),
            "POST",
            &format!("{base}/2/size/3"),
            Some(shared::testing::test_session("t54-wk-owner")),
        )
        .await;
        assert_eq!(s2, StatusCode::OK, "{b2}");
        assert_eq!(b2["count"].as_i64(), Some(expected), "{b2}");
        assert_eq!(ids_of(&b2).len(), 3);
        assert_ne!(ids_of(&b1), ids_of(&b2));
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM x_work WHERE id LIKE 't54-wk-%'", &[])
            .await
            .unwrap();
    }

    // ── t62：/list/my 读端按会话人员过滤，跨人不可见 ──────────────
    #[tokio::test]
    async fn my_list_endpoints_filter_by_session_person_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM PP_C_TASKCOMPLETED WHERE \"xid\" LIKE 't62-done-%'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute("DELETE FROM x_work WHERE id LIKE 't62-wk-%'", &[])
            .await
            .unwrap();
        for (i, person) in ["e2e_test", "admin"].iter().enumerate() {
            let person = person.to_string();
            for j in 0..3i64 {
                client
                    .execute(
                        "INSERT INTO PP_C_TASKCOMPLETED (\"xid\", \"xjob\", \"xtitle\", \"xcreateTime\", \"id\", xperson) VALUES ($1,$2,$3,$4,$5,$6)",
                        &[
                            &format!("t62-done-{person}-{j}"),
                            &format!("t62-job-{j}"),
                            &format!("t62 已办 {person} {j}"),
                            &format!("2026-02-0{} 00:00:00", i + 1),
                            &format!("t62-done-row-{person}-{j}"),
                            &person,
                        ],
                    )
                    .await
                    .unwrap();
                client
                    .execute(
                        "INSERT INTO x_work (id, title, process, application, create_time, creator) VALUES ($1,$2,'t62-process','t62-app', NOW(), $3)",
                        &[&format!("t62-wk-{person}-{j}"), &format!("t62 发起 {person} {j}"), &person],
                    )
                    .await
                    .unwrap();
            }
        }
        // 无会话一律 401。
        let (s_done, _) = call_json(
            pool.clone(),
            "GET",
            "/processplatform/assemble/surface/taskcompleted/list/my/paging/1/size/3",
            None,
        )
        .await;
        assert_eq!(s_done, StatusCode::UNAUTHORIZED);
        let (s_filter, _) = call_json(
            pool.clone(),
            "POST",
            "/processplatform/assemble/surface/taskcompleted/list/my/filter/1/size/3",
            None,
        )
        .await;
        assert_eq!(s_filter, StatusCode::UNAUTHORIZED);
        let (s_work, _) = call_json(
            pool.clone(),
            "POST",
            "/processplatform/assemble/surface/work/list/my/paging/1/size/3",
            None,
        )
        .await;
        assert_eq!(s_work, StatusCode::UNAUTHORIZED);

        // e2e_test 只能看到自己的行，看不到 admin 的行。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            "/processplatform/assemble/surface/taskcompleted/list/my/paging/1/size/100",
            Some(shared::testing::test_session("e2e_test")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let ids = ids_of(&body);
        assert!(
            ids.iter().any(|id| id.starts_with("t62-done-e2e_test-")),
            "{body}"
        );
        assert!(
            !ids.iter().any(|id| id.starts_with("t62-done-admin-")),
            "{body}"
        );
        let expected: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM PP_C_TASKCOMPLETED WHERE xperson = 'e2e_test'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(body["count"].as_i64(), Some(expected), "{body}");
        let (status, body) = call_json(
            pool.clone(),
            "POST",
            "/processplatform/assemble/surface/work/list/my/paging/1/size/100",
            Some(shared::testing::test_session("e2e_test")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let ids = ids_of(&body);
        assert!(
            ids.iter().any(|id| id.starts_with("t62-wk-e2e_test-")),
            "{body}"
        );
        assert!(
            !ids.iter().any(|id| id.starts_with("t62-wk-admin-")),
            "{body}"
        );
        let expected: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM x_work WHERE deleted_at IS NULL AND creator = 'e2e_test'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(body["count"].as_i64(), Some(expected), "{body}");

        // admin 也只看到自己的行，看不到 e2e_test 的行。
        let (status, body) = call_json(
            pool.clone(),
            "POST",
            "/processplatform/assemble/surface/taskcompleted/list/my/filter/1/size/100",
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let ids = ids_of(&body);
        assert!(
            ids.iter().any(|id| id.starts_with("t62-done-admin-")),
            "{body}"
        );
        assert!(
            !ids.iter().any(|id| id.starts_with("t62-done-e2e_test-")),
            "{body}"
        );
        let (status, body) = call_json(
            pool.clone(),
            "POST",
            "/processplatform/assemble/surface/work/list/my/paging/1/size/100",
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let ids = ids_of(&body);
        assert!(
            ids.iter().any(|id| id.starts_with("t62-wk-admin-")),
            "{body}"
        );
        assert!(
            !ids.iter().any(|id| id.starts_with("t62-wk-e2e_test-")),
            "{body}"
        );

        // 表里有行、该人无行时返回 0 而不是全表行数。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            "/processplatform/assemble/surface/taskcompleted/list/my/paging/1/size/10",
            Some(shared::testing::test_session("t62-nobody")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["count"].as_i64(), Some(0), "{body}");
        assert_eq!(ids_of(&body).len(), 0);

        client
            .execute(
                "DELETE FROM PP_C_TASKCOMPLETED WHERE \"xid\" LIKE 't62-done-%'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute("DELETE FROM x_work WHERE id LIKE 't62-wk-%'", &[])
            .await
            .unwrap();
    }

    // ── t80：抄送已办读真源 x_readcompleted，按登录人过滤 ─────────────────

    #[tokio::test]
    async fn readcompleted_my_lists_and_counts_read_x_readcompleted_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t80-owner@u2@P";
        let other = "t80-other@u2@P";
        let work = "t80-work-1";
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM x_readcompleted WHERE id LIKE 't80-%'", &[])
            .await
            .unwrap();
        client
            .execute("DELETE FROM x_work WHERE id LIKE 't80-%'", &[])
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_work (id, title, process, application, creator) VALUES ($1,$2,$3,$4,$5)",
                &[&work, &"t80 抄送工作", &"t80-process", &"t80-app", &owner],
            )
            .await
            .unwrap();
        for (id, person, ts, deleted) in [
            ("t80-rc-own-1", owner, "2026-02-01 10:00:00", false),
            ("t80-rc-own-2", owner, "2026-02-02 10:00:00", false),
            ("t80-rc-other", other, "2026-02-03 10:00:00", false),
            ("t80-rc-deleted", owner, "2026-02-04 10:00:00", true),
        ] {
            client
                .execute(
                    "INSERT INTO x_readcompleted (id, work_id, person, completed_time, deleted_at) \
                     VALUES ($1,$2,$3,$4::text::timestamp, CASE WHEN $5 THEN NOW() ELSE NULL END)",
                    &[&id, &work, &person, &ts, &deleted],
                )
                .await
                .unwrap();
        }
        drop(client);

        let base = "/processplatform/assemble/surface/readcompleted";

        // 两族 list/my 都只回本人未删行，count 是本人总数；展示字段来自 x_work，时间取 completed_time。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/list/my/paging/0/size/20"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["count"].as_i64(), Some(2), "{body}");
        assert_eq!(
            ids_of(&body),
            vec!["t80-rc-own-2", "t80-rc-own-1"],
            "{body}"
        );
        let first = &body["data"][0];
        assert_eq!(first["title"].as_str(), Some("t80 抄送工作"), "{body}");
        assert_eq!(first["application"].as_str(), Some("t80-app"), "{body}");
        assert_eq!(first["process"].as_str(), Some("t80-process"), "{body}");
        assert_eq!(first["person"].as_str(), Some(owner), "{body}");
        assert_eq!(first["work"].as_str(), Some(work), "{body}");
        assert_eq!(first["workCompleted"].as_str(), Some(work), "{body}");
        assert_eq!(
            first["createTime"].as_str(),
            Some("2026-02-02 10:00:00"),
            "{body}"
        );

        let (status, body) = call_json(
            pool.clone(),
            "POST",
            &format!("{base}/list/my/filter/0/size/20"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["count"].as_i64(), Some(2), "{body}");
        assert_eq!(ids_of(&body).len(), 2, "{body}");
        assert!(
            !ids_of(&body).contains(&"t80-rc-deleted".to_string()),
            "{body}"
        );
        assert!(
            !ids_of(&body).contains(&"t80-rc-other".to_string()),
            "{body}"
        );

        // 他人视角互换：只看到自己的 1 行。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/list/my/paging/0/size/20"),
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["count"].as_i64(), Some(1), "{body}");
        assert_eq!(ids_of(&body), vec!["t80-rc-other"], "{body}");

        // 分页时 count 不随页变化；page 从 1 起（page_window 换算 offset=(page-1)*size）。
        let (_, p0) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/list/my/paging/0/size/1"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        let (_, p1) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/list/my/paging/1/size/1"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        let (_, p2) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/list/my/paging/2/size/1"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(p0["count"].as_i64(), Some(2), "{p0}");
        assert_eq!(p1["count"].as_i64(), Some(2), "{p1}");
        assert_eq!(p2["count"].as_i64(), Some(2), "{p2}");
        assert_eq!(ids_of(&p0), vec!["t80-rc-own-2"], "{p0}");
        assert_eq!(
            ids_of(&p1),
            vec!["t80-rc-own-2"],
            "第 1 页从最新一条起: {p1}"
        );
        assert_eq!(ids_of(&p2), vec!["t80-rc-own-1"], "{p2}");

        // 两个 count 端点按会话人计数。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/list/count/application"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["count"].as_i64(), Some(2), "{body}");
        let (status, body) = call_json(
            pool.clone(),
            "POST",
            &format!("{base}/v2/count"),
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["count"].as_i64(), Some(1), "{body}");

        // admin 不特赦：看不到他人的 t80 行。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/list/my/paging/0/size/100"),
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(
            !ids_of(&body).iter().any(|id| id.starts_with("t80-")),
            "{body}"
        );

        // 无会话一律 401（在任何 pool.get 之前）。
        for (method, uri) in [
            ("GET", format!("{base}/list/my/paging/0/size/20")),
            ("POST", format!("{base}/list/my/filter/0/size/20")),
            ("GET", format!("{base}/list/count/application")),
            ("POST", format!("{base}/v2/count")),
        ] {
            let (status, _) = call_json(pool.clone(), method, &uri, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        }

        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM x_readcompleted WHERE id LIKE 't80-%'", &[])
            .await
            .unwrap();
        client
            .execute("DELETE FROM x_work WHERE id LIKE 't80-%'", &[])
            .await
            .unwrap();
    }

    // ── t82：草稿读真源 pp_c_draft（t96 修正读写分表）、移交读 pp_c_handover，均按会话人过滤 ──

    #[tokio::test]
    async fn draft_and_handover_my_lists_filter_by_session_person_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t82-owner@u2@P";
        let other = "t82-other@u2@P";
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM pp_c_draft WHERE xid LIKE 't82-%' OR xperson LIKE 't82-%'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute("DELETE FROM pp_c_handover WHERE id LIKE 't82-%'", &[])
            .await
            .unwrap();
        for (xid, person, deleted) in [
            ("t82-draft-own", owner, false),
            ("t82-draft-own-deleted", owner, true),
            ("t82-draft-other", other, false),
        ] {
            client
                .execute(
                    "INSERT INTO pp_c_draft (id, xid, xtitle, xperson, \"xcreateTime\", \"xupdateTime\", creator_person, deleted_at) VALUES ($1,$1,$2,$3,'2026-03-01 00:00:00','2026-03-01 00:00:00',$3, CASE WHEN $4 THEN NOW() ELSE NULL END)",
                    &[&xid, &format!("t82 草稿 {person}"), &person, &deleted],
                )
                .await
                .unwrap();
        }
        for (xid, person) in [("t82-hv-own", owner), ("t82-hv-other", other)] {
            client
                .execute(
                    "INSERT INTO pp_c_handover (\"xid\", \"xtitle\", \"xperson\", \"xcreateTime\", \"id\") VALUES ($1,$2,$3,'2026-03-01 00:00:00',$4)",
                    &[&xid, &format!("t82 移交 {person}"), &person, &format!("{xid}-row")],
                )
                .await
                .unwrap();
        }
        drop(client);

        let draft_get = "/processplatform/assemble/surface/draft/list/my/paging/0/size/20";
        let draft_post = draft_get;
        let hand_get = "/processplatform/assemble/surface/handover/list/paging/0/20/20";
        let hand_post = "/processplatform/assemble/surface/handover/list/paging/0/size/20";

        // 无会话一律 401（在任何 pool.get 之前）。
        for (method, uri) in [
            ("GET", draft_get),
            ("POST", draft_post),
            ("GET", hand_get),
            ("POST", hand_post),
        ] {
            let (status, _) = call_json(pool.clone(), method, uri, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        }

        // 草稿：本人只看到自己未删的那条；count 是本人总数而不是当前页行数。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            draft_get,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids_of(&body), vec!["t82-draft-own"], "{body}");
        assert_eq!(body["count"].as_i64(), Some(1), "{body}");
        assert!(body["data"][0]["createTime"].as_str().is_some(), "{body}");
        assert!(body["data"][0]["updateTime"].as_str().is_some(), "{body}");

        let (status, body) = call_json(
            pool.clone(),
            "POST",
            draft_post,
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids_of(&body), vec!["t82-draft-other"], "{body}");
        assert_eq!(body["count"].as_i64(), Some(1), "{body}");

        // admin 不特赦：看不到他人的 t82 草稿。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            draft_get,
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(
            !ids_of(&body).iter().any(|id| id.starts_with("t82-")),
            "{body}"
        );

        // t96 闭环：保存端写的表必须就是列表端读的表。
        let (status, body) = call_json_body(
            pool.clone(),
            "PUT",
            "/processplatform/assemble/surface/draft",
            Some(shared::testing::test_session(owner)),
            serde_json::json!({"title": "t96 草稿闭环", "process": "t96-process", "data": {"form": "t96", "amount": 42}}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let saved_id = body["data"]["id"].as_str().expect("saved id").to_string();
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            draft_get,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(
            ids_of(&body).contains(&saved_id),
            "保存的草稿必须出现在我的草稿里: {body}"
        );
        // 列表读端按 xperson 过滤：保存行对他人不可见。
        let (status, body) = call_json(
            pool.clone(),
            "POST",
            draft_post,
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(!ids_of(&body).contains(&saved_id), "{body}");
        // count 是总数而不是当前页行数：owner 现有 2 条未删草稿，page=1&size=1 只返回 1 行。
        let (status, body) = call_json(
            pool.clone(),
            "POST",
            "/processplatform/assemble/surface/draft/list/my/paging/1/size/1",
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["count"].as_i64(), Some(2), "{body}");
        assert_eq!(ids_of(&body).len(), 1, "{body}");
        // 详情读端同门：本人 200、他人 403、匿名 401。
        let detail = format!("/processplatform/assemble/surface/draft/{saved_id}");
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &detail,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["data"]["id"].as_str(),
            Some(saved_id.as_str()),
            "{body}"
        );
        // t96：draft_id 返回保存时的 data（JSON 对象），写端存什么详情就取回什么。
        assert_eq!(body["data"]["data"]["form"].as_str(), Some("t96"), "{body}");
        assert_eq!(body["data"]["data"]["amount"].as_i64(), Some(42), "{body}");
        let (status, _) = call_json(
            pool.clone(),
            "GET",
            &detail,
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "他人草稿详情必须 403");
        let (status, _) = call_json(pool.clone(), "GET", &detail, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名草稿详情必须 401");
        let (status, _) = call_json(
            pool.clone(),
            "DELETE",
            &detail,
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "他人草稿不可被删");

        // t96：详情族 4 个可达 handler 的会话门与归属门（draft_mockputtopost 见下）。
        for uri in [
            detail.clone(),
            format!("/processplatform/assemble/surface/draft/list/{saved_id}/next/5"),
            format!("/processplatform/assemble/surface/draft/list/{saved_id}/prev/5"),
            format!("/processplatform/assemble/surface/draft/process/{saved_id}"),
        ] {
            let (status, _) = call_json(pool.clone(), "GET", &uri, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 {uri}");
            let (status, _) = call_json(
                pool.clone(),
                "GET",
                &uri,
                Some(shared::testing::test_session(other)),
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "他人 {uri}");
        }
        // draft_mockputtopost 的注册路径没有 {id} 段（axum 在进 handler 前就 400），
        // 直接从 handler 入口验证同一个门。
        let res = crate::draft_mockputtopost(
            axum::Extension(pool.clone()),
            axum::extract::Path(saved_id.clone()),
            None,
        )
        .await;
        assert!(
            matches!(res, Err(shared::error::AppError::Unauthorized)),
            "匿名 mockputtopost 必须 401"
        );
        let res = crate::draft_mockputtopost(
            axum::Extension(pool.clone()),
            axum::extract::Path(saved_id.clone()),
            Some(axum::Extension(shared::testing::test_session(other))),
        )
        .await;
        assert!(
            matches!(res, Err(shared::error::AppError::Forbidden)),
            "他人 mockputtopost 必须 403"
        );

        // 不存在的草稿：admin 过门后仍是原有 draft not found 信封（200 type=error，不是 500）。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            "/processplatform/assemble/surface/draft/t96-does-not-exist",
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"].as_str(), Some("error"), "{body}");
        assert_eq!(body["message"].as_str(), Some("draft not found"), "{body}");

        // 软删的草稿不出现在 list/my，count 同步减少。
        let client = pool.get().await.unwrap();
        client
            .execute(
                "UPDATE pp_c_draft SET deleted_at = NOW() WHERE xid = $1",
                &[&saved_id],
            )
            .await
            .unwrap();
        drop(client);
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            draft_get,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(!ids_of(&body).contains(&saved_id), "{body}");
        assert_eq!(body["count"].as_i64(), Some(1), "{body}");

        // 移交：保留幽灵表 pp_c_handover，但必须按 xperson 过滤且 count 独立。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            hand_get,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids_of(&body), vec!["t82-hv-own"], "{body}");
        assert_eq!(body["count"].as_i64(), Some(1), "{body}");

        let (status, body) = call_json(
            pool.clone(),
            "POST",
            hand_post,
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids_of(&body), vec!["t82-hv-other"], "{body}");
        assert_eq!(body["count"].as_i64(), Some(1), "{body}");

        let (status, body) = call_json(
            pool.clone(),
            "GET",
            hand_get,
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(
            !ids_of(&body).iter().any(|id| id.starts_with("t82-")),
            "{body}"
        );

        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM pp_c_draft WHERE xid LIKE 't82-%' OR xperson LIKE 't82-%'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute("DELETE FROM pp_c_handover WHERE id LIKE 't82-%'", &[])
            .await
            .unwrap();
    }

    /// t115：草稿删除双缺陷闭环（真库）。
    ///
    /// 缺陷 A：DELETE /draft/{id} 曾绑只读详情 handler，一行都不删却回 success；
    /// 缺陷 B：draft_id_mockdeletetoget 删两次、第二次必然 0 行，于是恒回 draft not found。
    /// 本用例对两条路由逐格取证：本人删一次 → 200 success 且库里行数归零；再删一次 →
    /// 不 500（admin 过门后是 draft not found 信封，非 admin 卡在归属门 403）；
    /// 他人 → 403 且行仍在；匿名 → 401 且行仍在。
    #[tokio::test]
    async fn draft_delete_routes_really_delete_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        async fn rows(pool: &deadpool_postgres::Pool, xid: &str) -> i64 {
            let client = pool.get().await.unwrap();
            client
                .query_one(
                    "SELECT COUNT(*) AS n FROM pp_c_draft WHERE xid = $1",
                    &[&xid],
                )
                .await
                .unwrap()
                .get("n")
        }
        let pool = shared::testing::test_pool();
        let owner = "t115-owner@u2@P";
        let other = "t115-other@u2@P";
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM pp_c_draft WHERE xid LIKE 't115-%'", &[])
            .await
            .unwrap();
        for (xid, person) in [
            ("t115-del", owner),
            ("t115-mock", owner),
            ("t115-other-del", other),
            ("t115-other-mock", other),
        ] {
            client
                .execute(
                    "INSERT INTO pp_c_draft (id, xid, xtitle, xperson, \"xcreateTime\", \"xupdateTime\", creator_person, deleted_at) VALUES ($1,$1,$2,$3,'2026-04-01 08:00:00','2026-04-01 09:00:00',$3,NULL)",
                    &[&xid, &format!("t115 草稿 {xid}"), &person],
                )
                .await
                .unwrap();
        }
        drop(client);

        let detail = |xid: &str| format!("/processplatform/assemble/surface/draft/{xid}");
        let mockdel =
            |xid: &str| format!("/processplatform/assemble/surface/draft/mockdeletetoget/{xid}");

        // 匿名：两条路由都 401 且行仍在。
        for (method, uri) in [
            ("DELETE", detail("t115-del")),
            ("POST", mockdel("t115-mock")),
        ] {
            let (status, _) = call_json(pool.clone(), method, &uri, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 {method} {uri}");
        }
        assert_eq!(rows(&pool, "t115-del").await, 1);
        assert_eq!(rows(&pool, "t115-mock").await, 1);

        // 他人：两条路由都 403 且行仍在。
        for (method, uri) in [
            ("DELETE", detail("t115-del")),
            ("POST", mockdel("t115-mock")),
        ] {
            let (status, _) = call_json(
                pool.clone(),
                method,
                &uri,
                Some(shared::testing::test_session(other)),
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "他人 {method} {uri}");
        }
        assert_eq!(rows(&pool, "t115-del").await, 1);
        assert_eq!(rows(&pool, "t115-mock").await, 1);

        // 本人 DELETE：success 信封（带删除前时间戳）且行真的没了。
        let (status, body) = call_json(
            pool.clone(),
            "DELETE",
            &detail("t115-del"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"].as_str(), Some("success"), "{body}");
        assert_eq!(body["data"]["id"].as_str(), Some("t115-del"), "{body}");
        assert_eq!(
            body["data"]["createTime"].as_str(),
            Some("2026-04-01 08:00:00"),
            "{body}"
        );
        assert_eq!(
            body["data"]["updateTime"].as_str(),
            Some("2026-04-01 09:00:00"),
            "{body}"
        );
        assert_eq!(rows(&pool, "t115-del").await, 0, "DELETE 必须真删行");

        // 本人 POST mockdeletetoget：同样 success 且行真的没了（不再恒回 not found）。
        let (status, body) = call_json(
            pool.clone(),
            "POST",
            &mockdel("t115-mock"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"].as_str(), Some("success"), "{body}");
        assert_eq!(body["data"]["id"].as_str(), Some("t115-mock"), "{body}");
        assert_eq!(
            rows(&pool, "t115-mock").await,
            0,
            "mockdeletetoget 必须真删行"
        );

        // 重复删除：不 500。admin 过门后回原有 draft not found 信封；
        // 非 admin 的行已不存在，归属门按既有口径 403（u4_require_ppc_person 不另加分支）。
        let (status, body) = call_json(
            pool.clone(),
            "DELETE",
            &detail("t115-del"),
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"].as_str(), Some("error"), "{body}");
        assert_eq!(body["message"].as_str(), Some("draft not found"), "{body}");
        let (status, _) = call_json(
            pool.clone(),
            "DELETE",
            &detail("t115-del"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "行已不存在时非 admin 卡归属门，不得 500"
        );

        // 他人草稿始终没被删掉。
        assert_eq!(rows(&pool, "t115-other-del").await, 1);
        assert_eq!(rows(&pool, "t115-other-mock").await, 1);

        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM pp_c_draft WHERE xid LIKE 't115-%'", &[])
            .await
            .unwrap();
    }

    /// t99：`/data/work/{id}` 与 path0..path7 九个只读 handler 的会话门 + 归属门（真库）。
    ///
    /// 事实来源：真机 `GET /processplatform/assemble/surface/data/work/{id}` 曾让非归属者读到
    /// x_data bundle。本用例覆盖五格：① 归属人读到非空 bundle
    /// 且 pathN 读到该 work 行；② 他人 403；③ 匿名 401；④ 不存在的 id 得 `work not found` 信封
    /// （admin 过门后，200 + type=error，不是空对象/500）；⑤ admin 仍可读。附（t509）：
    /// PUT 无路由 → 405；DELETE 已绑真软删 service handler，x_work 无该 id 时普通会话 403；
    /// 两者都**不改数据**（写后重读 bundle 与 PP_C_WORK 行都不变）。
    #[tokio::test]
    async fn u2r_data_work_read_family_enforces_work_owner_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t99-wk-owner";
        let other = "t99-wk-other";
        let own_work = "t99-wk-own";
        let foreign_work = "t99-wk-foreign";
        let missing = "t99-wk-missing";

        async fn seed_work(pool: &deadpool_postgres::Pool, xid: &str, creator: &str) {
            let c = pool.get().await.unwrap();
            c.execute(
                "INSERT INTO pp_c_work (\"id\", \"xid\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\") \
                 VALUES ($1, $1, $2, '2026-01-01 00:00:00', 't99-before') \
                 ON CONFLICT (\"id\") DO UPDATE SET \"xcreatorPerson\" = EXCLUDED.\"xcreatorPerson\", \
                 \"xupdateTime\" = 't99-before'",
                &[&xid.to_string(), &creator.to_string()],
            )
            .await
            .unwrap();
        }
        async fn seed_bundle(pool: &deadpool_postgres::Pool, bundle: &str) {
            let c = pool.get().await.unwrap();
            c.execute(
                "INSERT INTO x_data (scope, bundle, data) VALUES ('work', $1, '{\"comment\":\"t99-bundle\"}'::jsonb) \
                 ON CONFLICT (scope, bundle) DO UPDATE SET data = EXCLUDED.data",
                &[&bundle.to_string()],
            )
            .await
            .unwrap();
        }
        async fn wipe(pool: &deadpool_postgres::Pool) {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM pp_c_work WHERE xid LIKE 't99-wk-%'", &[])
                .await
                .unwrap();
            c.execute(
                "DELETE FROM x_data WHERE scope = 'work' AND bundle LIKE 't99-wk-%'",
                &[],
            )
            .await
            .unwrap();
        }
        wipe(&pool).await;
        seed_work(&pool, own_work, owner).await;
        seed_work(&pool, foreign_work, other).await;
        seed_bundle(&pool, own_work).await;

        const BASE: &str = "/processplatform/assemble/surface/data/work";

        // ① 归属人：base 读到非空 bundle；pathN 读到该 work 行（id ← xid）。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{BASE}/{own_work}"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"].as_str(), Some("success"), "{body}");
        assert_eq!(
            body["data"]["data"]["comment"].as_str(),
            Some("t99-bundle"),
            "{body}"
        );
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{BASE}/{own_work}/p0"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"][0]["id"].as_str(), Some(own_work), "{body}");

        // ② 他人：同一把门 → base / path0 / 最深 path7 三格全部 403。
        for uri in [
            format!("{BASE}/{own_work}"),
            format!("{BASE}/{own_work}/p0"),
            format!("{BASE}/{own_work}/p0/p1/p2/p3/p4/p5/p6/p7"),
        ] {
            let (status, _) = call_json(
                pool.clone(),
                "GET",
                &uri,
                Some(shared::testing::test_session(other)),
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "他人 {uri}");
        }

        // ③ 匿名：同一组路径 401（门在 SQL 之前）。
        for uri in [
            format!("{BASE}/{own_work}"),
            format!("{BASE}/{own_work}/p0"),
            format!("{BASE}/{own_work}/p0/p1/p2/p3/p4/p5/p6/p7"),
        ] {
            let (status, _) = call_json(pool.clone(), "GET", &uri, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 {uri}");
        }

        // ④ 不存在的 id：admin 过门后是 work not found 信封（200 + type=error），
        //    普通会话拿不到行归属 → 403，两种都不泄露存在性、都不回空对象。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{BASE}/{missing}"),
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"].as_str(), Some("error"), "{body}");
        assert_eq!(body["message"].as_str(), Some("work not found"), "{body}");
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{BASE}/{missing}/p0"),
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"].as_str(), Some("error"), "{body}");
        assert_eq!(body["message"].as_str(), Some("work not found"), "{body}");
        let (status, _) = call_json(
            pool.clone(),
            "GET",
            &format!("{BASE}/{missing}"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "不存在 id 对普通会话仍是 403"
        );

        // ⑤ admin 仍可读同一行（不写特赦分支，走同一把 u4_require_work_actor）。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{BASE}/{own_work}"),
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["data"]["data"]["comment"].as_str(),
            Some("t99-bundle"),
            "{body}"
        );

        // ⑥ 写动词与真实路由绑定一致（routes.rs:429 只有 GET，:862 是 DELETE 真软删）。
        //    PUT 无路由 → 405；本例 work 只在 PP_C_WORK、x_work 无该 id，普通会话 DELETE 必须 403。
        let (status, _) = call_json(
            pool.clone(),
            "PUT",
            &format!("{BASE}/{own_work}"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::METHOD_NOT_ALLOWED,
            "PUT /data/work/{{id}} 无路由"
        );
        let (status, _) = call_json(
            pool.clone(),
            "DELETE",
            &format!("{BASE}/{own_work}"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "x_work 无该行时普通会话不得删"
        );
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{BASE}/{own_work}"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["data"]["data"]["comment"].as_str(),
            Some("t99-bundle"),
            "写动词不得改动 bundle：{body}"
        );
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{BASE}/{own_work}/p0"),
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["data"][0]["updateTime"].as_str(),
            Some("t99-before"),
            "写动词不得改动 work 行：{body}"
        );

        wipe(&pool).await;
    }

    // ── t100：已办详情族 / 计数 / process 写端 / 人员待办读端的会话门与归属门 ──

    #[tokio::test]
    async fn t100_taskcompleted_detail_count_process_and_person_tasks_enforce_owner_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t100-owner@u2@P";
        let other = "t100-other@u2@P";
        let own_id = "t100-done-own";
        let own_id2 = "t100-done-own2";
        let foreign_id = "t100-done-foreign";
        let missing = "t100-done-missing";
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM PP_C_TASKCOMPLETED WHERE xid LIKE 't100-%'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute("DELETE FROM PP_C_TASK WHERE xid LIKE 't100-%'", &[])
            .await
            .unwrap();
        for (xid, person, title) in [
            (own_id, owner, "t100 已办一"),
            (own_id2, owner, "t100 已办二"),
            (foreign_id, other, "t100 他人已办"),
        ] {
            client
                .execute(
                    "INSERT INTO PP_C_TASKCOMPLETED (id, xid, xtitle, xperson, \"xcreateTime\", \"xupdateTime\") \
                     VALUES ($1, $1, $2, $3, '2026-05-01 09:00:00', 't100-before') \
                     ON CONFLICT (id) DO UPDATE SET xperson = EXCLUDED.xperson, \"xupdateTime\" = 't100-before'",
                    &[&xid, &title, &person],
                )
                .await
                .unwrap();
        }
        for (xid, person, title) in [
            ("t100-task-own", owner, "t100 待办一"),
            ("t100-task-foreign", other, "t100 他人待办"),
        ] {
            client
                .execute(
                    "INSERT INTO PP_C_TASK (id, xid, xtitle, xperson, \"xcreateTime\") \
                     VALUES ($1, $1, $2, $3, '2026-05-01 09:00:00') \
                     ON CONFLICT (id) DO UPDATE SET xperson = EXCLUDED.xperson",
                    &[&xid, &title, &person],
                )
                .await
                .unwrap();
        }
        drop(client);

        let base = "/processplatform/assemble/surface/taskcompleted";
        let detail_uris = [
            ("GET", format!("{base}/manage/{own_id}")),
            ("POST", format!("{base}/opinion/manage/{own_id}")),
            ("POST", format!("{base}/reference/{own_id}")),
            ("POST", format!("{base}/reference/control/{own_id}")),
        ];
        for (method, uri) in &detail_uris {
            let (status, _) = call_json(pool.clone(), method, uri, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 {method} {uri}");
            let (status, _) = call_json(
                pool.clone(),
                method,
                uri,
                Some(shared::testing::test_session(other)),
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "他人 {method} {uri}");
            let (status, body) = call_json(
                pool.clone(),
                method,
                uri,
                Some(shared::testing::test_session(owner)),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "本人 {method} {uri}: {body}");
        }

        // 不存在的 id：admin 过门后保持既有信封（200 + type=error），不是 404/500。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/manage/{missing}"),
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"].as_str(), Some("error"), "{body}");
        assert_eq!(
            body["message"].as_str(),
            Some("taskcompleted not found"),
            "{body}"
        );

        // count/application 按会话人计数：本人 2、他人 1、匿名 401；admin 不特赦（只数自己的行）。
        let count_uri = format!("{base}/list/count/application");
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &count_uri,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["count"].as_i64(), Some(2), "{body}");
        let (_, body) = call_json(
            pool.clone(),
            "GET",
            &count_uri,
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(body["count"].as_i64(), Some(1), "{body}");
        let (status, _) = call_json(pool.clone(), "GET", &count_uri, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 count");
        // 并发测试也会增删 admin 行，取样重试；特赦时 admin 会拿到全表计数。
        let mut admin_matches = false;
        for _ in 0..3 {
            let client = pool.get().await.unwrap();
            let admin_rows: i64 = client
                .query_one(
                    "SELECT COUNT(*) FROM PP_C_TASKCOMPLETED WHERE xperson = 'admin'",
                    &[],
                )
                .await
                .unwrap()
                .get(0);
            drop(client);
            let (_, body) = call_json(
                pool.clone(),
                "GET",
                &count_uri,
                Some(shared::testing::test_session("admin")),
            )
            .await;
            if body["count"].as_i64() == Some(admin_rows) {
                admin_matches = true;
                break;
            }
        }
        assert!(
            admin_matches,
            "admin 只能数到自己名下的行（不得特赦为全表）"
        );

        // process 写端：他人 403 且不得改动 xupdateTime；匿名 401；本人 200。
        let process_uri = format!("{base}/list/count/application/{own_id}/process");
        let (status, _) = call_json(
            pool.clone(),
            "GET",
            &process_uri,
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "他人不可触发 process 写");
        let client = pool.get().await.unwrap();
        let untouched: String = client
            .query_one(
                "SELECT \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
                &[&own_id],
            )
            .await
            .unwrap()
            .get(0);
        drop(client);
        assert_eq!(untouched, "t100-before", "403 之后 UPDATE 不得执行");
        let (status, _) = call_json(pool.clone(), "GET", &process_uri, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 process");
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &process_uri,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");

        // 人员待办读端：path 里的 person 是查询主体，非 admin 查他人 403，admin 保持既有语义。
        let task_base = "/processplatform/assemble/surface/task/list/person";
        let own_uri = format!("{task_base}/{owner}/exclude/draft/false/manage");
        let foreign_uri = format!("{task_base}/{other}/exclude/draft/false/manage");
        let (status, _) = call_json(pool.clone(), "GET", &own_uri, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名人员待办");
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &own_uri,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids_of(&body), vec!["t100-task-own"], "{body}");
        let (status, _) = call_json(
            pool.clone(),
            "GET",
            &foreign_uri,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "非 admin 查他人 person 必须 403"
        );
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &foreign_uri,
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(ids_of(&body), vec!["t100-task-foreign"], "{body}");

        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM PP_C_TASKCOMPLETED WHERE xid LIKE 't100-%'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute("DELETE FROM PP_C_TASK WHERE xid LIKE 't100-%'", &[])
            .await
            .unwrap();
    }

    // ── t102：core UPDATE 族的会话门与归属门（read / work / workcompleted） ──

    #[tokio::test]
    async fn t102_process_core_updates_require_owner_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t102-owner@u2@P";
        let other = "t102-other@u2@P";
        let client = pool.get().await.unwrap();
        for t in ["PP_C_READ", "PP_C_WORK", "PP_C_WORKCOMPLETED"] {
            client
                .execute(&format!("DELETE FROM {t} WHERE xid LIKE 't102-%'"), &[])
                .await
                .unwrap();
        }
        for (xid, person) in [("t102-read-own", owner), ("t102-read-foreign", other)] {
            client
                .execute(
                    "INSERT INTO PP_C_READ (id, xid, xperson, \"xcreateTime\", \"xupdateTime\") \
                     VALUES ($1, $1, $2, '2026-06-01 00:00:00', 't102-before') \
                     ON CONFLICT (id) DO UPDATE SET xperson = EXCLUDED.xperson, \"xupdateTime\" = 't102-before'",
                    &[&xid, &person],
                )
                .await
                .unwrap();
        }
        for (xid, person) in [("t102-work-own", owner), ("t102-work-foreign", other)] {
            client
                .execute(
                    "INSERT INTO PP_C_WORK (id, xid, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\") \
                     VALUES ($1, $1, $2, '2026-06-01 00:00:00', 't102-before') \
                     ON CONFLICT (id) DO UPDATE SET \"xcreatorPerson\" = EXCLUDED.\"xcreatorPerson\", \"xupdateTime\" = 't102-before'",
                    &[&xid, &person],
                )
                .await
                .unwrap();
        }
        for (xid, person) in [("t102-wc-own", owner), ("t102-wc-foreign", other)] {
            client
                .execute(
                    "INSERT INTO PP_C_WORKCOMPLETED (id, xid, \"xcreatorPerson\", \"xupdateTime\") \
                     VALUES ($1, $1, $2, 't102-before') \
                     ON CONFLICT (id) DO UPDATE SET \"xcreatorPerson\" = EXCLUDED.\"xcreatorPerson\", \"xupdateTime\" = 't102-before'",
                    &[&xid, &person],
                )
                .await
                .unwrap();
        }
        drop(client);

        let base = "/processplatform/assemble/surface";
        let cases = [
            (
                format!("{base}/read/list/application/process/1/t102-read-own"),
                "GET",
                "PP_C_READ",
                "t102-read-own",
            ),
            (
                format!("{base}/work/list/application/process/1/t102-work-own"),
                "POST",
                "PP_C_WORK",
                "t102-work-own",
            ),
            (
                format!("{base}/workcompleted/list/application/process/1/t102-wc-own"),
                "GET",
                "PP_C_WORKCOMPLETED",
                "t102-wc-own",
            ),
        ];
        for (uri, method, table, xid) in &cases {
            let (status, _) = call_json(pool.clone(), method, uri, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 {method} {uri}");
            let (status, _) = call_json(
                pool.clone(),
                method,
                uri,
                Some(shared::testing::test_session(other)),
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "他人 {uri}");
            let client = pool.get().await.unwrap();
            let untouched: String = client
                .query_one(
                    &format!("SELECT \"xupdateTime\" FROM {table} WHERE xid = $1"),
                    &[xid],
                )
                .await
                .unwrap()
                .get(0);
            drop(client);
            assert_eq!(untouched, "t102-before", "403 之后 UPDATE 不得执行：{uri}");
            let (status, body) = call_json(
                pool.clone(),
                method,
                uri,
                Some(shared::testing::test_session(owner)),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "本人 {uri}: {body}");
        }

        // count/application 与 list/my 同源同谓词：x_read.person、x_task.person（+未完成状态）、
        // x_work.creator、x_readcompleted.person，均排除软删；admin 不特赦。
        let client = pool.get().await.unwrap();
        for t in ["x_read", "x_task", "x_work", "x_readcompleted"] {
            client
                .execute(&format!("DELETE FROM {t} WHERE id LIKE 't102-%'"), &[])
                .await
                .unwrap();
        }
        for (id, person, deleted) in [
            ("t102-xr-own", owner, false),
            ("t102-xr-own-del", owner, true),
            ("t102-xr-other", other, false),
        ] {
            client
                .execute(
                    "INSERT INTO x_read (id, work_id, person, deleted_at) \
                     VALUES ($1, 't102-work', $2, CASE WHEN $3 THEN NOW() ELSE NULL END) \
                     ON CONFLICT (id) DO UPDATE SET person = EXCLUDED.person, deleted_at = EXCLUDED.deleted_at",
                    &[&id, &person, &deleted],
                )
                .await
                .unwrap();
        }
        for (id, person, task_status) in [
            ("t102-xt-own-a", owner, "active"),
            ("t102-xt-own-done", owner, "completed"),
            ("t102-xt-other", other, "active"),
        ] {
            client
                .execute(
                    "INSERT INTO x_task (id, work, person, task_status) VALUES ($1, 't102-work', $2, $3) \
                     ON CONFLICT (id) DO UPDATE SET person = EXCLUDED.person, task_status = EXCLUDED.task_status",
                    &[&id, &person, &task_status],
                )
                .await
                .unwrap();
        }
        for (id, person) in [("t102-xw-own", owner), ("t102-xw-other", other)] {
            client
                .execute(
                    "INSERT INTO x_work (id, title, process, creator) VALUES ($1, 't102', 't102', $2) \
                     ON CONFLICT (id) DO UPDATE SET creator = EXCLUDED.creator",
                    &[&id, &person],
                )
                .await
                .unwrap();
        }
        for (id, person) in [("t102-xrc-own", owner), ("t102-xrc-other", other)] {
            client
                .execute(
                    "INSERT INTO x_readcompleted (id, work_id, person) VALUES ($1, 't102-work', $2) \
                     ON CONFLICT (id) DO UPDATE SET person = EXCLUDED.person",
                    &[&id, &person],
                )
                .await
                .unwrap();
        }
        drop(client);

        let count_base = "/processplatform/assemble/surface";
        async fn count_of(pool: &deadpool_postgres::Pool, uri: &str, person: &str) -> i64 {
            let (status, body) = call_json(
                pool.clone(),
                "GET",
                uri,
                Some(shared::testing::test_session(person)),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{uri}: {body}");
            body["count"].as_i64().unwrap_or(-1)
        }
        let count_uris = [
            format!("{count_base}/read/list/count/application"),
            format!("{count_base}/task/list/count/application"),
            format!("{count_base}/work/list/count/application"),
            format!("{count_base}/workcompleted/list/count/application"),
        ];
        for uri in &count_uris {
            let (status, _) = call_json(pool.clone(), "GET", uri, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 {uri}");
        }
        assert_eq!(
            count_of(&pool, &count_uris[0], owner).await,
            1,
            "x_read 只数未删行"
        );
        assert_eq!(
            count_of(&pool, &count_uris[1], owner).await,
            1,
            "x_task 只数未完成状态"
        );
        assert_eq!(
            count_of(&pool, &count_uris[2], owner).await,
            1,
            "x_work.creator"
        );
        assert_eq!(
            count_of(&pool, &count_uris[3], owner).await,
            1,
            "x_readcompleted.person"
        );
        assert_eq!(
            count_of(&pool, &count_uris[0], other).await,
            1,
            "他人只数自己的待阅"
        );
        // admin 不特赦：四个计数等于 admin 自己名下的行数（并发测试会增删，取样重试）。
        let mut admin_ok = false;
        for _ in 0..3 {
            let client = pool.get().await.unwrap();
            let mut expect: Vec<i64> = Vec::new();
            for sql in [
                "SELECT COUNT(*) FROM x_read WHERE person = 'admin' AND deleted_at IS NULL",
                "SELECT COUNT(*) FROM x_task WHERE person = 'admin' AND deleted_at IS NULL AND task_status IN ('active','pending','processing')",
                "SELECT COUNT(*) FROM x_work WHERE creator = 'admin' AND deleted_at IS NULL",
                "SELECT COUNT(*) FROM x_readcompleted WHERE person = 'admin' AND deleted_at IS NULL",
            ] {
                expect.push(client.query_one(sql, &[]).await.unwrap().get::<_, i64>(0));
            }
            drop(client);
            let mut got: Vec<i64> = Vec::new();
            for uri in &count_uris {
                got.push(count_of(&pool, uri, "admin").await);
            }
            if got == expect {
                admin_ok = true;
                break;
            }
        }
        assert!(admin_ok, "admin 只能数到自己名下的行（不得特赦为全表）");

        let client = pool.get().await.unwrap();
        for t in ["PP_C_READ", "PP_C_WORK", "PP_C_WORKCOMPLETED"] {
            client
                .execute(&format!("DELETE FROM {t} WHERE xid LIKE 't102-%'"), &[])
                .await
                .unwrap();
        }
        for t in ["x_read", "x_task", "x_work", "x_readcompleted"] {
            client
                .execute(&format!("DELETE FROM {t} WHERE id LIKE 't102-%'"), &[])
                .await
                .unwrap();
        }
    }

    // ── t136：pp_c_* 快照表 workorworkcompleted / xid 裸查询读端点的会话门与 work 归属门 ──

    #[tokio::test]
    async fn t136_ppc_read_endpoints_require_session_and_work_owner_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t136-owner@u2@P";
        let other = "t136-other@u2@P";
        let base = "/processplatform/assemble/surface";
        let pp_c_tables = [
            "PP_C_READ",
            "PP_C_READCOMPLETED",
            "PP_C_DATA_RECORD",
            "PP_C_RECORD",
            "PP_C_TASKCOMPLETED",
            "PP_C_WORKLOG",
        ];
        let client = pool.get().await.unwrap();
        for t in pp_c_tables {
            client
                .execute(&format!("DELETE FROM {t} WHERE xid LIKE 't136-%'"), &[])
                .await
                .unwrap();
        }
        for t in ["x_work", "x_task", "x_job"] {
            client
                .execute(&format!("DELETE FROM {t} WHERE id LIKE 't136-%'"), &[])
                .await
                .unwrap();
        }

        // 归属基准：A 的 work 由 A 发起（x_work.creator）且 A 是当事人（x_task.person）；B 的 work 只由 B 发起。
        for (id, creator) in [("t136-work-own", owner), ("t136-work-other", other)] {
            client
                .execute(
                    "INSERT INTO x_work (id, title, process, creator) VALUES ($1, 't136', 't136', $2) \
                     ON CONFLICT (id) DO UPDATE SET creator = EXCLUDED.creator",
                    &[&id, &creator],
                )
                .await
                .unwrap();
        }
        client
            .execute(
                "INSERT INTO x_task (id, work, person, activity, activity_token, task_status) \
                 VALUES ('t136-task-own', 't136-work-own', $1, 'act-1', 'tok-1', 'active') \
                 ON CONFLICT (id) DO UPDATE SET person = EXCLUDED.person, work = EXCLUDED.work",
                &[&owner],
            )
            .await
            .unwrap();
        for (id, work, person) in [
            ("t136-job-own", "t136-work-own", owner),
            ("t136-job-other", "t136-work-other", other),
        ] {
            client
                .execute(
                    "INSERT INTO x_job (id, work_id, person) VALUES ($1, $2, $3) \
                     ON CONFLICT (id) DO UPDATE SET work_id = EXCLUDED.work_id, person = EXCLUDED.person",
                    &[&id, &work, &person],
                )
                .await
                .unwrap();
        }

        // 六张快照表各一对行：A 的 work 与 B 的 work 各一行，行上不带人员列（归属只能靠 x_work/x_task 间接判定）。
        for (xid, work, person) in [
            ("t136-rd-own", "t136-work-own", owner),
            ("t136-rd-other", "t136-work-other", other),
        ] {
            client
                .execute(
                    "INSERT INTO PP_C_READ (id, xid, xwork, xperson, \"xcreateTime\", \"xupdateTime\") \
                     VALUES ($1, $1, $2, $3, '2026-06-01 00:00:00', '2026-06-01 00:00:00') \
                     ON CONFLICT (id) DO UPDATE SET xwork = EXCLUDED.xwork, xperson = EXCLUDED.xperson",
                    &[&xid, &work, &person],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO PP_C_READCOMPLETED (id, xid, xwork, xperson, \"xcreateTime\", \"xupdateTime\") \
                     VALUES ($1, $1, $2, $3, '2026-06-01 00:00:00', '2026-06-01 00:00:00') \
                     ON CONFLICT (id) DO UPDATE SET xwork = EXCLUDED.xwork, xperson = EXCLUDED.xperson",
                    &[&xid, &work, &person],
                )
                .await
                .unwrap();
        }
        for (xid, work) in [
            ("t136-dr-own", "t136-work-own"),
            ("t136-dr-other", "t136-work-other"),
        ] {
            client
                .execute(
                    "INSERT INTO PP_C_DATA_RECORD (id, xid, xwork, xdata, \"xcreateTime\", \"xupdateTime\") \
                     VALUES ($1, $1, $2, 't136-data', '2026-06-01 00:00:00', '2026-06-01 00:00:00') \
                     ON CONFLICT (id) DO UPDATE SET xwork = EXCLUDED.xwork",
                    &[&xid, &work],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO PP_C_RECORD (id, xid, xwork, xjob, xtitle, \"xcreateTime\", \"xupdateTime\") \
                     VALUES ($1, $1, $2, $2, 't136-record', '2026-06-01 00:00:00', '2026-06-01 00:00:00') \
                     ON CONFLICT (id) DO UPDATE SET xwork = EXCLUDED.xwork",
                    &[&xid, &work],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO PP_C_WORKLOG (id, xid, xwork, xjob, xtitle, \"xcreateTime\", \"xupdateTime\") \
                     VALUES ($1, $1, $2, $2, 't136-worklog', '2026-06-01 00:00:00', '2026-06-01 00:00:00') \
                     ON CONFLICT (id) DO UPDATE SET xwork = EXCLUDED.xwork",
                    &[&xid, &work],
                )
                .await
                .unwrap();
        }
        for (xid, work, person) in [
            ("t136-tc-own", "t136-work-own", owner),
            ("t136-tc-other", "t136-work-other", other),
        ] {
            client
                .execute(
                    "INSERT INTO PP_C_TASKCOMPLETED (id, xid, xwork, xjob, \"job_id\", xtitle, xperson, \
                     \"xcreateTime\", \"xupdateTime\") \
                     VALUES ($1, $1, $2, $2, $2, 't136-done', $3, '2026-06-01 00:00:00', '2026-06-01 00:00:00') \
                     ON CONFLICT (id) DO UPDATE SET xwork = EXCLUDED.xwork, xperson = EXCLUDED.xperson",
                    &[&xid, &work, &person],
                )
                .await
                .unwrap();
        }
        // t140：record / worklog 两族已改读 x_record 真事件表。此处插真事件行，并把 PP_C_RECORD /
        // PP_C_WORKLOG 的旧夹具行留在库里当回归哨兵：若哪天又回去读死表，expected id 会变回 t136-dr-own。
        for (rid, work, task) in [
            ("t136-xrec-own", "t136-work-own", "t136-task-own"),
            ("t136-xrec-other", "t136-work-other", ""),
        ] {
            client
                .execute(
                    "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator)                      VALUES ($1, $2, $3, 'complete', 't136 complete', $4)                      ON CONFLICT (id) DO UPDATE SET work_id = EXCLUDED.work_id",
                    &[&rid, &work, &task, &work],
                )
                .await
                .unwrap();
        }
        drop(client);

        // 10 个端点（8 个裸 work 查询 + taskcompleted 的 xid 查询 + worklog 的 job 查询）：
        // (方法, A 名下的 URI, B 名下的 URI, A 名下应读到的行 id)
        let cases: Vec<(&str, String, String, &str)> = vec![
            (
                "GET",
                format!("{base}/read/list/workorworkcompleted/t136-work-own"),
                format!("{base}/read/list/workorworkcompleted/t136-work-other"),
                "t136-rd-own",
            ),
            (
                "GET",
                format!("{base}/readcompleted/list/workorworkcompleted/t136-work-own"),
                format!("{base}/readcompleted/list/workorworkcompleted/t136-work-other"),
                "t136-rd-own",
            ),
            (
                "GET",
                format!("{base}/readrecord/list/workorworkcompleted/t136-work-own"),
                format!("{base}/readrecord/list/workorworkcompleted/t136-work-other"),
                "t136-dr-own",
            ),
            (
                "GET",
                format!("{base}/record/list/workorworkcompleted/t136-work-own"),
                format!("{base}/record/list/workorworkcompleted/t136-work-other"),
                "t136-xrec-own",
            ),
            // t416：分页与 job 变体与上面非分页同族，必须同样有会话+work 归属门。
            (
                "GET",
                format!("{base}/record/list/workorworkcompleted/t136-work-own/paging/1/size/10"),
                format!("{base}/record/list/workorworkcompleted/t136-work-other/paging/1/size/10"),
                "t136-xrec-own",
            ),
            (
                "GET",
                format!("{base}/record/list/workorworkcompleted/paging/t136-work-own/1/10/10"),
                format!("{base}/record/list/workorworkcompleted/paging/t136-work-other/1/10/10"),
                "t136-xrec-own",
            ),
            (
                "GET",
                format!("{base}/record/list/job/t136-work-own"),
                format!("{base}/record/list/job/t136-work-other"),
                "t136-xrec-own",
            ),
            (
                "GET",
                format!("{base}/record/list/job/t136-work-own/paging/1/size/10"),
                format!("{base}/record/list/job/t136-work-other/paging/1/size/10"),
                "t136-xrec-own",
            ),
            (
                "GET",
                format!("{base}/taskcompleted/list/prev/manual/t136-tc-own"),
                format!("{base}/taskcompleted/list/prev/manual/t136-tc-other"),
                "t136-tc-own",
            ),
            (
                "GET",
                format!("{base}/taskcompleted/list/work/t136-work-own"),
                format!("{base}/taskcompleted/list/work/t136-work-other"),
                "t136-tc-own",
            ),
            (
                "POST",
                format!("{base}/worklog/list/add/split/work/t136-work-own"),
                format!("{base}/worklog/list/add/split/work/t136-work-other"),
                "t136-xrec-own",
            ),
            (
                "GET",
                format!("{base}/worklog/list/job/t136-work-own"),
                format!("{base}/worklog/list/job/t136-work-other"),
                "t136-xrec-own",
            ),
            (
                "GET",
                format!("{base}/worklog/list/rollback/workorworkcompleted/t136-work-own"),
                format!("{base}/worklog/list/rollback/workorworkcompleted/t136-work-other"),
                "t136-xrec-own",
            ),
            (
                "GET",
                format!("{base}/worklog/list/workorworkcompleted/t136-work-own"),
                format!("{base}/worklog/list/workorworkcompleted/t136-work-other"),
                "t136-xrec-own",
            ),
        ];
        for (method, own_uri, other_uri, expected_id) in &cases {
            // #784（2026-12-30，晚于 t136）：prev/manual 游标按 (xcreateTime, xid)
            // 严格排除锚点本身。owner 用 t136-tc-own 作锚点（同时间组最大 xid），
            // 返回 [] / count=0；admin 用 t136-tc-other 作锚点，按元组比较仍可读到
            // t136-tc-own。401/403/200 授权断言与其余非游标端点期望完全保留。
            let cursor_excludes_anchor = own_uri.contains("/list/prev/manual/");
            let expected_ids: Vec<String> = if cursor_excludes_anchor {
                Vec::new()
            } else {
                vec![expected_id.to_string()]
            };
            let expected_count = if cursor_excludes_anchor { 0 } else { 1 };
            let (admin_expected_ids, admin_expected_count) = if cursor_excludes_anchor {
                (vec![expected_id.to_string()], 1)
            } else {
                (expected_ids.clone(), expected_count)
            };
            let (status, _) = call_json(pool.clone(), method, own_uri, None).await;
            assert_eq!(
                status,
                StatusCode::UNAUTHORIZED,
                "无会话必须 401：{method} {own_uri}"
            );
            let (status, _) = call_json(
                pool.clone(),
                method,
                own_uri,
                Some(shared::testing::test_session(other)),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "他人读 A 的 work 必须 403（不是 200 空数组、不是 404）：{method} {own_uri}"
            );
            let (status, body) = call_json(
                pool.clone(),
                method,
                own_uri,
                Some(shared::testing::test_session(owner)),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "本人 {method} {own_uri}: {body}");
            assert_eq!(
                ids_of(&body),
                expected_ids.clone(),
                "{method} {own_uri}: {body}"
            );
            assert_eq!(
                body["count"].as_i64().unwrap_or(-1),
                expected_count,
                "count 必须仍是本批行数：{method} {own_uri}: {body}"
            );
            let (status, body) = call_json(
                pool.clone(),
                method,
                other_uri,
                Some(shared::testing::test_session("admin")),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "admin 全量旁路 {method} {other_uri}: {body}"
            );
            if cursor_excludes_anchor {
                assert_eq!(
                    ids_of(&body),
                    admin_expected_ids,
                    "admin {method} {other_uri}: {body}"
                );
            }
            assert_eq!(
                body["count"].as_i64().unwrap_or(-1),
                admin_expected_count,
                "admin {method} {other_uri}: {body}"
            );
        }

        // t416：readrecord job 变体同族，也必须先解析 work 再做归属门。
        {
            let uri = format!("{base}/readrecord/list/job/t136-work-own");
            let (status, _) = call_json(pool.clone(), "GET", &uri, None).await;
            assert_eq!(
                status,
                StatusCode::UNAUTHORIZED,
                "无会话必须 401：GET {uri}"
            );
            let (status, _) = call_json(
                pool.clone(),
                "GET",
                &uri,
                Some(shared::testing::test_session(other)),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "他人读 A 的 job 必须 403：GET {uri}"
            );
            let (status, _) = call_json(
                pool.clone(),
                "GET",
                &uri,
                Some(shared::testing::test_session(owner)),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "本人 GET {uri}");
        }

        // 清理并贴计数（t136- 前缀数据必须归零）。
        let client = pool.get().await.unwrap();
        for t in pp_c_tables {
            client
                .execute(&format!("DELETE FROM {t} WHERE xid LIKE 't136-%'"), &[])
                .await
                .unwrap();
        }
        for t in ["x_record", "x_work", "x_task", "x_job"] {
            client
                .execute(&format!("DELETE FROM {t} WHERE id LIKE 't136-%'"), &[])
                .await
                .unwrap();
        }
        let mut remaining = 0_i64;
        for t in pp_c_tables {
            remaining += client
                .query_one(
                    &format!("SELECT COUNT(*) FROM {t} WHERE xid LIKE 't136-%'"),
                    &[],
                )
                .await
                .unwrap()
                .get::<_, i64>(0);
        }
        for t in ["x_record", "x_work", "x_task", "x_job"] {
            remaining += client
                .query_one(
                    &format!("SELECT COUNT(*) FROM {t} WHERE id LIKE 't136-%'"),
                    &[],
                )
                .await
                .unwrap()
                .get::<_, i64>(0);
        }
        eprintln!("t136 清理后残留行数 = {remaining}");
        assert_eq!(remaining, 0, "t136 测试数据必须清理干净");
    }

    // ── t140：record / worklog 族改读 x_record 真事件表（PP_C_RECORD / PP_C_WORKLOG 全仓无写入方，恒空）──
    #[tokio::test]
    async fn t140_record_and_worklog_read_real_events_from_x_record_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t140-owner@u2@P";
        let other = "t140-other@u2@P";
        let base = "/processplatform/assemble/surface";

        // 幂等清理：先删上次残留，再插本次夹具。
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_record WHERE id LIKE 't140-%'", &[])
                .await
                .unwrap();
            c.execute("DELETE FROM PP_C_WORKLOG WHERE xid LIKE 't140-%'", &[])
                .await
                .unwrap();
            for t in ["x_work", "x_task"] {
                c.execute(&format!("DELETE FROM {t} WHERE id LIKE 't140-%'"), &[])
                    .await
                    .unwrap();
            }

            for (work, creator) in [("t140-work-own", owner), ("t140-work-other", other)] {
                c.execute(
                    "INSERT INTO x_work (id, title, process, creator) VALUES ($1, 't140 工单标题', 't140-process', $2)                      ON CONFLICT (id) DO UPDATE SET title = EXCLUDED.title, creator = EXCLUDED.creator",
                    &[&work, &creator],
                )
                .await
                .unwrap();
            }
            c.execute(
                "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status, activity_name)                  VALUES ('t140-task-own', 't140 任务', 't140-work-own', 'act-140', 'tok-140', $1, 'completed', '审批节点')                  ON CONFLICT (id) DO UPDATE SET person = EXCLUDED.person, activity_name = EXCLUDED.activity_name",
                &[&owner],
            )
            .await
            .unwrap();

            // 真事件行。title / person / activity 故意留空的行用来验证 JOIN x_work / x_task 回填；
            // claim 不在任何白名单内，必须一个端点都读不到。
            let rows: [(&str, &str, i32, Option<&str>, Option<&str>, Option<&str>); 6] = [
                ("t140-rec-claim", "claim", 1, None, None, None),
                (
                    "t140-rec-terminate",
                    "terminate",
                    2,
                    None,
                    None,
                    Some("t140-task-own"),
                ),
                (
                    "t140-rec-reject",
                    "reject",
                    3,
                    Some("t140 事件标题"),
                    Some("t140-explicit-person"),
                    Some("t140-task-own"),
                ),
                (
                    "t140-rec-urge",
                    "urge",
                    4,
                    None,
                    None,
                    Some("t140-task-own"),
                ),
                (
                    "t140-rec-complete",
                    "complete",
                    5,
                    None,
                    None,
                    Some("t140-task-own"),
                ),
                (
                    "t140-other-complete",
                    "complete",
                    6,
                    None,
                    None,
                    Some("t140-task-own"),
                ),
            ];
            for (rid, rtype, sec, title, person, task) in rows {
                let work = if rid.starts_with("t140-other") {
                    "t140-work-other"
                } else {
                    "t140-work-own"
                };
                c.execute(
                    "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator, create_time, title, person)                      VALUES ($1, $2, $3, $4, 't140 content', $5, $6::text::timestamp, $7, $8)                      ON CONFLICT (id) DO UPDATE SET record_type = EXCLUDED.record_type",
                    &[
                        &rid,
                        &work,
                        &task,
                        &rtype,
                        &owner,
                        &format!("2026-07-01 00:00:0{}", sec),
                        &title,
                        &person,
                    ],
                )
                .await
                .unwrap();
            }

            // 死表回归哨兵：PP_C_WORKLOG 仍留一行同 work 数据，改读 x_record 后它必须一条也读不到，
            // 且调用前后该行仍在（证明本改动没有给它造 INSERT）。
            c.execute(
                "INSERT INTO PP_C_WORKLOG (id, xid, xwork, xjob, xtitle, \"xcreateTime\", \"xupdateTime\")                  VALUES ('t140-wl-dead', 't140-wl-dead', 't140-work-own', 't140-work-own', 't140 死表行',                  '2026-07-01 00:00:09', '2026-07-01 00:00:09')                  ON CONFLICT (id) DO UPDATE SET xwork = EXCLUDED.xwork",
                &[],
            )
            .await
            .unwrap();
        }

        let record_uri = format!("{base}/record/list/workorworkcompleted/t140-work-own");
        let worklog_uri = format!("{base}/worklog/list/workorworkcompleted/t140-work-own");
        let record_other_uri = format!("{base}/record/list/workorworkcompleted/t140-work-other");
        let worklog_other_uri = format!("{base}/worklog/list/workorworkcompleted/t140-work-other");

        for uri in [&record_uri, &worklog_uri] {
            let (status, body) = call_json(pool.clone(), "GET", uri, None).await;
            assert_eq!(
                status,
                StatusCode::UNAUTHORIZED,
                "无会话必须 401：{uri} -> {body}"
            );
            let (status, body) = call_json(
                pool.clone(),
                "GET",
                uri,
                Some(shared::testing::test_session(other)),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "他人读 A 的 work 必须 403：{uri} -> {body}"
            );
        }

        // record 族：白名单 complete / reject / terminate 三类事件，按 createTime 倒序。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &record_uri,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "本人读 record 族必须 200：{body}");
        assert_eq!(
            ids_of(&body),
            vec![
                "t140-rec-complete".to_string(),
                "t140-rec-reject".to_string(),
                "t140-rec-terminate".to_string()
            ],
            "record 族白名单必须只放三类事件：{body}"
        );
        assert_eq!(
            body["count"].as_i64().unwrap_or(-1),
            3,
            "count 必须为本批行数：{body}"
        );
        assert_eq!(
            body["data"][0]["title"].as_str().unwrap_or(""),
            "t140 工单标题",
            "x_record.title 为空时必须回填 x_work.title：{body}"
        );
        assert_eq!(
            body["data"][1]["title"].as_str().unwrap_or(""),
            "t140 事件标题",
            "x_record.title 有值时必须优先用它：{body}"
        );
        assert_eq!(
            body["data"][1]["createTime"].as_str().unwrap_or(""),
            "2026-07-01 00:00:03",
            "createTime 必须来自 x_record.create_time：{body}"
        );

        // worklog 族：白名单 8 类（record 三类 + urge / touch_delay / long_detained / rollback / transfer）。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &worklog_uri,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "本人读 worklog 族必须 200：{body}");
        assert_eq!(
            ids_of(&body),
            vec![
                "t140-rec-complete".to_string(),
                "t140-rec-urge".to_string(),
                "t140-rec-reject".to_string(),
                "t140-rec-terminate".to_string()
            ],
            "worklog 族白名单必须含 urge（record 族不含）：{body}"
        );
        assert_eq!(
            body["count"].as_i64().unwrap_or(-1),
            4,
            "count 必须为本批行数：{body}"
        );
        let first = &body["data"][0];
        assert_eq!(
            first["title"].as_str().unwrap_or(""),
            "t140 工单标题",
            "title 必须回填：{body}"
        );
        assert_eq!(
            first["person"].as_str().unwrap_or(""),
            owner,
            "person 必须回填 x_task.person：{body}"
        );
        assert_eq!(
            first["activity"].as_str().unwrap_or(""),
            "act-140",
            "activity 必须回填 x_task.activity：{body}"
        );
        assert_eq!(
            first["activityName"].as_str().unwrap_or(""),
            "审批节点",
            "activityName 必须回填 x_task.activity_name：{body}"
        );
        assert_eq!(
            first["activityType"].as_str().unwrap_or(""),
            "complete",
            "activityType 必须取 record_type：{body}"
        );
        assert_eq!(
            first["work"].as_str().unwrap_or(""),
            "t140-work-own",
            "work 必须是 work id：{body}"
        );
        assert_eq!(
            first["job"].as_str().unwrap_or(""),
            "t140-work-own",
            "job 当前为 work id：{body}"
        );
        assert_eq!(
            first["workCompleted"].as_str().unwrap_or("x"),
            "",
            "workCompleted 无真列必须留空：{body}"
        );
        assert_eq!(
            body["data"][2]["person"].as_str().unwrap_or(""),
            "t140-explicit-person",
            "x_record.person 有值时必须优先用它：{body}"
        );

        // 死表哨兵：PP_C_WORKLOG 的同 work 行一条也不得出现。
        for id in ids_of(&body) {
            assert_ne!(id, "t140-wl-dead", "不得再读 PP_C_WORKLOG 死表：{body}");
        }
        assert_ne!(
            body["count"].as_i64().unwrap_or(-1),
            5,
            "死表行不得计入：{body}"
        );

        // admin 全量旁路，且死表行仍未被写入/删除。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &worklog_other_uri,
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "admin 读他人 work 必须 200：{body}");
        assert_eq!(
            ids_of(&body),
            vec!["t140-other-complete".to_string()],
            "admin 必须看到他人真事件行：{body}"
        );
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &record_other_uri,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::FORBIDDEN,
            "非 admin 读他人 work 仍是 403：{body}"
        );

        // 清理并贴计数：t140- 前缀必须归零，PP_C_WORKLOG 哨兵行删掉后也要归零。
        let client = pool.get().await.unwrap();
        let dead_before = client
            .query_one(
                "SELECT COUNT(*) FROM PP_C_WORKLOG WHERE xid LIKE 't140-%'",
                &[],
            )
            .await
            .unwrap()
            .get::<_, i64>(0);
        assert_eq!(
            dead_before, 1,
            "PP_C_WORKLOG 哨兵行必须始终存在（读端不得写入）"
        );
        client
            .execute("DELETE FROM x_record WHERE id LIKE 't140-%'", &[])
            .await
            .unwrap();
        client
            .execute("DELETE FROM PP_C_WORKLOG WHERE xid LIKE 't140-%'", &[])
            .await
            .unwrap();
        for t in ["x_work", "x_task"] {
            client
                .execute(&format!("DELETE FROM {t} WHERE id LIKE 't140-%'"), &[])
                .await
                .unwrap();
        }
        let mut remaining = 0_i64;
        remaining += client
            .query_one("SELECT COUNT(*) FROM x_record WHERE id LIKE 't140-%'", &[])
            .await
            .unwrap()
            .get::<_, i64>(0);
        remaining += client
            .query_one(
                "SELECT COUNT(*) FROM PP_C_WORKLOG WHERE xid LIKE 't140-%'",
                &[],
            )
            .await
            .unwrap()
            .get::<_, i64>(0);
        for t in ["x_work", "x_task"] {
            remaining += client
                .query_one(
                    &format!("SELECT COUNT(*) FROM {t} WHERE id LIKE 't140-%'"),
                    &[],
                )
                .await
                .unwrap()
                .get::<_, i64>(0);
        }
        eprintln!("t140 清理后残留行数 = {remaining}");
        assert_eq!(remaining, 0, "t140 测试数据必须清理干净");
    }

    // ── t149：流转记录行可读（content 原文 / action 动作中文 / activityName 中文映射）──
    #[tokio::test]
    async fn t149_worklog_rows_expose_content_action_and_readable_activity_name_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t149-owner@u2@P";
        let base = "/processplatform/assemble/surface";

        // 幂等清理：先删上次残留，再插本次夹具。
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM x_record WHERE id LIKE 't149-%'", &[])
                .await
                .unwrap();
            for t in ["x_work", "x_task"] {
                c.execute(&format!("DELETE FROM {t} WHERE id LIKE 't149-%'"), &[])
                    .await
                    .unwrap();
            }

            c.execute(
                "INSERT INTO x_work (id, title, process, creator) VALUES ('t149-work-own', 't149 工单标题', 't149-process', $1)                      ON CONFLICT (id) DO UPDATE SET title = EXCLUDED.title, creator = EXCLUDED.creator",
                &[&owner],
            )
            .await
            .unwrap();
            // 两个任务：begin token 无 activity_name（必须映射成中文「起始环节」）；
            // 未登记 token（未登记节点）必须原样透出，不得被翻译成别的名字。
            c.execute(
                "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status)                  VALUES ('t149-task-begin', 't149 任务', 't149-work-own', 'act-t149', 'begin', $1, 'completed')                  ON CONFLICT (id) DO UPDATE SET person = EXCLUDED.person, activity_token = EXCLUDED.activity_token",
                &[&owner],
            )
            .await
            .unwrap();
            c.execute(
                "INSERT INTO x_task (id, title, work, activity, activity_token, person, task_status)                  VALUES ('t149-task-raw', 't149 任务', 't149-work-own', 'act-t149-raw', 'activity_t149_未登记', $1, 'completed')                  ON CONFLICT (id) DO UPDATE SET person = EXCLUDED.person, activity_token = EXCLUDED.activity_token",
                &[&owner],
            )
            .await
            .unwrap();

            // 三条真事件：complete（带审批意见原文）、urge（意见为空串兜底）、未登记 record_type。
            let rows: [(&str, &str, i32, Option<&str>, &str); 3] = [
                (
                    "t149-rec-complete",
                    "complete",
                    1,
                    Some("t149-task-begin"),
                    "同意，按此方案执行。",
                ),
                ("t149-rec-urge", "urge", 2, Some("t149-task-begin"), ""),
                (
                    "t149-rec-unknown",
                    "t149_unregistered_type",
                    3,
                    Some("t149-task-raw"),
                    "未登记动作的原文",
                ),
            ];
            for (rid, rtype, sec, task, content) in rows {
                c.execute(
                    "INSERT INTO x_record (id, work_id, task_id, record_type, content, creator, create_time)                      VALUES ($1, 't149-work-own', $2, $3, $4, $5, $6::text::timestamp)                      ON CONFLICT (id) DO UPDATE SET record_type = EXCLUDED.record_type, content = EXCLUDED.content",
                    &[
                        &rid,
                        &task,
                        &rtype,
                        &content,
                        &owner,
                        &format!("2026-08-01 00:00:0{}", sec),
                    ],
                )
                .await
                .unwrap();
            }
        }

        let worklog_uri = format!("{base}/worklog/list/workorworkcompleted/t149-work-own");

        // 门禁不变：匿名仍 401（在任何 db 调用之前）。
        let (status, body) = call_json(pool.clone(), "GET", &worklog_uri, None).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "无会话必须 401：{worklog_uri} -> {body}"
        );

        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &worklog_uri,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "本人读 worklog 族必须 200：{body}");
        // 白名单外的未登记 record_type 不出现，故本次只有两条。
        assert_eq!(
            ids_of(&body),
            vec!["t149-rec-urge".to_string(), "t149-rec-complete".to_string()],
            "worklog 族仍只放白名单 8 类事件：{body}"
        );
        assert_eq!(
            body["count"].as_i64().unwrap_or(-1),
            2,
            "count 必须为本批行数：{body}"
        );

        // ① content 原文透出（不再是没有意见的破折号）。
        let complete = &body["data"][1];
        assert_eq!(
            complete["content"].as_str().unwrap_or(""),
            "同意，按此方案执行。",
            "content 必须透出 x_record.content 原文：{body}"
        );
        // ② action 按 record_type 映射中文动作语义。
        assert_eq!(
            complete["action"].as_str().unwrap_or(""),
            "审批通过",
            "complete 必须映射为审批通过：{body}"
        );
        assert_eq!(
            body["data"][0]["action"].as_str().unwrap_or(""),
            "催办",
            "urge 必须映射为催办：{body}"
        );
        assert_eq!(
            complete["activityType"].as_str().unwrap_or(""),
            "complete",
            "activityType 必须仍取 record_type 原值：{body}"
        );
        // ③ begin token 映射成中文可读活动名；content 空串兜底。
        assert_eq!(
            complete["activityName"].as_str().unwrap_or(""),
            "起始环节",
            "begin token 必须映射为起始环节：{body}"
        );
        assert_eq!(
            body["data"][0]["content"].as_str().unwrap_or("x"),
            "",
            "content 为空时必须兜底空串而不是省略键：{body}"
        );
        // ④ 行形状只增不改：14 个键全部存在。
        for key in [
            "id",
            "job",
            "work",
            "workCompleted",
            "title",
            "person",
            "identity",
            "activity",
            "activityName",
            "activityType",
            "createTime",
            "updateTime",
            "content",
            "action",
        ] {
            assert!(
                complete.get(key).is_some(),
                "行必须含键 {key}（形状只增不改）：{body}"
            );
        }
        assert_eq!(
            complete["work"].as_str().unwrap_or(""),
            "t149-work-own",
            "既有键取值必须不变：{body}"
        );
        assert_eq!(
            complete["createTime"].as_str().unwrap_or(""),
            "2026-08-01 00:00:01",
            "createTime 必须仍来自 x_record.create_time：{body}"
        );

        // ⑤ 未登记 record_type：白名单外不出现；把同一条行换成白名单内的 rollback 验证未登记 token 原样透出。
        {
            let c = pool.get().await.unwrap();
            c.execute(
                "UPDATE x_record SET record_type = 'rollback' WHERE id = 't149-rec-unknown'",
                &[],
            )
            .await
            .unwrap();
        }
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &worklog_uri,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "本人读 worklog 族必须 200：{body}");
        let unknown = body["data"]
            .as_array()
            .and_then(|a| {
                a.iter()
                    .find(|r| r["id"].as_str() == Some("t149-rec-unknown"))
            })
            .cloned()
            .unwrap_or_else(|| panic!("未登记 record_type 换成 rollback 后必须可读：{body}"));
        assert_eq!(
            unknown["action"].as_str().unwrap_or(""),
            "回滚",
            "rollback 必须映射为回滚：{body}"
        );
        assert_eq!(
            unknown["activityName"].as_str().unwrap_or(""),
            "activity_t149_未登记",
            "未登记 activity token 必须原样透出：{body}"
        );

        // 清理并贴计数：t149- 前缀必须归零。
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM x_record WHERE id LIKE 't149-%'", &[])
            .await
            .unwrap();
        for t in ["x_work", "x_task"] {
            client
                .execute(&format!("DELETE FROM {t} WHERE id LIKE 't149-%'"), &[])
                .await
                .unwrap();
        }
        let mut remaining = 0_i64;
        remaining += client
            .query_one("SELECT COUNT(*) FROM x_record WHERE id LIKE 't149-%'", &[])
            .await
            .unwrap()
            .get::<_, i64>(0);
        for t in ["x_work", "x_task"] {
            remaining += client
                .query_one(
                    &format!("SELECT COUNT(*) FROM {t} WHERE id LIKE 't149-%'"),
                    &[],
                )
                .await
                .unwrap()
                .get::<_, i64>(0);
        }
        eprintln!("t149 清理后残留行数 = {remaining}");
        assert_eq!(remaining, 0, "t149 测试数据必须清理干净");
    }
    // ── t161：「我发起的审批」列表必须回带事项状态 workStatus ────────────
    //
    // 缺陷：work_list_my_paging_page_size_size_core 只投影 6 个键
    //（id/title/processName/applicationName/createTime/currentNode），
    // 前端拿不到 x_work.work_status，列表里所有事项状态都显示不出来。
    // 修法：SELECT 增列 COALESCE(work_status,'') AS work_status，投影末尾
    // 增键 workStatus；既有 6 键顺序与取值一律不动（形状只增不改）。
    #[tokio::test]
    async fn t161_my_work_list_exposes_work_status_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t161-owner";
        let other = "t161-other";
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM x_work WHERE id LIKE 't161-%'", &[])
            .await
            .unwrap();
        // 两行业务状态各一（completed / pending），外加一行他人数据验归属过滤。
        for (id, title, status, creator) in [
            ("t161-wk-done", "t161 已办结事项", "completed", owner),
            ("t161-wk-pending", "t161 进行中事项", "pending", owner),
            ("t161-wk-other", "t161 他人事项", "completed", other),
        ] {
            client
                .execute(
                    "INSERT INTO x_work (id, title, process, application, work_status, create_time, creator) VALUES ($1,$2,'t161-process','t161-app',$3,NOW(),$4)",
                    &[&id, &title, &status, &creator],
                )
                .await
                .unwrap();
        }

        // ① 匿名一律 401（会话门先于读库）。
        let (s_anon_post, _) = call_json(
            pool.clone(),
            "POST",
            "/processplatform/assemble/surface/work/list/my/paging/1/size/100",
            None,
        )
        .await;
        assert_eq!(
            s_anon_post,
            StatusCode::UNAUTHORIZED,
            "匿名读我发起的列表必须 401"
        );
        let (s_anon_get, _) = call_json(
            pool.clone(),
            "GET",
            "/processplatform/assemble/surface/work/list/my/paging/1/size/100",
            None,
        )
        .await;
        assert_eq!(
            s_anon_get,
            StatusCode::UNAUTHORIZED,
            "p3 变体匿名也必须 401"
        );

        // ② 本人读：只回本人工单，且每行都带 workStatus。
        let (status, body) = call_json(
            pool.clone(),
            "POST",
            "/processplatform/assemble/surface/work/list/my/paging/1/size/100",
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "本人读我发起的列表必须 200：{body}");
        let ids = ids_of(&body);
        assert!(
            ids.iter().any(|id| id == "t161-wk-done"),
            "必须含本人工单：{body}"
        );
        assert!(
            ids.iter().any(|id| id == "t161-wk-pending"),
            "必须含本人工单：{body}"
        );
        assert!(
            !ids.iter().any(|id| id == "t161-wk-other"),
            "不得跨人可见：{body}"
        );
        assert_eq!(
            body["count"].as_i64(),
            Some(2),
            "count 必须是本人工单数：{body}"
        );

        let row_of = |want: &str| {
            body["data"]
                .as_array()
                .and_then(|rows| {
                    rows.iter()
                        .find(|r| r["id"].as_str() == Some(want))
                        .cloned()
                })
                .unwrap_or_else(|| panic!("列表里找不到工单 {want}：{body}"))
        };
        let done = row_of("t161-wk-done");
        let pending = row_of("t161-wk-pending");

        // ③ 缺陷本身：workStatus 必须存在且等于 x_work.work_status。
        assert_eq!(
            done["workStatus"].as_str(),
            Some("completed"),
            "已办结工单必须回带 workStatus=completed：{body}"
        );
        assert_eq!(
            pending["workStatus"].as_str(),
            Some("pending"),
            "进行中工单必须回带 workStatus=pending：{body}"
        );

        // ④ 行形状只增不改：既有 6 键必须全部还在，取值口径不变。
        for key in [
            "id",
            "title",
            "processName",
            "applicationName",
            "createTime",
            "currentNode",
        ] {
            assert!(
                done.get(key).is_some(),
                "行必须含既有键 {key}（形状只增不改）：{body}"
            );
        }
        assert_eq!(
            done["title"].as_str(),
            Some("t161 已办结事项"),
            "title 必须仍来自 x_work.title：{body}"
        );
        assert_eq!(
            done["processName"].as_str(),
            Some("t161-process"),
            "processName 必须仍来自 x_work.process：{body}"
        );
        assert_eq!(
            done["applicationName"].as_str(),
            Some("t161-app"),
            "applicationName 必须仍来自 x_work.application：{body}"
        );
        assert!(
            !done["createTime"].as_str().unwrap_or("").is_empty(),
            "createTime 必须仍由 to_char 出文本：{body}"
        );

        // ⑤ GET 与 POST 走同一个 core，GET 也必须回带 workStatus（t282：GET 形状统一）。
        let (status, body_p3) = call_json(
            pool.clone(),
            "GET",
            "/processplatform/assemble/surface/work/list/my/paging/1/size/100",
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "GET 变体必须 200：{body_p3}");
        let done_p3 = body_p3["data"]
            .as_array()
            .and_then(|rows| {
                rows.iter()
                    .find(|r| r["id"].as_str() == Some("t161-wk-done"))
                    .cloned()
            })
            .unwrap_or_else(|| panic!("p3 变体里找不到工单：{body_p3}"));
        assert_eq!(
            done_p3["workStatus"].as_str(),
            Some("completed"),
            "p3 变体必须同样回带 workStatus：{body_p3}"
        );

        // ⑥ work_status 为空的行不得崩，兜底空串。
        client
            .execute(
                "UPDATE x_work SET work_status = '' WHERE id = 't161-wk-pending'",
                &[],
            )
            .await
            .unwrap();
        let (status, body) = call_json(
            pool.clone(),
            "POST",
            "/processplatform/assemble/surface/work/list/my/paging/1/size/100",
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let blank = body["data"]
            .as_array()
            .and_then(|rows| {
                rows.iter()
                    .find(|r| r["id"].as_str() == Some("t161-wk-pending"))
                    .cloned()
            })
            .unwrap_or_else(|| panic!("列表里找不到工单：{body}"));
        assert_eq!(
            blank["workStatus"].as_str(),
            Some(""),
            "work_status 为空时必须兜底空串而不是省略键：{body}"
        );

        // 清理并贴计数。
        client
            .execute("DELETE FROM x_work WHERE id LIKE 't161-%'", &[])
            .await
            .unwrap();
        let remaining: i64 = client
            .query_one("SELECT COUNT(*) FROM x_work WHERE id LIKE 't161-%'", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(remaining, 0, "t161 测试数据必须清理干净");
    }

    /// t190：草稿列表与草稿详情必须把库里已有的标题 / 流程标识 / 流程名 / 状态投影出来。
    /// 缺值一律空串（列表 SQL 用 COALESCE，详情投影用 unwrap_or_default），不写占位文案。
    #[tokio::test]
    async fn t190_draft_lists_and_detail_expose_title_process_status_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t190-owner";
        let other = "t190-other";
        let full_id = "t190-draft-full";
        let blank_id = "t190-draft-blank";
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM pp_c_draft WHERE xid LIKE 't190-%' OR xperson LIKE 't190-%'",
                &[],
            )
            .await
            .unwrap();
        // 两行夹具：一行各字段有值，一行标题/流程标识/流程名/状态全 NULL（验缺值兜底空串）。
        for (xid, title, process, process_name, status, data, create_time) in [
            (
                full_id,
                Some("t190-草稿标题"),
                Some("t190-flow"),
                Some("t190-流程名"),
                Some("started"),
                Some("{\"a\":1}"),
                "2026-05-02 00:00:00",
            ),
            (
                blank_id,
                None,
                None,
                None,
                None,
                None,
                "2026-05-01 00:00:00",
            ),
        ] {
            client
                .execute(
                    "INSERT INTO pp_c_draft (id, xid, xtitle, xperson, xprocess, \"xprocessName\", xstatus, xdata, \"xcreateTime\", \"xupdateTime\", creator_person) VALUES ($1,$1,$2,$3,$4,$5,$6,$7,$8,$8,$3)",
                    &[&xid, &title, &owner, &process, &process_name, &status, &data, &create_time],
                )
                .await
                .unwrap();
        }
        drop(client);

        let list_post = "/processplatform/assemble/surface/draft/list/my/paging/0/size/20";
        let list_get = list_post;
        let detail_full = format!("/processplatform/assemble/surface/draft/{full_id}");
        let detail_blank = format!("/processplatform/assemble/surface/draft/{blank_id}");

        // ① 匿名一律 401（会话门先于读库），不得弱化。
        for (method, uri) in [
            ("GET", list_get),
            ("POST", list_post),
            ("GET", detail_full.as_str()),
            ("GET", detail_blank.as_str()),
        ] {
            let (status, _) = call_json(pool.clone(), method, uri, None).await;
            assert_eq!(
                status,
                StatusCode::UNAUTHORIZED,
                "{method} {uri} 匿名必须 401"
            );
        }

        // ② 列表：有值行四新键带真实值，既有三键仍在（GET 与 POST 同 core，两条都验）。
        for (method, uri) in [("POST", list_post), ("GET", list_get)] {
            let (status, body) = call_json(
                pool.clone(),
                method,
                uri,
                Some(shared::testing::test_session(owner)),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{body}");
            assert_eq!(body["count"].as_i64(), Some(2), "{body}");
            let rows = body["data"].as_array().expect("data 必须是数组");
            let pick = |want: &str| {
                rows.iter()
                    .find(|r| r["id"].as_str() == Some(want))
                    .cloned()
                    .unwrap_or_else(|| panic!("{method} {uri} 列表里找不到草稿 {want}：{body}"))
            };
            let full = pick(full_id);
            assert_eq!(
                full["title"].as_str(),
                Some("t190-草稿标题"),
                "列表必须回带标题：{full}"
            );
            assert_eq!(
                full["process"].as_str(),
                Some("t190-flow"),
                "列表必须回带流程标识：{full}"
            );
            assert_eq!(
                full["processName"].as_str(),
                Some("t190-流程名"),
                "列表必须回带流程名：{full}"
            );
            assert_eq!(
                full["status"].as_str(),
                Some("started"),
                "列表必须回带状态：{full}"
            );
            assert_eq!(full["id"].as_str(), Some(full_id), "{full}");
            assert!(full["createTime"].as_str().is_some(), "{full}");
            assert!(full["updateTime"].as_str().is_some(), "{full}");

            let blank = pick(blank_id);
            assert_eq!(
                blank["title"].as_str(),
                Some(""),
                "缺标题必须兜底空串而不是省略键：{blank}"
            );
            assert_eq!(
                blank["process"].as_str(),
                Some(""),
                "缺流程标识必须兜底空串：{blank}"
            );
            assert_eq!(
                blank["processName"].as_str(),
                Some(""),
                "缺流程名必须兜底空串：{blank}"
            );
            assert_eq!(
                blank["status"].as_str(),
                Some(""),
                "缺状态必须兜底空串：{blank}"
            );
        }

        // ③ 详情：三新键有值、data 仍解析成对象（解析失败才回落空对象）。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &detail_full,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["data"]["title"].as_str(),
            Some("t190-草稿标题"),
            "详情必须回带标题：{body}"
        );
        assert_eq!(
            body["data"]["process"].as_str(),
            Some("t190-flow"),
            "详情必须回带流程标识：{body}"
        );
        assert_eq!(
            body["data"]["processName"].as_str(),
            Some("t190-流程名"),
            "详情必须回带流程名：{body}"
        );
        assert!(
            body["data"]["data"].is_object(),
            "data 仍必须是对象，不许因为加键退化成字符串：{body}"
        );
        assert_eq!(body["data"]["data"]["a"].as_i64(), Some(1), "{body}");
        assert_eq!(body["data"]["id"].as_str(), Some(full_id), "{body}");
        assert!(body["data"]["createTime"].as_str().is_some(), "{body}");
        assert!(body["data"]["updateTime"].as_str().is_some(), "{body}");

        // ④ 详情：全 NULL 行三新键为空串，且 data 回落空对象不报错。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &detail_blank,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["title"].as_str(), Some(""), "{body}");
        assert_eq!(body["data"]["process"].as_str(), Some(""), "{body}");
        assert_eq!(body["data"]["processName"].as_str(), Some(""), "{body}");
        assert!(body["data"]["data"].is_object(), "{body}");

        // ⑤ 归属门行为不变：他人读详情 403，行不存在仍是 200 + draft not found 信封。
        let (status, _) = call_json(
            pool.clone(),
            "GET",
            &detail_full,
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "他人草稿详情必须 403");
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            "/processplatform/assemble/surface/draft/t190-does-not-exist",
            Some(shared::testing::test_session("admin")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["message"].as_str(), Some("draft not found"), "{body}");

        // ⑥ 清理并贴计数。
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM pp_c_draft WHERE xid LIKE 't190-%' OR xperson LIKE 't190-%'",
                &[],
            )
            .await
            .unwrap();
        let remaining: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM pp_c_draft WHERE xid LIKE 't190-%' OR xperson LIKE 't190-%'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(remaining, 0, "t190 测试数据必须清理干净");
    }

    /// t194：审批详情「附件」读端必须把 x_data 表单值里的附件 id 解析成 x_file 行。
    /// 覆盖：命中（逗号分隔 + 嵌套数组）、无附件 id（空数组 count=0）、指向不存在
    /// x_file 的 id 被忽略、同 id 两表都有时只留 pp_c_attachment 行、匿名 401。
    #[tokio::test]
    async fn t194_attachment_work_list_merges_x_file_rows_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t194-owner";
        let work_hit = "t194-work-hit";
        let work_empty = "t194-work-empty";
        let work_blank = "t194-work-blank";
        let client = pool.get().await.unwrap();
        // 先清后建：三张表一律按 t194- 前缀收口，避免历史残留污染断言。
        for sql in [
            "DELETE FROM pp_c_attachment WHERE xid LIKE 't194-%' OR \"xwork\" LIKE 't194-%'",
            "DELETE FROM x_data WHERE bundle LIKE 't194-%'",
            "DELETE FROM x_file WHERE id LIKE 't194-%'",
            "DELETE FROM x_work WHERE id LIKE 't194-%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
        // x_file 三行：甲/乙只存在于 x_file（验新增），dup 同时存在于 pp_c_attachment（验去重）。
        for (id, name, size, ctime) in [
            (
                "t194-file-a",
                "t194-附件甲.txt",
                1024_i64,
                "2026-07-01 10:00:00",
            ),
            (
                "t194-file-b",
                "t194-附件乙.pdf",
                2048_i64,
                "2026-07-01 10:01:00",
            ),
            (
                "t194-file-dup",
                "t194-xfile-dup.bin",
                4096_i64,
                "2026-07-01 10:02:00",
            ),
        ] {
            client
                .execute(
                    "INSERT INTO x_file (id, name, size, creator, create_time, update_time) \
                     VALUES ($1,$2,$3,$4,$5,$5)",
                    &[&id, &name, &size, &owner, &ctime],
                )
                .await
                .unwrap();
        }
        // pp_c_attachment 一行：与 x_file 同 id 但名字不同 ⇒ 去重后必须保留这一行。
        let dup_id = "t194-file-dup";
        let dup_name = "t194-附件-既有行";
        let dup_ext = "bin";
        let dup_len: i64 = 4096;
        let dup_store = "t194-store";
        let dup_site = "t194-site";
        let dup_time = "2026-07-01 10:05:00";
        client
            .execute(
                "INSERT INTO pp_c_attachment \
                 (\"xid\",\"xname\",\"xextension\",\"xlength\",\"xstorage\",\"xsite\",\"xjob\", \
                  \"xwork\",\"xperson\",\"xlastUpdatePerson\",\"xcreateTime\",\"xupdateTime\", \
                  id,\"creator\",\"creator_person\",\"create_time\",\"update_time\") \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$7,$8,$8,$9,$9,$1,$8,$8,$9,$9)",
                &[
                    &dup_id, &dup_name, &dup_ext, &dup_len, &dup_store, &dup_site, &work_hit,
                    &owner, &dup_time,
                ],
            )
            .await
            .unwrap();
        // x_data 表单值：命中臂把 id 分散在逗号分隔字符串与嵌套数组里，另夹一个不存在的 id。
        let data_hit = "{\"attachmentField\":\"t194-file-a,t194-file-b\",\
                         \"nested\":{\"files\":[\"t194-file-dup\",\"t194-file-missing\"]},\"count\":3}";
        let data_empty = "{\"comment\":\"t194-无附件\"}";
        for (bundle, payload) in [(work_hit, data_hit), (work_empty, data_empty)] {
            client
                .execute(
                    "INSERT INTO x_data (scope, bundle, data) VALUES ('work', $1, $2::text::jsonb) \
                     ON CONFLICT (scope, bundle) DO UPDATE SET data = EXCLUDED.data",
                    &[&bundle, &payload],
                )
                .await
                .unwrap();
        }
        drop(client);

        // t491：附件列表现在按 work 归属门（admin ∪ x_work.creator ∪ 当前任务 person），
        // 本用例的会话人是 owner ⇒ 给三条 work 建 creator=owner 的 x_work 行。
        let client = pool.get().await.unwrap();
        for work in [work_hit, work_empty, work_blank] {
            client
                .execute(
                    "INSERT INTO x_work (id, title, process, work_status, creator) \
                     VALUES ($1,'t194','p','pending',$2) \
                     ON CONFLICT (id) DO UPDATE SET creator = EXCLUDED.creator",
                    &[&work, &owner],
                )
                .await
                .unwrap();
        }
        drop(client);

        let base = "/processplatform/assemble/surface/attachment/list/work/";
        let uri_hit = format!("{base}{work_hit}");
        let uri_empty = format!("{base}{work_empty}");
        let uri_blank = format!("{base}{work_blank}");

        // ① 命中臂：x_file 行必须被追加进来，且与 pp_c_attachment 同键同义。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &uri_hit,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let rows = body["data"].as_array().expect("data 必须是数组");
        let ids = ids_of(&body);
        assert!(
            ids.contains(&"t194-file-a".to_string()),
            "x_data 逗号分隔的附件 id 必须解析出 x_file 行：{body}"
        );
        assert!(
            ids.contains(&"t194-file-b".to_string()),
            "逗号分隔里的第二个 id 同样必须命中：{body}"
        );
        assert!(
            ids.contains(&"t194-file-dup".to_string()),
            "嵌套数组里的附件 id 也必须命中：{body}"
        );
        assert!(
            !ids.contains(&"t194-file-missing".to_string()),
            "指向不存在 x_file 的 id 必须被忽略：{body}"
        );
        assert_eq!(
            ids.iter()
                .filter(|id| id.as_str() == "t194-file-dup")
                .count(),
            1,
            "同一 id 两表都有时只能出现一次：{body}"
        );
        assert_eq!(
            ids.len(),
            3,
            "命中臂应只有 3 行（甲/乙/去重后的既有行）：{body}"
        );
        let pick = |want: &str| {
            rows.iter()
                .find(|r| r["id"].as_str() == Some(want))
                .cloned()
                .unwrap_or_else(|| panic!("附件列表里找不到 {want}：{body}"))
        };
        let file_a = pick("t194-file-a");
        assert_eq!(
            file_a["name"].as_str(),
            Some("t194-附件甲.txt"),
            "x_file 行必须回带 name：{file_a}"
        );
        assert_eq!(
            file_a["length"].as_i64(),
            Some(1024),
            "x_file 行 length 必须取 x_file.size：{file_a}"
        );
        assert_eq!(
            file_a["work"].as_str(),
            Some(work_hit),
            "追加行必须回带 work：{file_a}"
        );
        assert_eq!(
            file_a["person"].as_str(),
            Some(owner),
            "追加行 person 必须取 x_file.creator：{file_a}"
        );
        for key in [
            "id",
            "job",
            "name",
            "extension",
            "length",
            "site",
            "type",
            "work",
            "workCompleted",
            "completed",
            "person",
            "application",
            "process",
            "lastUpdatePerson",
            "createTime",
            "updateTime",
        ] {
            assert!(
                file_a.get(key).is_some(),
                "追加行必须与 pp_c_attachment 同键同义，缺键 {key}：{file_a}"
            );
        }
        let dup = pick("t194-file-dup");
        assert_eq!(
            dup["name"].as_str(),
            Some("t194-附件-既有行"),
            "同 id 必须保留 pp_c_attachment 行：{dup}"
        );
        assert_eq!(
            body["count"].as_i64(),
            Some(rows.len() as i64),
            "count 必须是合并后的真实行数：{body}"
        );

        // ② 无附件 id 的 work：空数组 + count=0，不得因查询报错。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &uri_empty,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["count"].as_i64(),
            Some(0),
            "无附件 id 时 count 必须是 0：{body}"
        );
        assert!(
            ids_of(&body).is_empty(),
            "无附件 id 时必须返回空数组：{body}"
        );

        // ③ 连 x_data 行都没有的 work：同样空数组，不 500。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &uri_blank,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["count"].as_i64(),
            Some(0),
            "无表单行时 count 必须是 0：{body}"
        );
        assert!(ids_of(&body).is_empty(), "无表单行时必须返回空数组：{body}");

        // ④ 匿名 401：401 由全局 auth_middleware 提供，直调 router 不经过该层，
        // 故另建挂同一中间件的 Router，无 token 必须在中间件层被拒（与端点参数无关）。
        let state = shared::middleware::SecurityState {
            session_manager: shared::SessionManager::new(),
            rate_limiter: shared::RateLimiter::new(),
            pool: pool.clone(),
        };
        let guarded = axum::Router::new()
            .route(
                "/processplatform/assemble/surface/attachment/list/work/{workId}",
                axum::routing::get(crate::attachment_u2_list_work_work_id),
            )
            .layer(axum::middleware::from_fn_with_state(
                state,
                shared::middleware::auth_middleware,
            ));
        let resp = guarded
            .oneshot(
                Request::builder()
                    .uri(uri_hit.as_str())
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::UNAUTHORIZED,
            "附件列表匿名必须 401"
        );

        // ⑤ 清理并贴残留计数。
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM pp_c_attachment WHERE xid LIKE 't194-%' OR \"xwork\" LIKE 't194-%'",
            "DELETE FROM x_data WHERE bundle LIKE 't194-%'",
            "DELETE FROM x_file WHERE id LIKE 't194-%'",
            "DELETE FROM x_work WHERE id LIKE 't194-%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
        let mut residual: i64 = 0;
        for sql in [
            "SELECT COUNT(*) FROM pp_c_attachment WHERE xid LIKE 't194-%' OR \"xwork\" LIKE 't194-%'",
            "SELECT COUNT(*) FROM x_data WHERE bundle LIKE 't194-%'",
            "SELECT COUNT(*) FROM x_file WHERE id LIKE 't194-%'",
        ] {
            residual += client.query_one(sql, &[]).await.unwrap().get::<_, i64>(0);
        }
        assert_eq!(residual, 0, "t194 测试数据必须清理干净");
    }

    // ── t36：草稿软删语义──detail 族端点必须对软删行不可见 ──────────────
    // 证据：list/count 已带 deleted_at IS NULL（draft.rs:20/:73），但 detail/next/
    // prev/process/mockputtopost/start 的 SQL 都不带该过滤（draft.rs:114/:138/:162/
    // :174/:199/:224/:304/:316）。结果：被软删的草稿从「我的草稿」消失，却仍能凭
    // URL 直接读到标题/表单数据、被启动、被写入时间戳——业务正确性与数据可见性缺口。
    #[tokio::test]
    async fn draft_soft_deleted_row_invisible_across_detail_family_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let tag = format!("t36-{}", uuid::Uuid::new_v4().simple());
        let owner = format!("{tag}-owner@u2@P");
        let live = format!("{tag}-live");
        let dead = format!("{tag}-dead");
        let prefix = format!("{tag}%");

        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM pp_c_draft WHERE xid LIKE $1", &[&prefix])
            .await
            .unwrap();
        for (xid, deleted) in [(&live, false), (&dead, true)] {
            client
                .execute(
                    "INSERT INTO pp_c_draft (id, xid, xtitle, xperson, \"xcreateTime\", \"xupdateTime\", creator_person, deleted_at) VALUES ($1,$1,$2,$3,'2026-05-01 00:00:00','2026-05-01 00:00:00',$3, CASE WHEN $4 THEN NOW() ELSE NULL END)",
                    &[xid, &format!("{tag} title"), &owner, &deleted],
                )
                .await
                .unwrap();
        }
        drop(client);

        let sess = Some(shared::testing::test_session(&owner));
        let base = "/processplatform/assemble/surface/draft";

        // 基线：列表/计数已隐藏软删行（钉住既有语义，防止实现时误伤）。
        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &format!("{base}/list/my/paging/0/size/20"),
            sess.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids_of(&body),
            vec![live.clone()],
            "列表须隐藏软删行: {body}"
        );
        assert_eq!(body["count"].as_i64(), Some(1), "计数须隐藏软删行: {body}");

        // 详情族：软删行必须表现为「不存在」。next/prev 用空 data；其余用 error 信封。
        for (method, uri) in [
            ("GET", format!("{base}/{dead}")),
            ("GET", format!("{base}/list/{dead}/next/10")),
            ("GET", format!("{base}/list/{dead}/prev/10")),
            ("GET", format!("{base}/process/{dead}")),
            ("GET", format!("{base}/{dead}/start")),
            ("POST", format!("{base}/start/{dead}")),
        ] {
            let (status, body) = call_json(pool.clone(), method, &uri, sess.clone()).await;
            assert_eq!(status, StatusCode::OK, "{method} {uri} -> {body}");
            if uri.contains("/list/") {
                assert_eq!(
                    body["data"].as_array().map(|a| a.is_empty()),
                    Some(true),
                    "软删行 next/prev 须空: {body}"
                );
            } else {
                assert_eq!(
                    body["type"].as_str(),
                    Some("error"),
                    "{method} {uri} 软删行须 error: {body}"
                );
                assert_eq!(
                    body["message"].as_str(),
                    Some("draft not found"),
                    "{method} {uri}: {body}"
                );
            }
        }

        // mockputtopost 的注册路径没有 {id} 段，直接走 handler 入口。
        let res = crate::draft_mockputtopost(
            axum::Extension(pool.clone()),
            axum::extract::Path(dead.clone()),
            Some(axum::Extension(shared::testing::test_session(&owner))),
        )
        .await
        .unwrap();
        assert_eq!(
            res.0.r#type.as_deref(),
            Some("error"),
            "软删行 mockputtopost 须 error"
        );
        assert_eq!(
            res.0.message.as_deref(),
            Some("draft not found"),
            "软删行 mockputtopost 须 not found"
        );

        // 未删行仍可正常读取/启动（正向对照，防止「一律 not found」的假修复）。
        let (status, body) =
            call_json(pool.clone(), "GET", &format!("{base}/{live}"), sess.clone()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["type"].as_str(),
            Some("success"),
            "未删行 detail 须可读: {body}"
        );
        let (status, body) = call_json(
            pool.clone(),
            "POST",
            &format!("{base}/start/{live}"),
            sess.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["type"].as_str(),
            Some("success"),
            "未删行 start 须可启动: {body}"
        );

        // 软删行未被 start/mockputtopost 真正改动（xstatus 仍 NULL、时间仍为固定值）。
        let client = pool.get().await.unwrap();
        let row = client
            .query_one(
                "SELECT xstatus, \"xupdateTime\" FROM pp_c_draft WHERE xid = $1",
                &[&dead],
            )
            .await
            .unwrap();
        let status_v: Option<String> = row.get("xstatus");
        let upd_v: Option<String> = row.get("xupdateTime");
        assert!(status_v.is_none(), "软删行不得被 start 改动: {status_v:?}");
        assert_eq!(
            upd_v.as_deref(),
            Some("2026-05-01 00:00:00"),
            "软删行不得被写入时间戳: {upd_v:?}"
        );

        // 清理并断言残留 0。
        client
            .execute("DELETE FROM pp_c_draft WHERE xid LIKE $1", &[&prefix])
            .await
            .unwrap();
        let n: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM pp_c_draft WHERE xid LIKE $1",
                &[&prefix],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 0, "t36 测试数据须清理干净");
    }

    #[tokio::test]
    async fn u2_work_draft_my_paging_get_canonical_reachable() {
        // t282：规范 GET 形状必须命中会话门（401）；旧 p3 形状下线（404）；POST 兼容保留。
        for base in [
            "/processplatform/assemble/surface/work/list/my/paging",
            "/processplatform/assemble/surface/draft/list/my/paging",
        ] {
            assert_eq!(
                status_of("GET", &format!("{base}/1/size/20")).await,
                StatusCode::UNAUTHORIZED,
                "{base} GET 规范形状应命中会话门"
            );
            assert_eq!(
                status_of("GET", &format!("{base}/1/20/20")).await,
                StatusCode::NOT_FOUND,
                "{base} GET 旧 p3 形状应已下线"
            );
            assert_eq!(
                status_of("POST", &format!("{base}/1/size/20")).await,
                StatusCode::UNAUTHORIZED,
                "{base} POST 兼容形状保留"
            );
        }
    }

    #[tokio::test]
    async fn u2_fake_write_alias_non_get_returns_405() {
        // t282 P2：只读端点只保留 GET；非 GET 必须 405（Allow: GET），GET 不得 404。
        // 这些路径的 handler 都是纯 SELECT（无写 SQL、无 Session、无归属门），
        // 此前的 PUT/POST/DELETE 绑定只是「假写别名」。
        const S: &str = "/processplatform/assemble/surface";
        let p = |suffix: &str| format!("{S}{suffix}");
        let mut paths = Vec::new();
        // applicationdict path0..7（t309：path0 的 PUT/POST/DELETE 假写别名已一并治理）。
        for n in 0..=7usize {
            let segs: String = (0..=n).map(|i| format!("/p{i}")).collect();
            paths.push(p(&format!("/applicationdict/a/application/b{segs}/data")));
        }
        paths.extend([
            p("/form/f1"),
            p("/form/application/f1/a1"),
            p("/form/application/mobile/f1/a1"),
            p("/form/mobile/f1"),
            p("/form/f1/mobile"),
            p("/form/f1/application/a1"),
            p("/form/f1/application/a1/mobile"),
            p("/handover/h1"),
            p("/documentversion/list/workorworkcompleted/w1"),
            p("/workcompleted/wc1/manage"),
            p("/work/v3/workorworkcompleted/w1/permission"),
            p("/data/workcompleted/from/data/wc1"),
            p("/data/workcompleted/from/item/wc1"),
            p("/data/workcompleted/wc1/from/data"),
            p("/data/workcompleted/wc1/from/item"),
            p("/data/workcompleted/wc1"),
            p("/serialnumber/s1"),
            p("/work/w1"),
            // t309 ③：多方法族里 DELETE/PUT 仍绑纯 SELECT handler 的路径。
            p("/sign/s1"),
            p("/sign/task/t1"),
            p("/task/t1"),
            p("/task/manage/t1"),
            p("/taskcompleted/manage/tc1"),
        ]);
        for path in paths {
            assert_ne!(
                status_of("GET", &path).await,
                StatusCode::NOT_FOUND,
                "{path} GET 应仍注册"
            );
            for method in ["PUT", "POST", "DELETE"] {
                let resp = router(shared::testing::mock_pool())
                    .oneshot(
                        Request::builder()
                            .uri(&path)
                            .method(method)
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                assert_eq!(
                    resp.status(),
                    StatusCode::METHOD_NOT_ALLOWED,
                    "{path} {method} 必须是 405，不得是假写成功"
                );
                // t282 P4：405 的 Allow 头必须指向对应 GET，客户端据此改用 GET。
                let allow = resp
                    .headers()
                    .get(axum::http::header::ALLOW)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                assert!(
                    allow.contains("GET"),
                    "{path} {method} 的 405 必须带 Allow: GET，实际 {allow:?}"
                );
            }
        }
        // t309 ③：`/task/{id}/manage` 与 `/taskcompleted/{id}/manage` 只有 DELETE 一条假写绑定，
        // 没有任何写语义；删除绑定后非 GET 不得再落到旧只读 handler（404 或 405 皆可）。
        // 注意：GET 仍会命中通用的 `/task/{count}/{credential}`、`/taskcompleted/{count}/{credential}`
        // 计数路由（503 mock pool），那是另一条既有只读路由，不是被删的别名，故不在此断言 GET。
        for path in [p("/task/t1/manage"), p("/taskcompleted/tc1/manage")] {
            for method in ["PUT", "POST", "DELETE"] {
                let st = status_of(method, &path).await;
                assert!(
                    st == StatusCode::METHOD_NOT_ALLOWED || st == StatusCode::NOT_FOUND,
                    "{path} {method} 旧假写别名应已下线（405/404），实际 {st}"
                );
            }
        }
    }

    // ── t286：附件读族跨用户授权三角（匿名 401 / 非属主 403 / 属主放行）──

    #[tokio::test]
    async fn attachment_read_family_cross_user_gates_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let tag = format!("t286-{}", uuid::Uuid::new_v4().simple());
        let owner = format!("{tag}-owner@u2@P");
        let stranger = format!("{tag}-stranger@u2@P");
        let work = format!("{tag}-work");
        let wc = format!("{tag}-wc");
        let att = format!("{tag}-att");
        let prefix = format!("{tag}%");

        let cleanup = [
            "DELETE FROM pp_c_attachment WHERE id LIKE $1",
            "DELETE FROM x_workcompleted WHERE id LIKE $1",
            "DELETE FROM x_work WHERE id LIKE $1",
        ];
        let client = pool.get().await.unwrap();
        for sql in cleanup {
            client.execute(sql, &[&prefix]).await.unwrap();
        }
        client
            .execute(
                "INSERT INTO x_work (id, title, process, creator) VALUES ($1,$1,'proc-1',$2)",
                &[&work, &owner],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_workcompleted (id, work_id) VALUES ($1,$2)",
                &[&wc, &work],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO pp_c_attachment (id, xwork, \"xworkCompleted\", xperson, xname, xstorage, xlength, xtext, \"xcreateTime\", \"xupdateTime\") VALUES ($1,$2,$3,$4,'a.txt','',5,'hello','2026-01-01 00:00:00','2026-01-01 00:00:00')",
                &[&att, &work, &wc, &owner],
            )
            .await
            .unwrap();
        drop(client);

        let b = "/processplatform/assemble/surface/attachment";
        // (path, 属主是否应拿到 200)：元数据族有行即 200；下载族无 blob key 时为 501，
        // 这里只要求「已过门」（非 401/403），不把存储后端行为混进授权断言。
        let cases: Vec<(String, bool)> = vec![
            (format!("{b}/{att}/available"), true),
            (format!("{b}/{att}/work/{work}"), true),
            (format!("{b}/{att}/work/{work}/text"), true),
            (format!("{b}/{att}/workcompleted/{wc}"), true),
            (format!("{b}/{att}/workorworkcompleted/{work}"), true),
            (format!("{b}/{att}/mockdeletetoget"), true),
            (format!("{b}/{att}/online/info"), true),
            (format!("{b}/{att}/work/{work}/mockdeletetoget"), true),
            (
                format!("{b}/{att}/workcompleted/{wc}/mockdeletetoget"),
                true,
            ),
            (format!("{b}/download/{att}"), false),
            (format!("{b}/download/{att}/stream"), false),
            (format!("{b}/download/{att}/work/{work}"), false),
            (format!("{b}/download/{att}/work/{work}/stream"), false),
            (format!("{b}/download/{att}/workcompleted/{wc}"), false),
            (
                format!("{b}/download/{att}/workcompleted/{wc}/stream"),
                false,
            ),
            (format!("{b}/download/work/{work}/att/{att}"), false),
            (format!("{b}/download/transfer/flag/{work}"), false),
        ];
        for (path, owner_ok) in &cases {
            let (status, body) = call_json(
                pool.clone(),
                "GET",
                path,
                Some(shared::testing::test_session(&owner)),
            )
            .await;
            if *owner_ok {
                assert_eq!(status, StatusCode::OK, "属主应 200：{path} -> {body}");
            } else {
                assert!(
                    !matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN),
                    "属主应已过门：{path} -> {status} {body}"
                );
            }
            let (status, body) = call_json(
                pool.clone(),
                "GET",
                path,
                Some(shared::testing::test_session(&stranger)),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "非属主必须 403：{path} -> {body}"
            );
            let (status, _) = call_json(pool.clone(), "GET", path, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名必须 401：{path}");
        }

        let client = pool.get().await.unwrap();
        for sql in cleanup {
            client.execute(sql, &[&prefix]).await.unwrap();
        }
    }

    // ── t301：IDOR-17 /read/{id} 归属门（匿名 401 / 非属主 403 / 属主 200；PUT 405）──

    #[tokio::test]
    async fn read_id_requires_owner_and_put_is_405_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let tag = format!("t301-{}", uuid::Uuid::new_v4().simple());
        let owner = format!("{tag}-owner@u2@P");
        let stranger = format!("{tag}-stranger@u2@P");
        let work = format!("{tag}-work");
        let read = format!("{tag}-read");
        let read_work_only = format!("{tag}-read-workonly");
        let read_no_owner = format!("{tag}-read-noowner");
        let prefix = format!("{tag}%");
        let cleanup = [
            "DELETE FROM PP_C_READ WHERE xid LIKE $1",
            "DELETE FROM x_work WHERE id LIKE $1",
        ];
        let client = pool.get().await.unwrap();
        for sql in cleanup {
            client.execute(sql, &[&prefix]).await.unwrap();
        }
        client
            .execute(
                "INSERT INTO x_work (id, title, process, creator) VALUES ($1,$1,'proc-1',$2)",
                &[&work, &owner],
            )
            .await
            .unwrap();
        // r1：xperson=A；r2：xperson=B 但 work.creator=A；r3：无任何属主源（xperson 与 xwork 均空）。
        for (rid, person, wid) in [
            (&read, owner.as_str(), work.as_str()),
            (&read_work_only, stranger.as_str(), work.as_str()),
            (&read_no_owner, "", ""),
        ] {
            client
                .execute(
                    "INSERT INTO PP_C_READ (xid, id, xjob, xwork, xperson, xidentity, xunit, xtitle, xapplication, xserial) \
                     VALUES ($1,$1,'job-1',$2,$3,'identity-A','unit-A','title-A','app-1','serial-1')",
                    &[rid, &wid, &person],
                )
                .await
                .unwrap();
        }
        drop(client);

        let path = |rid: &str| format!("/processplatform/assemble/surface/read/{rid}");
        let owner_sess = || Some(shared::testing::test_session(&owner));
        let stranger_sess = || Some(shared::testing::test_session(&stranger));

        // 匿名：401（会话门在任何 db 调用之前）。
        let (status, _) = call_json(pool.clone(), "GET", &path(&read), None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名必须 401");

        // 无关用户 B：403，且响应体不得含 A 的字段。
        let (status, body) = call_json(pool.clone(), "GET", &path(&read), stranger_sess()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "非属主必须 403：{body}");
        let body_text = body.to_string();
        for leaked in ["identity-A", "unit-A", "title-A", owner.as_str()] {
            assert!(
                !body_text.contains(leaked),
                "403 响应不得泄露 {leaked}：{body_text}"
            );
        }

        // PUT：该路径无更新语义 → 属主/非属主都 405（不得 200）。
        for sess in [owner_sess(), stranger_sess()] {
            let (status, _) = call_json(pool.clone(), "PUT", &path(&read), sess).await;
            assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "PUT 必须 405");
        }

        // 属主 A：200 且返回自己的行。
        let (status, body) = call_json(pool.clone(), "GET", &path(&read), owner_sess()).await;
        assert_eq!(status, StatusCode::OK, "属主必须 200：{body}");
        assert_eq!(
            body["data"]["title"], "title-A",
            "属主应看到自己的 xtitle：{body}"
        );

        // work 维度属主源：xperson 是 B，但 work.creator=A → A 可读。
        let (status, body) =
            call_json(pool.clone(), "GET", &path(&read_work_only), owner_sess()).await;
        assert_eq!(status, StatusCode::OK, "work.creator 应放行：{body}");

        // 无任何属主源：非 admin 一律 403（不虚构「人人可读」）。
        let (status, _) = call_json(pool.clone(), "GET", &path(&read_no_owner), owner_sess()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "无属主源时只允许 admin");

        let client = pool.get().await.unwrap();
        for sql in cleanup {
            client.execute(sql, &[&prefix]).await.unwrap();
        }
    }

    // ── t508：data/work mockdeletetoget 只删一次并返回 success 信封 ─────────

    /// t508（t505-2 的 RED 判据）：9 个 mockdeletetoget handler 曾删除两次，
    /// 第二次必然 0 行 → 恒回 error("work not found")，尽管行已被物理删除。
    /// 本用例覆盖 GET 别名（routes.rs 与 DELETE 同 handler）：无会话 401、
    /// 非属主 403 且行仍在、属主 200 且 type=success、data.xid=id、行已删。
    #[tokio::test]
    async fn t508_data_work_mockdeletetoget_deletes_once_and_returns_success_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t508-owner@u2@P";
        let stranger = "t508-stranger@u2@P";
        let xid = "t508-work-mockdelete";
        let uri = format!("/processplatform/assemble/surface/data/work/{xid}/mockdeletetoget");
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM PP_C_WORK WHERE xid = $1", &[&xid])
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO PP_C_WORK (id, xid, \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\") \
                 VALUES ($1, $1, $2, '2026-06-01 00:00:00', 't508-before')",
                &[&xid, &owner],
            )
            .await
            .unwrap();
        drop(client);

        let (status, _) = call_json(pool.clone(), "GET", &uri, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 GET mockdeletetoget");

        let (status, _) = call_json(
            pool.clone(),
            "GET",
            &uri,
            Some(shared::testing::test_session(stranger)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "他人 GET mockdeletetoget");

        let (status, body) = call_json(
            pool.clone(),
            "GET",
            &uri,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["type"],
            serde_json::json!("success"),
            "属主删除成功必须回 success 信封，实际 {body}"
        );
        assert_eq!(body["data"]["id"], serde_json::json!(xid));

        let client = pool.get().await.unwrap();
        let left = client
            .query_opt("SELECT xid FROM PP_C_WORK WHERE xid = $1", &[&xid])
            .await
            .unwrap();
        assert!(left.is_none(), "删除后不得残留行");
    }

    // ── t509：DELETE /data/work/{id} 的真软删语义 ──────────────────────────

    /// t509（t505-1）：`routes.rs:862` 的 DELETE 已绑 service `data_work_id_delete`
    /// （真软删 `x_work.deleted_at`），不再是只读壳：无会话 401、非属主 403 且
    /// `deleted_at` 仍空、属主 200 且 `deleted_at` 非空。
    #[tokio::test]
    async fn t509_data_work_id_delete_real_write_semantics_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t509-wk-owner";
        let other = "t509-wk-other";
        let xid = "t509-wk-del";
        let uri = format!("/processplatform/assemble/surface/data/work/{xid}");
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM x_work WHERE id = $1", &[&xid])
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_work (id, title, process, creator, create_time) \
                 VALUES ($1, 't509', 't509', $2, NOW())",
                &[&xid, &owner],
            )
            .await
            .unwrap();
        drop(client);

        let (status, _) = call_json(pool.clone(), "DELETE", &uri, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "匿名 DELETE");

        let (status, _) = call_json(
            pool.clone(),
            "DELETE",
            &uri,
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "他人 DELETE");
        let client = pool.get().await.unwrap();
        let row = client
            .query_one(
                "SELECT deleted_at IS NOT NULL AS deleted FROM x_work WHERE id = $1",
                &[&xid],
            )
            .await
            .unwrap();
        assert!(!row.get::<_, bool>("deleted"), "403 不得改动 deleted_at");
        drop(client);

        let (status, body) = call_json(
            pool.clone(),
            "DELETE",
            &uri,
            Some(shared::testing::test_session(owner)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"].as_str(), Some("success"), "{body}");
        let client = pool.get().await.unwrap();
        let row = client
            .query_one(
                "SELECT deleted_at IS NOT NULL AS deleted FROM x_work WHERE id = $1",
                &[&xid],
            )
            .await
            .unwrap();
        assert!(
            row.get::<_, bool>("deleted"),
            "属主删除后 deleted_at 必须非空"
        );
        client
            .execute("DELETE FROM x_work WHERE id = $1", &[&xid])
            .await
            .unwrap();
    }

    /// t648 / t643-2：`GET .../form/v2/lookup/workorworkcompleted/{work}` 通过
    /// work → process → form 链返回完整表单 definition，必须受 work 归属门保护。
    /// 匿名 401、他人 403 且无 definition canary、属主与管理员 200；不存在 id 不给普通会话存在性 oracle。
    #[tokio::test]
    async fn u2r_form_v2_lookup_work_enforces_work_owner_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t648-wk-owner";
        let other = "t648-wk-other";
        let work_id = "t648-wk-own";
        let proc = "t648-proc";
        let form_id = "t648-form";
        const CANARY: &str = "canary-r6a1-t648-form-definition";

        async fn wipe(pool: &deadpool_postgres::Pool) {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM pp_c_work WHERE id LIKE 't648-%'", &[])
                .await
                .unwrap();
            c.execute("DELETE FROM x_work WHERE id LIKE 't648-%'", &[])
                .await
                .unwrap();
            c.execute(
                "DELETE FROM x_process_definition WHERE id LIKE 't648-%'",
                &[],
            )
            .await
            .unwrap();
            c.execute("DELETE FROM x_cms_form WHERE id LIKE 't648-%'", &[])
                .await
                .unwrap();
        }
        wipe(&pool).await;

        let c = pool.get().await.unwrap();
        c.execute(
            "INSERT INTO pp_c_work (id, xid, \"xcreatorPerson\") VALUES ($1, $1, $2)",
            &[&work_id.to_string(), &owner.to_string()],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_work (id, title, process, creator) VALUES ($1, 't648-work', $2, $3)",
            &[&work_id.to_string(), &proc.to_string(), &owner.to_string()],
        )
        .await
        .unwrap();
        let proc_def = format!("{{\"begin\":{{\"form\":\"{form_id}\"}}}}");
        c.execute(
            "INSERT INTO x_process_definition (id, name, process_definition) VALUES ($1, 't648-proc', $2)",
            &[&proc.to_string(), &proc_def],
        )
        .await
        .unwrap();
        let form_def =
            format!("{{\"moduleList\":{{\"m1\":{{\"label\":\"{CANARY}\",\"name\":\"f1\"}}}}}}");
        c.execute(
            "INSERT INTO x_cms_form (id, app_id, name, definition, status, creator) VALUES ($1, 't648-app', 't648-form', $2, 'draft', $3)",
            &[&form_id.to_string(), &form_def, &owner.to_string()],
        )
        .await
        .unwrap();
        drop(c);

        let uri = format!(
            "/processplatform/assemble/surface/form/v2/lookup/workorworkcompleted/{work_id}"
        );
        let (anon, anon_body) = call_json(pool.clone(), "GET", &uri, None).await;
        assert_eq!(anon, StatusCode::UNAUTHORIZED, "匿名 {uri} 必须 401");
        assert!(
            !anon_body.to_string().contains(CANARY),
            "匿名不得读到表单定义: {anon_body}"
        );
        let (b_status, b_body) = call_json(
            pool.clone(),
            "GET",
            &uri,
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(b_status, StatusCode::FORBIDDEN, "他人 {uri} 必须 403");
        assert!(
            !b_body.to_string().contains(CANARY),
            "他人不得读到表单定义: {b_body}"
        );
        for (who, label) in [(owner, "属主"), ("admin", "管理员")] {
            let (status, body) = call_json(
                pool.clone(),
                "GET",
                &uri,
                Some(shared::testing::test_session(who)),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{label} GET {uri}: {body}");
            assert!(
                body.to_string().contains(CANARY),
                "{label} 应读到绑定表单定义: {body}"
            );
        }

        let missing =
            "/processplatform/assemble/surface/form/v2/lookup/workorworkcompleted/t648-missing";
        let (anon_missing, _) = call_json(pool.clone(), "GET", missing, None).await;
        assert_eq!(
            anon_missing,
            StatusCode::UNAUTHORIZED,
            "匿名不存在 id 仍 401"
        );
        let (other_missing, _) = call_json(
            pool.clone(),
            "GET",
            missing,
            Some(shared::testing::test_session(other)),
        )
        .await;
        assert_eq!(
            other_missing,
            StatusCode::FORBIDDEN,
            "普通会话不存在 id 仍 403"
        );

        wipe(&pool).await;
    }
}

#[cfg(test)]
mod issue756_tests {
    use crate::u2_support::{u2_snap_cursor_order, u2_snap_cursor_predicate};
    use std::cmp::Ordering;

    fn parse_op(predicate: &str) -> &'static str {
        if predicate.contains(") < (SELECT") {
            "<"
        } else if predicate.contains(") > (SELECT") {
            ">"
        } else {
            panic!("unexpected cursor predicate: {predicate}")
        }
    }

    fn parse_desc(order: &str) -> bool {
        if order.contains("DESC") {
            true
        } else if order.contains("ASC") {
            false
        } else {
            panic!("unexpected cursor order: {order}")
        }
    }

    /// Simulates SQL ORDER BY + tuple comparison on the same TEXT columns.
    /// Predicate and order come from the production SQL builders, so a
    /// single-column xcreateTime cursor cannot satisfy this test.
    fn cursor_page(
        rows: &[(&str, &str)],
        anchor: &str,
        predicate: &str,
        order: &str,
        count: usize,
    ) -> Vec<String> {
        let op = parse_op(predicate);
        let desc = parse_desc(order);
        let anchor_row = *rows
            .iter()
            .find(|(_, id)| *id == anchor)
            .expect("anchor exists");
        let mut sorted = rows.to_vec();
        sorted.sort();
        if desc {
            sorted.reverse();
        }
        sorted
            .into_iter()
            .filter(|r| {
                let c = r.cmp(&anchor_row);
                if op == "<" {
                    c == Ordering::Less
                } else {
                    c == Ordering::Greater
                }
            })
            .take(count)
            .map(|(_, id)| id.to_string())
            .collect()
    }

    /// 5 snapshots; s2a and s2b share the exact same xcreateTime.
    fn fixture() -> Vec<(&'static str, &'static str)> {
        vec![
            ("2026-01-04T00:00:00Z", "s4"),
            ("2026-01-03T00:00:00Z", "s3"),
            ("2026-01-02T00:00:00Z", "s2b"),
            ("2026-01-02T00:00:00Z", "s2a"),
            ("2026-01-01T00:00:00Z", "s1"),
        ]
    }

    /// #756: every cursor helper must use a total (xcreateTime, id) order so
    /// rows sharing the same xcreateTime are never skipped as a group.
    #[test]
    fn issue756_cursor_sql_uses_composite_tuple_order() {
        let src = include_str!("u2_support.rs");
        let helpers = [
            "u2_snap_page_access_filtered",
            "u2_snap_page_all",
            "u2_snap_cursor_filtered_access_filtered",
            "u2_snap_manage_cursor",
        ];
        for helper in helpers {
            let start = src
                .find(&format!("pub(crate) async fn {helper}("))
                .unwrap_or_else(|| panic!("{helper} not found"));
            let end = src[start..]
                .find("\npub(crate) ")
                .map(|p| start + p)
                .unwrap_or(src.len());
            let body = &src[start..end];
            assert!(
                body.contains("u2_snap_cursor_predicate("),
                "{helper}: cursor predicate must use u2_snap_cursor_predicate"
            );
            assert!(
                body.contains("u2_snap_cursor_order("),
                "{helper}: ORDER BY must use u2_snap_cursor_order"
            );
        }
        let p1 = u2_snap_cursor_predicate("<", 1);
        assert!(
            p1.contains("(\"xcreateTime\", \"id\") < (SELECT \"xcreateTime\", \"id\" FROM \"pp_c_snap\" WHERE id = $1 AND \"xcreateTime\" IS NOT NULL)"),
            "unexpected predicate: {p1}"
        );
        let p2 = u2_snap_cursor_predicate(">", 2);
        assert!(
            p2.contains("WHERE id = $2 AND"),
            "anchor index must follow bound params"
        );
        assert_eq!(
            u2_snap_cursor_order(true),
            "\"xcreateTime\" DESC, \"id\" DESC"
        );
        assert_eq!(
            u2_snap_cursor_order(false),
            "\"xcreateTime\" ASC, \"id\" ASC"
        );
    }

    #[test]
    fn issue756_same_time_group_traversal_visits_every_snapshot_once() {
        let rows = fixture();
        let expected_desc = vec!["s4", "s3", "s2b", "s2a", "s1"];

        // Normal / filtered next (forward=false): tuple < anchor, DESC.
        let mut anchor = "s4".to_string();
        let mut seen = vec![anchor.clone()];
        loop {
            let page = cursor_page(
                &rows,
                &anchor,
                &u2_snap_cursor_predicate("<", 1),
                u2_snap_cursor_order(true),
                2,
            );
            if page.is_empty() {
                break;
            }
            anchor = page.last().unwrap().clone();
            seen.extend(page);
        }
        assert_eq!(
            seen, expected_desc,
            "next cursor must not skip same-time rows"
        );

        // Normal / filtered prev (forward=true): tuple > anchor, ASC, caller reverses.
        let mut anchor = "s1".to_string();
        let mut seen_prev = vec![anchor.clone()];
        loop {
            let mut page = cursor_page(
                &rows,
                &anchor,
                &u2_snap_cursor_predicate(">", 1),
                u2_snap_cursor_order(false),
                1,
            );
            page.reverse();
            if page.is_empty() {
                break;
            }
            anchor = page.first().unwrap().clone();
            seen_prev.extend(page);
        }
        assert_eq!(
            seen_prev,
            vec!["s1", "s2a", "s2b", "s3", "s4"],
            "prev cursor must not skip same-time rows"
        );

        // Same-time boundary: anchor on one half of the tie must reach the other.
        let next_from_tie = cursor_page(
            &rows,
            "s2b",
            &u2_snap_cursor_predicate("<", 1),
            u2_snap_cursor_order(true),
            2,
        );
        assert_eq!(next_from_tie, vec!["s2a", "s1"]);
        let mut prev_from_tie = cursor_page(
            &rows,
            "s2a",
            &u2_snap_cursor_predicate(">", 1),
            u2_snap_cursor_order(false),
            2,
        );
        prev_from_tie.reverse();
        assert_eq!(prev_from_tie, vec!["s3", "s2b"]);

        // Manage cursor keeps its (>, ASC) / (<, DESC then reverse) direction semantics.
        let mut anchor = "s1".to_string();
        let mut manage_next = Vec::new();
        loop {
            let page = cursor_page(
                &rows,
                &anchor,
                &u2_snap_cursor_predicate(">", 1),
                u2_snap_cursor_order(false),
                2,
            );
            if page.is_empty() {
                break;
            }
            anchor = page.last().unwrap().clone();
            manage_next.extend(page);
        }
        assert_eq!(
            manage_next,
            vec!["s2a", "s2b", "s3", "s4"],
            "manage next must not skip same-time rows"
        );
        let mut manage_prev = cursor_page(
            &rows,
            "s4",
            &u2_snap_cursor_predicate("<", 1),
            u2_snap_cursor_order(true),
            2,
        );
        manage_prev.reverse();
        assert_eq!(
            manage_prev,
            vec!["s2b", "s3"],
            "manage prev must not skip same-time row"
        );
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn issue756_same_time_snapshot_cursor_pages_real_db() {
        use crate::u2_support::{
            u2_snap_cursor_filtered, u2_snap_page_access_filtered, u2_snap_page_all,
        };
        use shared::testing::test_pool;

        let pool = test_pool();
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM \"pp_c_snap\" WHERE id LIKE 'issue756-%'", &[])
            .await
            .unwrap();
        let rows = [
            ("issue756-s4", "2026-01-04T00:00:00Z"),
            ("issue756-s3", "2026-01-03T00:00:00Z"),
            ("issue756-s2b", "2026-01-02T00:00:00Z"),
            ("issue756-s2a", "2026-01-02T00:00:00Z"),
            ("issue756-s1", "2026-01-01T00:00:00Z"),
        ];
        for (id, ts) in rows {
            c.execute(
                "INSERT INTO \"pp_c_snap\" (id, xid, xtitle, xapplication, \"xcreateTime\", \"xupdateTime\") \
                 VALUES ($1, $1, 'issue756', 'app-a', $2, $2)",
                &[&id, &ts],
            )
            .await
            .unwrap();
        }
        let expected = vec![
            "issue756-s4",
            "issue756-s3",
            "issue756-s2b",
            "issue756-s2a",
            "issue756-s1",
        ];

        let mut anchor = expected[0].to_string();
        let mut visited = vec![anchor.clone()];
        loop {
            let page = u2_snap_page_all(&pool, &anchor, 2, false).await.unwrap();
            if page.is_empty() {
                break;
            }
            let ids: Vec<String> = page.iter().map(|r| r.get::<_, String>("xid")).collect();
            anchor = ids.last().unwrap().clone();
            visited.extend(ids);
        }
        assert_eq!(
            visited, expected,
            "u2_snap_page_all must visit every snapshot"
        );

        let access =
            u2_snap_page_access_filtered(&pool, "issue756-s2b", 2, false, Some(("1=1", "u1")))
                .await
                .unwrap();
        let ids: Vec<String> = access.iter().map(|r| r.get::<_, String>("xid")).collect();
        assert_eq!(ids, vec!["issue756-s2a", "issue756-s1"]);

        let filtered =
            u2_snap_cursor_filtered(&pool, "issue756-s2b", 2, false, "xapplication", "app-a")
                .await
                .unwrap();
        let ids: Vec<String> = filtered.iter().map(|r| r.get::<_, String>("xid")).collect();
        assert_eq!(ids, vec!["issue756-s2a", "issue756-s1"]);

        c.execute("DELETE FROM \"pp_c_snap\" WHERE id LIKE 'issue756-%'", &[])
            .await
            .unwrap();
    }
}
