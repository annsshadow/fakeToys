// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2 收尾：对齐 x_processplatform_service_processing 契约。
//!
//! 权威端点清单：docs/audits 下的端点清单 JSON 中
//! x_processplatform_service_processing（127 动词注解 / 121 唯一端点，剥注释口径）。
//! 本模块按 `{war}/<类路径>/<方法路径>` 形状补齐缺口路由；前缀沿用本 crate 惯例
//! /processplatform/service/processing。既有契约形状一致的端点保持不动。
//!
//! 落地语义说明（schema 子集）：
//! - applicationdict/data 走 migration 079 的 x_application_dict / x_data（JSONB 路径寻址）；
//! - record/review/read/snap/task/work 等复用 crate 既有状态机与事务模式；
//! - 归一化查重：review/read 同 (work,person) 不重复建、record 同内容去重、
//!   attachment 复制按目标+文件名去重、documentversion 版本号取 max+1；
//! - IDOR 门禁：跨引用参数必须匹配归属（attachment×work/workcompleted、
//!   taskcompleted press×work），不匹配返回业务错误而非静默删除。

// DTO 契约测试（dto/id_value_row.rs）逐字取证写操作回执必须是
// `IdValueRow` 的 `id: id, value: true` 的显式字段形态；该形态必然触发
// clippy::redundant_field_names，这里整模块豁免该风格 lint，语义与简写等价。
#![allow(clippy::redundant_field_names)]
// 带库测试以 `DB_TEST_LOCK`（std Mutex）串行化共享库访问，守卫有意贯穿整个
// #[tokio::test]（每个测试各自 runtime），clippy::await_holding_lock 在此是误报。
#![allow(clippy::await_holding_lock)]

use crate::dto::id_deleted_row::IdDeletedRow;
use crate::dto::id_value_row::IdValueRow;
use axum::{
    Json,
    extract::{Extension, Path},
};
use chrono::{DateTime, Duration, NaiveDateTime, NaiveTime, Utc};
use deadpool_postgres::Pool;
use serde_json::{Value, json};
use shared::{
    error::AppError,
    response::{ActionResult, row_to_json},
};
use uuid::Uuid;

type H = Result<Json<ActionResult<Value>>, AppError>;

/// t76：与 x_work.idempotency_key VARCHAR(255) 对齐的幂等键长度上限。
const MAX_IDEMPOTENCY_KEY_LEN: usize = 255;
type Row = deadpool_postgres::tokio_postgres::Row;
type Client = deadpool_postgres::Client;

fn ok(v: Value) -> H {
    Ok(Json(ActionResult::success(v)))
}

fn biz_err(msg: impl Into<String>) -> H {
    Ok(Json(ActionResult::error(msg.into())))
}

/// 运维维护作业门禁（admin）：touch/* 批量维护作业原先只要求「任意登录会话」
/// 且挂在 GET 上，等于任意登录用户可用 GET 触发批量物理删除（2026-11 授权缺陷）。
/// 本轮统一收紧为 admin：无会话 401，非 admin 403；路由同时改为 POST，GET 不再写。
pub(crate) async fn require_admin_opt(
    pool: &Pool,
    session: Option<&shared::session::Session>,
) -> Result<(), AppError> {
    let session = session.ok_or(AppError::Unauthorized)?;
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

// ── 第四轮 R4-2：工作流实体写的归属门 ───────────────────────────────────────
//
// 本模块的 work / task / record / review / attachment / draft 写原本「登录即可」：
// 任何有效会话都能改或删别人的工作流数据（水平越权，含 work_delete 的级联物理删库），
// 既不取会话也不校归属。本轮按两档收紧：
// - admin 档（dict_edit / job_delete / snap_delete）：字典表与引擎内部 job / snap 属
//   系统级数据，复用既有 require_admin_opt（无会话 401，非 admin 403）；
// - 归属档：按资源行的发起人 / 负责人 / 作者列走 require_owner（本人或 admin）。
// 归属档取「严格」口径：归属列为空的历史脏行、孤儿草稿只允许 admin 动，不用
// 「空归属 = 人人可写」把数据缺陷洗成权限放行。

/// 归属列取法（每个资源各写一条 SQL 字面量，不做字符串拼接）。
enum U4Res {
    Work,
    Task,
    Record,
    Review,
    Read,
    Attachment,
    ReadCompleted,
}

fn u4_actor_sql(res: U4Res) -> &'static str {
    match res {
        U4Res::Work => "SELECT creator AS actor FROM x_work WHERE id = $1",
        U4Res::Task => "SELECT person AS actor FROM x_task WHERE id = $1",
        U4Res::Record => "SELECT creator AS actor FROM x_record WHERE id = $1",
        U4Res::Review => "SELECT reviewer AS actor FROM x_review WHERE id = $1",
        U4Res::Read => "SELECT person AS actor FROM x_read WHERE id = $1",
        U4Res::Attachment => "SELECT creator AS actor FROM x_attachment WHERE id = $1",
        U4Res::ReadCompleted => "SELECT person AS actor FROM x_readcompleted WHERE id = $1",
    }
}

/// 取该资源行的归属人；行不存在返回 None（由调用方保住原有 not-found 语义）。
async fn u4_actor_of(client: &Client, res: U4Res, id: &str) -> Result<Option<String>, AppError> {
    let row = client
        .query_opt(u4_actor_sql(res), &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row.map(|r| opt_str(&r, "actor")))
}

/// 严格归属门：非空 → 本人或 admin（require_owner，无 DB 时 fail-closed）；
/// 空或 None（脏行 / 孤儿行）→ 仅 admin。
async fn u4_require_actor_of(
    pool: &Pool,
    session: &shared::session::Session,
    actor: Option<&str>,
) -> Result<(), AppError> {
    match actor.map(str::trim).filter(|a| !a.is_empty()) {
        Some(a) => shared::middleware::require_owner(pool, session, a).await,
        None => {
            if shared::middleware::is_admin(pool, &session.person_unique).await {
                Ok(())
            } else {
                Err(AppError::Forbidden)
            }
        }
    }
}

fn opt_str(row: &Row, col: &str) -> String {
    row.get::<_, Option<String>>(col).unwrap_or_default()
}

fn body_str(body: &Value, keys: &[&str]) -> String {
    for k in keys {
        if let Some(s) = body.get(k).and_then(|v| v.as_str()) {
            return s.trim().to_string();
        }
    }
    String::new()
}

