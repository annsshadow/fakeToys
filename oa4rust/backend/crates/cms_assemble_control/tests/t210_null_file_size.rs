// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t210：`x_cms_file.size` 是可空 BIGINT（`023_create_cms_assemble_tables.sql:61`
//! `size BIGINT DEFAULT 0`，DEFAULT 只覆盖省略列的 INSERT），`file_copy_u3` 用
//! `source.get::<_, i64>("size")` 解码：一行显式 NULL 就让 tokio-postgres 的
//! `Row::get` panic → 500。
//!
//! 本测试在一次性 scratch 库造 size IS NULL 的源文件，带会话直调 handler，
//! 断言不 panic 且复制行 size 为 0。

use axum::extract::{Extension, Path};
use cms_assemble_control::file_copy_u3;
use deadpool_postgres::Pool;
use shared::session::Session;

const SCRATCH_DB: &str = "oa_t210_cms_file_size";
const PERSON: &str = "t210-person@P";

fn session_for(person: &str) -> Extension<Session> {
    let s: Session = serde_json::from_value(serde_json::json!({
        "token": "t210-probe",
        "person_unique": person,
        "created_at": "2026-01-01T00:00:00",
        "expires_at": "2099-01-01T00:00:00"
    }))
    .expect("构造测试 Session");
    Extension(s)
}

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:scratch@localhost:55571/oa4rust_test".into());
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
        .expect("scratch 库迁移");
    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO x_cms_file (id, app_id, name, size, content_type, content_base64, creator) \
         VALUES ('t210-file', 'app', 'n.txt', NULL, 'text/plain', 'aGk=', $1)",
        &[&PERSON.to_string()],
    )
    .await
    .expect("seed size IS NULL");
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

#[tokio::test]
async fn null_size_does_not_panic_file_copy() {
    let pool = fresh_scratch().await;
    // 旧实现 panic at lib.rs:12372。
    let res = file_copy_u3(
        Extension(pool.clone()),
        session_for(PERSON),
        Path(("t210-file".to_string(), "app2".to_string())),
    )
    .await
    .expect("file_copy_u3 不得 panic");
    let data = res.0.data.expect("缺 data");
    let new_id = data
        .get("copiedTo")
        .and_then(|v| v.as_str())
        .expect("缺 copiedTo")
        .to_string();

    let c = pool.get().await.expect("scratch 连接");
    let row = c
        .query_one("SELECT size FROM x_cms_file WHERE id = $1", &[&new_id])
        .await
        .expect("复制行必须存在");
    let size: Option<i64> = row.get("size");
    assert_eq!(size, Some(0), "NULL size 必须按 0 复制");
    drop(c);

    drop_scratch().await;
}
