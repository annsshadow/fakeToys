// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t629（修 t625-1）RED→GREEN 真库契约：
//! documentversion_work_work、snap_work_workId_type_snap、
//! snap_workcompleted_workCompletedId_type_snapworkcompleted 三条内容读口
//! 必须 Session + x_work.creator 归属门（admin 放行），匿名 401、B 403 无 canary、A/admin 200。

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use deadpool_postgres::Pool;
use tower::ServiceExt;

const SCRATCH_DB: &str = "oa_t629_docver_snap";
const ALICE: &str = "t629-alice";
const BOB: &str = "t629-bob";
const ADMIN: &str = "t629-admin";
const ADMIN_ROLE: &str = "t629-admin-role";
const WORK: &str = "t629-work";
const WC: &str = "t629-workcompleted";
const DOCVER_SECRET: &str = "t629-docver-secret";
const SNAP_SECRET: &str = "t629-snap-secret";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let mut cfg: deadpool_postgres::tokio_postgres::Config =
        url.parse().expect("parse DATABASE_URL");
    cfg.dbname(dbname);
    let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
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
        "INSERT INTO auth_role (id,name) VALUES ($1,'admin') ON CONFLICT (id) DO NOTHING",
        &[&ADMIN_ROLE],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO auth_person (id,unique_id,name,password_hash) VALUES ($1,$1,'t629 admin','t629-fixture-noop') ON CONFLICT (id) DO UPDATE SET unique_id=EXCLUDED.unique_id",
        &[&ADMIN],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO auth_person_role (person_id,role_id,unit_id) VALUES ($1,$2,'t629-unit') ON CONFLICT DO NOTHING",
        &[&ADMIN, &ADMIN_ROLE],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO x_work (id,title,process,creator) VALUES ($1,'t629 work','t629-proc',$2)",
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
        "INSERT INTO x_document_version (id,work_id,version,content,creator) VALUES \
         ('t629-docver',$1,1,jsonb_build_object('secret',$2::text),$3)",
        &[&WORK, &DOCVER_SECRET, &ALICE],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO x_snap (id,work_id,snap_type,snap_data) VALUES \
         ('t629-snap-snap',$1,'snap',jsonb_build_object('secret',$2::text))",
        &[&WORK, &SNAP_SECRET],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO x_snap (id,work_id,snap_type,snap_data) VALUES \
         ('t629-snap-wc',$1,'snapworkcompleted',jsonb_build_object('secret',$2::text))",
        &[&WORK, &SNAP_SECRET],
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
async fn t629_docver_snap_read_gates_three_arms() {
    let pool = fresh_scratch().await;
    seed(&pool).await;

    let cases = [
        (
            "documentversion_work_work",
            format!("/processplatform/service/processing/documentversion/{WORK}/{WORK}"),
            DOCVER_SECRET,
        ),
        (
            "snap_work_workId_type_snap",
            format!("/processplatform/service/processing/snap/snap/{WORK}/{WORK}/snap"),
            SNAP_SECRET,
        ),
        (
            "snap_workcompleted_workCompletedId_type_snapworkcompleted",
            format!(
                "/processplatform/service/processing/snap/workcompleted/snapworkcompleted/{WC}/snapworkcompleted"
            ),
            SNAP_SECRET,
        ),
    ];

    for (name, uri, secret) in cases {
        let (anon_status, anon_body) = get(&pool, None, &uri).await;
        println!(
            "T629_{name}_ANON status={} leaked={}",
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
            "T629_{name}_BOB status={} leaked={}",
            bob_status.as_u16(),
            bob_body.contains(secret)
        );
        assert_eq!(
            bob_status,
            StatusCode::FORBIDDEN,
            "{name}: 非属主读 A 的内容必须 403，实际 {bob_status} body={bob_body}"
        );
        assert!(!bob_body.contains(secret), "{name}: B 不得拿到 A 的内容");

        let (alice_status, alice_body) = get(&pool, Some(ALICE), &uri).await;
        println!(
            "T629_{name}_ALICE status={} has_secret={}",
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
    println!("T629_DOCVER_SNAP_READ_GATES_ALL_OK");
}
