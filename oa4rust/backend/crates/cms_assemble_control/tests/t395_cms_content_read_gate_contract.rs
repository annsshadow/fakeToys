// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t395: cms 内容读端点 Session + 读权限门 RED→GREEN 真库契约。
//! 覆盖 fileinfo base64、document list data、script appInfo 与 fileinfo 列表。
//! 匿名 401；非属主不得拿到内容或枚举条目；属主与 admin 200。

use axum::{
    Router,
    body::Body,
    extract::Extension,
    http::{Request, StatusCode},
};
use cms_assemble_control::cms_assemble_control_router;
use deadpool_postgres::{Manager, Pool};
use serde_json::{Value, json};
use tower::ServiceExt;

const SCRATCH_DB: &str = "oa_t395_cms_read";
const ALICE: &str = "t395-alice";
const BOB: &str = "t395-bob";
const ADMIN: &str = "t395-admin";
const MGR: &str = "t395-mgr";
const DOC_A: &str = "t395-doc-a";
const FILE: &str = "t395-file";
const FILEINFO: &str = "t395-fi";
const SCRIPT_APP: &str = "t395-app";
const FILE_SECRET_B64: &str = "VDM5NV9GSUxFX1NFQ1JFVA=="; // base64("T395_FILE_SECRET")
const DOC_SECRET: &str = "T395_DOC_CONTENT";
const SCRIPT_SECRET: &str = "T395_SCRIPT_SECRET";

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
           ('t395-alice','t395-alice','alice','t395-fixture-noop'),\
           ('t395-bob','t395-bob','bob','t395-fixture-noop'),\
           ('t395-admin','t395-admin','admin','t395-fixture-noop'),\
           ('t395-mgr','t395-mgr','mgr','t395-fixture-noop') ON CONFLICT (id) DO NOTHING;\
         INSERT INTO auth_role (id, name, deleted_at, disable) VALUES ('t395-role','admin',NULL,false) ON CONFLICT (id) DO NOTHING;\
         INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('t395-admin','t395-role','t395-unit') ON CONFLICT DO NOTHING;",
    )
    .await
    .expect("seed persons");
    c.batch_execute(&format!(
        "INSERT INTO x_cms_data_document (id, app_id, title, content, author_id, status, creator) \
           VALUES ('{DOC_A}','{SCRIPT_APP}','A draft','{DOC_SECRET}','{ALICE}','draft','{ALICE}');\
         INSERT INTO x_cms_file (id, app_id, name, content_base64, content_type, size, creator) \
           VALUES ('{FILE}','{SCRIPT_APP}','a.txt','{FILE_SECRET_B64}','text/plain',16,'{ALICE}');\
         INSERT INTO x_cms_fileinfo (id, doc_id, file_id, original_name, size, content_type, upload_person) \
           VALUES ('{FILEINFO}','{DOC_A}','{FILE}','a.txt',16,'text/plain','{ALICE}');\
         INSERT INTO x_cms_script (id, app_id, name, unique_name, script_content, imported, creator) \
           VALUES ('t395-script','{SCRIPT_APP}','s1','s1','{SCRIPT_SECRET}',false,'{ALICE}');\
         INSERT INTO x_cms_appinfo (id, app_type, alias, manager, enabled) \
           VALUES ('{SCRIPT_APP}','cms','app','{MGR}',true);"
    ))
    .await
    .expect("seed cms rows");
}