fn body_str_list(body: &Value, keys: &[&str]) -> Vec<String> {
    for k in keys {
        if let Some(arr) = body.get(k).and_then(|v| v.as_array()) {
            let list: Vec<String> = arr
                .iter()
                .filter_map(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if !list.is_empty() {
                return list;
            }
        }
    }
    Vec::new()
}

async fn record_insert(
    client: &Client,
    work_id: &str,
    record_type: &str,
    content: &str,
    creator: &str,
) -> Result<String, AppError> {
    let id = Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) \
             VALUES ($1, $2, $3, $4, $5, NOW())",
            &[
                &id,
                &work_id.to_string(),
                &record_type.to_string(),
                &content.to_string(),
                &creator.to_string(),
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(id)
}

/// 归一化查重：同 work + 类型 + 内容的记录只保留一条
async fn record_exists(
    client: &Client,
    work_id: &str,
    record_type: &str,
    content: &str,
) -> Result<bool, AppError> {
    let n = client
        .query_one(
            "SELECT COUNT(*) AS c FROM x_record \
             WHERE work_id = $1 AND COALESCE(record_type,'') = $2 AND COALESCE(content,'') = $3",
            &[
                &work_id.to_string(),
                &record_type.to_string(),
                &content.to_string(),
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, i64>("c");
    Ok(n > 0)
}

// ── applicationdict（ApplicationDictAction）─────────────────────────────────

#[allow(non_snake_case)]
pub async fn dict_edit(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let id = id.trim().to_string();
    if id.is_empty() {
        return biz_err("id is required");
    }
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    tx.execute(
        "INSERT INTO x_application_dict (id, data) VALUES ($1, '{}'::jsonb) \
             ON CONFLICT (id) DO NOTHING",
        &[&id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(name) = body.get("name").and_then(|v| v.as_str()) {
        tx.execute(
            "UPDATE x_application_dict SET name = $2, update_time = NOW() WHERE id = $1",
            &[&id, &name.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    if let Some(data) = body.get("data") {
        if !data.is_null() {
            tx
                .execute(
                    "UPDATE x_application_dict SET data = ($2::text)::jsonb, update_time = NOW() WHERE id = $1",
                    &[&id, &data.to_string()],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        }
    }
    let row = tx
        .query_opt(
            "SELECT id, name, category, COALESCE(data::text, '{}') AS data FROM x_application_dict WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let raw: String = row
        .get::<_, Option<String>>("data")
        .unwrap_or_else(|| "{}".to_string());
    let data: Value = serde_json::from_str(&raw).unwrap_or(json!({}));
    tx.commit().await?;
    ok(json!({
        "id": row.get::<_, String>("id"),
        "name": opt_str(&row, "name"),
        "data": data,
    }))
}

async fn dict_set(pool: &Pool, parts: &[String], body: Value) -> H {
    let id = parts[0].trim().to_string();
    if id.is_empty() || parts.len() < 2 {
        return biz_err("id and path are required");
    }
    let client = shared::db::acquire(pool).await?;
    client
        .execute(
            "INSERT INTO x_application_dict (id, data) VALUES ($1, '{}'::jsonb) \
             ON CONFLICT (id) DO NOTHING",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let segments: Vec<String> = parts[1..].to_vec();
    client
        .execute(
            "UPDATE x_application_dict \
             SET data = jsonb_set(COALESCE(data, '{}'::jsonb), $2::text[], ($3::text)::jsonb, true), \
                 update_time = NOW() \
             WHERE id = $1",
            &[&id, &segments, &body.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let raw: String = client
        .query_opt(
            "SELECT COALESCE(data::text, '{}') AS data FROM x_application_dict WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?
        .get("data");
    let data: Value = serde_json::from_str(&raw).unwrap_or(json!({}));
    ok(json!({ "id": id, "value": data }))
}

async fn dict_del(pool: &Pool, parts: &[String]) -> H {
    let id = parts[0].trim().to_string();
    if id.is_empty() || parts.len() < 2 {
        return biz_err("id and path are required");
    }
    let client = shared::db::acquire(pool).await?;
    let segments: Vec<String> = parts[1..].to_vec();
    let n = client
        .execute(
            "UPDATE x_application_dict \
             SET data = COALESCE(data, '{}'::jsonb) #- $2::text[], update_time = NOW() \
             WHERE id = $1",
            &[&id, &segments],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("application dict not found");
    }
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

macro_rules! dict_data_fns {
    ($set:ident, $del:ident ($($p:ident : $t:ty),+ $(,)?)) => {
        pub async fn $set(
            pool: Extension<Pool>,
            session: Option<Extension<shared::session::Session>>,
            Path(($($p),+)): Path<($($t),+)>,
            Json(body): Json<Value>,
        ) -> H {
            // x_application_dict 是系统级数据（本文件 §applicationdict 口径：dict 表 = admin 档），
            // 深度路径写与 dict_edit 同一把门。
            require_admin_opt(&pool.0, session.as_deref()).await?;
            dict_set(&pool, &[$($p.to_string()),+], body).await
        }

        pub async fn $del(
            pool: Extension<Pool>,
            session: Option<Extension<shared::session::Session>>,
            Path(($($p),+)): Path<($($t),+)>,
        ) -> H {
            require_admin_opt(&pool.0, session.as_deref()).await?;
            dict_del(&pool, &[$($p.to_string()),+]).await
        }
    };
}

dict_data_fns!(dict_set_1, dict_del_1(id: String, p0: String));
dict_data_fns!(dict_set_2, dict_del_2(id: String, p0: String, p1: String));
dict_data_fns!(
    dict_set_3,
    dict_del_3(id: String, p0: String, p1: String, p2: String)
);
dict_data_fns!(
    dict_set_4,
    dict_del_4(id: String, p0: String, p1: String, p2: String, p3: String)
);
dict_data_fns!(
    dict_set_5,
    dict_del_5(id: String, p0: String, p1: String, p2: String, p3: String, p4: String)
);
dict_data_fns!(
    dict_set_6,
    dict_del_6(id: String, p0: String, p1: String, p2: String, p3: String, p4: String, p5: String)
);
dict_data_fns!(
    dict_set_7,
    dict_del_7(
        id: String,
        p0: String,
        p1: String,
        p2: String,
        p3: String,
        p4: String,
        p5: String,
        p6: String,
    )
);
dict_data_fns!(
    dict_set_8,
    dict_del_8(
        id: String,
        p0: String,
        p1: String,
        p2: String,
        p3: String,
        p4: String,
        p5: String,
        p6: String,
        p7: String,
    )
);

// ── data（DataAction：job/work/workcompleted 业务数据，migration 079 x_data）──

const DATA_SCOPE_JOB: &str = "job";
const DATA_SCOPE_WORK: &str = "work";
const DATA_SCOPE_WC: &str = "workcompleted";

async fn entity_exists(client: &Client, table: &str, id: &str) -> Result<bool, AppError> {
    let sql = format!("SELECT COUNT(*) AS c FROM {table} WHERE id = $1");
    let n = client
        .query_one(&sql, &[&id.to_string()])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, i64>("c");
    Ok(n > 0)
}

async fn data_row_exists(client: &Client, scope: &str, bundle: &str) -> Result<bool, AppError> {
    let n = client
        .query_one(
            "SELECT COUNT(*) AS c FROM x_data WHERE scope = $1 AND bundle = $2",
            &[&scope.to_string(), &bundle.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, i64>("c");
    Ok(n > 0)
}

/// PUT 语义：整体替换（不存在则创建）
async fn data_put_whole(pool: &Pool, scope: &str, bundle: &str, body: Value) -> H {
    if bundle.trim().is_empty() {
        return biz_err("bundle is required");
    }
    let data = if body.is_null() { json!({}) } else { body };
    let client = shared::db::acquire(pool).await?;
    client
        .execute(
            "INSERT INTO x_data (scope, bundle, data) VALUES ($1, $2, ($3::text)::jsonb) \
             ON CONFLICT (scope, bundle) DO UPDATE SET data = EXCLUDED.data, update_time = NOW()",
            &[&scope.to_string(), &bundle.to_string(), &data.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(json!({ "scope": scope, "bundle": bundle, "value": data }))
}

/// POST 语义：仅创建；已存在报错（ExceptionDataAlreadyExist）
async fn data_create_whole(
    pool: &Pool,
    scope: &str,
    bundle: &str,
    body: Value,
    gate_table: Option<&str>,
) -> H {
    if bundle.trim().is_empty() {
        return biz_err("bundle is required");
    }
    let client = shared::db::acquire(pool).await?;
    if let Some(table) = gate_table {
        if !entity_exists(&client, table, bundle).await? {
            return biz_err(format!("{table} not found: {bundle}"));
        }
    }
    if data_row_exists(&client, scope, bundle).await? {
        return biz_err("data already exist");
    }
    let data = if body.is_null() { json!({}) } else { body };
    // t140 ⑤：预检与 INSERT 之间的并发窗口会让同键第二个请求撞 23505 → 500。
    // ON CONFLICT 把唯一键冲突收敛成「0 行受影响」，与预检失败走同一业务错误。
    let inserted = client
        .execute(
            "INSERT INTO x_data (scope, bundle, data) VALUES ($1, $2, ($3::text)::jsonb) \
             ON CONFLICT (scope, bundle) DO NOTHING",
            &[&scope.to_string(), &bundle.to_string(), &data.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if inserted == 0 {
        return biz_err("data already exist");
    }
    ok(json!({ "scope": scope, "bundle": bundle, "value": data }))
}

async fn data_update_whole(pool: &Pool, scope: &str, bundle: &str, body: Value) -> H {
    if bundle.trim().is_empty() {
        return biz_err("bundle is required");
    }
    let client = shared::db::acquire(pool).await?;
    if !data_row_exists(&client, scope, bundle).await? {
        return biz_err("data not exist");
    }
    let data = if body.is_null() { json!({}) } else { body };
    client
        .execute(
            "UPDATE x_data SET data = ($3::text)::jsonb, update_time = NOW() \
             WHERE scope = $1 AND bundle = $2",
            &[&scope.to_string(), &bundle.to_string(), &data.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(json!({ "scope": scope, "bundle": bundle, "value": data }))
}

/// 单键写入：create 要求键不存在、update 要求键已存在（parent/already-exist 异常语义）
async fn data_set_key(
    pool: &Pool,
    scope: &str,
    bundle: &str,
    key: &str,
    body: Value,
    create_mode: bool,
) -> H {
    if bundle.trim().is_empty() || key.trim().is_empty() {
        return biz_err("bundle and path are required");
    }
    let mut client = shared::db::acquire(pool).await?;
    // t140 ④：present 检查与 jsonb_set 更新必须在同一事务、同一行锁下完成，
    // 否则并发建/删同一键时检查结果过期，后写覆盖前写（lost update）。
    let tx = client.transaction().await?;
    let present: bool = match tx
        .query_opt(
            "SELECT (COALESCE(data,'{}'::jsonb) #> ARRAY[$3::text]) IS NOT NULL AS present \
             FROM x_data WHERE scope = $1 AND bundle = $2 FOR UPDATE",
            &[&scope.to_string(), &bundle.to_string(), &key.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        Some(row) => row.get("present"),
        None => return biz_err("data not exist"),
    };
    if create_mode && present {
        return biz_err("data path already exist");
    }
    if !create_mode && !present {
        return biz_err("parent not exist");
    }
    tx.execute(
            "UPDATE x_data \
             SET data = jsonb_set(COALESCE(data,'{}'::jsonb), ARRAY[$4::text], ($3::text)::jsonb, true), \
                 update_time = NOW() \
             WHERE scope = $1 AND bundle = $2",
            &[&scope.to_string(), &bundle.to_string(), &body.to_string(), &key.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let raw: String = tx
        .query_one(
            "SELECT COALESCE(data::text, '{}') AS data FROM x_data WHERE scope = $1 AND bundle = $2",
            &[&scope.to_string(), &bundle.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("data");
    tx.commit().await?;
    let data: Value = serde_json::from_str(&raw).unwrap_or(json!({}));
    ok(json!({ "scope": scope, "bundle": bundle, "value": data }))
}

async fn data_delete_whole(pool: &Pool, scope: &str, bundle: &str) -> H {
    let client = shared::db::acquire(pool).await?;
    let n = client
        .execute(
            "DELETE FROM x_data WHERE scope = $1 AND bundle = $2",
            &[&scope.to_string(), &bundle.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("data not exist");
    }
    ok(json!({ "scope": scope, "bundle": bundle, "deleted": true }))
}

async fn data_delete_key(pool: &Pool, scope: &str, bundle: &str, key: &str) -> H {
    let client = shared::db::acquire(pool).await?;
    if !data_row_exists(&client, scope, bundle).await? {
        return biz_err("data not exist");
    }
    client
        .execute(
            "UPDATE x_data SET data = COALESCE(data,'{}'::jsonb) #- ARRAY[$3::text], \
                 update_time = NOW() \
             WHERE scope = $1 AND bundle = $2",
            &[&scope.to_string(), &bundle.to_string(), &key.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(json!({ "scope": scope, "bundle": bundle, "deleted": true }))
}

#[allow(non_snake_case)]
pub async fn data_job_put(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(job): Path<String>,
    Json(body): Json<Value>,
) -> H {
    // job 数据面按本 crate job 族口径收 admin 门（先例 `job_delete`）。
    require_admin_opt(&pool.0, session.as_deref()).await?;
    data_put_whole(&pool, DATA_SCOPE_JOB, &job, body).await
}

#[allow(non_snake_case)]
pub async fn data_job_put_path(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((job, path)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> H {
    // job 数据面收 admin 门（先例 `job_delete`）。
    require_admin_opt(&pool.0, session.as_deref()).await?;
    data_set_key(&pool, DATA_SCOPE_JOB, &job, &path, body, false).await
}

#[allow(non_snake_case)]
pub async fn data_work_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    // work 数据面按 `x_work.creator` 归属（无会话 401 / 非属主且非 admin 403）。
    crate::u4_require_work_owner(&pool.0, session, &id).await?;
    data_create_whole(&pool, DATA_SCOPE_WORK, &id, body, Some("x_work")).await
}

#[allow(non_snake_case)]
pub async fn data_work_update(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    // work 数据面按 `x_work.creator` 归属。
    crate::u4_require_work_owner(&pool.0, session, &id).await?;
    data_update_whole(&pool, DATA_SCOPE_WORK, &id, body).await
}

#[allow(non_snake_case)]
pub async fn data_work_create_path(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, path)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> H {
    // work 数据面按 `x_work.creator` 归属。
    crate::u4_require_work_owner(&pool.0, session, &id).await?;
    data_set_key(&pool, DATA_SCOPE_WORK, &id, &path, body, true).await
}

#[allow(non_snake_case)]
pub async fn data_work_update_path(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, path)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> H {
    // work 数据面按 `x_work.creator` 归属。
    crate::u4_require_work_owner(&pool.0, session, &id).await?;
    data_set_key(&pool, DATA_SCOPE_WORK, &id, &path, body, false).await
}

#[allow(non_snake_case)]
pub async fn data_work_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> H {
    // work 数据面（整包删）按 `x_work.creator` 归属。
    crate::u4_require_work_owner(&pool.0, session, &id).await?;
    data_delete_whole(&pool, DATA_SCOPE_WORK, &id).await
}

#[allow(non_snake_case)]
pub async fn data_work_delete_path(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, path)): Path<(String, String)>,
) -> H {
    // work 数据面（按键删）按 `x_work.creator` 归属。
    crate::u4_require_work_owner(&pool.0, session, &id).await?;
    data_delete_key(&pool, DATA_SCOPE_WORK, &id, &path).await
}

#[allow(non_snake_case)]
pub async fn data_wc_update(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    // 第五十三批：写完成记录的数据 bundle，按完成记录发起人 / work 发起人校归属。
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    if !entity_exists(&client, "x_workcompleted", &id).await? {
        return biz_err("workcompleted not found");
    }
    drop(client);
    crate::u4_require_actors(&pool.0, &session, crate::U4ActorKey::WorkCompleted, &id).await?;
    data_put_whole(&pool, DATA_SCOPE_WC, &id, body).await
}

#[allow(non_snake_case)]
pub async fn data_wc_update_path(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, path)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> H {
    // 第五十三批：写完成记录的数据键，按完成记录发起人 / work 发起人校归属。
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    if !entity_exists(&client, "x_workcompleted", &id).await? {
        return biz_err("workcompleted not found");
    }
    drop(client);
    crate::u4_require_actors(&pool.0, &session, crate::U4ActorKey::WorkCompleted, &id).await?;
    data_set_key(&pool, DATA_SCOPE_WC, &id, &path, body, false).await
}

// ── attachment（AttachmentAction）───────────────────────────────────────────

/// DELETE attachment/{id}：软删除
#[allow(non_snake_case)]
pub async fn att_delete_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::Attachment, &id).await? else {
        return biz_err("attachment not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute(
            "UPDATE x_attachment SET deleted_at = NOW() \
             WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("attachment not found");
    }
    ok(
        serde_json::to_value(IdDeletedRow { id, deleted: true })
            .expect("IdDeletedRow 必须可序列化"),
    )
}

/// DELETE attachment/{id}/work/{workId}：IDOR 门禁——附件必须归属该 work
#[allow(non_snake_case)]
pub async fn att_delete_with_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, work_id)): Path<(String, String)>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT work_id, creator FROM x_attachment WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("attachment not found");
    };
    let owner: String = opt_str(&row, "work_id");
    if owner != work_id {
        return biz_err("attachment does not belong to work");
    }
    // 既有 IDOR 门只保证「附件属于该 work」，任一登录用户仍能删他人附件；补上传者归属门
    let actor = opt_str(&row, "creator");
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute(
            "UPDATE x_attachment SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(serde_json::to_value(IdDeletedRow { id, deleted: n > 0 })
        .expect("IdDeletedRow 必须可序列化"))
}

/// DELETE attachment/{id}/workcompleted/{workCompletedId}：IDOR 门禁同理
#[allow(non_snake_case)]
pub async fn att_delete_with_workcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, wc_id)): Path<(String, String)>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT workcompleted_id, creator FROM x_attachment WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("attachment not found");
    };
    let owner: String = opt_str(&row, "workcompleted_id");
    if owner.is_empty() || owner != wc_id {
        return biz_err("attachment does not belong to workcompleted");
    }
    let actor = opt_str(&row, "creator");
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute(
            "UPDATE x_attachment SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(serde_json::to_value(IdDeletedRow { id, deleted: n > 0 })
        .expect("IdDeletedRow 必须可序列化"))
}

/// PUT attachment/{id}：编辑元信息（name）
#[allow(non_snake_case)]
pub async fn att_edit_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let name = body_str(&body, &["name", "fileName"]);
    if name.is_empty() {
        return biz_err("name is required");
    }
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::Attachment, &id).await? else {
        return biz_err("attachment not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute(
            "UPDATE x_attachment SET name = $2 WHERE id = $1 AND deleted_at IS NULL",
            &[&id, &name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("attachment not found");
    }
    let row = client
        .query_opt(
            "SELECT id, work_id, workcompleted_id, name, creator FROM x_attachment WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    ok(row_to_json(&row))
}

/// PUT attachment/edit/{id}/text：编辑文本内容（content 列承载 text）
#[allow(non_snake_case)]
pub async fn att_edit_text(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let text = body_str(&body, &["text", "content"]);
    if text.is_empty() {
        return biz_err("text is required");
    }
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::Attachment, &id).await? else {
        return biz_err("attachment not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute(
            "UPDATE x_attachment SET content = $2 WHERE id = $1 AND deleted_at IS NULL",
            &[&id, &text],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("attachment not found");
    }
    ok(json!({ "id": id, "edited": true }))
}

/// POST attachment/copy/work/{workId}：按 Wi.attachmentList 复制到目标 work；
/// 归一化查重——目标下同名附件已存在则跳过。
#[allow(non_snake_case)]
pub async fn att_copy_to_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(work_id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let list = body_str_list(&body, &["attachmentList"]);
    if work_id.trim().is_empty() {
        return biz_err("workId is required");
    }
    if list.is_empty() {
        return biz_err("attachmentList is required");
    }
    let mut client = shared::db::acquire(&pool).await?;
    let creator = u4_actor_of(&client, U4Res::Work, &work_id).await?;
    if creator.is_none() {
        return biz_err("work not found");
    }
    u4_require_actor_of(&pool.0, &session, creator.as_deref()).await?;
    // 批量化：源件一次 ANY 查回、目标已有重名一次查回（原逐条 SELECT+COUNT 为 3N+1）；
    // 写入包同一事务。同请求内重复 id/同名经 map/set 回填保持原逐条判重语义。
    let tx = client.transaction().await?;
    let sources: std::collections::HashMap<String, deadpool_postgres::tokio_postgres::Row> = tx
        .query(
            "SELECT id, name, content, creator FROM x_attachment \
             WHERE id = ANY($1) AND deleted_at IS NULL",
            &[&list],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .into_iter()
        .map(|r| (r.get::<_, String>("id"), r))
        .collect();
    let existing_names: std::collections::HashSet<String> = tx
        .query(
            "SELECT DISTINCT COALESCE(name,'') FROM x_attachment \
             WHERE work_id = $1 AND deleted_at IS NULL",
            &[&work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .iter()
        .map(|r| r.get::<_, String>(0))
        .collect();
    let mut existing_names = existing_names;

    let mut success: Vec<Value> = Vec::new();
    for src_id in &list {
        let Some(src) = sources.get(src_id) else {
            success.push(json!({ "id": src_id, "copied": false, "reason": "not found" }));
            continue;
        };
        let name: String = opt_str(src, "name");
        if existing_names.contains(&name) {
            success.push(json!({ "id": src_id, "copied": false, "reason": "already exist" }));
            continue;
        }
        let new_id = Uuid::new_v4().to_string();
        let content: Option<String> = src.get("content");
        let creator: String = opt_str(src, "creator");
        tx.execute(
            "INSERT INTO x_attachment (id, work_id, workcompleted_id, name, content, creator) \
             VALUES ($1, $2, NULL, $3, $4, $5)",
            &[&new_id, &work_id, &name, &content, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        existing_names.insert(name.clone());
        success.push(json!({ "id": new_id, "name": name, "copied": true }));
    }
    tx.commit().await?;
    ok(json!({ "successList": success }))
}

// ── job（JobAction）────────────────────────────────────────────────────────

/// DELETE job/{job}：结束 job 及其运行任务
#[allow(non_snake_case)]
pub async fn job_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(job): Path<String>,
) -> H {
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let n = tx
        .execute(
            "UPDATE x_job SET job_status = 'cancelled', end_time = NOW() \
             WHERE id = $1 AND end_time IS NULL",
            &[&job],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute(
        "UPDATE x_task SET task_status = 'cancelled', end_time = NOW() \
         WHERE work = $1 AND end_time IS NULL",
        &[&job],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    if n == 0 {
        return biz_err("job already completed or not found");
    }
    ok(json!({ "job": job, "value": true }))
}

/// GET job/v2/{job}/person/{person}/view：该人员视角下的 job 任务视图
#[allow(non_snake_case)]
pub async fn job_v2_view(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((job, person)): Path<(String, String)>,
) -> H {
    let sess = crate::u4_session(session)?;
    crate::u4_require_actor(&pool.0, &sess, &person).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, activity, activity_token, person, task_status \
             FROM x_task WHERE work = $1 AND (person = $2 OR $2 = '')",
            &[&job, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let tasks: Vec<Value> = rows.iter().map(row_to_json).collect();
    ok(json!({ "job": job, "person": person, "count": tasks.len() as i64, "taskList": tasks }))
}

// ── read（ReadAction）──────────────────────────────────────────────────────

/// 归一化查重：同 (bundle,person,scope) 未删除的已阅只建一条
async fn read_exists(
    client: &Client,
    bundle: &str,
    person: &str,
    scope: &str,
) -> Result<bool, AppError> {
    let n = client
        .query_one(
            "SELECT COUNT(*) AS c FROM x_read \
             WHERE work_id = $1 AND person = $2 AND scope = $3 AND deleted_at IS NULL",
            &[&bundle.to_string(), &person.to_string(), &scope.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, i64>("c");
    Ok(n > 0)
}

/// t178：把抄送请求里的收件人归一化成登录账号（auth_person.unique_id）。
///
/// 前端搜索框可能给出两种身份：登录账号本身，或组织人员 id（x_org_person.id）。
/// 读端 x_read.person 按登录账号过滤，写端不归一化就会静默丢数据。比较口径与
/// is_admin / 会话一致：精确相等，不做大小写折叠。两跳都解析不到返回 None，
/// 由调用方放进 unresolvedList，不写库。
pub(crate) async fn resolve_read_person(
    client: &impl deadpool_postgres::GenericClient,
    value: &str,
) -> Result<Option<String>, AppError> {
    let login = client
        .query_opt(
            "SELECT unique_id FROM auth_person WHERE unique_id = $1",
            &[&value.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = login {
        return Ok(Some(row.get("unique_id")));
    }
    let mapped = client
        .query_opt(
            "SELECT person FROM x_org_person WHERE id = $1 AND deleted_at IS NULL",
            &[&value.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|row| row.get::<_, Option<String>>("person"))
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty());
    let Some(mapped) = mapped else {
        return Ok(None);
    };
    let login = client
        .query_opt(
            "SELECT unique_id FROM auth_person WHERE unique_id = $1",
            &[&mapped],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(login.map(|row| row.get("unique_id")))
}

async fn read_create(pool: &Pool, bundle: &str, body: Value, scope: &str, gate_table: &str) -> H {
    let mut persons = body_str_list(&body, &["personList", "persons"]);
    if persons.is_empty() {
        let single = body_str(&body, &["person"]);
        if single.is_empty() {
            return biz_err("personList is required");
        }
        persons.push(single);
    }
    let client = shared::db::acquire(pool).await?;
    if !entity_exists(&client, gate_table, bundle).await? {
        return biz_err(format!("{gate_table} not found"));
    }
    let mut created = Vec::new();
    let mut skipped = Vec::new();
    let mut unresolved = Vec::new();
    for raw in persons {
        // t178：先归一化成登录账号再判重（顺序不能反，否则同一人换个 id 形态会重复写入）。
        let Some(person) = resolve_read_person(&client, &raw).await? else {
            unresolved.push(json!({ "id": raw, "reason": "该人员未关联登录账号" }));
            continue;
        };
        if read_exists(&client, bundle, &person, scope).await? {
            skipped.push(person);
            continue;
        }
        let id = Uuid::new_v4().to_string();
        client
            .execute(
                "INSERT INTO x_read (id, work_id, person, scope) VALUES ($1, $2, $3, $4)",
                &[&id, &bundle.to_string(), &person, &scope.to_string()],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        created.push(json!({ "id": id, "person": person }));
    }
    ok(
        json!({ "value": true, "createdList": created, "existList": skipped, "unresolvedList": unresolved }),
    )
}

/// POST read/work/{workId}
#[allow(non_snake_case)]
pub async fn read_create_with_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(work_id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    // 第五十三批：给 work 造阅读回执，按 work 发起人校归属。
    crate::u4_require_work_owner(&pool.0, session, &work_id).await?;
    read_create(&pool, &work_id, body, DATA_SCOPE_WORK, "x_work").await
}

/// POST read/workcompleted/{workCompletedId}
#[allow(non_snake_case)]
pub async fn read_create_with_workcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(wc_id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    // 第五十三批：给 workcompleted 造阅读回执，按完成记录发起人 / work 发起人校归属。
    let session = crate::u4_session(session)?;
    crate::u4_require_actors(&pool.0, &session, crate::U4ActorKey::WorkCompleted, &wc_id).await?;
    read_create(&pool, &wc_id, body, DATA_SCOPE_WC, "x_workcompleted").await
}

/// DELETE read/{id}：软删除
#[allow(non_snake_case)]
pub async fn read_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::Read, &id).await? else {
        return biz_err("read not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute(
            "UPDATE x_read SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("read not found");
    }
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

/// PUT read/{id}/processing：标记已读——事务内迁移至 x_readcompleted 并软删源记录
#[allow(non_snake_case)]
pub async fn read_processing(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, work_id, person, scope FROM x_read \
             WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("read not found");
    };
    let actor = opt_str(&row, "person");
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let rc_id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO x_readcompleted (id, work_id, person) VALUES ($1, $2, $3)",
        &[
            &rc_id,
            &row.get::<_, String>("work_id"),
            &row.get::<_, String>("person"),
        ],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute(
        "UPDATE x_read SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
        &[&id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    ok(json!({ "id": id, "readCompletedId": rc_id, "value": true }))
}

/// POST read/{id}/replace：更换阅读人
#[allow(non_snake_case)]
pub async fn read_replace(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let person = body_str(&body, &["person"]);
    if person.is_empty() {
        return biz_err("person is required");
    }
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::Read, &id).await? else {
        return biz_err("read not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute(
            "UPDATE x_read SET person = $2 WHERE id = $1 AND deleted_at IS NULL",
            &[&id, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("read not found");
    }
    ok(json!({ "id": id, "person": person, "value": true }))
}

/// POST read/{id}/reset：重置为待读（可同时更换阅读人）
#[allow(non_snake_case)]
pub async fn read_reset(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let person = body_str(&body, &["person"]);
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::Read, &id).await? else {
        return biz_err("read not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = if person.is_empty() {
        client
            .execute("UPDATE x_read SET deleted_at = NULL WHERE id = $1", &[&id])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .execute(
                "UPDATE x_read SET deleted_at = NULL, person = $2 WHERE id = $1",
                &[&id, &person],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };
    if n == 0 {
        return biz_err("read not found");
    }
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

// ── readcompleted ──────────────────────────────────────────────────────────

/// DELETE readcompleted/{id}
#[allow(non_snake_case)]
pub async fn readcompleted_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::ReadCompleted, &id).await? else {
        return biz_err("readcompleted not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute("DELETE FROM x_readcompleted WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("readcompleted not found");
    }
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

// ── record（RecordAction）──────────────────────────────────────────────────

async fn record_create_dedup(pool: &Pool, work_id: &str, body: Value) -> H {
    let r#type = {
        let t = body_str(&body, &["recordType", "type"]);
        if t.is_empty() {
            "info".to_string()
        } else {
            t.to_lowercase()
        }
    };
    let content_val = body.get("content").cloned().unwrap_or(json!({}));
    let content = content_val.to_string();
    let creator = {
        let c = body_str(&body, &["creator", "person"]);
        if c.is_empty() {
            "system".to_string()
        } else {
            c
        }
    };
    if work_id.trim().is_empty() {
        return biz_err("work/job is required");
    }
    let client = shared::db::acquire(pool).await?;
    if record_exists(&client, work_id, &r#type, &content).await? {
        return ok(json!({ "value": true, "duplicated": true }));
    }
    let id = record_insert(&client, work_id, &r#type, &content, &creator).await?;
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

/// POST record/job/{job}
#[allow(non_snake_case)]
pub async fn record_create_with_job(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(job): Path<String>,
    Json(body): Json<Value>,
) -> H {
    // 第五十三批：按 job 落记录，job 即 work 归属键，按 work 发起人校归属。
    crate::u4_require_work_owner(&pool.0, session, &job).await?;
    record_create_dedup(&pool, &job, body).await
}

/// POST record/work/processing
#[allow(non_snake_case)]
pub async fn record_work_processing(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> H {
    let work = body_str(&body, &["work", "workId"]);
    if work.is_empty() {
        return biz_err("work is required");
    }
    // 第五十三批：按 body.work 落 processing 记录，按 work 发起人校归属。
    crate::u4_require_work_owner(&pool.0, session, &work).await?;
    record_create_dedup(&pool, &work, body).await
}

/// POST record/work/terminate
#[allow(non_snake_case)]
pub async fn record_work_terminate(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> H {
    let work = body_str(&body, &["work", "workId"]);
    if work.is_empty() {
        return biz_err("work is required");
    }
    // 第五十三批：先无会话即拒（401 先于任何读库），再保留 not-found 语义，最后按 work 发起人校归属。
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    if !entity_exists(&client, "x_work", &work).await? {
        return biz_err("work not found");
    }
    drop(client);
    crate::u4_require_work_owner(&pool.0, Some(Extension(session)), &work).await?;
    record_create_dedup(&pool, &work, body).await
}

/// PUT record/{id}：编辑记录内容/类型
#[allow(non_snake_case)]
pub async fn record_edit(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::Record, &id).await? else {
        return biz_err("record not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    if let Some(t) = body.get("recordType").or_else(|| body.get("type")) {
        if let Some(t) = t.as_str() {
            client
                .execute(
                    "UPDATE x_record SET record_type = $2 WHERE id = $1",
                    &[&id, &t.to_string()],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        }
    }
    if let Some(c) = body.get("content") {
        let content = c.to_string();
        client
            .execute(
                "UPDATE x_record SET content = $2 WHERE id = $1",
                &[&id, &content],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    let row = client
        .query_opt(
            "SELECT id, work_id, task_id, record_type, content, creator, create_time \
             FROM x_record WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    ok(row_to_json(&row))
}

/// DELETE record/{id}：物理删除（Record delete 语义）
#[allow(non_snake_case)]
pub async fn record_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::Record, &id).await? else {
        return biz_err("record not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute("DELETE FROM x_record WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("record not found");
    }
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

// ── review（ReviewAction）──────────────────────────────────────────────────

/// 归一化查重：同 (work,reviewer) 有效评审不重复创建
async fn review_exists(client: &Client, work_id: &str, reviewer: &str) -> Result<bool, AppError> {
    let n = client
        .query_one(
            "SELECT COUNT(*) AS c FROM x_review \
             WHERE work_id = $1 AND COALESCE(reviewer,'') = $2 AND deleted_at IS NULL",
            &[&work_id.to_string(), &reviewer.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, i64>("c");
    Ok(n > 0)
}

/// t286 ②：work 参与者 = 该 work 下任一任务的负责人（`x_task.person`）。
async fn review_participant(
    client: &Client,
    work_id: &str,
    person: &str,
) -> Result<bool, AppError> {
    if work_id.trim().is_empty() {
        return Ok(false);
    }
    let hit = client
        .query_opt(
            "SELECT 1 FROM x_task WHERE work = $1 AND NULLIF(BTRIM(person), '') = $2 LIMIT 1",
            &[&work_id, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(hit.is_some())
}

/// t286 ②：建评审的归属门（不再只收 admin）。
///
/// 放行：work 发起人（`x_work.creator`）、work 下任一任务负责人（参与者）、或 admin。
/// 无会话 401；行不存在 / 归属列全空 → 仅 admin（沿用 `u4_require_*` 口径）。
/// 无库时与 `is_admin` / `require_owner` 同口径 fail-closed 为 403，绝不放行。
async fn require_review_work_creator(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    work_id: &str,
) -> Result<(), AppError> {
    let sess = crate::u4_session(session)?;
    let client = match shared::db::acquire(pool).await {
        Ok(client) => client,
        Err(_) => return Err(AppError::Forbidden),
    };
    let participant = review_participant(&client, work_id, &sess.person_unique).await?;
    drop(client);
    if participant {
        return Ok(());
    }
    crate::u4_require_work_owner(pool, Some(Extension(sess)), work_id).await
}

/// t286 ②：同上，目标为 workcompleted：workcompleted / work 发起人、该 work
/// 参与者、或 admin。
async fn require_review_workcompleted_creator(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    workcompleted_id: &str,
) -> Result<(), AppError> {
    let sess = crate::u4_session(session)?;
    let client = match shared::db::acquire(pool).await {
        Ok(client) => client,
        Err(_) => return Err(AppError::Forbidden),
    };
    let work = client
        .query_opt(
            "SELECT work_id FROM x_workcompleted WHERE id = $1",
            &[&workcompleted_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get::<_, Option<String>>("work_id"));
    let participant = match work.as_deref() {
        Some(work) => review_participant(&client, work, &sess.person_unique).await?,
        None => false,
    };
    drop(client);
    if participant {
        return Ok(());
    }
    crate::u4_require_actors(
        pool,
        &sess,
        crate::U4ActorKey::WorkCompleted,
        workcompleted_id,
    )
    .await
}

async fn review_create_batch(pool: &Pool, work_id: &str, body: Value, gate_table: &str) -> H {
    let persons = {
        let mut p = body_str_list(&body, &["personList", "persons"]);
        if p.is_empty() {
            let single = body_str(&body, &["person", "reviewer"]);
            if !single.is_empty() {
                p.push(single);
            }
        }
        p
    };
    if work_id.trim().is_empty() {
        return biz_err("work is required");
    }
    if persons.is_empty() {
        return biz_err("personList is required");
    }
    let client = shared::db::acquire(pool).await?;
    if !entity_exists(&client, gate_table, work_id).await? {
        return biz_err(format!("{gate_table} not found: {work_id}"));
    }
    let comment = body_str(&body, &["opinion", "comment"]);
    let mut success = Vec::new();
    let mut failure = Vec::new();
    for person in persons {
        if review_exists(&client, work_id, &person).await? {
            failure.push(json!({ "person": person, "reason": "already exist" }));
            continue;
        }
        let id = Uuid::new_v4().to_string();
        client
            .execute(
                "INSERT INTO x_review (id, work_id, reviewer, comment, status) \
                 VALUES ($1, $2, $3, $4, 'pending')",
                &[&id, &work_id.to_string(), &person, &comment],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        success.push(json!({ "id": id, "person": person }));
    }
    ok(json!({ "successList": success, "failureList": failure }))
}

/// POST review/create/work
///
/// 四轮审计 N-01 活口：`x_review` 是审批链行，reviewer 由请求体任意指定且 creator 不落真人，
/// 此前整族不取会话——任一匿名/登录用户都能给任意 work 挂评审人（伪造审批人、抢先占位后
/// 该 (work,person) 永久去重拒绝真人入列）。按「审批链 = 系统级数据」档收 admin。
/// t286 ②：改为 admin 或 work 发起人/参与者，详见 `require_review_work_creator`。
#[allow(non_snake_case)]
pub async fn review_create_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> H {
    let work = body_str(&body, &["work", "workId"]);
    require_review_work_creator(&pool.0, session, &work).await?;
    review_create_batch(&pool, &work, body, "x_work").await
}

/// POST review/create/workcompleted
#[allow(non_snake_case)]
pub async fn review_create_workcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> H {
    let work = body_str(&body, &["workCompleted", "workCompletedId", "work"]);
    require_review_workcompleted_creator(&pool.0, session, &work).await?;
    review_create_batch(&pool, &work, body, "x_workcompleted").await
}

/// POST review/init/review：为所有有任务的工作补齐缺失评审（幂等批量）
///
/// 全表扫描 + 批量 INSERT，一次调用能给库内所有 work 造评审行，属运维维护作业，
/// 与 touch/mergeitem 同档收 admin。
#[allow(non_snake_case)]
pub async fn review_init_for_view(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> H {
    require_admin_opt(&pool.0, session.as_ref().map(|e| &e.0)).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT DISTINCT t.work, t.person FROM x_task t \
             WHERE t.person IS NOT NULL AND t.person <> '' \
               AND NOT EXISTS (\
                   SELECT 1 FROM x_review r \
                   WHERE r.work_id = t.work AND COALESCE(r.reviewer,'') = t.person \
                     AND r.deleted_at IS NULL)",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut created = Vec::new();
    for row in &rows {
        let work: String = row.get("work");
        let person: String = row.get::<_, Option<String>>("person").unwrap_or_default();
        let id = Uuid::new_v4().to_string();
        client
            .execute(
                "INSERT INTO x_review (id, work_id, reviewer, status) \
                 VALUES ($1, $2, $3, 'pending')",
                &[&id, &work, &person],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        created.push(json!({ "work": work, "person": person }));
    }
    ok(json!({ "value": true, "count": created.len() as i64, "createdList": created }))
}

/// DELETE review/{id}：软删除
#[allow(non_snake_case)]
pub async fn review_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::Review, &id).await? else {
        return biz_err("review not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute(
            "UPDATE x_review SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("review not found");
    }
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

// ── snap（SnapAction）──────────────────────────────────────────────────────

/// DELETE snap/{id}
#[allow(non_snake_case)]
pub async fn snap_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> H {
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute("DELETE FROM x_snap WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("snap not found");
    }
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

/// 快照类型操作公共实现：事务内快照 + 状态迁移
async fn snap_take_for_work(
    pool: &Pool,
    work_id: &str,
    snap_type: &str,
    cancel_tasks: bool,
    next_status: Option<&str>,
) -> H {
    let mut client = shared::db::acquire(pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, process, application, work_status, creator \
             FROM x_work WHERE id = $1 FOR UPDATE",
            &[&work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("work not found");
    };
    let snap_data = row_to_json(&row);
    let snap_id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO x_snap (id, work_id, snap_type, snap_data) VALUES ($1, $2, $3, ($4::text)::jsonb)",
        &[&snap_id, &work_id.to_string(), &snap_type.to_string(), &snap_data.to_string()],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if cancel_tasks {
        tx.execute(
            "UPDATE x_task SET task_status = 'cancelled' \
             WHERE work = $1 AND task_status = 'active'",
            &[&work_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    if let Some(status) = next_status {
        tx.execute(
            "UPDATE x_work SET work_status = $2 WHERE id = $1",
            &[&work_id, &status.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    tx.commit().await?;
    ok(json!({ "id": snap_id, "type": snap_type }))
}

async fn snap_take_for_wc(pool: &Pool, wc_id: &str, snap_type: &str) -> H {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT id, work_id, completed_time, creator FROM x_workcompleted WHERE id = $1",
            &[&wc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("workcompleted not found");
    };
    let snap_data = row_to_json(&row);
    // 第十六批取证顺带修正：x_snap.work_id 原来写的是 workcompleted 的 ID。
    // 读回侧（`snap_workcompleted/{id}/type/snapworkcompleted`、rollback 取最新快照）
    // 一律按真实 work_id 查，所以这些完成项快照存进去就再也读不到——键写错，不是权限问题。
    let work_id: String = opt_str(&row, "work_id");
    let snap_id = Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_snap (id, work_id, snap_type, snap_data) VALUES ($1, $2, $3, ($4::text)::jsonb)",
            &[&snap_id, &work_id, &snap_type.to_string(), &snap_data.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(json!({ "id": snap_id, "type": snap_type }))
}

/// GET snap/work/{workId}/type/abandoned：放弃工作（快照+取消任务+置状态）
#[allow(non_snake_case)]
pub async fn snap_type_abandoned(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(work_id): Path<String>,
) -> H {
    crate::u4_require_work_owner(&pool.0, session, &work_id).await?;
    snap_take_for_work(&pool, &work_id, "abandoned", true, Some("abandoned")).await
}

/// GET snap/work/{workId}/type/snap
#[allow(non_snake_case)]
pub async fn snap_type_snap(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(work_id): Path<String>,
) -> H {
    crate::u4_require_work_owner(&pool.0, session, &work_id).await?;
    snap_take_for_work(&pool, &work_id, "snap", false, None).await
}

/// GET snap/work/{workId}/type/suspend：挂起工作
#[allow(non_snake_case)]
pub async fn snap_type_suspend(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(work_id): Path<String>,
) -> H {
    crate::u4_require_work_owner(&pool.0, session, &work_id).await?;
    snap_take_for_work(&pool, &work_id, "suspend", false, Some("suspended")).await
}

/// GET snap/workcompleted/{workCompletedId}/type/abandonedworkcompleted
#[allow(non_snake_case)]
pub async fn snap_wc_type_abandoned(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(wc_id): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    crate::u4_require_actors(&pool.0, &session, crate::U4ActorKey::WorkCompleted, &wc_id).await?;
    snap_take_for_wc(&pool, &wc_id, "abandonedWorkCompleted").await
}

/// GET snap/workcompleted/{workCompletedId}/type/snapworkcompleted
#[allow(non_snake_case)]
pub async fn snap_wc_type_snap(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(wc_id): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    crate::u4_require_actors(&pool.0, &session, crate::U4ActorKey::WorkCompleted, &wc_id).await?;
    snap_take_for_wc(&pool, &wc_id, "snapWorkCompleted").await
}

// ── task（TaskAction 补缺）─────────────────────────────────────────────────

/// DELETE task/{id}：软删除待办
#[allow(non_snake_case)]
pub async fn task_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::Task, &id).await? else {
        return biz_err("task not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute(
            "UPDATE x_task SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("task not found");
    }
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

// ── taskcompleted（TaskCompletedAction 补缺）───────────────────────────────

/// DELETE taskcompleted/{id}：物理删除已完成任务
#[allow(non_snake_case)]
pub async fn taskcompleted_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::ReadCompleted, &id).await? else {
        return biz_err("taskcompleted not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute("DELETE FROM x_readcompleted WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("taskcompleted not found");
    }
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

/// GET taskcompleted/{id}/press/work/{work}：催办；IDOR 门禁——记录必须归属该 work
#[allow(non_snake_case)]
pub async fn taskcompleted_press(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, work)): Path<(String, String)>,
) -> H {
    crate::u4_require_work_owner(&pool.0, session, &work).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt("SELECT work_id FROM x_readcompleted WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("taskcompleted not found");
    };
    let owner: String = opt_str(&row, "work_id");
    if owner != work {
        return biz_err("taskcompleted does not belong to work");
    }
    if record_exists(&client, &work, "press", &format!("taskcompleted:{id}")).await? {
        return ok(json!({ "value": true, "duplicated": true }));
    }
    let rid = record_insert(
        &client,
        &work,
        "press",
        &format!("taskcompleted:{id}"),
        "system",
    )
    .await?;
    ok(serde_json::to_value(IdValueRow {
        id: rid,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

/// PUT taskcompleted/next/task/identity：设置任务的下一处理身份
#[allow(non_snake_case)]
pub async fn taskcompleted_update_next_identity(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> H {
    let id = body_str(&body, &["id", "taskId"]);
    let identity = body_str(&body, &["nextTaskIdentity", "nextIdentity", "identity"]);
    if id.is_empty() || identity.is_empty() {
        return biz_err("id and nextTaskIdentity are required");
    }
    // 第五十三批：改任务下一处理身份，按 task 负责人 / work 发起人两列 OR 校归属。
    let session = crate::u4_session(session)?;
    crate::u4_require_actors(&pool.0, &session, crate::U4ActorKey::Task, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "UPDATE x_task SET next_task_identity = $2 WHERE id = $1 AND deleted_at IS NULL",
            &[&id, &identity],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("task not found");
    }
    ok(json!({ "id": id, "nextTaskIdentity": identity, "value": true }))
}

// ── touch（TouchAction：参数化批量维护作业，全部真实 SQL）──────────────────

/// POST touch/cleanevent：清理超过 24h 的陈旧事件记录
#[allow(non_snake_case)]
pub async fn touch_clean_event(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> H {
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "DELETE FROM x_record \
             WHERE record_type = 'event' AND create_time < NOW() - INTERVAL '24 hours'",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(json!({ "value": true, "deleted": n as i64 }))
}

/// POST touch/deletedraft：清理已结束工作的草稿
#[allow(non_snake_case)]
pub async fn touch_delete_draft(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> H {
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "UPDATE x_draft SET deleted_at = NOW() \
             WHERE deleted_at IS NULL \
               AND work_id IN (SELECT id FROM x_work WHERE end_time IS NOT NULL)",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(json!({ "value": true, "deleted": n as i64 }))
}

/// POST touch/handoverjob：把无主 job 移交其工作创建者
#[allow(non_snake_case)]
pub async fn touch_handover_job(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> H {
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "UPDATE x_job j SET person = w.creator \
             FROM x_work w \
             WHERE w.id = j.work_id \
               AND COALESCE(j.person,'') = '' AND w.creator IS NOT NULL AND w.creator <> ''",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(json!({ "value": true, "handovered": n as i64 }))
}

/// 业务日界（北京自然日 00:00）在 UTC 轴上的裸时间值。
///
/// `x_record.create_time` 是 `timestamp without time zone`，存量与写入均是 UTC 裸时间。
/// 旧实现用 `NOW() AT TIME ZONE 'Asia/Shanghai'` 得到「北京墙钟的 naive 值」直接与
/// UTC 裸时间列比较：北京时间 00:00–08:00 时边界落在次日 00:00，去重条件恒不成立，
/// 维护作业每批重复插入。这里只把边界换算到 UTC，**不改写入时基**。
pub(crate) fn business_day_start_utc(now: DateTime<Utc>) -> NaiveDateTime {
    let beijing_date = (now.naive_utc() + Duration::hours(8)).date();
    beijing_date.and_time(NaiveTime::MIN) - Duration::hours(8)
}

/// 单批最多处理行数；单次运行最多批数（10 × 1000 = 单次最多 1 万行）。
pub const MAINTENANCE_BATCH_SIZE: i64 = 1000;
pub const MAINTENANCE_MAX_BATCHES: usize = 10;

/// 分批执行 `INSERT ... SELECT ... LIMIT $1`，直到插入 0 行或达到批数上限。
///
/// 每批打印计数日志（capability / batch / inserted / total），便于生产观测。
/// 去重条件必须写在 SQL 内（`NOT EXISTS`），因此重复执行是幂等的：上一批
/// 插入的行会让下一批的候选集自然缩小，第二批起通常直接为 0。
async fn insert_batched(
    pool: &Pool,
    capability: &'static str,
    sql: &str,
    params: &[&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)],
) -> Result<Vec<String>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let mut all: Vec<String> = Vec::new();
    for batch in 1..=MAINTENANCE_MAX_BATCHES {
        let rows = client
            .query(sql, params)
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        let inserted = rows.len();
        all.extend(
            rows.iter()
                .map(|r| r.get::<_, Option<String>>("work_id").unwrap_or_default()),
        );
        tracing::info!(
            capability,
            batch,
            inserted,
            total = all.len(),
            "maintenance batch inserted"
        );
        if inserted == 0 {
            break;
        }
    }
    Ok(all)
}

/// 周期任务入口：滞留超 24h 的活动工作补记日志（按业务日幂等去重，分批）。
pub async fn run_log_long_detained(pool: &Pool) -> Result<Vec<String>, AppError> {
    run_log_long_detained_at(pool, Utc::now()).await
}

/// 同 `run_log_long_detained`，但以显式 `now` 为时间基准（测试注入，避免依赖真实钟点）。
async fn run_log_long_detained_at(
    pool: &Pool,
    now: DateTime<Utc>,
) -> Result<Vec<String>, AppError> {
    let now_naive = now.naive_utc();
    let day_start = business_day_start_utc(now);
    let batch_size = MAINTENANCE_BATCH_SIZE;
    // 写库仍用 UTC 裸时间（$2），只有去重边界（$3）是换算到 UTC 的业务日界。
    let sql = "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) \
         SELECT gen_random_uuid()::text, w.id, 'long_detained', \
                'work detained over 24 hours', 'system', $2::timestamp \
         FROM x_work w \
         WHERE w.end_time IS NULL \
           AND w.start_time < $2::timestamp - INTERVAL '24 hours' \
           AND NOT EXISTS (\
               SELECT 1 FROM x_record r \
               WHERE r.work_id = w.id AND r.record_type = 'long_detained' \
                 AND r.create_time >= $3::timestamp) \
         ORDER BY w.start_time, w.id \
         LIMIT $1 \
         RETURNING work_id";
    insert_batched(
        pool,
        "loglongdetained",
        sql,
        &[&batch_size, &now_naive, &day_start],
    )
    .await
}

/// 周期任务入口：存在过期任务的工作补接触摸记录（业务日幂等去重，分批）。
pub async fn run_touch_delay(pool: &Pool) -> Result<Vec<String>, AppError> {
    run_touch_delay_at(pool, Utc::now()).await
}

/// 同 `run_touch_delay`，但以显式 `now` 为时间基准（测试注入）。
async fn run_touch_delay_at(pool: &Pool, now: DateTime<Utc>) -> Result<Vec<String>, AppError> {
    let now_naive = now.naive_utc();
    let day_start = business_day_start_utc(now);
    let batch_size = MAINTENANCE_BATCH_SIZE;
    let sql = "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) \
         SELECT gen_random_uuid()::text, COALESCE(t.work, ''), 'touch_delay', \
                'delay touched', 'system', $2::timestamp \
         FROM (SELECT DISTINCT t.work FROM x_task t \
               WHERE t.task_status = 'expired' \
                 AND NOT EXISTS (\
                     SELECT 1 FROM x_record r \
                     WHERE r.work_id = t.work AND r.record_type = 'touch_delay' \
                       AND r.create_time >= $3::timestamp) \
               ORDER BY t.work LIMIT $1) t \
         RETURNING work_id";
    insert_batched(
        pool,
        "touchdelay",
        sql,
        &[&batch_size, &now_naive, &day_start],
    )
    .await
}

/// POST touch/loglongdetained：滞留超 24h 的活动工作补记日志（按业务日幂等去重）
///
/// 单条 `INSERT ... SELECT ... RETURNING` 取代原「SELECT 候选 + 对每行一条
/// INSERT」的写 N+1（命中行数无上限，滞留越多越慢）。NOT EXISTS 已在语句内
/// 完成每日去重，RETURNING 回填 workList。
#[allow(non_snake_case)]
pub async fn touch_log_long_detained(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> H {
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let logged = run_log_long_detained(&pool).await?;
    ok(json!({ "value": true, "count": logged.len() as i64, "workList": logged }))
}

/// POST touch/touchdelay：为存在过期任务的工作补接触摸记录（业务日幂等去重）
///
/// 同 loglongdetained：单条 `INSERT ... SELECT ... RETURNING` 取代写 N+1。
/// 内层 DISTINCT + NOT EXISTS 复刻原逐行查重；`COALESCE(t.work,'')` 复刻原
/// `unwrap_or_default()` 的空串归属。
#[allow(non_snake_case)]
pub async fn touch_delay(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> H {
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let touched = run_touch_delay(&pool).await?;
    ok(json!({ "value": true, "count": touched.len() as i64, "workList": touched }))
}

/// POST touch/urge：为滞留超 24h 的活动任务补催办记录（按 work+类型+内容去重）
///
/// 同族写 N+1 折叠：原逐行 `record_exists`（work+type+content，无日期）去重，
/// 这里以内层 DISTINCT + 外层 NOT EXISTS（同谓词）等价复刻为单条语句。
#[allow(non_snake_case)]
pub async fn touch_urge(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> H {
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) \
             SELECT gen_random_uuid()::text, t.work, 'urge', 'urge processing', 'system', NOW() \
             FROM (SELECT DISTINCT t.work FROM x_task t \
                   WHERE t.task_status = 'active' \
                     AND t.start_time < NOW() - INTERVAL '24 hours') t \
             WHERE NOT EXISTS (\
                 SELECT 1 FROM x_record r \
                 WHERE r.work_id = t.work \
                   AND COALESCE(r.record_type,'') = 'urge' \
                   AND COALESCE(r.content,'') = 'urge processing') \
             RETURNING work_id",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let urged: Vec<String> = rows
        .iter()
        .map(|r| r.get::<_, Option<String>>("work_id").unwrap_or_default())
        .collect();
    ok(json!({ "value": true, "count": urged.len() as i64, "workList": urged }))
}

/// POST touch/merge：合并同 work 的重复 workcompleted（保留最早一条）
#[allow(non_snake_case)]
pub async fn touch_merge(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> H {
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "DELETE FROM x_workcompleted a \
             USING x_workcompleted b \
             WHERE a.work_id = b.work_id AND a.id <> b.id \
               AND (b.completed_time, b.id) < (a.completed_time, a.id)",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(json!({ "value": true, "merged": n as i64 }))
}

/// POST touch/mergeitem：合并同名重复附件（同一归属下保留最早一条）
#[allow(non_snake_case)]
pub async fn touch_merge_item(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> H {
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "DELETE FROM x_attachment a \
             USING x_attachment b \
             WHERE a.id <> b.id \
               AND COALESCE(a.name,'') = COALESCE(b.name,'') \
               AND COALESCE(a.work_id,'') = COALESCE(b.work_id,'') \
               AND COALESCE(a.workcompleted_id,'') = COALESCE(b.workcompleted_id,'') \
               AND (COALESCE(b.create_time, TIMESTAMP 'epoch'), b.id) < (COALESCE(a.create_time, TIMESTAMP 'epoch'), a.id)",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    ok(json!({ "value": true, "merged": n as i64 }))
}

// ── documentversion ────────────────────────────────────────────────────────

/// POST documentversion/work/{work}：版本号取 max+1（归一化查重防并发重号）
#[allow(non_snake_case)]
pub async fn documentversion_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(work): Path<String>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    // 行锁父 work：MAX+1 是读-改-写序号分配，无锁时两并发创建对同一 work 读到
    // 相同 MAX 而插入重复版本号；锁父行串行化后后者的 MAX 读到前者已提交的行。
    // 锁同时兼作存在性检查（不存在则无行可锁）。
    let locked = tx
        .query_opt(
            "SELECT creator FROM x_work WHERE id = $1 FOR UPDATE",
            &[&work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(locked_row) = locked else {
        return biz_err("work not found");
    };
    let work_creator = opt_str(&locked_row, "creator");
    u4_require_actor_of(&pool.0, &session, Some(&work_creator)).await?;
    let next: i32 = tx
        .query_one(
            "SELECT COALESCE(MAX(version), 0) + 1 AS v FROM x_document_version WHERE work_id = $1",
            &[&work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("v");
    let id = Uuid::new_v4().to_string();
    let content_val = body.get("content").cloned().unwrap_or(json!({}));
    let creator = session.person_unique.clone();
    tx.execute(
        "INSERT INTO x_document_version (id, work_id, version, content, creator) \
         VALUES ($1, $2, $3, ($4::text)::jsonb, $5)",
        &[&id, &work, &next, &content_val.to_string(), &creator],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    ok(json!({ "id": id, "work": work, "version": next }))
}

// ── work（WorkAction 补缺）─────────────────────────────────────────────────

/// POST work：按流程标识创建工作实例（事务内建 work + 首个任务）
#[allow(non_snake_case)]
pub async fn work_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let process_id = body_str(&body, &["process", "processId"]);
    work_start_impl(pool, process_id, None, body, &session.person_unique).await
}

/// POST work/process/{processId}：流程标识取自路径
#[allow(non_snake_case)]
pub async fn work_create_for_process(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(process_id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    work_start_impl(pool, process_id, None, body, &session.person_unique).await
}

/// POST work/process/{processId}/name/{name}/serial：按名称创建，流水号服务端生成（同流程现有工作数+1）
#[allow(non_snake_case)]
pub async fn work_create_with_serial(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((process_id, name)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let n: i64 = client
        .query_one(
            "SELECT COUNT(*) AS c FROM x_work WHERE process = $1",
            &[&process_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("c");
    drop(client);
    let title = format!("{name}-{next}", next = n + 1);
    work_start_impl(pool, process_id, Some(title), body, &session.person_unique).await
}

pub async fn startable(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> H {
    crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, process_definition, create_time::text FROM x_process_definition \
         WHERE deleted_at IS NULL AND status = 'enabled' ORDER BY category, name, id",
            &[],
        )
        .await?;
    let mut flows = Vec::new();
    for row in rows {
        let definition = opt_str(&row, "process_definition");
        let definition = serde_json::from_str::<Value>(&definition).unwrap_or_default();
        let form = ["/begin/form", "/manualList/0/form"]
            .into_iter()
            .filter_map(|path| definition.pointer(path)?.as_str())
            .find(|flag| !flag.trim().is_empty())
            .unwrap_or_default();
        flows.push(json!({
            "id": opt_str(&row, "id"), "name": opt_str(&row, "name"),
            "createTime": opt_str(&row, "create_time"), "form": form,
        }));
    }
    ok(Value::Array(flows))
}

pub async fn approvers(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> H {
    let actor = crate::u4_session(session)?;
    let keyword = params
        .get("name")
        .map(String::as_str)
        .unwrap_or_default()
        .trim();
    let client = shared::db::acquire(&pool).await?;
    let rows = client.query(
        "SELECT unique_id AS id, name FROM auth_person WHERE locked IS NOT TRUE AND unique_id <> $1 \
         AND (name ILIKE '%' || $2 || '%' OR unique_id = $3) ORDER BY name, unique_id LIMIT 20",
        &[&actor.person_unique, &shared::db::escape_like(keyword), &keyword],
    ).await?;
    ok(Value::Array(rows.iter().map(row_to_json).collect()))
}

async fn work_start_impl(
    pool: Extension<Pool>,
    process_id: String,
    title_override: Option<String>,
    body: Value,
    person: &str,
) -> H {
    let process_id = process_id.trim().to_string();
    let title = title_override.unwrap_or_else(|| {
        let t = body_str(&body, &["title", "name"]);
        if t.is_empty() {
            format!("work-{process_id}")
        } else {
            t
        }
    });
    if process_id.is_empty() {
        return biz_err("processId is required");
    }
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let requested = body_str(&body, &["approver"]);
    let assigned = !requested.is_empty();
    let definition = tx
        .query_opt(
            "SELECT id, status FROM x_process_definition WHERE (id = $1 OR name = $1) AND deleted_at IS NULL ORDER BY (id = $1) DESC, id LIMIT 1 FOR SHARE",
            &[&process_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(definition) = definition else {
        return biz_err("process not found");
    };
    let process_id = opt_str(&definition, "id");
    if assigned && opt_str(&definition, "status") != "enabled" {
        return Err(AppError::BadRequest("流程未启用，请刷新后重新选择".into()));
    }
    if !assigned && (body.get("approver").is_some() || process_id == "oa-general-approval") {
        return Err(AppError::BadRequest("请选择审批人".into()));
    }
    // 发起人以会话为权威：原取请求体 creator / person，任一登录用户可替他人建 work 并
    // 把首个待办塞给对方
    let creator = person.to_string();
    // t31：建单幂等键。客户端提交时携带 idempotencyKey；同一 creator + 键只建一单。
    // 用 ON CONFLICT DO NOTHING + 部分唯一索引（uq_x_work_creator_idempotency_key）
    // 让顺序重试与并发竞态都在一条 INSERT 内收敛：命中冲突时不抛错、不新增 task/data，
    // 而是回读原单返回原 id/taskId；无键流量（key_opt=None）行为完全不变。
    let idempotency_key = body_str(&body, &["idempotencyKey", "idempotency_key"]);
    // 与 x_work.idempotency_key VARCHAR(255) 对齐：超长键在入库前 400 拒绝，避免 DB 500。
    if idempotency_key.chars().count() > MAX_IDEMPOTENCY_KEY_LEN {
        return Err(AppError::BadRequest(format!(
            "idempotencyKey too long (max {MAX_IDEMPOTENCY_KEY_LEN} chars)"
        )));
    }
    let key_opt: Option<&str> = if idempotency_key.is_empty() {
        None
    } else {
        Some(&idempotency_key)
    };
    let id = Uuid::new_v4().to_string();
    let inserted = tx
        .query_opt(
            "INSERT INTO x_work (id, title, process, application, work_status, creator, create_time, start_time, idempotency_key) \
             VALUES ($1, $2, $3, '', 'pending', $4, NOW(), NOW(), $5) \
             ON CONFLICT (creator, idempotency_key) WHERE idempotency_key IS NOT NULL DO NOTHING \
             RETURNING id",
            &[&id, &title, &process_id, &creator, &key_opt],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let (work_id, task_id) = if let Some(row) = inserted {
        let work_id: String = row.get("id");
        let assignee = if assigned {
            let login = resolve_read_person(&tx, &requested)
                .await?
                .ok_or_else(|| AppError::BadRequest("所选审批人尚未关联登录账号".into()))?;
            if login == creator
                || tx
                    .query_opt(
                        "SELECT 1 FROM auth_person WHERE unique_id = $1 AND locked IS NOT TRUE",
                        &[&login],
                    )
                    .await?
                    .is_none()
            {
                return Err(AppError::BadRequest("请选择本人以外的可用审批账号".into()));
            }
            tx.execute(
                "UPDATE x_work SET work_status = 'processing' WHERE id = $1",
                &[&work_id],
            )
            .await?;
            login
        } else {
            creator.clone()
        };
        let form = body.get("formData").cloned().unwrap_or_else(|| json!({}));
        if !form.is_object() {
            return Err(AppError::BadRequest("表单数据必须是对象".into()));
        }
        let task_id = Uuid::new_v4().to_string();
        let app_name = crate::resolve_application_name(&tx, &work_id).await?;
        tx.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, application_name, task_status, start_time, activity_name, process) \
             VALUES ($1, $2, $3, 'start', $6, $4, $5, 'active', NOW(), $7, $8)",
            &[&task_id, &title, &work_id, &assignee, &app_name, &if assigned { "oa-approval" } else { "" }, &if assigned { "审批" } else { "起始环节" }, &process_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        // 初始化该 work 的数据 bundle（scope='work'），使前端填报数据可 PUT/GET（update 需行存在）
        tx.execute(
            "INSERT INTO x_data (scope, bundle, data) VALUES ('work', $1, $2::jsonb)",
            &[&work_id, &form],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        record_insert_tx(&tx, &work_id, "submit", "提交申请", &creator).await?;
        (work_id, task_id)
    } else {
        // 同 creator+键已存在（顺序重试或并发胜出者）：回读原单与原 start 待办，不新增任何行。
        let existing: String = tx
            .query_one(
                "SELECT id FROM x_work WHERE creator = $1 AND idempotency_key = $2",
                &[&creator, &idempotency_key],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .get("id");
        // 命中幂等键却找不到 start task 属于数据不一致：显式报错而不是返回空 taskId
        // 让前端拿着空值继续办理。
        let original_task: String = tx
            .query_opt(
                "SELECT id FROM x_task WHERE work = $1 AND activity = 'start' ORDER BY start_time LIMIT 1",
                &[&existing],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .ok_or_else(|| {
                AppError::internal_with_source(
                    concat!(file!(), ":", line!()),
                    format!("start task missing for idempotent work {existing}"),
                )
            })?
            .get("id");
        (existing, original_task)
    };
    tx.commit().await?;
    ok(json!({ "id": work_id, "taskId": task_id, "formSaved": body.get("formData").is_some() }))
}

/// GET work/{id}
#[allow(non_snake_case)]
pub async fn work_get(pool: Extension<Pool>, Path(id): Path<String>) -> H {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, process, application, work_status, creator, \
                    create_time, start_time, end_time \
             FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("work not found");
    };
    let tasks = client
        .query(
            "SELECT id, title, activity, activity_token, person, task_status \
             FROM x_task WHERE work = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let task_list: Vec<Value> = tasks.iter().map(row_to_json).collect();
    let mut data = row_to_json(&row);
    if let Value::Object(ref mut m) = data {
        m.insert("tasks".to_string(), Value::Array(task_list));
    }
    ok(data)
}

/// PUT work/{id}：编辑标题等基础信息
#[allow(non_snake_case)]
pub async fn work_edit(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let title = body_str(&body, &["title"]);
    if title.is_empty() {
        return biz_err("title is required");
    }
    let client = shared::db::acquire(&pool).await?;
    let Some(actor) = u4_actor_of(&client, U4Res::Work, &id).await? else {
        return biz_err("work not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&actor)).await?;
    let n = client
        .execute("UPDATE x_work SET title = $2 WHERE id = $1", &[&id, &title])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("work not found");
    }
    let row = client
        .query_opt(
            "SELECT id, title, work_status FROM x_work WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    ok(row_to_json(&row))
}

/// DELETE work/{id}：物理删除工作及其任务（delete 级联语义，事务内执行）
#[allow(non_snake_case)]
pub async fn work_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    // 级联物理删 x_work / x_task / x_draft 之前先取发起人做归属门，**这里不加行锁**：
    // 锁序必须与 task_complete（先锁 x_task、最后写 x_work）一致，否则 ABBA 死锁
    // （t612 已用两条并发事务复现 40P01：A 锁 x_task→等 x_work，B 锁 x_work→等 x_task）。
    // x_work 的行锁由最后那条 DELETE 自然获得（子表先、父表后）。
    let row = tx
        .query_opt("SELECT creator FROM x_work WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(creator) = row.map(|r| opt_str(&r, "creator")) else {
        return biz_err("work not found");
    };
    u4_require_actor_of(&pool.0, &session, Some(&creator)).await?;
    // x_timer_job.work_id 是有 FK 的子表（NO ACTION，information_schema 现场确认），
    // 必须先于 x_work 删除，否则 E23503 foreign_key_violation；x_task / x_draft 同属
    // 该 work 的数据面，按「先子后父」一并清掉。
    tx.execute("DELETE FROM x_timer_job WHERE work_id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute("DELETE FROM x_task WHERE work = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute("DELETE FROM x_draft WHERE work_id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let n = tx
        .execute("DELETE FROM x_work WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("work not found");
    }
    tx.commit().await?;
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

/// DELETE work/{id}/draft：删除该工作的全部草稿；无草稿报错（ExceptionDeleteDraft）
#[allow(non_snake_case)]
pub async fn work_draft_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(work): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let creator = u4_actor_of(&client, U4Res::Work, &work).await?;
    u4_require_actor_of(&pool.0, &session, creator.as_deref()).await?;
    let n = client
        .execute("DELETE FROM x_draft WHERE work_id = $1", &[&work])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("draft not found");
    }
    ok(json!({ "work": work, "deleted": n as i64 }))
}

/// POST work/manual/after/processing：人工流转后置记录（内容幂等去重）
#[allow(non_snake_case)]
pub async fn work_manual_after(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> H {
    let work = body_str(&body, &["work", "workId"]);
    if work.is_empty() {
        return biz_err("work is required");
    }
    // 第五十三批：先无会话即拒（401 先于任何读库），再保留 not-found 语义，最后按 work 发起人校归属。
    let session = crate::u4_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    if !entity_exists(&client, "x_work", &work).await? {
        return biz_err("work not found");
    }
    crate::u4_require_work_owner(&pool.0, Some(Extension(session)), &work).await?;
    if record_exists(
        &client,
        &work,
        "manual_after_processing",
        "manual after processing",
    )
    .await?
    {
        return ok(json!({ "value": true, "duplicated": true }));
    }
    let id = record_insert(
        &client,
        &work,
        "manual_after_processing",
        "manual after processing",
        "system",
    )
    .await?;
    ok(serde_json::to_value(IdValueRow {
        id: id,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

/// POST work/v3/retract：按 body.work 撤回（状态机迁移 + 任务取消，事务内）
#[allow(non_snake_case)]
pub async fn work_v3_retract_body(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let work = body_str(&body, &["work", "workId"]);
    if work.is_empty() {
        return biz_err("work is required");
    }
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT creator, work_status FROM x_work WHERE id = $1 FOR UPDATE",
            &[&work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("work not found");
    };
    let creator = opt_str(&row, "creator");
    u4_require_actor_of(&pool.0, &session, Some(&creator)).await?;
    let work_status = opt_str(&row, "work_status");
    crate::work_actions::validate_work_action(
        crate::work_actions::WorkAction::Retract,
        &work_status,
    )?;
    let n = tx
        .execute(
            "UPDATE x_work SET work_status = 'retracted', end_time = NOW() WHERE id = $1",
            &[&work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return biz_err("work not found");
    }
    tx.execute(
        "UPDATE x_task SET task_status = 'cancelled', end_time = NOW() \
         WHERE work = $1 AND task_status IN ('active','pending','processing')",
        &[&work],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    record_insert_tx(&tx, &work, "retract", "v3 retract", &session.person_unique).await?;
    tx.commit().await?;
    ok(serde_json::to_value(IdValueRow {
        id: work,
        value: true,
    })
    .expect("IdValueRow 必须可序列化"))
}

async fn record_insert_tx(
    tx: &deadpool_postgres::tokio_postgres::Transaction<'_>,
    work_id: &str,
    record_type: &str,
    content: &str,
    creator: &str,
) -> Result<(), AppError> {
    let id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) \
         VALUES ($1, $2, $3, $4, $5, NOW())",
        &[
            &id,
            &work_id.to_string(),
            &record_type.to_string(),
            &content.to_string(),
            &creator.to_string(),
        ],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(())
}

/// GET work/{id}/series/{series}/activitytoken/{activityToken}/processing/signal：
/// 按 activityToken 定位任务并完成信号处理
#[allow(non_snake_case)]
pub async fn work_processing_signal(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, series, activity_token)): Path<(String, String, String)>,
) -> H {
    let _ = series;
    let session = crate::u4_session(session)?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, person, task_status FROM x_task \
             WHERE work = $1 AND activity_token = $2 AND deleted_at IS NULL FOR UPDATE",
            &[&id, &activity_token],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("task not found by activityToken");
    };
    let task_id: String = row.get("id");
    let assignee = opt_str(&row, "person");
    // 投影幂等：只对「此前未完成」的任务落已办行。重复打信号仍然照旧刷新状态与写 signal 记录
    // （既有语义不动），但不会给同一任务插第二行 pp_c_taskcompleted（该表索引全非唯一）。
    let was_completed = opt_str(&row, "task_status") == "completed";
    u4_require_actor_of(&pool.0, &session, Some(&assignee)).await?;
    tx.execute(
        "UPDATE x_task SET task_status = 'completed', end_time = NOW() WHERE id = $1",
        &[&task_id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // t113：完成信号同样是审批完成的一种，必须补已办投影 —— 否则这条路径完成的
    // 任务在「已办」列表里缺席，surface 的撤回门禁（按 xjob + xperson 查该表）随之失效。
    if !was_completed {
        let completed_time = crate::completed_time_now();
        crate::insert_taskcompleted_projection(
            &tx,
            &task_id,
            &session.person_unique,
            &completed_time,
            "completed",
        )
        .await?;
    }
    record_insert_tx(
        &tx,
        &id,
        "signal",
        &format!("activityToken:{activity_token}"),
        &session.person_unique,
    )
    .await?;
    tx.commit().await?;
    ok(json!({ "id": id, "taskId": task_id, "signaled": true }))
}

/// POST work/v2/{id}/add/manual/task/identity/matrix：为工作追加身份矩阵任务
#[allow(non_snake_case)]
pub async fn work_add_identity_matrix(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> H {
    let session = crate::u4_session(session)?;
    let identities = body_str_list(&body, &["identityList", "identityMatrix", "identities"]);
    if identities.is_empty() {
        return biz_err("identityList is required");
    }
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT id, title, creator FROM x_work WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("work not found");
    };
    let title: String = row.get("title");
    // 往他人工作里批量插待办属改写流程，按发起人判定
    let work_creator = opt_str(&row, "creator");
    u4_require_actor_of(&pool.0, &session, Some(&work_creator)).await?;
    let mut created = Vec::new();
    let app_name = crate::resolve_application_name(&tx, &id).await?;
    for identity in identities {
        let task_id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO x_task (id, title, work, activity, activity_token, person, application_name, task_status, start_time) \
             VALUES ($1, $2, $3, 'manual', '', $4, $5, 'active', NOW())",
            &[&task_id, &format!("manual:{title}"), &id, &identity, &app_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        created.push(json!({ "taskId": task_id, "identity": identity }));
    }
    tx.commit().await?;
    ok(json!({ "id": id, "taskList": created }))
}

// ── workcompleted ──────────────────────────────────────────────────────────

/// GET workcompleted/{flag}/merge：保留 flag 指定项，合并同 work 的其余重复项
#[allow(non_snake_case)]
pub async fn wc_merge_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(flag): Path<String>,
) -> H {
    let session = crate::u4_session(session)?;
    crate::u4_require_actors(&pool.0, &session, crate::U4ActorKey::WorkCompleted, &flag).await?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT work_id FROM x_workcompleted WHERE id = $1 FOR UPDATE",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("workcompleted not found");
    };
    let work_id: String = opt_str(&row, "work_id");
    let n = tx
        .execute(
            "DELETE FROM x_workcompleted WHERE work_id = $1 AND id <> $2",
            &[&work_id, &flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    ok(json!({ "id": flag, "merged": n as i64 }))
}

/// POST workcompleted/process/{processFlag}：为该流程已结束工作补齐完成记录（幂等）
#[allow(non_snake_case)]
pub async fn wc_process_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(process_flag): Path<String>,
) -> H {
    // 第五十三批：按流程批量补完成记录（跨多 work 的运维作业），收 admin 档。
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT w.id, w.creator FROM x_work w \
             WHERE w.process = $1 AND w.end_time IS NOT NULL \
               AND NOT EXISTS (SELECT 1 FROM x_workcompleted wc WHERE wc.work_id = w.id)",
            &[&process_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut created = Vec::new();
    for row in &rows {
        let work: String = row.get("id");
        let creator: String = opt_str(row, "creator");
        let id = Uuid::new_v4().to_string();
        client
            .execute(
                "INSERT INTO x_workcompleted (id, work_id, creator) VALUES ($1, $2, NULLIF($3,''))",
                &[&id, &work, &creator],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        created.push(json!({ "id": id, "work": work }));
    }
    ok(json!({ "process": process_flag, "count": created.len() as i64, "createdList": created }))
}

/// POST workcompleted/shift/time：平移完成时间（minutes 可正可负）
#[allow(non_snake_case)]
pub async fn wc_shift_time(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> H {
    // 第五十三批：批量平移完成时间（ids 为空时动全表），收 admin 档。
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let minutes = body.get("minutes").and_then(|v| v.as_i64()).unwrap_or(0);
    if minutes == 0 || minutes.abs() > 5_256_000 {
        return biz_err("minutes must be non-zero within ±10 years");
    }
    // #776: make_interval(mins => $1) 在 PostgreSQL 中必须为 int4，i64 绑定会报参数类型不符。
    let minutes_i32 = i32::try_from(minutes)
        .map_err(|_| AppError::BadRequest("minutes out of int4 range".to_string()))?;
    let ids = body_str_list(&body, &["ids", "idList"]);
    let client = shared::db::acquire(&pool).await?;
    let n = if ids.is_empty() {
        client
            .execute(
                "UPDATE x_workcompleted SET completed_time = completed_time + make_interval(mins => $1)",
                &[&minutes_i32],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .execute(
                "UPDATE x_workcompleted SET completed_time = completed_time + make_interval(mins => $1) \
                 WHERE id = ANY($2)",
                &[&minutes_i32, &ids],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };
    ok(json!({ "shifted": n as i64, "minutes": minutes }))
}

/// PUT workcompleted/{flag}/rollback：回滚完成态——对应工作恢复运行并补记 rollback
#[allow(non_snake_case)]
pub async fn wc_rollback_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(flag): Path<String>,
) -> H {
    // 第五十三批：回滚完成态（恢复 work + 删完成记录 + 补记 rollback），按完成记录发起人 / work 发起人校归属。
    let session = crate::u4_session(session)?;
    crate::u4_require_actors(&pool.0, &session, crate::U4ActorKey::WorkCompleted, &flag).await?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt(
            "SELECT work_id FROM x_workcompleted WHERE id = $1 FOR UPDATE",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return biz_err("workcompleted not found");
    };
    let work_id: String = opt_str(&row, "work_id");
    if work_id.is_empty() {
        return biz_err("workcompleted has no work reference");
    }
    tx.execute(
        "UPDATE x_work SET work_status = 'pending', end_time = NULL WHERE id = $1",
        &[&work_id],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute("DELETE FROM x_workcompleted WHERE id = $1", &[&flag])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    record_insert_tx(
        &tx,
        &work_id,
        "rollback",
        &format!("workcompleted {flag} rolled back"),
        "system",
    )
    .await?;
    tx.commit().await?;
    ok(json!({ "id": flag, "work": work_id, "rolledBack": true }))
}

#[cfg(test)]
mod security_gate_tests {
    use super::*;

    /// 安全审计回归（2026-10）：touch 批处理维护作业全部写库，
    /// 无会话必须 Unauthorized（不执行删除逻辑），非 admin 会话
    /// （无 DB 时 is_admin 查询失败 fail-closed）必须 Forbidden。
    fn build_session(person_unique: &str) -> shared::session::Session {
        // 与 shared::testing::test_session 同值的非弃用写法（from_timestamp 已弃用）。
        shared::session::Session {
            token: "t".to_string(),
            person_unique: person_unique.to_string(),
            created_at: chrono::NaiveDateTime::parse_from_str(
                "1970-01-01 00:00:00",
                "%Y-%m-%d %H:%M:%S",
            )
            .unwrap(),
            expires_at: chrono::NaiveDateTime::parse_from_str(
                "1970-01-01 01:00:00",
                "%Y-%m-%d %H:%M:%S",
            )
            .unwrap(),
        }
    }

    #[tokio::test]
    async fn touch_merge_item_requires_session() {
        let pool = shared::testing::test_pool();
        let res = touch_merge_item(Extension(pool), None).await;
        assert!(
            matches!(res, Err(AppError::Unauthorized)),
            "无会话调用 touch/mergeitem 必须 401"
        );
    }

    #[tokio::test]
    async fn touch_merge_item_forbidden_for_non_admin() {
        let pool = shared::testing::test_pool();
        let res = touch_merge_item(
            Extension(pool),
            Some(Extension(build_session("u-nonadmin"))),
        )
        .await;
        assert!(
            matches!(res, Err(AppError::Forbidden)),
            "非 admin 会话调用 touch/mergeitem 必须 403"
        );
    }

    #[tokio::test]
    async fn all_touch_jobs_require_session() {
        let pool = shared::testing::test_pool();
        let p = Extension(pool.clone());
        for res in [
            touch_clean_event(p, None).await,
            touch_delete_draft(Extension(pool.clone()), None).await,
            touch_handover_job(Extension(pool.clone()), None).await,
            touch_log_long_detained(Extension(pool.clone()), None).await,
            touch_delay(Extension(pool.clone()), None).await,
            touch_urge(Extension(pool.clone()), None).await,
            touch_merge(Extension(pool.clone()), None).await,
            touch_merge_item(Extension(pool.clone()), None).await,
        ] {
            assert!(matches!(res, Err(AppError::Unauthorized)));
        }
    }

    /// 2026-11 授权缺陷：任意登录会话（非 admin）不得触发 touch/*。
    /// 原实现 7 条只要求「有会话」，非 admin 会话可直接跑批量物理删除。
    #[tokio::test]
    async fn all_touch_jobs_forbidden_for_non_admin() {
        let pool = shared::testing::test_pool();
        let s = Some(Extension(build_session("u-nonadmin")));
        for res in [
            touch_clean_event(Extension(pool.clone()), s.clone()).await,
            touch_delete_draft(Extension(pool.clone()), s.clone()).await,
            touch_handover_job(Extension(pool.clone()), s.clone()).await,
            touch_log_long_detained(Extension(pool.clone()), s.clone()).await,
            touch_delay(Extension(pool.clone()), s.clone()).await,
            touch_urge(Extension(pool.clone()), s.clone()).await,
            touch_merge(Extension(pool.clone()), s.clone()).await,
            touch_merge_item(Extension(pool.clone()), s.clone()).await,
        ] {
            assert!(
                matches!(res, Err(AppError::Forbidden)),
                "非 admin 会话调用 touch/* 必须 403"
            );
        }
    }

    /// 分批上限：`LIMIT $1` 每批最多 batch_size 行，循环到插入 0 行为止，
    /// 且单次运行最多 `MAINTENANCE_MAX_BATCHES` 批（此处 1 × 10 = 最多 10 行）。
    #[tokio::test]
    async fn maintenance_batches_respect_limit_and_max_batches() {
        let pool = shared::testing::test_pool();
        let c = pool.get().await.unwrap();
        let tag = format!("batch-{}", uuid::Uuid::new_v4());
        for i in 0..15 {
            c.execute(
                "INSERT INTO x_work (id, title, process, creator, start_time) \
                 VALUES ($1, $2, 'P', 'u', NOW() - INTERVAL '48 hours')",
                &[
                    &format!("{tag}-{i:02}"),
                    &format!("maintenance batch probe {tag}"),
                ],
            )
            .await
            .unwrap();
        }
        let sql = format!(
            "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) \
             SELECT gen_random_uuid()::text, w.id, 'batch_probe', 'probe', 'system', NOW() \
             FROM x_work w \
             WHERE w.id LIKE '{tag}-%' \
               AND NOT EXISTS (SELECT 1 FROM x_record r \
                               WHERE r.work_id = w.id AND r.record_type = 'batch_probe') \
             ORDER BY w.id LIMIT $1 RETURNING work_id"
        );
        let batch_size = 1i64;
        let first = super::insert_batched(&pool, "probe", &sql, &[&batch_size])
            .await
            .unwrap();
        assert_eq!(
            first.len(),
            super::MAINTENANCE_MAX_BATCHES,
            "单次运行最多 10 批，每批 1 行"
        );
        let second = super::insert_batched(&pool, "probe", &sql, &[&batch_size])
            .await
            .unwrap();
        assert_eq!(second.len(), 5, "剩余 5 行在下一轮补齐");
        let left: i64 = c
            .query_one(
                "SELECT count(*) FROM x_work WHERE id LIKE $1",
                &[&format!("{tag}-%")],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(left, 15, "工作行本身不得被删除");
        // 清理
        c.execute(
            "DELETE FROM x_record WHERE work_id LIKE $1",
            &[&format!("{tag}-%")],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_work WHERE id LIKE $1",
            &[&format!("{tag}-%")],
        )
        .await
        .unwrap();
    }

    /// 纯 INSERT 两条能力：按业务日去重，重复执行不产生重复行。
    ///
    /// 时间基准显式注入（北京 2026-11-06 00:30 = UTC 2026-11-05 16:30，正落在
    /// 00:00–08:00 早窗），因此本用例在任何真实钟点跑都验证同一件事：
    /// 业务日界落在 UTC 11-05 16:00，写库仍是 UTC 裸时间。
    #[tokio::test]
    async fn maintenance_loglongdetained_and_touchdelay_are_idempotent() {
        let pool = shared::testing::test_pool();
        let c = pool.get().await.unwrap();
        let tag = format!("idem-{}", uuid::Uuid::new_v4());
        let w1 = format!("{tag}-w1");
        let w2 = format!("{tag}-w2");
        let now = chrono::DateTime::parse_from_rfc3339("2026-11-05T16:30:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let day_start = super::business_day_start_utc(now);
        assert_eq!(
            day_start.to_string(),
            "2026-11-05 16:00:00",
            "北京 11-06 00:30 的业务日界必须换算成 UTC 裸时间 11-05 16:00"
        );
        for id in [&w1, &w2] {
            c.execute(
                "INSERT INTO x_work (id, title, process, creator, start_time) \
                 VALUES ($1, $2, 'P', 'u', $3::timestamp - INTERVAL '48 hours')",
                &[id, &format!("maintenance idem {tag}"), &now.naive_utc()],
            )
            .await
            .unwrap();
            c.execute(
                "INSERT INTO x_task (id, work, task_status, start_time, person) \
                 VALUES ($1, $2, 'expired', $3::timestamp - INTERVAL '48 hours', 'p')",
                &[&format!("{id}-t"), id, &now.naive_utc()],
            )
            .await
            .unwrap();
        }

        // 断言只看本次构造的 tag：共享测试库里可能有其他测试遗留的候选行
        let ours = |rows: &[String]| rows.iter().filter(|id| id.starts_with(&tag)).count();

        let l1 = super::run_log_long_detained_at(&pool, now).await.unwrap();
        let l2 = super::run_log_long_detained_at(&pool, now).await.unwrap();
        assert_eq!(ours(&l1), 2, "首次：2 个滞留工作各登记 1 条");
        assert_eq!(ours(&l2), 0, "重复执行：不再新增");

        let d1 = super::run_touch_delay_at(&pool, now).await.unwrap();
        let d2 = super::run_touch_delay_at(&pool, now).await.unwrap();
        assert_eq!(ours(&d1), 2, "首次：2 个过期任务工作各登记 1 条");
        assert_eq!(ours(&d2), 0, "重复执行：不再新增");

        let long_rows: i64 = c
            .query_one(
                "SELECT count(*) FROM x_record WHERE work_id LIKE $1 AND record_type = 'long_detained'",
                &[&format!("{tag}-%")],
            )
            .await
            .unwrap()
            .get(0);
        let delay_rows: i64 = c
            .query_one(
                "SELECT count(*) FROM x_record WHERE work_id LIKE $1 AND record_type = 'touch_delay'",
                &[&format!("{tag}-%")],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(long_rows, 2, "两轮后仍只有 2 行（幂等）");
        assert_eq!(delay_rows, 2, "两轮后仍只有 2 行（幂等）");

        // 写库时基不变：create_time 仍是注入 now 的 UTC 裸时间，不是北京墙钟
        let written: chrono::NaiveDateTime = c
            .query_one(
                "SELECT create_time FROM x_record WHERE work_id = $1 AND record_type = 'long_detained'",
                &[&w1],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(
            written,
            now.naive_utc(),
            "create_time 必须写 UTC 裸时间（$2），不得改成北京墙钟"
        );

        // 清理
        c.execute(
            "DELETE FROM x_record WHERE work_id LIKE $1",
            &[&format!("{tag}-%")],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_task WHERE work LIKE $1",
            &[&format!("{tag}-%")],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM x_work WHERE id LIKE $1",
            &[&format!("{tag}-%")],
        )
        .await
        .unwrap();
    }
}

// ── t31/t76：startWork 建单幂等键测试 ─────────────────────────────────────────
// 同一 creator + 幂等键只建一单；重试返回原单（同 id/taskId），不同键/无键各自建单。
// t76：清理按实际 UUID 删除并断言 0 残留；键/creator 带唯一前缀避免跨运行污染。
#[cfg(test)]
mod work_idempotency_tests {
    use super::*;

    static DB_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn tag() -> String {
        format!("t31-{}", uuid::Uuid::new_v4().simple())
    }

    async fn insert_process(client: &deadpool_postgres::Object, pid: &str) {
        client
            .execute(
                "INSERT INTO x_process_definition (id, name, status) VALUES ($1, $1, 'enabled') \
                 ON CONFLICT (id) DO NOTHING",
                &[&pid],
            )
            .await
            .unwrap();
    }

    /// 完整清理：按实际创建的 work UUID 删除 task / data bundle / work，并按唯一前缀删流程定义。
    /// 不再用 `id LIKE 'prefix%'` 匹配 UUID 主键（永不命中，遗留工作行）。
    async fn cleanup(client: &deadpool_postgres::Object, prefix: &str, work_ids: &[String]) {
        let pat = format!("{prefix}%");
        if !work_ids.is_empty() {
            for statement in [
                "DELETE FROM x_record WHERE work_id = ANY($1)",
                "DELETE FROM pp_c_taskcompleted WHERE xjob = ANY($1)",
                "DELETE FROM x_workcompleted WHERE work_id = ANY($1)",
            ] {
                client.execute(statement, &[&work_ids]).await.unwrap();
            }
            client
                .execute("DELETE FROM x_task WHERE work = ANY($1)", &[&work_ids])
                .await
                .unwrap();
            client
                .execute(
                    "DELETE FROM x_data WHERE bundle = ANY($1) AND scope='work'",
                    &[&work_ids],
                )
                .await
                .unwrap();
            client
                .execute("DELETE FROM x_work WHERE id = ANY($1)", &[&work_ids])
                .await
                .unwrap();
            let left: i64 = client
                .query_one(
                    "SELECT count(*) FROM x_work WHERE id = ANY($1)",
                    &[&work_ids],
                )
                .await
                .unwrap()
                .get(0);
            assert_eq!(left, 0, "cleanup 后 x_work 残留必须为 0");
        }
        client
            .execute("DELETE FROM x_process_definition WHERE id LIKE $1", &[&pat])
            .await
            .unwrap();
    }

    /// 从 work_start_impl 返回值里取 id/taskId 信封数据。
    fn data_of(res: H) -> Value {
        res.unwrap().0.data.expect("成功信封必须带 data")
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn assigned_approval_round_trip_preserves_form_and_history() {
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        let prefix = tag();
        let applicant = format!("{prefix}-a");
        let reviewer = format!("{prefix}-b");
        insert_process(&client, &prefix).await;
        client.execute(
            "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) VALUES ($1, $1, $1, '', false)",
            &[&reviewer],
        ).await.unwrap();
        let database = || Extension(pool.clone());
        let actor = |login: &str| Some(Extension(shared::testing::test_session(login)));
        let candidates = data_of(
            approvers(
                database(),
                actor(&applicant),
                axum::extract::Query(std::collections::HashMap::from([(
                    "name".to_owned(),
                    reviewer.clone(),
                )])),
            )
            .await,
        );
        assert_eq!(candidates, json!([{"id": reviewer, "name": reviewer}]));
        let available = data_of(startable(database(), actor(&applicant)).await);
        assert!(
            available
                .as_array()
                .unwrap()
                .iter()
                .any(|flow| flow["id"] == prefix)
        );
        let start = || {
            work_start_impl(
                database(),
                prefix.clone(),
                None,
                json!({
                    "title": "采购申请", "approver": reviewer, "formData": {"qty": 1, "item": "纸"}
                }),
                &applicant,
            )
        };
        let created = data_of(start().await);
        assert_eq!(created["formSaved"], true);
        let work = created["id"].as_str().unwrap().to_string();
        let task = created["taskId"].as_str().unwrap().to_string();
        let detail =
            data_of(crate::task_id(database(), actor(&reviewer), Path(task.clone())).await);
        assert_eq!(detail["person"], reviewer);
        assert_eq!(detail["formData"]["qty"], 1);
        assert!(
            crate::task_complete(
                database(),
                actor(&reviewer),
                Path(task.clone()),
                Some(Json(json!({"formPatch": []})))
            )
            .await
            .is_err()
        );
        let returned = data_of(
            crate::work_v2_id_rollback(
                database(),
                actor(&reviewer),
                Path(work.clone()),
                Some(Json(json!({"reason":"核对数量"}))),
            )
            .await,
        );
        assert_eq!(returned["toPerson"], applicant);
        let revision = returned["newTaskId"].as_str().unwrap().to_string();
        let revised = data_of(
            crate::task_complete(
                database(),
                actor(&applicant),
                Path(revision),
                Some(Json(json!({"formPatch":{"qty":2}}))),
            )
            .await,
        );
        assert_eq!(revised["formSaved"], true);
        let next: String = client.query_one(
            "SELECT id FROM x_task WHERE work=$1 AND person=$2 AND task_status='active' AND activity_token='oa-approval' AND process=$3",
            &[&work, &reviewer, &prefix],
        ).await.unwrap().get(0);
        let detail =
            data_of(crate::task_id(database(), actor(&reviewer), Path(next.clone())).await);
        assert_eq!(detail["formData"], json!({"qty":2,"item":"纸"}));
        data_of(
            crate::task_complete(
                database(),
                actor(&reviewer),
                Path(next.clone()),
                Some(Json(json!({"formPatch":{"confirmed":true}}))),
            )
            .await,
        );
        assert!(
            crate::task_reject(database(), actor(&reviewer), Path(next), None)
                .await
                .is_err()
        );
        let completed = client.query_one(
            "SELECT data, (SELECT count(*) FROM pp_c_taskcompleted WHERE xjob=$1), (SELECT count(*) FROM x_record WHERE work_id=$1), (SELECT count(*) FROM x_workcompleted WHERE work_id=$1) FROM x_data JOIN x_work ON bundle=id WHERE id=$1 AND scope='work' AND work_status='completed' AND end_time IS NOT NULL",
            &[&work],
        ).await.unwrap();
        assert_eq!(
            completed.get::<_, Value>(0),
            json!({"qty":2,"item":"纸","confirmed":true})
        );
        assert_eq!(completed.get::<_, i64>(1), 3);
        assert_eq!(completed.get::<_, i64>(2), 4);
        assert_eq!(completed.get::<_, i64>(3), 1);
        let second = data_of(start().await);
        let rejected = second["id"].as_str().unwrap().to_string();
        data_of(
            crate::task_reject(
                database(),
                actor(&reviewer),
                Path(second["taskId"].as_str().unwrap().to_string()),
                None,
            )
            .await,
        );
        client.query_one(
            "SELECT 1 FROM x_work JOIN pp_c_taskcompleted ON xjob=x_work.id WHERE x_work.id=$1 AND x_work.work_status='rejected' AND x_work.end_time IS NOT NULL AND pp_c_taskcompleted.task_status='rejected' AND xperson=$2 AND NOT EXISTS (SELECT 1 FROM x_task WHERE work=$1 AND end_time IS NULL)",
            &[&rejected, &reviewer],
        ).await.unwrap();
        cleanup(&client, &prefix, &[work, rejected]).await;
        client
            .execute("DELETE FROM auth_person WHERE id=$1", &[&reviewer])
            .await
            .unwrap();
    }

    /// 带库（[ignore]）：同一幂等键重复提交只建一单，第二次返回原 id/taskId。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn same_key_replay_returns_original_work() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let prefix = tag();
        let pid = format!("{prefix}-proc");
        let creator = format!("{prefix}-u");
        let key = format!("{prefix}-key-A");
        insert_process(&client, &pid).await;

        let body = serde_json::json!({"title": "idem-title", "idempotencyKey": &key});
        let r1 = data_of(
            work_start_impl(
                Extension(pool.clone()),
                pid.clone(),
                None,
                body.clone(),
                &creator,
            )
            .await,
        );
        let r2 = data_of(
            work_start_impl(
                Extension(pool.clone()),
                pid.clone(),
                None,
                body.clone(),
                &creator,
            )
            .await,
        );
        assert_eq!(r1["id"], r2["id"], "同一幂等键重复提交必须返回同一 work id");
        assert_eq!(r1["taskId"], r2["taskId"], "重放必须返回原 start task id");

        let cnt: i64 = client
            .query_one(
                "SELECT count(*) FROM x_work WHERE creator=$1 AND idempotency_key=$2",
                &[&creator, &key],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(cnt, 1, "同一 creator+键只能有 1 条 work");
        let task_cnt: i64 = client
            .query_one(
                "SELECT count(*) FROM x_task WHERE work=$1 AND activity='start'",
                &[&r1["id"].as_str().unwrap()],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(task_cnt, 1, "重放不得新增第二个 start task");

        cleanup(&client, &prefix, &[r1["id"].as_str().unwrap().to_string()]).await;
    }

    /// 带库（[ignore]）：不同键各自建单；无键保留旧行为（每次新建）。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn different_and_absent_keys_create_separate_works() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let prefix = tag();
        let pid = format!("{prefix}-proc");
        let creator = format!("{prefix}-u");
        insert_process(&client, &pid).await;

        let k1 = data_of(
            work_start_impl(
                Extension(pool.clone()),
                pid.clone(),
                None,
                serde_json::json!({"idempotencyKey":format!("{prefix}-k1")}),
                &creator,
            )
            .await,
        );
        let k2 = data_of(
            work_start_impl(
                Extension(pool.clone()),
                pid.clone(),
                None,
                serde_json::json!({"idempotencyKey":format!("{prefix}-k2")}),
                &creator,
            )
            .await,
        );
        assert_ne!(k1["id"], k2["id"], "不同幂等键必须各建一单");
        let n1 = data_of(
            work_start_impl(
                Extension(pool.clone()),
                pid.clone(),
                None,
                serde_json::json!({}),
                &creator,
            )
            .await,
        );
        let n2 = data_of(
            work_start_impl(
                Extension(pool.clone()),
                pid.clone(),
                None,
                serde_json::json!({}),
                &creator,
            )
            .await,
        );
        assert_ne!(n1["id"], n2["id"], "无键必须保留旧行为：每次新建");

        cleanup(
            &client,
            &prefix,
            &[
                k1["id"].as_str().unwrap().to_string(),
                k2["id"].as_str().unwrap().to_string(),
                n1["id"].as_str().unwrap().to_string(),
                n2["id"].as_str().unwrap().to_string(),
            ],
        )
        .await;
    }

    /// 带库（[ignore]）：两真实连接并发同键，仍只建一单（DB 唯一索引兜底竞态）。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn concurrent_same_key_creates_single_work() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(ca) = pool.get().await else { return };
        let prefix = tag();
        let pid = format!("{prefix}-proc");
        let creator = format!("{prefix}-u");
        insert_process(&ca, &pid).await;
        let key = format!("{prefix}-race-key");
        let body = serde_json::json!({"title":"race", "idempotencyKey": key});

        let p = Extension(pool.clone());
        let body_a = body.clone();
        let pid_a = pid.clone();
        let creator_a = creator.clone();
        let a = tokio::spawn(async move {
            data_of(work_start_impl(p, pid_a, None, body_a, &creator_a).await)
        });
        let p = Extension(pool.clone());
        let pid_b = pid.clone();
        let creator_b = creator.clone();
        let b = tokio::spawn(async move {
            data_of(work_start_impl(p, pid_b, None, body, &creator_b).await)
        });
        let (ra, rb) = (a.await.unwrap(), b.await.unwrap());
        assert_eq!(ra["id"], rb["id"], "并发同键必须收敛到同一 work id");

        let cnt: i64 = ca
            .query_one(
                "SELECT count(*) FROM x_work WHERE creator=$1 AND idempotency_key=$2",
                &[&creator, &key],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(cnt, 1, "并发同键 DB 中只应有 1 条 work");
        drop(ca);
        let Ok(cc) = pool.get().await else { return };
        cleanup(&cc, &prefix, &[ra["id"].as_str().unwrap().to_string()]).await;
    }

    /// t76 F1：cleanup 必须按实际创建的 work UUID 清干净，不能只靠 id LIKE 'prefix%'（UUID 主键永不命中）。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn t76_cleanup_removes_actual_work_ids_with_zero_residue() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let prefix = tag();
        let pid = format!("{prefix}-proc");
        let creator = format!("{prefix}-u");
        insert_process(&client, &pid).await;
        let body = serde_json::json!({"title": "cleanup-probe", "idempotencyKey": format!("{prefix}-key")});
        let r = data_of(
            work_start_impl(Extension(pool.clone()), pid.clone(), None, body, &creator).await,
        );
        let wid = r["id"].as_str().unwrap().to_string();
        assert!(
            !wid.starts_with(&prefix),
            "work id 为 UUID，不会被前缀匹配命中"
        );

        cleanup(&client, &prefix, std::slice::from_ref(&wid)).await;

        let work_cnt: i64 = client
            .query_one("SELECT count(*) FROM x_work WHERE id=$1", &[&wid])
            .await
            .unwrap()
            .get(0);
        let task_cnt: i64 = client
            .query_one("SELECT count(*) FROM x_task WHERE work=$1", &[&wid])
            .await
            .unwrap()
            .get(0);
        let data_cnt: i64 = client
            .query_one(
                "SELECT count(*) FROM x_data WHERE bundle=$1 AND scope='work'",
                &[&wid],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(work_cnt, 0, "cleanup 后 x_work 残留必须 0");
        assert_eq!(task_cnt, 0, "cleanup 后 x_task 残留必须 0");
        assert_eq!(data_cnt, 0, "cleanup 后 x_data 残留必须 0");
    }

    /// t76 F3：幂等键超过 VARCHAR(255) 必须 400 拒绝，不能落到 DB 触发 500。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn t76_oversized_idempotency_key_returns_bad_request() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let prefix = tag();
        let pid = format!("{prefix}-proc");
        insert_process(&client, &pid).await;
        let key = "k".repeat(256);
        let res = work_start_impl(
            Extension(pool.clone()),
            pid.clone(),
            None,
            serde_json::json!({"title": "too-long", "idempotencyKey": key}),
            &format!("{prefix}-u"),
        )
        .await;
        assert!(
            matches!(res, Err(AppError::BadRequest(_))),
            "超长幂等键必须 400，而不是入库 500 或成功"
        );
        cleanup(&client, &prefix, &[]).await;
    }

    /// t76 F3：命中幂等键但 start task 缺失时必须显式报错，不能返回空 taskId。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn t76_missing_start_task_is_explicit_error_not_empty_task_id() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let prefix = tag();
        let pid = format!("{prefix}-proc");
        insert_process(&client, &pid).await;
        let creator = format!("{prefix}-u");
        let key = format!("{prefix}-key");
        let r = data_of(
            work_start_impl(
                Extension(pool.clone()),
                pid.clone(),
                None,
                serde_json::json!({"title": "orphan", "idempotencyKey": &key}),
                &creator,
            )
            .await,
        );
        let wid = r["id"].as_str().unwrap().to_string();
        client
            .execute(
                "DELETE FROM x_task WHERE work=$1 AND activity='start'",
                &[&wid],
            )
            .await
            .unwrap();
        let res = work_start_impl(
            Extension(pool.clone()),
            pid.clone(),
            None,
            serde_json::json!({"title": "orphan", "idempotencyKey": &key}),
            &creator,
        )
        .await;
        assert!(
            res.is_err(),
            "start task 缺失时必须显式报错，不得返回空 taskId"
        );
        cleanup(&client, &prefix, &[wid]).await;
    }

    /// t76 F4：写入工作后表单校验失败必须回滚，同键重试仍能成功建单。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn t76_failed_transaction_does_not_poison_idempotency_key() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let prefix = tag();
        let pid = format!("{prefix}-proc");
        insert_process(&client, &pid).await;
        let creator = format!("{prefix}-u");
        let key = format!("{prefix}-retry-key");
        let bad = work_start_impl(
            Extension(pool.clone()),
            pid.clone(),
            None,
            serde_json::json!({"title": "retry", "formData": [], "idempotencyKey": &key}),
            &creator,
        )
        .await;
        assert!(
            matches!(bad, Err(AppError::BadRequest(_))),
            "非法表单必须导致事务失败"
        );
        let cnt: i64 = client
            .query_one(
                "SELECT count(*) FROM x_work WHERE creator=$1 AND idempotency_key=$2",
                &[&creator, &key],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(cnt, 0, "事务回滚后不得残留 x_work，也不得占用幂等键");

        let ok = data_of(
            work_start_impl(
                Extension(pool.clone()),
                pid.clone(),
                None,
                serde_json::json!({"title": "recovered", "idempotencyKey": &key}),
                &creator,
            )
            .await,
        );
        assert!(
            !ok["taskId"].as_str().unwrap_or_default().is_empty(),
            "同键重试成功必须带回 start task id"
        );
        let cnt: i64 = client
            .query_one(
                "SELECT count(*) FROM x_work WHERE creator=$1 AND idempotency_key=$2",
                &[&creator, &key],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(cnt, 1, "失败不污染键：同键重试只应建 1 单");
        cleanup(&client, &prefix, &[ok["id"].as_str().unwrap().to_string()]).await;
    }
}
