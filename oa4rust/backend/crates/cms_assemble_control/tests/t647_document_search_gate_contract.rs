// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t647: cms document_search 全文检索 Session + 归属过滤 RED→GREEN 真库契约。
//! 匿名 401；非属主搜不到他人私有草稿；属主可见自身草稿；admin 可见全量；
//! published 文档全员可读，软删除文档不可见。

use axum::{
    Router,
    body::Body,
    extract::Extension,
    http::{Request, StatusCode},
};
use cms_assemble_control::cms_assemble_control_router;
use deadpool_postgres::{Manager, Pool};
use tower::ServiceExt;

const SCRATCH_DB: &str = "oa_t647_cms_search";
const ALICE: &str = "t647-alice";
const BOB: &str = "t647-bob";
const ADMIN: &str = "t647-admin";
const DOC_PRIVATE: &str = "t647-doc-private";
const DOC_PUBLIC: &str = "t647-doc-public";
const DOC_DELETED: &str = "t647-doc-deleted";
const PRIVATE_CANARY: &str = "T647_PRIVATE_CANARY_ALPHA";
const PUBLIC_CANARY: &str = "T647_PUBLIC_CANARY_BETA";
const DELETED_CANARY: &str = "T647_DELETED_CANARY_GAMMA";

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
           ('t647-alice','t647-alice','alice','t647-fixture-noop'),\
           ('t647-bob','t647-bob','bob','t647-fixture-noop'),\
           ('t647-admin','t647-admin','admin','t647-fixture-noop') ON CONFLICT (id) DO NOTHING;\
         INSERT INTO auth_role (id, name, deleted_at, disable) VALUES ('t647-role','admin',NULL,false) ON CONFLICT (id) DO NOTHING;\
         INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('t647-admin','t647-role','t647-unit') ON CONFLICT DO NOTHING;",
    )
    .await
    .expect("seed persons");
    c.batch_execute(&format!(
        "INSERT INTO x_cms_document (id, title, content, creator_person, xdocstatus, deleted_at) VALUES \
           ('{DOC_PRIVATE}','A private','{PRIVATE_CANARY}','{ALICE}','draft',NULL),\
           ('{DOC_PUBLIC}','B public','{PUBLIC_CANARY}','{BOB}','published',NULL),\
           ('{DOC_DELETED}','A deleted','{DELETED_CANARY}','{ALICE}','published',NOW());"
    ))
    .await
    .expect("seed cms documents");
}

async fn call(app: &Router, who: Option<&str>, uri: &str) -> (StatusCode, String) {
    let req = Request::builder()
        .method("GET")
        .uri(uri)
        .body(Body::empty())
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
async fn t647_document_search_gate() {
    let pool = fresh_scratch().await;
    seed(&pool).await;
    let app = cms_assemble_control_router(pool.clone());
    let mut fails: Vec<String> = Vec::new();
    macro_rules! check {
        ($cond:expr, $($msg:tt)*) => {
            if !$cond {
                fails.push(format!($($msg)*));
            }
        };
    }

    let search = |q: &str| format!("/cms_assemble_control/document/search?q={q}");

    // ① 匿名不可检索
    let (st, body) = call(&app, None, &search(PRIVATE_CANARY)).await;
    println!(
        "T647_SEARCH_ANON status={} leaked={}",
        st.as_u16(),
        body.contains(PRIVATE_CANARY)
    );
    check!(st == StatusCode::UNAUTHORIZED, "匿名搜索期望 401 实际 {st}");
    check!(
        !body.contains(PRIVATE_CANARY),
        "匿名搜索不得返回私有草稿 canary"
    );

    // ② 非属主 B 不得搜到 A 的私有草稿，但可见 published 文档
    let (st, body) = call(&app, Some(BOB), &search(PRIVATE_CANARY)).await;
    println!(
        "T647_SEARCH_BOB status={} leaked={}",
        st.as_u16(),
        body.contains(PRIVATE_CANARY)
    );
    check!(st == StatusCode::OK, "B 搜索期望 200 实际 {st}");
    check!(
        !body.contains(PRIVATE_CANARY) && !body.contains(DOC_PRIVATE),
        "B 不得搜到 A 私有草稿"
    );
    let (st, body) = call(&app, Some(BOB), &search(PUBLIC_CANARY)).await;
    check!(
        st == StatusCode::OK && body.contains(PUBLIC_CANARY),
        "B 应可见 published 文档，实际 {st}"
    );

    // ③ 属主 A 可见自身草稿，软删除仍不可见
    let (st, body) = call(&app, Some(ALICE), &search(PRIVATE_CANARY)).await;
    println!(
        "T647_SEARCH_ALICE status={} leaked={}",
        st.as_u16(),
        body.contains(PRIVATE_CANARY)
    );
    check!(
        st == StatusCode::OK && body.contains(PRIVATE_CANARY),
        "A 应可见自身草稿，实际 {st}"
    );
    let (st, body) = call(&app, Some(ALICE), &search(DELETED_CANARY)).await;
    check!(
        st == StatusCode::OK && !body.contains(DELETED_CANARY),
        "软删除文档不得被检索，实际 {st}"
    );

    // ④ admin 可见全量（含他人草稿）
    let (st, body) = call(&app, Some(ADMIN), &search(PRIVATE_CANARY)).await;
    println!(
        "T647_SEARCH_ADMIN status={} leaked={}",
        st.as_u16(),
        body.contains(PRIVATE_CANARY)
    );
    check!(
        st == StatusCode::OK && body.contains(PRIVATE_CANARY),
        "admin 应可见 A 私有草稿，实际 {st}"
    );

    assert!(
        fails.is_empty(),
        "t647 gate failures:\n{}",
        fails.join("\n")
    );
}
