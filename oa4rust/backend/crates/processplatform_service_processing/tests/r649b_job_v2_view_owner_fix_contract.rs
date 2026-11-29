// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! R649b job_v2_view 归属门真修复契约：RED(跨人200泄露activity_token)→GREEN(403/读不到)。
//! 走真实路由 oneshot，注入 Extension(test_session) 模拟已认证会话；匿名臂不注入。

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use deadpool_postgres::Pool;
use tower::ServiceExt;

const SCRATCH_DB: &str = "oa_r649b_job_view";
const ALICE: &str = "r649b-alice";
const BOB: &str = "r649b-bob";
const ADMIN: &str = "r649b-admin";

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
    c.execute("INSERT INTO auth_role (id,name) VALUES ('r649b-admin-role','admin') ON CONFLICT (id) DO NOTHING", &[]).await.unwrap();
    for p in [ADMIN] {
        c.execute("INSERT INTO auth_person (id,unique_id,name,password_hash) VALUES ($1,$1,'r649b admin','r649b-fixture-noop') ON CONFLICT (id) DO UPDATE SET unique_id=EXCLUDED.unique_id", &[&p]).await.unwrap();
        c.execute("INSERT INTO auth_person_role (person_id,role_id,unit_id) VALUES ($1,'r649b-admin-role','r649b-unit') ON CONFLICT DO NOTHING", &[&p]).await.unwrap();
    }
    c.execute("INSERT INTO x_work (id,title,process,creator) VALUES ('r649b-work','r649b-work-title','r649b-proc',$1)", &[&BOB]).await.unwrap();
    c.execute("INSERT INTO x_task (id,title,work,activity,activity_token,person,task_status) VALUES ('r649b-bob-task','r649b-bob-private-title','r649b-work','r649b-activity','r649b-secret-activity-token',$1,'wait')", &[&BOB]).await.unwrap();
    c.execute("INSERT INTO x_task (id,title,work,activity,activity_token,person,task_status) VALUES ('r649b-alice-task','r649b-alice-title','r649b-work','r649b-activity','r649b-alice-token',$1,'wait')", &[&ALICE]).await.unwrap();
}

async fn view(pool: &Pool, actor: Option<&str>, person: &str) -> (StatusCode, String) {
    let app = processplatform_service_processing::router(pool.clone());
    let uri = format!(
        "/api/processplatform/service/processing/job/v2/r649b-work/person/{}/view",
        person
    );
    let mut req = Request::builder().uri(&uri).body(Body::empty()).unwrap();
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
async fn job_v2_view_owner_gate_six_arms() {
    let pool = fresh_scratch().await;
    seed(&pool).await;

    // ① RED 核心：alice 换路径 person=bob → 跨人读须403，body 不含 bob 私有 title/activity_token
    let (s1, b1) = view(&pool, Some(ALICE), BOB).await;
    println!(
        "R649B_ARM1_CROSS_PERSON status={} leaked_title={} leaked_token={}",
        s1.as_u16(),
        b1.contains("r649b-bob-private-title"),
        b1.contains("r649b-secret-activity-token")
    );
    assert_eq!(s1, StatusCode::FORBIDDEN, "① alice 读 bob 视图必须 403");
    assert!(
        !b1.contains("r649b-bob-private-title"),
        "① 不得泄露 bob 任务标题"
    );
    assert!(
        !b1.contains("r649b-secret-activity-token"),
        "① 不得泄露 activity_token"
    );

    // ② 本人读自己正常
    let (s2, b2) = view(&pool, Some(ALICE), ALICE).await;
    println!(
        "R649B_ARM2_OWNER status={} has_own={}",
        s2.as_u16(),
        b2.contains("r649b-alice-title")
    );
    assert_eq!(s2, StatusCode::OK, "② 本人读自己必须 200");
    assert!(b2.contains("r649b-alice-title"), "② 本人须见自身任务");
    assert!(
        !b2.contains("r649b-bob-private-title"),
        "② 本人视图不含 bob 任务"
    );

    // ③ admin 读他人
    let (s3, b3) = view(&pool, Some(ADMIN), BOB).await;
    println!(
        "R649B_ARM3_ADMIN status={} has_bob={}",
        s3.as_u16(),
        b3.contains("r649b-bob-private-title")
    );
    assert_eq!(s3, StatusCode::OK, "③ admin 读他人必须 200");
    assert!(
        b3.contains("r649b-bob-private-title"),
        "③ admin 须见 bob 任务"
    );

    // ④ person 空串拉全量分支：alice 非 admin 必须被拒（URL 空段用 %20? 空路径段路由不匹配）
    // 用空格填充路径段（URL 编码 %20）→ person 非空但 trim 后空，模拟原 $2='' 全量分支的等价绕过尝试
    let (s4, b4) = view(&pool, Some(ALICE), "%20").await;
    println!(
        "R649B_ARM4_BLANK_PERSON status={} leaked={}",
        s4.as_u16(),
        b4.contains("r649b-bob-private-title")
    );
    assert_ne!(s4, StatusCode::OK, "④ 空白 person 非 admin 不得放行");
    assert!(
        !b4.contains("r649b-bob-private-title"),
        "④ 空白 person 不得拉全量"
    );

    // ⑤ 匿名层：不注入 Session → handler u4_session 401
    let (s5, _) = view(&pool, None, BOB).await;
    println!("R649B_ARM5_ANON_HANDLER status={}", s5.as_u16());
    assert_eq!(s5, StatusCode::UNAUTHORIZED, "⑤ 无会话层必须 401");

    // ⑥ 源码守卫：签名含 session + u4_session/require_owner + 门在 SQL 前
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/u2.rs"))
        .expect("read u2.rs");
    let sig = "pub async fn job_v2_view";
    let start = src.find(sig).expect("job_v2_view");
    let search_from = start + sig.len();
    let next = src[search_from..]
        .find("pub async fn")
        .map(|i| i + search_from)
        .unwrap_or(src.len());
    let seg = &src[start..next];
    println!(
        "R649B_SOURCE_GUARD has_session={} u4_session={} gate_before_sql={}",
        seg.contains("session: Option<Extension<"),
        seg.contains("u4_session"),
        seg.find("u4_require_actor").unwrap_or(usize::MAX)
            < seg.find(".query(").unwrap_or(usize::MAX)
    );
    assert!(
        seg.contains("session: Option<Extension<"),
        "⑥ 签名须含 session"
    );
    assert!(seg.contains("u4_session"), "⑥ 须取会话");
    assert!(seg.contains("u4_require_actor"), "⑥ 须归属门");
    let gate_pos = seg.find("u4_require_actor").expect("gate exists");
    let sql_pos = seg.find(".query(").expect("sql exists");
    assert!(gate_pos < sql_pos, "⑥ 门必须先于 SQL");

    drop_scratch().await;
    println!("R649B_SIX_ARMS_ALL_OK");
}
