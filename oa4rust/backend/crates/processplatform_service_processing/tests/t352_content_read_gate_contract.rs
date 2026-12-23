// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t352 IDOR-07/08/09 RED→GREEN 真库契约：
//! 附件按 work / workcompleted 列内容与草稿按 work 读取必须 Session + work 归属门。
//! 匿名 401、非参与人 403、发起人/admin 200；修复前跨人读取 200（RED）。

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use deadpool_postgres::Pool;
use tower::ServiceExt;

const SCRATCH_DB: &str = "oa_t352_content_read";
const ALICE: &str = "t352-alice";
const BOB: &str = "t352-bob";
const ADMIN: &str = "t352-admin";
const WORK: &str = "t352-work";
const WC: &str = "t352-workcompleted";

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
        "INSERT INTO auth_role (id,name) VALUES ('t352-admin-role','admin') ON CONFLICT (id) DO NOTHING",
        &[],
    )
    .await
    .unwrap();
    for p in [ADMIN] {
        c.execute(
            "INSERT INTO auth_person (id,unique_id,name,password_hash) VALUES ($1,$1,'t352 admin','t352-fixture-noop') ON CONFLICT (id) DO UPDATE SET unique_id=EXCLUDED.unique_id",
            &[&p],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO auth_person_role (person_id,role_id,unit_id) VALUES ($1,'t352-admin-role','t352-unit') ON CONFLICT DO NOTHING",
            &[&p],
        )
        .await
        .unwrap();
    }
    c.execute(
        "INSERT INTO x_work (id,title,process,creator) VALUES ($1,'t352 work','t352-proc',$2)",
        &[&WORK, &ALICE],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO x_workcompleted (id,work_id,creator) VALUES ($1,$2,$3)",
        &[&WC, &WORK, &ALICE],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO x_attachment (id,work_id,workcompleted_id,name,content,creator) VALUES \
         ('t352-att-work',$1,$2,'work.txt','t352-work-secret',$3)",
        &[&WORK, &WC, &ALICE],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO x_draft (id,work_id,content,creator) VALUES \
         ('t352-draft',$1,'{\"t352\":\"t352-draft-secret\"}'::jsonb,$2)",
        &[&WORK, &ALICE],
    )
    .await
    .unwrap();
}

async fn get(pool: &Pool, actor: Option<&str>, uri: &str) -> (StatusCode, String) {
    let app = processplatform_service_processing::router(pool.clone());
    let mut req = Request::builder().uri(uri).body(Body::empty()).unwrap();
    if let Some(a) = actor {
        req.extensions_mut()
            .insert(shared::testing::test_session(a));
    }
    let resp = app.oneshot(req).await.expect("oneshot");
    let status = resp.status();
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8_lossy(&body).to_string())
}

#[tokio::test]
async fn t352_content_read_gate_four_arms() {
    let pool = fresh_scratch().await;
    seed(&pool).await;

    let cases = [
        (
            "IDOR-07 attachment-by-work",
            format!("/processplatform/service/processing/attachment/t352-att-work/{WORK}/{WORK}"),
            "t352-work-secret",
        ),
        (
            "IDOR-08 attachment-by-workcompleted",
            format!(
                "/processplatform/service/processing/attachment/workcompleted/t352-att-work/{WC}"
            ),
            "t352-work-secret",
        ),
        (
            "IDOR-09 draft-by-work",
            format!("/processplatform/service/processing/draft/work/{WORK}"),
            "t352-draft-secret",
        ),
    ];

    for (name, uri, secret) in cases {
        let (anon_status, anon_body) = get(&pool, None, &uri).await;
        println!(
            "T352_{name}_ANON status={} leaked={}",
            anon_status.as_u16(),
            anon_body.contains(secret)
        );
        assert_eq!(
            anon_status,
            StatusCode::UNAUTHORIZED,
            "{name}: 匿名读内容必须 401，实际 {anon_status} body={anon_body}"
        );
        assert!(!anon_body.contains(secret), "{name}: 匿名不得拿到内容");

        let (bob_status, bob_body) = get(&pool, Some(BOB), &uri).await;
        println!(
            "T352_{name}_BOB status={} leaked={}",
            bob_status.as_u16(),
            bob_body.contains(secret)
        );
        assert_eq!(
            bob_status,
            StatusCode::FORBIDDEN,
            "{name}: 非参与人读 A 的内容必须 403，实际 {bob_status} body={bob_body}"
        );
        assert!(!bob_body.contains(secret), "{name}: B 不得拿到 A 的内容");

        let (alice_status, alice_body) = get(&pool, Some(ALICE), &uri).await;
        println!(
            "T352_{name}_ALICE status={} has_secret={}",
            alice_status.as_u16(),
            alice_body.contains(secret)
        );
        assert_eq!(alice_status, StatusCode::OK, "{name}: A 本人必须 200");
        assert!(alice_body.contains(secret), "{name}: A 本人须读到内容");

        let (admin_status, admin_body) = get(&pool, Some(ADMIN), &uri).await;
        assert_eq!(admin_status, StatusCode::OK, "{name}: admin 必须 200");
        assert!(admin_body.contains(secret), "{name}: admin 须读到内容");
    }

    drop_scratch().await;
    println!("T352_CONTENT_READ_GATE_ALL_OK");
}
