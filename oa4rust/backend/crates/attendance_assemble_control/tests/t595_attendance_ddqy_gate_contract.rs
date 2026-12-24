// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t595：attendance 钉钉/企微同步记录与打卡明细读门回归契约（RED→GREEN）。
//!
//! 修前：`GET /dingding|qywx/sync/list` 与 `PUT /dingding|qywx/attendance/list/{id}/next/{count}`
//! 既不取 Session 也不按归属过滤，匿名或任意登录用户可读全公司同步记录与打卡明细。
//! 修复口径：
//! - sync/list：同步记录表无归属列，同族 sync/start、delete/all 都是管理员档 ⇒
//!   无会话 401、非 admin 403、admin 200（按 type 过滤）。
//! - attendance/list_next：必须先有会话；admin 可读全部或按 body.user 过滤；
//!   非 admin 省略/指定本人时只返回本人行，显式指定他人 403。
//!
//! 需要真实 PostgreSQL：`DB_REQUIRED=1 cargo test -p attendance_assemble_control --test t595_attendance_ddqy_gate_contract`。

#[cfg(test)]
mod t595_attendance_ddqy_gate_contract {
    use attendance_assemble_control::attendance_assemble_control_router;
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use deadpool_postgres::Pool;
    use serde_json::{Value, json};
    use shared::testing::{is_db_available, test_pool, test_session, upsert_fixture_person};
    use tower::ServiceExt;

    const OWNER: &str = "t595-owner";
    const OTHER: &str = "t595-other";
    const ADMIN: &str = "t595-admin";
    const ADMIN_ROLE: &str = "t595-admin-role";

    // 明细 canary 放在 location_result（响应字段 locationResult），同步记录 canary 放在 exception_message。
    const DD_A: &str = "t595-dd-canary-a";
    const DD_B: &str = "t595-dd-canary-b";
    const QW_A: &str = "t595-qw-canary-a";
    const QW_B: &str = "t595-qw-canary-b";
    const SYNC_DD: &str = "t595-sync-canary-dd";
    const SYNC_QW: &str = "t595-sync-canary-qw";

    const DETAIL_TABLES: [&str; 2] = ["x_attendance_dingding_detail", "x_attendance_qywx_detail"];

    // 两个用例共用同批 t595- 夹具，串行化 seed/cleanup，避免并发互相删行。
    static SEED_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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
            .header("content-type", "application/json")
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

    async fn purge_fixture_rows(c: &deadpool_postgres::Client) {
        for table in DETAIL_TABLES {
            c.execute(&format!("DELETE FROM {table} WHERE id LIKE 't595-%'"), &[])
                .await
                .expect("clean detail");
        }
        c.execute(
            "DELETE FROM x_attendance_sync_record WHERE id LIKE 't595-%'",
            &[],
        )
        .await
        .expect("clean sync record");
    }

