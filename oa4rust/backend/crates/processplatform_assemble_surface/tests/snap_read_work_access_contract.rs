// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t688：snap 读口家族的会话门与 work 读归属门。
//!
//! 缺陷：`snap_u2_get` 已有 `u4_work_read_access`（t460），但同文件 13 个列表/类型读口
//! 没有会话与归属过滤，任意登录用户可列举或按 work/workCompleted 查他人 snap 元数据。
//!
//! 修后口径：匿名 401；非 admin 仅见自己有 work 读权限的 snap；
//! 真库 RED→GREEN：HEAD 下 13 个读口全部匿名 200 且跨用户泄露 canary。

use axum::body::{Body, to_bytes};
use axum::extract::Extension;
use axum::http::{Method, Request, StatusCode};
use deadpool_postgres::Pool;
use tower::ServiceExt;

const SCRATCH: &str = "oa_t688_snap_gate";
const ALICE: &str = "t688-alice";
const BOB: &str = "t688-bob";
const ADMIN: &str = "t688-admin";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL").expect("真库契约需要 DATABASE_URL（DB_REQUIRED）");
    let mut cfg: deadpool_postgres::tokio_postgres::Config =
        url.parse().expect("DATABASE_URL 解析失败");
    cfg.dbname(dbname);
    let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    deadpool_postgres::Pool::builder(mgr)
        .max_size(4)
        .build()
        .expect("pool 构建失败")
}

async fn fresh_scratch(dbname: &str) -> Pool {
    let admin = pool_to("postgres");
    let c = admin.get().await.expect("admin 连接");
    c.execute(
        &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
        &[],
    )
    .await
    .expect("drop scratch");
    c.execute(&format!("CREATE DATABASE {dbname}"), &[])
        .await
        .expect("create scratch");
    drop(c);
    let pool = pool_to(dbname);
    shared::migrate::run_migrations(&pool)
        .await
        .expect("scratch 库迁移");
    pool
}

async fn drop_scratch(dbname: &str) {
    if let Ok(c) = pool_to("postgres").get().await {
        let _ = c
            .execute(
                &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
                &[],
            )
            .await;
    }
}

fn session(person: &str) -> shared::session::Session {
    shared::session::Session {
        token: format!("t688-tok-{person}"),
        person_unique: person.to_string(),
        created_at: chrono::Utc::now().naive_utc(),
        expires_at: (chrono::Utc::now() + chrono::Duration::hours(1)).naive_utc(),
    }
}

async fn seed(pool: &Pool) {
    let c = pool.get().await.expect("scratch 连接");
    c.batch_execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash) \
           VALUES ('t688-admin', 't688-admin', 't688 admin', 'x'); \
         INSERT INTO auth_role (id, name, deleted_at, disable) \
           VALUES ('t688-role', 'admin', NULL, false); \
         INSERT INTO auth_person_role (person_id, role_id, unit_id) \
           VALUES ('t688-admin', 't688-role', 't688-unit'); \
         INSERT INTO x_work (id, title, process, work_status, creator) VALUES \
           ('t688-work', 't688', 'p', 'pending', 't688-alice'), \
           ('t688-bob-work', 't688', 'p', 'pending', 't688-bob'), \
           ('t688-workcompleted', 't688', 'p', 'pending', 't688-alice'); \
         INSERT INTO x_task (id, work, person, task_status, title) VALUES \
           ('t688-task', 't688-work', 't688-alice', 'active', 't688');",
    )
    .await
    .expect("seed 身份与 work");

    for (id, title, work, work_completed, person, xtype, created) in [
        (
            "t688-earlier",
            "t688-canary-earlier",
            "t688-work",
            None,
            ALICE,
            "snap",
            "2026-12-19 10:00:01",
        ),
        (
            "t688-anchor",
            "t688-anchor",
            "t688-work",
            None,
            ALICE,
            "snap",
            "2026-12-20 10:00:01",
        ),
        (
            "t688-alice-snap",
            "t688-canary-alice",
            "t688-work",
            None,
            ALICE,
            "snap",
            "2026-12-21 10:00:01",
        ),
        (
            "t688-alice-abandoned",
            "t688-canary-alice",
            "t688-work",
            None,
            ALICE,
            "abandoned",
            "2026-12-21 10:00:02",
        ),
        (
            "t688-alice-suspend",
            "t688-canary-alice",
            "t688-work",
            None,
            ALICE,
            "suspend",
            "2026-12-21 10:00:03",
        ),
        (
            "t688-alice-wc",
            "t688-canary-alice",
            "t688-work",
            Some("t688-workcompleted"),
            ALICE,
            "snapWorkCompleted",
            "2026-12-21 10:00:04",
        ),
        (
            "t688-alice-wc-ab",
            "t688-canary-alice",
            "t688-work",
            Some("t688-workcompleted"),
            ALICE,
            "abandonedWorkCompleted",
            "2026-12-21 10:00:05",
        ),
        (
            "t688-bob-snap",
            "t688-canary-bob",
            "t688-bob-work",
            None,
            BOB,
            "snap",
            "2026-12-22 10:00:01",
        ),
        (
            "t688-admin-snap",
            "t688-canary-admin",
            "t688-bob-work",
            None,
            ADMIN,
            "snap",
            "2026-12-23 10:00:01",
        ),
    ] {
        c.execute(
            "INSERT INTO \"pp_c_snap\" (id, \"xid\", \"xtitle\", \"xwork\", \"xworkCompleted\", \
             \"xtype\", \"xperson\", \"xapplication\", \"xprocess\", \"xcreateTime\", \"xupdateTime\") \
             VALUES ($1, $1, $2, $3, $4, $5, $6, 't688-app', 't688-proc', $7, $7)",
            &[&id, &title, &work, &work_completed, &xtype, &person, &created],
        )
        .await
        .expect("seed snap");
    }
}

