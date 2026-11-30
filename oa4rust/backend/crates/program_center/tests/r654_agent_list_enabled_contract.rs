// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R654: ProgramCenter Agent 启停恒错配真修复回归。
//! 真父: agent_list_all 六键无 enabled -> 前端 a.enabled!==false 恒真 -> 已停用 Agent 无法主列表重新启用。
//! 修复: SELECT 增 enable 列 + map 补返 enabled 布尔键（键名钉死 enabled 非 enable）；前端零改。
//! 三臂: (a) 后端真跑校验 enabled 布尔值与 DB 一致且原六键保留;
//!       (b) 源码守卫锁定 SELECT/map 与前端零改(SHA256);
//!       (c) node+typescript 真执行前端三处表达式（含真父无 enabled 对照组）。

use axum::{extract::Extension, response::IntoResponse};
use deadpool_postgres::{Manager, Pool};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::process::Command;

const SCRATCH: &str = "r654_enabled_test";
const AGENT_ON: &str = "r654-agent-on";
const AGENT_OFF: &str = "r654-agent-off";

fn pg_pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres@localhost:5432/postgres".into());
    let mut cfg: deadpool_postgres::tokio_postgres::Config = url.parse().expect("DATABASE_URL");
    cfg.dbname(dbname);
    let mgr = Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    Pool::builder(mgr).max_size(4).build().unwrap()
}

async fn fresh_scratch(dbname: &str) -> Pool {
    let admin = pg_pool_to("postgres");
    let c = admin.get().await.expect("admin conn");
    c.execute(
        &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
        &[],
    )
    .await
    .expect("drop scratch");
    c.execute(&format!("CREATE DATABASE {dbname}"), &[])
        .await
        .expect("create scratch");
    drop(c);
    let pool = pg_pool_to(dbname);
    shared::migrate::run_migrations(&pool)
        .await
        .expect("scratch migration");
    pool
}

async fn seed(pool: &Pool) {
    let c = pool.get().await.expect("seed conn");
    c.batch_execute("INSERT INTO x_program_agent (id,name,flag,description,creator_person,create_time,enable) VALUES ('r654-agent-on','on','flag-on','desc-on','cp','2026-01-01',true),('r654-agent-off','off','flag-off','desc-off','cp','2026-01-02',false) ON CONFLICT (id) DO NOTHING")
        .await.expect("seed agents");
}

async fn call_list(pool: &Pool) -> Value {
    let res = program_center::agent_list_all(Extension(pool.clone()))
        .await
        .expect("handler ok");
    let resp = res.into_response();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).expect("json body")
}

#[tokio::test]
async fn r654_backend_returns_enabled_boolean() {
    let pool = fresh_scratch(SCRATCH).await;
    seed(&pool).await;
    let body = call_list(&pool).await;
    let arr = body
        .get("data")
        .and_then(|v| v.as_array())
        .expect("data array");
    assert_eq!(arr.len(), 2, "两行 agent 均须返回");
    let on = arr.iter().find(|v| v["id"] == AGENT_ON).expect("on row");
    let off = arr.iter().find(|v| v["id"] == AGENT_OFF).expect("off row");
    assert_eq!(
        on["enabled"],
        Value::Bool(true),
        "enable=true 行须回显 enabled:true"
    );
    assert_eq!(
        off["enabled"],
        Value::Bool(false),
        "enable=false 行须回显 enabled:false"
    );
    for k in [
        "id",
        "name",
        "flag",
        "description",
        "creatorPerson",
        "createTime",
    ] {
        assert!(on.get(k).is_some(), "原六键 {} 必须保留", k);
        assert!(off.get(k).is_some(), "原六键 {} 必须保留", k);
    }
}

#[test]
fn r654_source_guard() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs")).unwrap();
    let start = src
        .find("pub async fn agent_list_all")
        .expect("handler sig");
    let tail = &src[start..];
    let end = tail.find("\n}").unwrap_or(tail.len());
    let seg = &tail[..end];
    assert!(
        seg.contains("enable, creator_person"),
        "SELECT 必须取 enable 列"
    );
    assert!(
        seg.contains("\"enabled\".to_string()"),
        "map 必须补返 enabled 键"
    );
    assert!(seg.contains("Value::Bool"), "enabled 必须是布尔值");
    assert!(seg.contains("Option<bool>"), "读 enable 须布尔类型");
    let vue = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../frontend/apps/desktop/src/views/ProgramCenterApp.vue"
    ))
    .expect("vue source");
    let mut h = Sha256::new();
    h.update(vue.as_bytes());
    let hex: String = h.finalize().iter().map(|b| format!("{:02x}", b)).collect();
    assert_eq!(
        hex, "19c0a36ca60e336c08dcf53d900738b2922b048e260d37fb0f4c2ca46695261e",
        "前端源文件不得改动（方案一零前端改）"
    );
}

#[test]
fn r654_frontend_expressions_runtime() {
    let vue = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../frontend/apps/desktop/src/views/ProgramCenterApp.vue"
    ))
    .expect("vue source");
    let exprs = [
        "a.enabled!==false?'enabled':'disabled'",
        "a.enabled!==false?'启用':'禁用'",
        "a.enabled!==false ? '禁用' : '启用'",
        "a.enabled !== false ? 'disable' : 'enable'",
    ];
    for e in &exprs {
        assert!(vue.contains(e), "前端源必须含表达式 {}", e);
    }
    let exprs_json = serde_json::to_string(&exprs).unwrap();
    let script = r#"const ts=require('typescript');const exprs=__EXPRS__;function run(e,a){const js=ts.transpileModule('return ('+e+')',{compilerOptions:{target:ts.ScriptTarget.ES2020}}).outputText;return new Function('a',js)(a);}const cases={f:{enabled:false},t:{enabled:true},u:{}};const out={};for(const [k,a] of Object.entries(cases))out[k]=exprs.map(e=>run(e,a));console.log(JSON.stringify(out));"#.replace("__EXPRS__", &exprs_json);
    let run = Command::new("node")
        .arg("-e")
        .arg(&script)
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../frontend"))
        .output()
        .expect("node available");
    assert!(
        run.status.success(),
        "node 探针失败: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let v: Value =
        serde_json::from_str(String::from_utf8_lossy(&run.stdout).trim()).expect("node json");
    // 后端补返 enabled:false -> 禁用态
    assert_eq!(v["f"][0], Value::from("disabled"));
    assert_eq!(v["f"][1], Value::from("禁用"));
    assert_eq!(v["f"][2], Value::from("启用"));
    assert_eq!(v["f"][3], Value::from("enable"));
    // enabled:true -> 启用态
    assert_eq!(v["t"][0], Value::from("enabled"));
    assert_eq!(v["t"][1], Value::from("启用"));
    assert_eq!(v["t"][2], Value::from("禁用"));
    assert_eq!(v["t"][3], Value::from("disable"));
    // 真父六键无 enabled 对照组 -> 恒启用/恒禁用/恒disable（无法重新启用）
    assert_eq!(v["u"][0], Value::from("enabled"));
    assert_eq!(v["u"][1], Value::from("启用"));
    assert_eq!(v["u"][2], Value::from("禁用"));
    assert_eq!(v["u"][3], Value::from("disable"));
}