    async fn seed(pool: &Pool) {
        let c = pool.get().await.expect("db client");
        purge_fixture_rows(&c).await;

        c.execute(
            "INSERT INTO x_attendance_dingding_detail \
             (id, user_id, time, checkin_type, location_result, source_type, group_id, create_time, update_time) \
             VALUES ('t595-dd-a', $1, '2026-09-01 09:00:00', '上班', $2, 'dingtalk', 't595-g', '2026-09-01 09:00:00', '2026-09-01 09:00:00'), \
                    ('t595-dd-b', $3, '2026-09-01 09:05:00', '上班', $4, 'dingtalk', 't595-g', '2026-09-01 09:05:00', '2026-09-01 09:05:00')",
            &[
                &OWNER.to_string(),
                &DD_A.to_string(),
                &OTHER.to_string(),
                &DD_B.to_string(),
            ],
        )
        .await
        .expect("seed dingding detail");

        c.execute(
            "INSERT INTO x_attendance_qywx_detail \
             (id, user_id, time, checkin_type, location_result, source_type, group_id, create_time, update_time) \
             VALUES ('t595-qw-a', $1, '2026-09-01 09:10:00', '上班', $2, 'qywx', 't595-g', '2026-09-01 09:10:00', '2026-09-01 09:10:00'), \
                    ('t595-qw-b', $3, '2026-09-01 09:15:00', '上班', $4, 'qywx', 't595-g', '2026-09-01 09:15:00', '2026-09-01 09:15:00')",
            &[
                &OWNER.to_string(),
                &QW_A.to_string(),
                &OTHER.to_string(),
                &QW_B.to_string(),
            ],
        )
        .await
        .expect("seed qywx detail");

        c.execute(
            "INSERT INTO x_attendance_sync_record \
             (id, type, status, exception_message, start_date, end_date, create_time, update_time) \
             VALUES ('t595-sync-dd', 'dingding', '成功', $1, '2026-09-01', '2026-09-02', '2026-09-02 00:00:00', '2026-09-02 00:00:00'), \
                    ('t595-sync-qw', 'qywx', '成功', $2, '2026-09-01', '2026-09-02', '2026-09-02 00:00:00', '2026-09-02 00:00:00')",
            &[&SYNC_DD.to_string(), &SYNC_QW.to_string()],
        )
        .await
        .expect("seed sync record");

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
            upsert_fixture_person(&c, pid, pid, "t595 fixture").await;
        }
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, $2, 't595-unit')",
            &[&ADMIN.to_string(), &ADMIN_ROLE.to_string()],
        )
        .await
        .expect("seed admin link");
    }

    async fn cleanup(pool: &Pool) {
        let c = pool.get().await.expect("db client");
        purge_fixture_rows(&c).await;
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
    async fn ddqy_detail_list_requires_session_and_owner_scope() {
        if !is_db_available().await {
            return;
        }
        let _guard = SEED_LOCK.lock().await;
        let pool = test_pool();
        seed(&pool).await;
        let app = attendance_assemble_control_router(pool.clone());

        // (uri, 本人行 id, 本人 canary, 同渠道他人行 id, 同渠道他人 canary, 另一渠道 canary)
        let cases = [
            (
                "/attendance/assemble/control/dingding/attendance/list/t595-/next/20",
                "t595-dd-a",
                DD_A,
                "t595-dd-b",
                DD_B,
                QW_A,
            ),
            (
                "/attendance/assemble/control/qywx/attendance/list/t595-/next/20",
                "t595-qw-a",
                QW_A,
                "t595-qw-b",
                QW_B,
                DD_A,
            ),
        ];
        for (uri, own_id, own_canary, peer_id, peer_canary, foreign_canary) in cases {
            // ── 匿名：无论带不带 body 都 401 ──────────────────────────────
            let (st, body) = call(&app, None, Method::PUT, uri, json!({})).await;
            assert_eq!(st, StatusCode::UNAUTHORIZED, "匿名 {uri} 必须 401：{body}");
            assert!(
                !body.contains(own_canary) && !body.contains(peer_canary),
                "匿名 401 不得夹带明细：{body}"
            );
            let (st, body) = call(&app, None, Method::PUT, uri, json!({"user": OWNER})).await;
            assert_eq!(
                st,
                StatusCode::UNAUTHORIZED,
                "匿名指定 user {uri} 必须 401：{body}"
            );

            // ── 非 admin 点名他人：403，且不回任何明细 ────────────────────
            for (who, target) in [(OTHER, OWNER), (OWNER, OTHER)] {
                let (st, body) =
                    call(&app, Some(who), Method::PUT, uri, json!({"user": target})).await;
                assert_eq!(
                    st,
                    StatusCode::FORBIDDEN,
                    "{who} 指定他人 {target} {uri} 必须 403：{body}"
                );
                assert!(
                    !body.contains(own_canary)
                        && !body.contains(peer_canary)
                        && !body.contains(own_id),
                    "403 不得夹带他人明细：{body}"
                );
            }

            // ── 非 admin OTHER：省略 / 空串 / 指定本人 ⇒ 200 且只有本人行 ──
            for req in [json!({}), json!({"user": ""}), json!({"user": OTHER})] {
                let (st, body) = call(&app, Some(OTHER), Method::PUT, uri, req).await;
                assert_eq!(st, StatusCode::OK, "非 admin {uri} {body} 应 200：{body}");
                assert!(
                    body.contains(peer_id) && body.contains(peer_canary),
                    "非 admin 应见本人行 {peer_id}：{body}"
                );
                assert!(
                    !body.contains(own_id)
                        && !body.contains(own_canary)
                        && !body.contains(foreign_canary),
                    "非 admin 不得见他人或别渠道行：{body}"
                );
            }

            // ── 非 admin OWNER：省略 / 指定本人 ⇒ 200 且只有本人行 ────────
            for req in [json!({}), json!({"user": OWNER})] {
                let (st, body) = call(&app, Some(OWNER), Method::PUT, uri, req).await;
                assert_eq!(st, StatusCode::OK, "属主 {uri} 应 200：{body}");
                assert!(
                    body.contains(own_id) && body.contains(own_canary),
                    "属主应见本人行 {own_id}：{body}"
                );
                assert!(
                    !body.contains(peer_id)
                        && !body.contains(peer_canary)
                        && !body.contains(foreign_canary),
                    "属主不得见他人或别渠道行：{body}"
                );
            }

            // ── admin 省略 user：全量（本人 + 他人，且不串渠道） ────────────
            let (st, body) = call(&app, Some(ADMIN), Method::PUT, uri, json!({})).await;
            assert_eq!(st, StatusCode::OK, "admin {uri} 应 200：{body}");
            assert!(
                body.contains(own_id)
                    && body.contains(own_canary)
                    && body.contains(peer_id)
                    && body.contains(peer_canary),
                "admin 应见全量明细：{body}"
            );
            assert!(
                !body.contains(foreign_canary),
                "admin {uri} 不得串到另一渠道明细：{body}"
            );

            // ── admin 指定 user：按 user 过滤，只见目标行 ────────────────
            let (st, body) =
                call(&app, Some(ADMIN), Method::PUT, uri, json!({"user": OWNER})).await;
            assert_eq!(st, StatusCode::OK, "admin 按 user {uri} 应 200：{body}");
            assert!(
                body.contains(own_id) && body.contains(own_canary),
                "admin 按 user 过滤应含目标行 {own_id}：{body}"
            );
            assert!(
                !body.contains(peer_id) && !body.contains(peer_canary),
                "admin 按 user 过滤不得含非目标行 {peer_id}：{body}"
            );
        }
        cleanup(&pool).await;
    }

    #[tokio::test]
    async fn ddqy_sync_list_admin_only() {
        if !is_db_available().await {
            return;
        }
        let _guard = SEED_LOCK.lock().await;
        let pool = test_pool();
        seed(&pool).await;
        let app = attendance_assemble_control_router(pool.clone());

        // (uri, 本渠道记录 id, 本渠道 canary, 另一渠道记录 id, 另一渠道 canary)
        let cases = [
            (
                "/attendance/assemble/control/dingding/sync/list",
                "t595-sync-dd",
                SYNC_DD,
                "t595-sync-qw",
                SYNC_QW,
            ),
            (
                "/attendance/assemble/control/qywx/sync/list",
                "t595-sync-qw",
                SYNC_QW,
                "t595-sync-dd",
                SYNC_DD,
            ),
        ];
        for (uri, own_id, own_canary, peer_id, peer_canary) in cases {
            let (st, body) = call(&app, None, Method::GET, uri, Value::Null).await;
            assert_eq!(st, StatusCode::UNAUTHORIZED, "匿名 {uri} 必须 401：{body}");
            assert!(
                !body.contains(own_canary) && !body.contains(own_id),
                "匿名 401 不得夹带同步记录：{body}"
            );

            for who in [OTHER, OWNER] {
                let (st, body) = call(&app, Some(who), Method::GET, uri, Value::Null).await;
                assert_eq!(
                    st,
                    StatusCode::FORBIDDEN,
                    "非 admin {who} {uri} 必须 403：{body}"
                );
                assert!(
                    !body.contains(own_canary) && !body.contains(own_id),
                    "非 admin 403 不得夹带同步记录：{body}"
                );
            }

            let (st, body) = call(&app, Some(ADMIN), Method::GET, uri, Value::Null).await;
            assert_eq!(st, StatusCode::OK, "admin {uri} 应 200：{body}");
            assert!(
                body.contains(own_id) && body.contains(own_canary),
                "admin 应见 {own_id}：{body}"
            );
            assert!(
                !body.contains(peer_id) && !body.contains(peer_canary),
                "type 过滤应只见本渠道记录：{body}"
            );
        }
        cleanup(&pool).await;
    }
}
