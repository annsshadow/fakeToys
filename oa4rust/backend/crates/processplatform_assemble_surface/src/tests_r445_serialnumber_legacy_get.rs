// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! #445：遗留 GET 取号别名不得忽略 `name` 且恒不递增；
//! 委托到 `serialnumber_u2_generate` 后，按登记的 (process, name) 事务内自增。

use crate::router;
use axum::body::Body;
use axum::extract::{Extension, Path};
use axum::http::{Request, StatusCode};
use deadpool_postgres::Pool;
use shared::session::Session;
use tower::ServiceExt;

const SCRATCH_DB: &str = "oa_par_surface_r445";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL").expect("R445 需 DATABASE_URL 指向临时 PG");
    let mut cfg: deadpool_postgres::tokio_postgres::Config =
        url.parse().expect("DATABASE_URL 解析失败");
    cfg.dbname(dbname);
    let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    deadpool_postgres::Pool::builder(mgr)
        .max_size(4)
        .build()
        .unwrap()
}

async fn fresh_scratch() -> Pool {
    let admin = pool_to("postgres");
    let c = admin.get().await.expect("admin 连接");
    c.execute(
        &format!("DROP DATABASE IF EXISTS {SCRATCH_DB} WITH (FORCE)"),
        &[],
    )
    .await
    .expect("drop scratch");
    c.execute(&format!("CREATE DATABASE {SCRATCH_DB}"), &[])
        .await
        .expect("create scratch");
    drop(c);
    let pool = pool_to(SCRATCH_DB);
    shared::migrate::run_migrations(&pool)
        .await
        .expect("scratch 迁移");
    pool
}

async fn drop_scratch() {
    if let Ok(c) = pool_to("postgres").get().await {
        let _ = c
            .execute(
                &format!("DROP DATABASE IF EXISTS {SCRATCH_DB} WITH (FORCE)"),
                &[],
            )
            .await;
    }
}

fn admin_session() -> Session {
    Session {
        token: "r445-token".to_string(),
        person_unique: "r445-admin".to_string(),
        created_at: chrono::NaiveDateTime::default(),
        expires_at: chrono::NaiveDateTime::default(),
    }
}

#[tokio::test]
async fn legacy_get_serialnumber_generate_increments_in_transaction() {
    let pool = fresh_scratch().await;
    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash) \
         VALUES ('r445-admin', 'r445-admin', 'r445 admin', 'x')",
        &[],
    )
    .await
    .expect("seed admin person");
    c.execute(
        "INSERT INTO auth_role (id, name, disable) VALUES ('r445-role', 'admin', false)",
        &[],
    )
    .await
    .expect("seed admin role");
    c.execute(
        "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
         VALUES ('r445-admin', 'r445-role', 'r445-unit')",
        &[],
    )
    .await
    .expect("seed admin person role");
    c.execute(
        "INSERT INTO pp_c_serialnumber (id, xid, xname, xprocess, xapplication, \"xserial\") \
         VALUES ('r445-1', 'r445-1', 'name', 'r445-proc', 'r445-app', 10), \
                ('r445-2', 'r445-2', 'other', 'r445-proc', 'r445-app', 100)",
        &[],
    )
    .await
    .expect("seed serialnumber");
    drop(c);

    // 1) 匿名调用：委托后先检查会话，返回 401，不再泄漏只读记录。
    let app = router(pool.clone());
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/processplatform/assemble/surface/serialnumber/generate/process/name/name/serial/r445-proc")
                .method("GET")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("oneshot");
    assert_ne!(
        r.status(),
        StatusCode::OK,
        "遗留 GET 别名不能再匿名返回只读记录"
    );

    // 2) 带 admin 会话直调 handler：连续两次应递增，且只命中 (process, name) 行。
    let session = admin_session();
    let first = crate::serialnumber_generate_process_processId_name_name_serial(
        Extension(pool.clone()),
        Extension(session.clone()),
        Path("r445-proc".to_string()),
    )
    .await
    .expect("first generate");
    let second = crate::serialnumber_generate_process_processId_name_name_serial(
        Extension(pool.clone()),
        Extension(session),
        Path("r445-proc".to_string()),
    )
    .await
    .expect("second generate");

    assert_eq!(first.0.data.and_then(|v| v.as_i64()), Some(11));
    assert_eq!(second.0.data.and_then(|v| v.as_i64()), Some(12));

    let c = pool.get().await.expect("scratch 连接");
    let row = c
        .query_one(
            "SELECT \"xserial\" FROM pp_c_serialnumber WHERE id = 'r445-1'",
            &[],
        )
        .await
        .expect("read serial");
    assert_eq!(row.get::<_, i32>("xserial"), 12);
    let other = c
        .query_one(
            "SELECT \"xserial\" FROM pp_c_serialnumber WHERE id = 'r445-2'",
            &[],
        )
        .await
        .expect("read other serial");
    assert_eq!(
        other.get::<_, i32>("xserial"),
        100,
        "其他 name 行不得受影响"
    );
    drop(c);
    drop_scratch().await;
}
