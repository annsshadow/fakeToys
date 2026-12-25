// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t658 job_v2 投影三入口归属门真库契约：RED(匿名/B 200 泄露 activity_token/title)→GREEN(401/403)。
//! 走真实路由 oneshot，注入 Extension(test_session) 模拟已认证会话；匿名不注入。

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use deadpool_postgres::Pool;
use tower::ServiceExt;

const SCRATCH_DB: &str = "oa_t658_job_v2_projection";
const ALICE: &str = "t658-alice";
const BOB: &str = "t658-bob";
const ADMIN: &str = "t658-admin";
const JOB: &str = "t658-job";
const WORK: &str = "t658-work";
const JOB_TOKEN: &str = "t658-secret-job-token";
const TASK_TOKEN: &str = "t658-secret-task-token";
const TASK_TITLE: &str = "t658-private-task-title";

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
        "INSERT INTO auth_role (id,name) VALUES ('t658-admin-role','admin') ON CONFLICT (id) DO NOTHING",
        &[],
    )
    .await
    .unwrap();
    for p in [ADMIN] {
        c.execute(
            "INSERT INTO auth_person (id,unique_id,name,password_hash) VALUES ($1,$1,'t658 admin','t658-fixture-noop') ON CONFLICT (id) DO UPDATE SET unique_id=EXCLUDED.unique_id",
            &[&p],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO auth_person_role (person_id,role_id,unit_id) VALUES ($1,'t658-admin-role','t658-unit') ON CONFLICT DO NOTHING",
            &[&p],
        )
        .await
        .unwrap();
    }
    c.execute(
        "INSERT INTO x_work (id,title,process,creator) VALUES ($1,'t658-work-title','t658-proc',$2)",
        &[&WORK, &ALICE],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO x_task (id,title,work,activity,activity_token,person,task_status) VALUES ('t658-task',$1,$2,'t658-activity',$3,$4,'active')",
        &[&TASK_TITLE, &WORK, &TASK_TOKEN, &ALICE],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO x_job (id,work_id,person,activity_token,job_status) VALUES ($1,$2,$3,$4,'pending')",
        &[&JOB, &WORK, &ALICE, &JOB_TOKEN],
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
async fn t658_job_v2_projection_gate_contract() {
    let pool = fresh_scratch().await;
    seed(&pool).await;

    let routes = [
        (
            "person_view",
            format!("/processplatform/service/processing/v2/{JOB}/{JOB}/{ALICE}/{ALICE}/view"),
            false,
        ),
        (
            "projection_p2",
            format!("/processplatform/service/processing/v2/projection/{JOB}/{JOB}"),
            true,
        ),
        (
            "projection",
            format!("/processplatform/service/processing/job/v2/{JOB}/projection"),
            true,
        ),
    ];

    for (name, uri, with_tasks) in routes {
        let (s_anon, b_anon) = get(&pool, None, &uri).await;
        println!(
            "T658_{name}_ANON status={} leaked={}",
            s_anon.as_u16(),
            b_anon.contains(JOB_TOKEN)
        );
        assert_eq!(s_anon, StatusCode::UNAUTHORIZED, "{name}: 匿名须 401");
        assert!(
            !b_anon.contains(JOB_TOKEN),
            "{name}: 匿名不得泄露 job token"
        );

        let (s_bob, b_bob) = get(&pool, Some(BOB), &uri).await;
        println!(
            "T658_{name}_BOB status={} leaked_job={} leaked_task={} leaked_title={}",
            s_bob.as_u16(),
            b_bob.contains(JOB_TOKEN),
            b_bob.contains(TASK_TOKEN),
            b_bob.contains(TASK_TITLE),
        );
        assert_eq!(s_bob, StatusCode::FORBIDDEN, "{name}: 非属主 B 须 403");
        assert!(!b_bob.contains(JOB_TOKEN), "{name}: B 不得读 job token");
        assert!(!b_bob.contains(TASK_TOKEN), "{name}: B 不得读 task token");
        assert!(!b_bob.contains(TASK_TITLE), "{name}: B 不得读 task title");

        for (actor, label) in [(ALICE, "ALICE"), (ADMIN, "ADMIN")] {
            let (s, b) = get(&pool, Some(actor), &uri).await;
            println!(
                "T658_{name}_{label} status={} has_job_token={}",
                s.as_u16(),
                b.contains(JOB_TOKEN)
            );
            assert_eq!(s, StatusCode::OK, "{name}: {label} 须 200");
            assert!(b.contains(JOB_TOKEN), "{name}: {label} 可见 job token");
            if with_tasks {
                assert!(b.contains(TASK_TOKEN), "{name}: {label} 可见 task token");
                assert!(b.contains(TASK_TITLE), "{name}: {label} 可见 task title");
            }
        }
    }

    drop_scratch().await;
}