const LIST_URIS: &[(&str, Method)] = &[
    (
        "/processplatform/assemble/surface/snap/list/t688-anchor/next/10",
        Method::GET,
    ),
    (
        "/processplatform/assemble/surface/snap/list/t688-anchor/prev/10",
        Method::GET,
    ),
    (
        "/processplatform/assemble/surface/snap/list/my/paging/1/size/20",
        Method::GET,
    ),
    (
        "/processplatform/assemble/surface/snap/list/my/filter/1/size/20",
        Method::POST,
    ),
    (
        "/processplatform/assemble/surface/snap/list/t688-anchor/next/10/application/t688-app",
        Method::GET,
    ),
    (
        "/processplatform/assemble/surface/snap/list/t688-anchor/prev/10/application/t688-app",
        Method::GET,
    ),
    (
        "/processplatform/assemble/surface/snap/list/t688-anchor/next/10/process/t688-proc",
        Method::GET,
    ),
    (
        "/processplatform/assemble/surface/snap/list/t688-anchor/prev/10/process/t688-proc",
        Method::GET,
    ),
];

const TYPE_URIS: &[&str] = &[
    "/processplatform/assemble/surface/snap/work/t688-work/type/snap",
    "/processplatform/assemble/surface/snap/work/t688-work/type/abandoned",
    "/processplatform/assemble/surface/snap/work/t688-work/type/suspend",
    "/processplatform/assemble/surface/snap/workcompleted/t688-workcompleted/type/snapworkcompleted",
    "/processplatform/assemble/surface/snap/workcompleted/t688-workcompleted/type/abandonedworkcompleted",
];

async fn call(
    pool: &Pool,
    person: Option<&str>,
    uri: &str,
    method: Method,
) -> (StatusCode, String) {
    let mut app = processplatform_assemble_surface::router(pool.clone());
    if let Some(p) = person {
        app = app.layer(Extension(session(p)));
    }
    let body = if method == Method::POST {
        Body::from("{}")
    } else {
        Body::empty()
    };
    let req = Request::builder()
        .uri(uri)
        .method(method.clone())
        .header("content-type", "application/json")
        .body(body)
        .expect("build request");
    let resp = app.oneshot(req).await.expect("oneshot dispatch");
    let (parts, body) = resp.into_parts();
    let text =
        String::from_utf8_lossy(&to_bytes(body, usize::MAX).await.expect("read body")).into_owned();
    (parts.status, text)
}

