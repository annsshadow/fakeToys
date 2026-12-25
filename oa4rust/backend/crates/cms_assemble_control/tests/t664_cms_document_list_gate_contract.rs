// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t664: cms document list 无 Session 草稿整行导出闸门 RED→GREEN 真库契约。
//! 匿名 401；非属主 B 读不到 A 的草稿 canary；A/管理员可见；安全投影不含 content。

use axum::{
    Router,
    body::Body,
    extract::Extension,
    http::{Request, StatusCode},
};
use cms_assemble_control::cms_assemble_control_router;
use deadpool_postgres::{Manager, Pool};
use serde_json::Value;
use tower::ServiceExt;

const SCRATCH_DB: &str = "oa_t664_cms_doclist";
const ALICE: &str = "t664-alice";
const BOB: &str = "t664-bob";
const ADMIN: &str = "t664-admin";
const A_DRAFT: &str = "T664_A_DRAFT_CANARY";
const A_PUB: &str = "T664_A_PUB_CANARY";
const B_DRAFT: &str = "T664_B_DRAFT_CANARY";
const A_CIPHER: &str = "T664_A_CIPHER_CANARY";
const B_CIPHER: &str = "T664_B_CIPHER_CANARY";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres@localhost:5432/postgres".into());
    let mut cfg: deadpool_postgres::tokio_postgres::Config = url.parse().expect("DATABASE_URL");
    cfg.dbname(dbname);
    let mgr = Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    Pool::builder(mgr).max_size(4).build().unwrap()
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

async fn seed(pool: &Pool) {
    let c = pool.get().await.expect("seed conn");
    c.batch_execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES \
           ('t664-alice','t664-alice','alice','t664-fixture-noop'),\
           ('t664-bob','t664-bob','bob','t664-fixture-noop'),\
           ('t664-admin','t664-admin','admin','t664-fixture-noop') ON CONFLICT (id) DO NOTHING;\
         INSERT INTO auth_role (id, name, deleted_at, disable) VALUES ('t664-role','admin',NULL,false) ON CONFLICT (id) DO NOTHING;\
         INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('t664-admin','t664-role','t664-unit') ON CONFLICT DO NOTHING;",
    )
    .await
    .expect("seed persons");
    c.batch_execute(&format!(
        "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) VALUES \
           ('t664-a-draft','t664 alice draft {A_DRAFT}','{A_DRAFT}','{ALICE}','{ALICE}','draft'),\
           ('t664-a-pub','t664 alice pub {A_PUB}','{A_PUB}','{ALICE}','{ALICE}','published'),\
           ('t664-b-draft','t664 bob draft {B_DRAFT}','{B_DRAFT}','{BOB}','{BOB}','draft');\
         INSERT INTO x_cms_document_cipher (id, doc_id, cipher_text, person_id) VALUES \
           ('t664-cipher-a-draft','t664-a-draft','{A_CIPHER}','{ALICE}'),\
           ('t664-cipher-b-draft','t664-b-draft','{B_CIPHER}','{BOB}');"
    ))
    .await
    .expect("seed documents");
}

