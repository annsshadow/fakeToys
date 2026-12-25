// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t563：t557 F1/F2 回归契约（RED→GREEN）。
//!
//! F1：`attendanceemployeeconfig/list/all` 无 Session 全表泄露 `person_id` +
//! `config_data`；`attendanceemployeeconfig/{id}` DELETE 必须是 admin 门且
//! 非 admin 不得删他人行。
//! F2：`dingdingstatistic/person*`、`qywxstatistic/person*` 四个端点原无
//! Session 无归属门，任何匿名/登录用户可查他人月度姓名与迟到/缺勤次数。
//! 修复口径：登录+admin 可查任意；非 admin 仅本人（person_unit 追加
//! `o2_user=session.person_unique`），匿名 401。

#[cfg(test)]
mod t563_attendance_gate_contract {
    use attendance_assemble_control::attendance_assemble_control_router;
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use deadpool_postgres::Pool;
    use serde_json::{Value, json};
    use shared::testing::{is_db_available, test_pool, test_session, upsert_fixture_person};
    use tower::ServiceExt;

    const OWNER: &str = "t563-owner";
    const OTHER: &str = "t563-other";
    const ADMIN: &str = "t563-admin";
    const ADMIN_ROLE: &str = "t563-admin-role";
    const YEAR: &str = "2026";
    const MONTH: &str = "8";

    const STAT_TABLES: [&str; 2] = [
        "x_attendance_statistic_dd_person_month",
        "x_attendance_statistic_qywx_person_month",
    ];
    // 两个用例共用同批 t563- 夹具，串行化 seed/cleanup，避免并发互相删行。
    static SEED_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    fn person_uris() -> [String; 4] {
        [
            format!("/attendance/assemble/control/dingdingstatistic/person/{OWNER}/{YEAR}/{MONTH}"),
            format!(
                "/attendance/assemble/control/dingdingstatistic/person/unit/t563-unit/{YEAR}/{MONTH}"
            ),
            format!("/attendance/assemble/control/qywxstatistic/person/{OWNER}/{YEAR}/{MONTH}"),
            format!(
                "/attendance/assemble/control/qywxstatistic/person/unit/t563-unit/{YEAR}/{MONTH}"
            ),
        ]
    }