#[tokio::test]
async fn snap_read_requires_session_and_work_access() {
    let pool = fresh_scratch(SCRATCH).await;
    seed(&pool).await;

    let all_uris: Vec<(String, Method)> = LIST_URIS
        .iter()
        .map(|(u, m)| ((*u).to_string(), m.clone()))
        .chain(TYPE_URIS.iter().map(|u| ((*u).to_string(), Method::GET)))
        .collect();
    assert_eq!(all_uris.len(), 13, "t688 覆盖 13 个 snap 读口");

    for (uri, method) in &all_uris {
        // ① 匿名必须 401，不得返回任何 metadata/canary。
        let (status, text) = call(&pool, None, uri, method.clone()).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "匿名 {method} {uri} 应 401：{text}"
        );
        assert!(
            !text.contains("t688-canary-alice"),
            "匿名 {uri} 不得泄露 canary：{text}"
        );

        // ② 无关用户 B 不得读到 A 的 canary。
        let (status, text) = call(&pool, Some(BOB), uri, method.clone()).await;
        assert!(
            status != StatusCode::OK || !text.contains("t688-canary-alice"),
            "B 在 {uri} 越权读到 A 的 snap：{text}"
        );
        // 非 my 端点对无权限的 B 必须直接 403（参数 work 明确）；my 端点过滤后 200。
        if !uri.contains("/list/my/") && !uri.contains("/workcompleted/") {
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "无 work 读权限在 {uri} 应 403：{text}"
            );
        }

        // ③ 属主 A 与 admin 200 且能看到自己的 canary（my 端点按本人 xperson 过滤）。
        let (status, text) = call(&pool, Some(ALICE), uri, method.clone()).await;
        assert_eq!(status, StatusCode::OK, "A 在 {uri} 应 200：{text}");
        assert!(
            text.contains("t688-canary-alice") || text.contains("t688-canary-earlier"),
            "A 在 {uri} 应看到自身 canary：{text}"
        );
        assert!(
            !text.contains("t688-canary-bob") && !text.contains("t688-canary-admin"),
            "A 在 {uri} 不得看到他人 canary：{text}"
        );
        let (status, text) = call(&pool, Some(ADMIN), uri, method.clone()).await;
        assert_eq!(status, StatusCode::OK, "admin 在 {uri} 应 200：{text}");
        if !uri.contains("/list/my/") {
            assert!(
                text.contains("t688-canary-alice") || text.contains("t688-canary-earlier"),
                "admin 在 {uri} 应看到全量 canary：{text}"
            );
        } else {
            assert!(
                text.contains("t688-canary-admin") && !text.contains("t688-canary-alice"),
                "admin 的 my 列表应仅本人行：{text}"
            );
        }
    }

    // ④ my 端点按本人 xperson 过滤：B 只看到自己的 canary，不看到 A/admin 的。
    for (uri, method) in LIST_URIS {
        if !uri.contains("/list/my/") {
            continue;
        }
        let (status, text) = call(&pool, Some(BOB), uri, method.clone()).await;
        assert_eq!(status, StatusCode::OK, "B 的 my 列表应 200：{text}");
        assert!(
            text.contains("t688-canary-bob") && !text.contains("t688-canary-alice"),
            "B 的 my 列表不得跨用户：{text}"
        );
    }

    drop_scratch(SCRATCH).await;
}

#[tokio::test]
async fn snap_cursor_paginates_after_work_access_filter() {
    const DB: &str = "oa_t688_snap_paging";
    let pool = fresh_scratch(DB).await;
    seed(&pool).await;
    {
        let c = pool.get().await.expect("scratch 连接");
        // 锚点（12-20 10:00）之前 9 条属 bob（不可见），其后一条属 alice（12-20 09:01）：
        // 先 LIMIT 再内存过滤会返回空页；先过滤再 LIMIT 必须返回 alice 那条。
        for idx in 1..=9 {
            let id = format!("t688-denied-{idx}");
            let time = format!("2026-12-20 11:00:{idx:02}");
            c.execute(
                "INSERT INTO \"pp_c_snap\" (id, \"xid\", \"xtitle\", \"xwork\", \"xtype\", \"xperson\", \
                 \"xapplication\", \"xprocess\", \"xcreateTime\", \"xupdateTime\") \
                 VALUES ($1, $1, 't688-canary-bob', 't688-bob-work', 'snap', $2, 't688-app', 't688-proc', $3, $3)",
                &[&id, &BOB, &time],
            )
            .await
            .expect("seed denied snap");
        }
        c.execute(
            "INSERT INTO \"pp_c_snap\" (id, \"xid\", \"xtitle\", \"xwork\", \"xtype\", \"xperson\", \
             \"xapplication\", \"xprocess\", \"xcreateTime\", \"xupdateTime\") \
             VALUES ('t688-allowed-behind', 't688-allowed-behind', 't688-canary-visible', \
             't688-work', 'snap', $1, 't688-app', 't688-proc', '2026-12-20 10:30:00', '2026-12-20 10:30:00')",
            &[&ALICE],
        )
        .await
        .expect("seed allowed snap behind denied rows");
    }

    for uri in [
        "/processplatform/assemble/surface/snap/list/t688-anchor/prev/1",
        "/processplatform/assemble/surface/snap/list/t688-anchor/prev/1/application/t688-app",
        "/processplatform/assemble/surface/snap/list/t688-anchor/prev/1/process/t688-proc",
    ] {
        let (status, text) = call(&pool, Some(ALICE), uri, Method::GET).await;
        assert_eq!(status, StatusCode::OK, "{uri}: {text}");
        assert!(
            text.contains("t688-canary-visible"),
            "应先按归属过滤再分页，{uri} 不得返回空页：{text}"
        );
        assert!(
            !text.contains("t688-canary-bob"),
            "{uri} 不得泄露他人快照：{text}"
        );
    }

    drop_scratch(DB).await;
}