async fn call(
    app: &Router,
    who: Option<&str>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, String) {
    let mut builder = Request::builder().method(method).uri(uri);
    let req = match body {
        Some(b) => {
            builder = builder.header("content-type", "application/json");
            builder
                .body(Body::from(serde_json::to_vec(&b).unwrap()))
                .unwrap()
        }
        None => builder.body(Body::empty()).unwrap(),
    };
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
async fn t395_cms_content_read_gate() {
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

    // ① fileinfo base64 内容读
    let uri = format!("/fileinfo/{FILEINFO}/binary/base64/1000");
    let (st, _) = call(&app, None, "GET", &uri, None).await;
    check!(
        st == StatusCode::UNAUTHORIZED,
        "fileinfo anon 期望 401 实际 {st}"
    );
    let (st, body) = call(&app, Some(BOB), "GET", &uri, None).await;
    println!(
        "T395_FILEINFO_BOB status={} leaked={}",
        st.as_u16(),
        body.contains(FILE_SECRET_B64)
    );
    check!(
        st == StatusCode::FORBIDDEN || st == StatusCode::NOT_FOUND,
        "fileinfo bob 期望 403/404 实际 {st}"
    );
    check!(
        !body.contains(FILE_SECRET_B64),
        "fileinfo bob 不得拿到 base64"
    );
    let (st, body) = call(&app, Some(ALICE), "GET", &uri, None).await;
    check!(
        st == StatusCode::OK && body.contains(FILE_SECRET_B64),
        "fileinfo alice 期望 200+内容 实际 {st}"
    );
    let (st, body) = call(&app, Some(ADMIN), "GET", &uri, None).await;
    check!(
        st == StatusCode::OK && body.contains(FILE_SECRET_B64),
        "fileinfo admin 期望 200+内容 实际 {st}"
    );

    // ② document list data
    let (st, _) = call(
        &app,
        None,
        "POST",
        "/document/list/document/data",
        Some(json!({"docIds": []})),
    )
    .await;
    check!(
        st == StatusCode::UNAUTHORIZED,
        "docdata anon 期望 401 实际 {st}"
    );
    let (st, body) = call(
        &app,
        Some(BOB),
        "POST",
        "/document/list/document/data",
        Some(json!({"docIds": []})),
    )
    .await;
    println!(
        "T395_DOCDATA_BOB_EMPTY status={} leaked={}",
        st.as_u16(),
        body.contains(DOC_A)
    );
    check!(
        st == StatusCode::OK && !body.contains(DOC_A),
        "docdata bob 空 docIds 不得含 A 文档 实际 {st}"
    );
    let (st, body) = call(
        &app,
        Some(BOB),
        "POST",
        "/document/list/document/data",
        Some(json!({"docIds": [DOC_A]})),
    )
    .await;
    check!(
        st == StatusCode::FORBIDDEN || st == StatusCode::NOT_FOUND,
        "docdata bob 指定 A 期望 403/404 实际 {st}"
    );
    check!(!body.contains(DOC_SECRET), "docdata bob 不得拿到内容");
    let (st, body) = call(
        &app,
        Some(ALICE),
        "POST",
        "/document/list/document/data",
        Some(json!({"docIds": [DOC_A]})),
    )
    .await;
    check!(
        st == StatusCode::OK && body.contains(DOC_A),
        "docdata alice 期望 200 实际 {st}"
    );
    let (st, body) = call(
        &app,
        Some(ADMIN),
        "POST",
        "/document/list/document/data",
        Some(json!({"docIds": []})),
    )
    .await;
    check!(
        st == StatusCode::OK && body.contains(DOC_A),
        "docdata admin 空 docIds 应见全部 实际 {st}"
    );

    // ③ script appInfo 源码读
    let uri = format!("/script/s1/appInfo/{SCRIPT_APP}");
    let (st, _) = call(&app, None, "POST", &uri, Some(json!({}))).await;
    check!(
        st == StatusCode::UNAUTHORIZED,
        "script anon 期望 401 实际 {st}"
    );
    let (st, body) = call(&app, Some(BOB), "POST", &uri, Some(json!({}))).await;
    println!(
        "T395_SCRIPT_BOB status={} leaked={}",
        st.as_u16(),
        body.contains(SCRIPT_SECRET)
    );
    check!(st == StatusCode::FORBIDDEN, "script bob 期望 403 实际 {st}");
    check!(!body.contains(SCRIPT_SECRET), "script bob 不得拿到源码");
    let (st, body) = call(&app, Some(ALICE), "POST", &uri, Some(json!({}))).await;
    check!(
        st == StatusCode::OK && body.contains(SCRIPT_SECRET),
        "script alice 期望 200+源码 实际 {st}"
    );
    let (st, body) = call(&app, Some(ADMIN), "POST", &uri, Some(json!({}))).await;
    check!(
        st == StatusCode::OK && body.contains(SCRIPT_SECRET),
        "script admin 期望 200+源码 实际 {st}"
    );
    let (st, body) = call(&app, Some(MGR), "POST", &uri, Some(json!({}))).await;
    check!(
        st == StatusCode::OK && body.contains(SCRIPT_SECRET),
        "script app manager 期望 200+源码 实际 {st}"
    );

    // ④ fileinfo 列表（all / by document）
    let (st, _) = call(&app, None, "GET", "/fileinfo/list/all", None).await;
    check!(
        st == StatusCode::UNAUTHORIZED,
        "fileinfo list anon 期望 401 实际 {st}"
    );
    let (st, body) = call(&app, Some(BOB), "GET", "/fileinfo/list/all", None).await;
    println!(
        "T395_FILEINFO_LIST_BOB status={} leaked={}",
        st.as_u16(),
        body.contains(FILEINFO)
    );
    check!(
        st == StatusCode::OK && !body.contains(FILEINFO),
        "fileinfo list bob 不得见 A 条目 实际 {st}"
    );
    let (st, body) = call(&app, Some(ALICE), "GET", "/fileinfo/list/all", None).await;
    check!(
        st == StatusCode::OK && body.contains(FILEINFO),
        "fileinfo list alice 应见 实际 {st}"
    );
    let (st, body) = call(&app, Some(ADMIN), "GET", "/fileinfo/list/all", None).await;
    check!(
        st == StatusCode::OK && body.contains(FILEINFO),
        "fileinfo list admin 应见 实际 {st}"
    );
    let uri = format!("/fileinfo/list/document/{DOC_A}");
    let (st, body) = call(&app, Some(BOB), "GET", &uri, None).await;
    check!(
        st == StatusCode::OK && !body.contains(FILEINFO),
        "fileinfo by-doc bob 不得见 实际 {st}"
    );
    let (st, body) = call(&app, Some(ALICE), "GET", &uri, None).await;
    check!(
        st == StatusCode::OK && body.contains(FILEINFO),
        "fileinfo by-doc alice 应见 实际 {st}"
    );

    // ⑤ 同族无路由的 fileinfo_list_filter：源码守卫要求同一会话读过滤（防未来接线复泄）。
    let src =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs")).expect("src");
    let start = src
        .find("pub async fn fileinfo_list_filter")
        .expect("filter marker");
    let tail = &src[start..];
    let end = tail.find("#[axum::debug_handler]").unwrap_or(tail.len());
    check!(
        tail[..end].contains("require_session") && tail[..end].contains("fileinfo_list_readable"),
        "fileinfo_list_filter 必须与会话读过滤同构"
    );

    assert!(fails.is_empty(), "t395 RED failures: {fails:#?}");
    println!("T395_CMS_CONTENT_READ_GATE_ALL_OK");
}
