// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! T23（A 类权限缺陷修复）：attachment_u2b_batch_download_zip_by_job / by_work
//! 两个批量下载 handler 原本不取 session，u2_att_batch_zip 仅按 xjob/xwork + xsite
//! 查全部附件打包，无任何归属校验——匿名或任意登录请求都能下载他人 job/work 下附件。
//! 按用户裁定「除了超管，只能下载自己 job/work 下的附件」修：无会话 401；超管放行；
//! 普通用户仅当该 job/work+site 下所有附件 xperson 均为本人时放行，否则 403（不静默空 200）。

use axum::body::Body;
use axum::http::{Request, StatusCode};
use deadpool_postgres::Pool;
use tower::ServiceExt;

const SCRATCH_DB: &str = "oa_t23_batch_dl";
const SITE: &str = "t23-site";
const JOB_OWN: &str = "t23-job-own";
const JOB_OTHER: &str = "t23-job-other";
const WORK_OWN: &str = "t23-work-own";
const WORK_OTHER: &str = "t23-work-other";
const PERSON_OWN: &str = "t23-owner";
const PERSON_OTHER: &str = "t23-other";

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

async fn seed_admin(pool: &Pool, tag: &str) -> String {
    let c = pool.get().await.expect("admin seed 连接");
    let person = format!("t23-admin-{tag}");
    let role = format!("t23-role-{tag}");
    c.execute(
        "INSERT INTO auth_role (id, name, deleted_at, disable) VALUES ($1, 'admin', NULL, false) ON CONFLICT (id) DO NOTHING",
        &[&role],
    )
    .await
    .expect("seed auth_role admin");
    shared::testing::upsert_fixture_person(&c, &person, &person, "t23 admin").await;
    c.execute(
        "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
        &[&person, &role, &format!("t23-unit-{tag}")],
    )
    .await
    .expect("seed auth_person_role");
    person
}

