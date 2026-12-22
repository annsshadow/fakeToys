// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t592：`attachment2_id_office_preview_type_type` 两种响应形状的契约钉。
//!
//! 设计出处：`docs/work/oa4rust/plans/2026-11-08-018-feat-oa4rust-remaining-gap-closure-plan.md`
//! U5：能渲染的 Office 文档返回 `{html, contentType: text/html}`；
//! 其余一律降级为 `{content: base64, contentType: <真实 mime>}`。
//! 因此「html 分支」与「降级分支」的键集不同是**有意契约**，不是漏键。
//!
//! 本测试用 scratch 库 + 真 handler 钉住：
//! - 非 Office 文件 → `{id, name, content, contentType}`，**没有 html**，content 是原字节的 base64；
//! - 最小 .docx（zip + word/document.xml）→ `{id, name, html, contentType:text/html}`，html 含正文。

use axum::extract::{Extension, Path};
use base64::Engine as _;
use deadpool_postgres::Pool;
use file_assemble_control::attachment2_id_office_preview_type_type;
use shared::session::Session;
use std::io::Write;

const SCRATCH_DBS: [&str; 3] = [
    "oa_t592_preview_fallback",
    "oa_t592_preview_rendered",
    "oa_t592_preview_stranger",
];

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

async fn fresh_scratch(scratch_db: &str) -> Pool {
    let admin = pool_to("postgres");
    let c = admin.get().await.expect("admin 连接");
    c.execute(
        &format!("DROP DATABASE IF EXISTS {scratch_db} WITH (FORCE)"),
        &[],
    )
    .await
    .expect("drop scratch");
    c.execute(&format!("CREATE DATABASE {scratch_db}"), &[])
        .await
        .expect("create scratch");
    drop(c);
    let pool = pool_to(scratch_db);
    shared::migrate::run_migrations(&pool)
        .await
        .expect("scratch 库迁移");
    pool
}

async fn drop_scratch(scratch_db: &str) {
    if let Ok(c) = pool_to("postgres").get().await {
        let _ = c
            .execute(
                &format!("DROP DATABASE IF EXISTS {scratch_db} WITH (FORCE)"),
                &[],
            )
            .await;
    }
}

fn session(person: &str) -> Session {
    Session {
        token: format!("t592-{person}"),
        person_unique: person.to_string(),
        created_at: chrono::Utc::now().naive_utc(),
        expires_at: (chrono::Utc::now() + chrono::Duration::hours(1)).naive_utc(),
    }
}

async fn seed_file(pool: &Pool, id: &str, extension: &str, mime: &str, bytes: &[u8]) {
    let c = pool.get().await.expect("scratch 连接");
    let content = base64::engine::general_purpose::STANDARD.encode(bytes);
    c.execute(
        "INSERT INTO FILE_FILE (id, name, person, extension, mime_type, content, length) \
         VALUES ($1, $2, 't592-owner', $3, $4, $5, $6)",
        &[
            &id,
            &"预览样本",
            &extension,
            &mime,
            &content,
            &(bytes.len() as i64),
        ],
    )
    .await
    .expect("seed FILE_FILE");
}

async fn preview(pool: &Pool, id: &str, person: &str) -> serde_json::Value {
    let resp = attachment2_id_office_preview_type_type(
        Extension(pool.clone()),
        Extension(session(person)),
        Path((id.to_string(), "any".to_string())),
    )
    .await
    .expect("handler 不应报错");
    serde_json::to_value(&resp.0).expect("可序列化")
}

/// 最小可解析 .docx：一个 zip，含 word/document.xml 的一段正文。
fn minimal_docx(text: &str) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut zw = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zw.start_file("word/document.xml", opts).expect("zip entry");
        zw.write_all(
            format!(
                r#"<?xml version="1.0"?><w:document><w:body><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:body></w:document>"#
            )
            .as_bytes(),
        )
        .expect("zip write");
        zw.finish().expect("zip finish");
    }
    buf
}

#[tokio::test]
async fn fallback_branch_returns_content_not_html() {
    let pool = fresh_scratch(SCRATCH_DBS[0]).await;
    let raw = b"plain text payload";
    seed_file(&pool, "t592-txt", "txt", "text/plain", raw).await;

    let v = preview(&pool, "t592-txt", "t592-owner").await;
    let data = &v["data"];
    let keys: Vec<&String> = data.as_object().expect("对象").keys().collect();
    assert_eq!(keys, ["content", "contentType", "id", "name"], "{v}");
    assert_eq!(data["contentType"], "text/plain");
    assert_eq!(
        data["content"],
        base64::engine::general_purpose::STANDARD.encode(raw),
        "降级分支回原始字节的 base64"
    );
    assert!(data.get("html").is_none(), "降级分支不带 html：{v}");

    drop_scratch(SCRATCH_DBS[0]).await;
}

#[tokio::test]
async fn rendered_branch_returns_html() {
    let pool = fresh_scratch(SCRATCH_DBS[1]).await;
    let docx = minimal_docx("你好 offer");
    seed_file(
        &pool,
        "t592-docx",
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        &docx,
    )
    .await;

    let v = preview(&pool, "t592-docx", "t592-owner").await;
    let data = &v["data"];
    let keys: Vec<&String> = data.as_object().expect("对象").keys().collect();
    assert_eq!(keys, ["contentType", "html", "id", "name"], "{v}");
    assert_eq!(data["contentType"], "text/html");
    assert!(
        data["html"]
            .as_str()
            .unwrap_or_default()
            .contains("你好 offer"),
        "html 必须含正文：{v}"
    );

    drop_scratch(SCRATCH_DBS[1]).await;
}

#[tokio::test]
async fn stranger_cannot_preview() {
    let pool = fresh_scratch(SCRATCH_DBS[2]).await;
    seed_file(&pool, "t592-txt", "txt", "text/plain", b"x").await;
    let got = attachment2_id_office_preview_type_type(
        Extension(pool.clone()),
        Extension(session("t592-stranger")),
        Path(("t592-txt".to_string(), "any".to_string())),
    )
    .await;
    assert!(
        matches!(got, Err(shared::error::AppError::Forbidden)),
        "非属主必须 403：{:?}",
        got.err()
    );
    drop_scratch(SCRATCH_DBS[2]).await;
}