async fn call(
    app: &Router,
    who: Option<&str>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, String) {
    let mut builder = Request::builder().method(method).uri(uri);
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    let req = builder
        .body(match body {
            Some(v) => Body::from(v.to_string()),
            None => Body::empty(),
        })
        .unwrap();
    let resp = match who {
        Some(p) => {
            app.clone()
                .layer(Extension(shared::testing::test_session(p)))
                .oneshot(req)
                .await
        }
        None => app.clone().oneshot(req).await,
    }
    .expect("oneshot");
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("body");
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn t664_cms_document_list_gate() {
    let pool = fresh_scratch().await;
    seed(&pool).await;
    let app = cms_assemble_control_router(pool.clone());

    let routes = [
        ("PUT", "/document/draft/list/x/next/10"),
        ("POST", "/document/draft/list/x/next/10/mockputtopost"),
        ("PUT", "/document/filter/list/x/next/10"),
        ("POST", "/document/filter/list/x/next/10/mockputtopost"),
        ("PUT", "/document/filter/list/x/prev/10"),
        ("POST", "/document/filter/list/x/prev/10/mockputtopost"),
        ("PUT", "/document/filter/list/1/size/10"),
        ("POST", "/document/filter/list/1/size/10/mockputtopost"),
        ("PUT", "/document/cipher/filter/list/1/size/10"),
        (
            "POST",
            "/document/cipher/filter/list/1/size/10/mockputtopost",
        ),
    ];
    for (method, uri) in routes {
        let (st, body) = call(&app, None, method, uri, None).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "匿名 {method} {uri}: {body}");
        assert!(!body.contains(A_DRAFT), "匿名不得泄漏 {uri}");
    }

    // B 读 A 草稿：列表行过滤后 200 空集（不见 canary）。
    let (st, body) = call(
        &app,
        Some(BOB),
        "PUT",
        "/document/draft/list/x/next/10",
        None,
    )
    .await;
    println!(
        "T664_DRAFT_B status={} leaked={}",
        st.as_u16(),
        body.contains(A_DRAFT)
    );
    assert_eq!(st, StatusCode::OK, "B draft list: {body}");
    assert!(!body.contains(A_DRAFT), "B 不得读 A 草稿 canary");
    assert!(!body.contains("t664-a-draft"), "B 不得见 A 草稿 id");
    assert!(body.contains(B_DRAFT), "B 应可见本人草稿");

    // A 读自己草稿 200 含 canary；admin 全量可见 A+B 草稿。
    let (st, body) = call(
        &app,
        Some(ALICE),
        "PUT",
        "/document/draft/list/x/next/10",
        None,
    )
    .await;
    println!(
        "T664_DRAFT_A status={} leaked={}",
        st.as_u16(),
        body.contains(A_DRAFT)
    );
    assert_eq!(st, StatusCode::OK, "A draft list: {body}");
    assert!(body.contains(A_DRAFT), "A 应见自己草稿 canary");
    assert!(!body.contains(B_DRAFT), "A 不得见 B 草稿");
    let (st, body) = call(
        &app,
        Some(ADMIN),
        "PUT",
        "/document/draft/list/x/next/10",
        None,
    )
    .await;
    println!(
        "T664_DRAFT_ADMIN status={} leaked={}",
        st.as_u16(),
        body.contains(A_DRAFT)
    );
    assert_eq!(st, StatusCode::OK, "admin draft list: {body}");
    assert!(
        body.contains(A_DRAFT) && body.contains(B_DRAFT),
        "admin 应见全量草稿"
    );

    // filter next/prev/paging：B 不见 A 草稿；A 可见；admin 可见。
    for uri in [
        "/document/filter/list/x/next/10",
        "/document/filter/list/x/prev/10",
        "/document/filter/list/1/size/10",
    ] {
        let (st, body) = call(&app, Some(BOB), "PUT", uri, None).await;
        assert_eq!(st, StatusCode::OK, "B {uri}");
        assert!(!body.contains(A_DRAFT), "B 不得见 A 草稿 {uri}");
        let (st, body) = call(&app, Some(ALICE), "PUT", uri, None).await;
        assert_eq!(st, StatusCode::OK, "A {uri}");
        assert!(body.contains(A_DRAFT), "A 应见自己草稿 {uri}");
        let (st, body) = call(&app, Some(ADMIN), "PUT", uri, None).await;
        assert_eq!(st, StatusCode::OK, "admin {uri}");
        assert!(
            body.contains(A_DRAFT) && body.contains(B_DRAFT),
            "admin {uri}"
        );
    }

    // 安全投影：文档列表不再回整行 content；密文列表不回 cipher_text。
    let (_, body) = call(
        &app,
        Some(ALICE),
        "PUT",
        "/document/filter/list/1/size/10",
        None,
    )
    .await;
    assert!(
        !body.contains(r#""content""#),
        "document list leaked content: {body}"
    );
    assert!(
        !body.contains(A_CIPHER),
        "document list leaked cipher: {body}"
    );
    let (st, body) = call(
        &app,
        Some(ALICE),
        "PUT",
        "/document/cipher/filter/list/1/size/10",
        None,
    )
    .await;
    println!(
        "T664_CIPHER_A status={} leaked={}",
        st.as_u16(),
        body.contains("t664-cipher-a-draft")
    );
    assert_eq!(st, StatusCode::OK, "A cipher list: {body}");
    assert!(
        body.contains("t664-cipher-a-draft"),
        "A 应见自己文档的密文行"
    );
    assert!(
        !body.contains(r#""cipher_text""#),
        "cipher list leaked cipher_text: {body}"
    );
    let (st, body) = call(
        &app,
        Some(BOB),
        "PUT",
        "/document/cipher/filter/list/1/size/10",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "B cipher list: {body}");
    assert!(!body.contains("t664-cipher-a-draft"), "B 不得见 A 的密文行");
    assert!(
        body.contains("t664-cipher-b-draft"),
        "B 应见自己文档的密文行"
    );
    let (st, body) = call(
        &app,
        Some(ADMIN),
        "PUT",
        "/document/cipher/filter/list/1/size/10",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "admin cipher list: {body}");
    assert!(
        body.contains("t664-cipher-a-draft") && body.contains("t664-cipher-b-draft"),
        "admin 应见全部密文行"
    );

    // paging + keyword（动态占位参数）不回归并且仍按读门过滤。
    let (st, body) = call(
        &app,
        Some(BOB),
        "PUT",
        "/document/filter/list/1/size/10",
        Some(serde_json::json!({"keyword": "t664"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "B paging keyword: {body}");
    assert!(!body.contains(A_DRAFT), "B paging keyword 不得见 A 草稿");
}