async fn fresh_scratch() -> (Pool, String) {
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
    // schema probe：确认归属列与站点列真存在，缺陷取证不靠臆断
    let cols: Vec<String> = c
        .query(
            "SELECT column_name FROM information_schema.columns WHERE table_name='pp_c_attachment'",
            &[],
        )
        .await
        .expect("schema probe")
        .iter()
        .map(|r| r.get::<_, String>(0))
        .collect();
    for required in ["xperson", "xjob", "xwork", "xsite", "xstorage"] {
        assert!(
            cols.iter().any(|c| c == required),
            "pp_c_attachment 缺归属列 {required}"
        );
    }
    let admin_person = seed_admin(&pool, "batch").await;
    for (id, job, work, person) in [
        ("t23-a1", JOB_OWN, WORK_OWN, PERSON_OWN),
        ("t23-a2", JOB_OTHER, WORK_OTHER, PERSON_OTHER),
    ] {
        c.execute(
            "INSERT INTO pp_c_attachment (id, xname, xjob, xwork, xsite, xperson, xstorage)              VALUES ($1, 't23.bin', $2, $3, $4, $5, NULL)",
            &[&id, &job, &work, &SITE, &person],
        )
        .await
        .expect("seed 附件行");
    }
    drop(c);
    (pool, admin_person)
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

fn job_uri(job: &str) -> String {
    format!("/processplatform/assemble/surface/attachment/batch/download/job/{job}/site/{SITE}")
}
fn work_uri(work: &str) -> String {
    format!("/processplatform/assemble/surface/attachment/batch/download/work/{work}/site/{SITE}")
}

async fn status_as(pool: &Pool, uri: &str, person: Option<&str>) -> StatusCode {
    let app = processplatform_assemble_surface::router(pool.clone());
    match person {
        Some(p) => {
            let session = shared::testing::test_session(p);
            app.layer(axum::Extension(session))
                .oneshot(
                    Request::builder()
                        .uri(uri)
                        .method("GET")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap()
                .status()
        }
        None => app
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
            .status(),
    }
}

#[tokio::test]
async fn batch_download_enforces_owner_or_admin_gate() {
    let (pool, admin) = fresh_scratch().await;

    // ① 无会话：两条正式路由 + work 的 stream 别名，全部必须 401（在拿到 blob 之前）。
    for uri in [
        job_uri(JOB_OWN),
        job_uri(JOB_OTHER),
        work_uri(WORK_OWN),
        work_uri(WORK_OTHER),
        format!("{}/stream", work_uri(WORK_OTHER)),
    ] {
        assert_eq!(
            status_as(&pool, &uri, None).await,
            StatusCode::UNAUTHORIZED,
            "匿名批量下载必须 401: {uri}"
        );
    }

    // ② 他人 job/work：普通用户 PERSON_OTHER 下载 PERSON_OWN 的附件，必须 403。
    for uri in [job_uri(JOB_OWN), work_uri(WORK_OWN)] {
        assert_eq!(
            status_as(&pool, &uri, Some(PERSON_OTHER)).await,
            StatusCode::FORBIDDEN,
            "越权批量下载必须 403: {uri}"
        );
    }

    // ③ 本人 job/work：PERSON_OWN 下载自己的附件，必须 200（不得误伤合法路径）。
    for uri in [job_uri(JOB_OWN), work_uri(WORK_OWN)] {
        assert_eq!(
            status_as(&pool, &uri, Some(PERSON_OWN)).await,
            StatusCode::OK,
            "本人批量下载必须放行 200: {uri}"
        );
    }

    // ④ 超管：admin 下载他人 job/work，必须 200（超管全量放行）。
    for uri in [job_uri(JOB_OTHER), work_uri(WORK_OTHER)] {
        assert_eq!(
            status_as(&pool, &uri, Some(&admin)).await,
            StatusCode::OK,
            "超管批量下载他人 job/work 必须放行 200: {uri}"
        );
    }

    drop_scratch().await;
}

/// T23 B 类静态守卫：u2_att_batch_zip 必须做 admin 放行 + 其余按 xperson 归属判定，
/// 且两个 handler 必须接收 session（无会话 401 由 u4_require_session 在 handler 层完成）。
#[test]
fn batch_download_handlers_enforce_ownership_gate() {
    // 2026-12-19（t413 顺手修）：`u2_att_batch_zip` 已被此前的重构搬到
    // u2_support.rs，两个下载 handler 在 attachment.rs；守卫此前只读 lib.rs，
    // 搬家后一直红（与 t413 无关）。语义不变，只把读取面跟上代码布局。
    let src = [
        include_str!("../src/lib.rs"),
        include_str!("../src/u2_support.rs"),
        include_str!("../src/attachment.rs"),
    ]
    .join("\n");

    let start = src
        .find("async fn u2_att_batch_zip(")
        .expect("u2_att_batch_zip 定义");
    let body = &src[start..];
    let end = body
        .find("/// (文件名, 字节) 序列打包 zip")
        .unwrap_or(body.len());
    let body = &body[..end];
    assert!(
        body.contains("u2_is_admin"),
        "u2_att_batch_zip 必须先按 u2_is_admin 放行超管"
    );
    assert!(
        body.contains("xperson"),
        "u2_att_batch_zip 必须按 pp_c_attachment.xperson 校验归属"
    );
    assert!(
        body.contains("AppError::Forbidden"),
        "u2_att_batch_zip 越权必须返回 403（AppError::Forbidden），不得静默空 200"
    );

    for name in [
        "pub async fn attachment_u2b_batch_download_zip_by_job(",
        "pub async fn attachment_u2b_batch_download_zip_by_work(",
    ] {
        let s = src
            .find(name)
            .unwrap_or_else(|| panic!("缺 handler {name}"));
        let sig = &src[s..];
        let e = sig
            .find(") -> Result<axum::response::Response")
            .unwrap_or(sig.len());
        let sig = &sig[..e];
        assert!(
            sig.contains("session"),
            "批量下载 handler 必须接收 session 才能做 401/403 门: {name}"
        );
    }
}
