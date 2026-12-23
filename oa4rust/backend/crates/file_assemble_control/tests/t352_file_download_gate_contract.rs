// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t352 IDOR-05/06 + share 保存到文件夹 RED→GREEN 真库契约。
//! 匿名 file/folder 直连下载须 Session+属主门（匿名分享另有 shareId+fileId token 通道）；
//! 分享保存到文件夹须校验目标文件夹归属（受邀接收人可保存到自己目录，不得写入他人目录）。

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use base64::Engine;
use deadpool_postgres::Pool;
use tower::ServiceExt;

const SCRATCH_DB: &str = "oa_t352_file_gate";
const ALICE: &str = "t352f-alice";
const BOB: &str = "t352f-bob";
const ADMIN: &str = "t352f-admin";
const FILE: &str = "t352f-file";
const FOLDER: &str = "t352f-folder";
const BOB_FOLDER: &str = "t352f-bob-folder";
const SHARE: &str = "t352f-share";
const SECRET: &str = "t352-file-secret";
const ZIP_ENTRY: &str = "t352f-secret.txt";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let mut cfg: deadpool_postgres::tokio_postgres::Config =
        url.parse().expect("parse DATABASE_URL");
    cfg.dbname(dbname);
    let mgr = deadpool_postgres::Manager::new(
        cfg,
        deadpool_postgres::tokio_postgres::NoTls,
    );
    deadpool_postgres::Pool::builder(mgr)
        .max_size(4)
        .build()
        .unwrap()
}

async fn fresh_scratch() -> Pool {
    let admin = pool_to("postgres");
    let c = admin.get().await.expect("admin conn");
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
        .expect("migrations");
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

async fn seed(pool: &Pool) {
    let c = pool.get().await.expect("scratch conn");
    c.execute(
        "INSERT INTO auth_role (id,name) VALUES ('t352f-admin-role','admin') ON CONFLICT (id) DO NOTHING",
        &[],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO auth_person (id,unique_id,name,password_hash) VALUES ($1,$1,'t352f admin','t352f-fixture-noop') ON CONFLICT (id) DO UPDATE SET unique_id=EXCLUDED.unique_id",
        &[&ADMIN],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO auth_person_role (person_id,role_id,unit_id) VALUES ($1,'t352f-admin-role','t352f-unit') ON CONFLICT DO NOTHING",
        &[&ADMIN],
    )
    .await
    .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(SECRET);
    c.execute(
        "INSERT INTO FILE_FOLDER (id,name,person) VALUES ($1,'t352f-alice-folder',$2),($3,'t352f-bob-folder',$4)",
        &[&FOLDER, &ALICE, &BOB_FOLDER, &BOB],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO FILE_FILE (id,name,person,superior,mime_type,content) VALUES ($1,'t352f-secret.txt',$2,$3,'text/plain',$4)",
        &[&FILE, &ALICE, &FOLDER, &encoded],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO FILE_SHARE (id,person,name,file_id,file_type,password,valid_time) VALUES ($1,$2,'t352f share',$3,'file','t352f-token',NOW() + INTERVAL '1 day')",
        &[&SHARE, &ALICE, &FILE],
    )
    .await
    .unwrap();
}

async fn call(pool: &Pool, actor: Option<&str>, method: Method, uri: &str) -> (StatusCode, Vec<u8>) {
    let app = file_assemble_control::router(pool.clone());
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    if let Some(a) = actor {
        req.extensions_mut()
            .insert(shared::testing::test_session(a));
    }
    let resp = app.oneshot(req).await.expect("oneshot");
    let status = resp.status();
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, body.to_vec())
}

#[tokio::test]
async fn t352_file_download_and_share_save_gate() {
    let pool = fresh_scratch().await;
    seed(&pool).await;

    for (name, method, uri) in [
        (
            "IDOR-05 anonymous/file/download",
            Method::GET,
            format!("/anonymous/file/{FILE}/download"),
        ),
        (
            "IDOR-05 file/anonymous/file/download",
            Method::GET,
            format!("/file/anonymous/file/{FILE}/download"),
        ),
        (
            "IDOR-05 anonymous/file/download/stream",
            Method::POST,
            format!("/anonymous/file/{FILE}/download/stream"),
        ),
        (
            "IDOR-06 folder2/download",
            Method::GET,
            format!("/folder2/{FOLDER}/download"),
        ),
        (
            "IDOR-06 file/folder2/download",
            Method::GET,
            format!("/file/folder2/{FOLDER}/download"),
        ),
    ] {
        let needle = if name.starts_with("IDOR-06") {
            ZIP_ENTRY
        } else {
            SECRET
        };
        let (s, body) = call(&pool, None, method.clone(), &uri).await;
        println!(
            "T352F_{name}_ANON status={} leaked={}",
            s.as_u16(),
            body.windows(needle.len()).any(|w| w == needle.as_bytes())
        );
        assert_eq!(s, StatusCode::UNAUTHORIZED, "{name}: 匿名须 401");
        assert!(!body.windows(needle.len()).any(|w| w == needle.as_bytes()));

        let (s, body) = call(&pool, Some(BOB), method.clone(), &uri).await;
        println!("T352F_{name}_BOB status={}", s.as_u16());
        assert_eq!(s, StatusCode::FORBIDDEN, "{name}: 非属主须 403");
        assert!(!body.windows(needle.len()).any(|w| w == needle.as_bytes()));

        let (s, body) = call(&pool, Some(ALICE), method.clone(), &uri).await;
        println!("T352F_{name}_ALICE status={}", s.as_u16());
        assert_eq!(s, StatusCode::OK, "{name}: 属主须 200");
        assert!(
            body.windows(needle.len()).any(|w| w == needle.as_bytes()),
            "{name}: 属主须拿到内容/压缩包条目"
        );

        let (s, _) = call(&pool, Some(ADMIN), method.clone(), &uri).await;
        assert_eq!(s, StatusCode::OK, "{name}: admin 须 200");
    }

    // share 保存到文件夹：有效 (shareId,fileId) 是 t227 公开 token 通道，
    // 接收人可保存到自己目录，但不得写入他人目录。
    let save_uri = format!("/share/share/{SHARE}/file/{FILE}/folder/{FOLDER}");
    let (s, _) = call(&pool, None, Method::POST, &save_uri).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "share 保存匿名须 401");
    let (s, _) = call(&pool, Some(BOB), Method::POST, &save_uri).await;
    println!("T352F_SHARE_SAVE_BOB_TO_ALICE status={}", s.as_u16());
    assert_eq!(s, StatusCode::FORBIDDEN, "B 不得保存到 A 的目录");
    let (s, _) = call(
        &pool,
        Some(BOB),
        Method::POST,
        &format!("/share/share/{SHARE}/file/{FILE}/folder/{BOB_FOLDER}"),
    )
    .await;
    println!("T352F_SHARE_SAVE_BOB_TO_OWN status={}", s.as_u16());
    assert_eq!(s, StatusCode::OK, "持有效分享对可保存到自己目录");
    let (s, _) = call(&pool, Some(ALICE), Method::POST, &save_uri).await;
    assert_eq!(s, StatusCode::OK, "属主保存到自己目录须 200");

    drop_scratch().await;
    println!("T352_FILE_GATE_ALL_OK");
}