    async fn call(
        app: &Router,
        person: Option<&str>,
        method: Method,
        uri: &str,
        body: Value,
    ) -> (StatusCode, String) {
        let mut req = Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::from(body.to_string()))
            .expect("request");
        if let Some(person) = person {
            req.extensions_mut().insert(test_session(person));
        }
        let resp = app.clone().oneshot(req).await.expect("response");
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .expect("body");
        (status, String::from_utf8_lossy(&bytes).into_owned())
    }

    async fn seed(pool: &Pool) {
        let c = pool.get().await.expect("db client");
        for table in STAT_TABLES {
            c.execute(&format!("DELETE FROM {table} WHERE id LIKE 't563-%'"), &[])
                .await
                .expect("clean stat");
            c.execute(
                &format!(
                    "INSERT INTO {table} (id, o2_user, o2_unit, statistic_year, statistic_month, late_times, absenteeism_times) \
                     VALUES ('t563-row', $1, 't563-unit', $2, $3, 7, 3)"
                ),
                &[&OWNER.to_string(), &YEAR.to_string(), &MONTH.to_string()],
            )
            .await
            .expect("seed stat");
        }
        c.execute(
            "DELETE FROM x_attendance_employee_config WHERE employee_name = 't563-secret'",
            &[],
        )
        .await
        .expect("clean config");
        c.execute(
            "INSERT INTO x_attendance_employee_config \
             (id, top_unit_name, unit_name, employee_name, employee_number, config_type, \
              person_id, creator_person, creator, create_time, update_time) \
             VALUES ('t563-cfg-1', 't563-unit', 't563-unit', 't563-secret', 't563-no', 't563-type', \
                     $1, $1, $1, '2026-08-01', '2026-08-01')",
            &[&OWNER.to_string()],
        )
        .await
        .expect("seed config");

        for pid in [OWNER, OTHER, ADMIN] {
            c.execute(
                "DELETE FROM auth_person_role WHERE person_id = $1",
                &[&pid.to_string()],
            )
            .await
            .expect("clean role link");
            c.execute("DELETE FROM auth_person WHERE id = $1", &[&pid.to_string()])
                .await
                .expect("clean person");
        }
        c.execute(
            "DELETE FROM auth_role WHERE id = $1",
            &[&ADMIN_ROLE.to_string()],
        )
        .await
        .expect("clean role");
        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ($1, 'admin', false)",
            &[&ADMIN_ROLE.to_string()],
        )
        .await
        .expect("seed role");
        for pid in [OWNER, OTHER, ADMIN] {
            upsert_fixture_person(&c, pid, pid, "t563 fixture").await;
        }
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, $2, 't563-unit')",
            &[&ADMIN.to_string(), &ADMIN_ROLE.to_string()],
        )
        .await
        .expect("seed admin link");
    }

    async fn cleanup(pool: &Pool) {
        let c = pool.get().await.expect("db client");
        c.execute(
            "DELETE FROM x_attendance_employee_config WHERE employee_name = 't563-secret'",
            &[],
        )
        .await
        .expect("clean config");
        for table in STAT_TABLES {
            c.execute(&format!("DELETE FROM {table} WHERE id LIKE 't563-%'"), &[])
                .await
                .expect("clean stat");
        }
        for pid in [OWNER, OTHER, ADMIN] {
            c.execute(
                "DELETE FROM auth_person_role WHERE person_id = $1",
                &[&pid.to_string()],
            )
            .await
            .expect("clean role link");
            c.execute("DELETE FROM auth_person WHERE id = $1", &[&pid.to_string()])
                .await
                .expect("clean person");
        }
        c.execute(
            "DELETE FROM auth_role WHERE id = $1",
            &[&ADMIN_ROLE.to_string()],
        )
        .await
        .expect("clean role");
    }

    #[tokio::test]
    async fn employeeconfig_list_all_session_and_delete_admin_gate() {
        if !is_db_available().await {
            return;
        }
        let _guard = SEED_LOCK.lock().await;
        let pool = test_pool();
        seed(&pool).await;
        let app = attendance_assemble_control_router(pool.clone());
        let list_uri = "/attendance/assemble/control/attendanceemployeeconfig/list/all";
        let del_uri = "/attendance/assemble/control/attendanceemployeeconfig/t563-cfg-1";

        let (st, body) = call(&app, None, Method::GET, list_uri, Value::Null).await;
        assert_eq!(
            st,
            StatusCode::UNAUTHORIZED,
            "匿名 list/all 必须 401：{body}"
        );

        let (st, body) = call(&app, Some(OTHER), Method::GET, list_uri, Value::Null).await;
        assert_eq!(st, StatusCode::OK, "非属主 list/all 200：{body}");
        assert!(
            !body.contains("t563-cfg-1") && !body.contains(OWNER),
            "非属主不得读到他人 employee config：{body}"
        );

        let (st, body) = call(&app, Some(OWNER), Method::GET, list_uri, Value::Null).await;
        assert_eq!(st, StatusCode::OK, "属主 list/all 200：{body}");
        assert!(body.contains("t563-cfg-1"), "属主应见自身配置：{body}");

        let (st, body) = call(&app, Some(ADMIN), Method::GET, list_uri, Value::Null).await;
        assert_eq!(st, StatusCode::OK, "admin list/all 200：{body}");
        assert!(body.contains("t563-cfg-1"), "admin 应见全量配置：{body}");

        let (st, body) = call(&app, Some(OTHER), Method::DELETE, del_uri, json!({})).await;
        assert_eq!(
            st,
            StatusCode::FORBIDDEN,
            "非 admin DELETE 必须 403：{body}"
        );
        let c = pool.get().await.expect("db client");
        let row = c
            .query_one(
                "SELECT count(*)::int FROM x_attendance_employee_config WHERE id = 't563-cfg-1'",
                &[],
            )
            .await
            .expect("count");
        assert_eq!(row.get::<_, i32>(0), 1, "403 后行必须仍在");

        let (st, body) = call(&app, Some(ADMIN), Method::DELETE, del_uri, json!({})).await;
        assert_eq!(st, StatusCode::OK, "admin DELETE 应 200：{body}");
        cleanup(&pool).await;
    }

    #[tokio::test]
    async fn person_month_statistics_session_and_owner_scope() {
        if !is_db_available().await {
            return;
        }
        let _guard = SEED_LOCK.lock().await;
        let pool = test_pool();
        seed(&pool).await;
        let app = attendance_assemble_control_router(pool.clone());

        for uri in person_uris() {
            let (st, body) = call(&app, None, Method::GET, &uri, Value::Null).await;
            assert_eq!(st, StatusCode::UNAUTHORIZED, "匿名 {uri} 必须 401：{body}");

            let (st, body) = call(&app, Some(OTHER), Method::GET, &uri, Value::Null).await;
            assert_eq!(st, StatusCode::OK, "非属主 {uri} 200：{body}");
            assert!(
                !body.contains(OWNER) && !body.contains("\"lateTimes\":7"),
                "非属主 {uri} 不得读他人月统计：{body}"
            );

            let (st, body) = call(&app, Some(OWNER), Method::GET, &uri, Value::Null).await;
            assert_eq!(st, StatusCode::OK, "属主 {uri} 200：{body}");
            assert!(body.contains("\"lateTimes\":7"), "属主应见自身统计：{body}");

            let (st, body) = call(&app, Some(ADMIN), Method::GET, &uri, Value::Null).await;
            assert_eq!(st, StatusCode::OK, "admin {uri} 200：{body}");
            assert!(
                body.contains("\"lateTimes\":7"),
                "admin 应见任意统计：{body}"
            );
        }
        cleanup(&pool).await;
    }
}
