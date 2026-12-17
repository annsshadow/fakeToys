// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! O38：`FILE_FILE.length` 是可空 BIGINT（`008_file_tables.sql:19`
//! `length BIGINT DEFAULT 0`，无 NOT NULL）。`DEFAULT` 只作用于省略该列的
//! INSERT，显式写 NULL（导入/历史数据/直接 SQL）仍可落库；同表其它列与其它
//! 读取点都按 `Option<i64>` 解码，唯独复制附件 handler 用 `row.get("length")`
//! 推断为 i64：一行 `length IS NULL` 就 panic（FromSql for i64 不接受 NULL）。
//!
//! 本测试在专用 scratch 库造这样一行，带会话直调 pub handler，断言：
//! - 不 panic；
//! - NULL 按 0 解码并写进复制出的新行（与该表其它读取点口径一致）。

use axum::extract::{Extension, Path};
use deadpool_postgres::Pool;
use file_assemble_control::file_copy_attachment_attachmentId_referencetype_referenceType_reference_reference_scale_scale;
use shared::session::Session;

/// 探针专用 scratch 库（每轮重建，跑完 DROP）。
const SCRATCH_DB: &str = "oa_file_len_null_scratch";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:password@localhost:5432/oa4rust_test".into());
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
async fn null_length_copy_attachment_does_not_panic() {
    let pool = fresh_scratch().await;

    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO FILE_FILE (id, name, person, extension, length, mime_type, content) \
         VALUES ('src-null-len', 'a.txt', 'owner1', 'txt', NULL, 'text/plain', 'aGk=')",
        &[],
    )
    .await
    .expect("seed length IS NULL 行");
    drop(c);

    let now = chrono::Utc::now().naive_utc();
    let session = Session {
        token: "token-null-len".into(),
        person_unique: "owner1".into(),
        created_at: now,
        expires_at: now + chrono::Duration::hours(1),
    };

    let res = file_copy_attachment_attachmentId_referencetype_referenceType_reference_reference_scale_scale(
        Extension(pool.clone()),
        Some(Extension(session)),
        Path((
            "src-null-len".to_string(),
            "attachment".to_string(),
            "ref-null-len".to_string(),
            "1".to_string(),
        )),
    )
    .await
    .expect("复制附件不得 panic/500");

    let data = res.0.data.expect("缺 data");
    assert_eq!(
        data.get("copied"),
        Some(&serde_json::Value::Bool(true)),
        "复制必须成功: {data}"
    );

    let c = pool.get().await.expect("scratch 连接");
    let row = c
        .query_one(
            "SELECT length, content FROM FILE_FILE WHERE reference_id = 'ref-null-len'",
            &[],
        )
        .await
        .expect("复制出的新行必须存在");
    let copied_len: Option<i64> = row.get("length");
    assert_eq!(copied_len, Some(0), "NULL length 必须按 0 复制");
    let copied_content: Option<String> = row.get("content");
    assert_eq!(copied_content.as_deref(), Some("aGk="));
    drop(c);

    drop_scratch().await;
}
