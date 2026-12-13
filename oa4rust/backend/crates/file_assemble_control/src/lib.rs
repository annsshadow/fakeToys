// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[allow(dead_code)]
use axum::{extract::Extension, Json};
use base64::Engine;
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::{
    db::dialect,
    error::AppError,
    response::{row_opt_json, ActionResult},
};
use std::sync::Arc;

pub use shared::{ControlClient, ControlPool, DynControlPool, RowGet};

pub const API_BASE: &str = "/file_assemble_control";
pub mod routes;

#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
mod security_gate_tests_b77;
#[cfg(test)]
mod security_gate_tests_r6;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

#[cfg(test)]
mod tests_manual;
pub fn file_assemble_control_router(pool: Pool) -> axum::Router {
    routes::router(pool)
}

/// round4-b77：TEXT 列宽容读取。`x_file_assemble_control_config` /
/// `x_file_assemble_control_storage_pool` 的 `enabled` 实为 TEXT 列
/// （migrations/032 DDL 起即全 TEXT 列），`RowGet::get_bool` 在真库上会因类型
/// 不符 panic；统一按字符串解析（"true"/"1"/"TRUE"/"True" 为真），mock 侧相应
/// 返回字符串值。schema 漂移本体记 §五（修 bind 或迁列型后此助手可退场）。
fn text_truthy(row: &dyn crate::RowGet, col: &str) -> bool {
    matches!(row.get_str(col), "true" | "1" | "TRUE" | "True")
}

/// TEXT 列宽容读 i64（parse 失败回落默认值）。
fn text_i64(row: &dyn crate::RowGet, col: &str, default: i64) -> i64 {
    row.get_str(col).parse::<i64>().unwrap_or(default)
}

/// A2-R6：写 handler 补"会话存在档"门禁——无会话（Option=None）→ 401，
/// 门置于首个 DB 访问之前，杜绝匿名写。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn get_control_config(
    pool: Extension<Arc<dyn ControlPool>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = pool.acquire().await?;

    let row = client
        .ctrl_query_one(
            &dialect().format_sql(
                "SELECT enabled, default_storage, max_upload_size FROM x_file_assemble_control_config LIMIT 1",
            ),
            &[],
        )
        .await;

    let data = match row {
        Ok(r) => serde_json::Map::from_iter([
            (
                "enabled".to_string(),
                Value::Bool(text_truthy(&*r, "enabled")),
            ),
            (
                "defaultStorage".to_string(),
                Value::String(r.get_str("default_storage").to_string()),
            ),
            (
                "maxUploadSize".to_string(),
                Value::Number(serde_json::Number::from(text_i64(
                    &*r,
                    "max_upload_size",
                    104857600,
                ))),
            ),
        ]),
        Err(_) => serde_json::Map::from_iter([
            ("enabled".to_string(), Value::Bool(true)),
            (
                "defaultStorage".to_string(),
                Value::String("local".to_string()),
            ),
            (
                "maxUploadSize".to_string(),
                Value::Number(serde_json::Number::from(104857600i64)),
            ),
        ]),
    };

    Ok(Json(ActionResult::success(Value::Object(data))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn list_storage_pools(
    pool: Extension<Arc<dyn ControlPool>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = pool.acquire().await?;

    let rows = client
        .ctrl_query(
            &dialect().format_sql(
                "SELECT id, name, enabled FROM x_file_assemble_control_storage_pool ORDER BY id",
            ),
            &[],
        )
        .await;

    let data: Vec<Value> = match rows {
        Ok(r) => r
            .iter()
            .map(|row| {
                Value::Object(serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get_str("id").to_string()),
                    ),
                    (
                        "name".to_string(),
                        Value::String(row.get_str("name").to_string()),
                    ),
                    (
                        "enabled".to_string(),
                        Value::Bool(text_truthy(&**row, "enabled")),
                    ),
                ]))
            })
            .collect(),
        Err(_) => vec![],
    };

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn update_control_config(
    pool: Extension<Arc<dyn ControlPool>>,
    admin_pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 安全审计 round4-b77：全局文件控制配置写（enabled / default_storage / max_upload_size）
    // 属管理面（与 calendar_assemble_control::update_control_config 同族口径）：
    // 无会话 401、非 admin 403（is_admin 查不到即 fail-closed）。门置于首个 DB
    // 访问（pool.acquire()）之前。
    //
    // 注：本 handler 取 ControlPool 扩展（写通道）；admin 判定复用
    // shared::middleware::is_admin 需裸 deadpool Pool，由并列的 Extension<Pool>
    // 提供（router 原有 layer；round4-b77 一并补齐 ControlPool 扩展接线）。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    if !shared::middleware::is_admin(&admin_pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let client = pool.acquire().await?;

    let enabled = match body.get("enabled") {
        None => true,
        Some(v) => v
            .as_bool()
            .ok_or_else(|| AppError::BadRequest("enabled must be a boolean".to_string()))?,
    };
    let default_storage = body
        .get("defaultStorage")
        .and_then(|v| v.as_str())
        .unwrap_or("local")
        .to_string();
    let max_upload_size: i64 = body
        .get("maxUploadSize")
        .and_then(|v| v.as_i64())
        .unwrap_or(104857600);

    let result = client
        .ctrl_execute(
            &dialect().format_sql(
                "UPDATE x_file_assemble_control_config SET enabled = $1, default_storage = $2, max_upload_size = $3 WHERE id = 'global'",
            ),
            // round4-b77：目标列实为 TEXT（schema 漂移，见 §五）——按字符串绑定。
            // 文本参数对 TEXT 列直写；若将来迁回 BOOLEAN/BIGINT 列，PG 的 assignment
            // cast（text→bool / text→bigint）同样接受，故文本绑定对两种 schema 都成立。
            &[
                &enabled.to_string(),
                &default_storage,
                &max_upload_size.to_string(),
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("updated".to_string(), Value::Bool(result > 0)),
            ("enabled".to_string(), Value::Bool(enabled)),
            ("defaultStorage".to_string(), Value::String(default_storage)),
            (
                "maxUploadSize".to_string(),
                Value::Number(serde_json::Number::from(max_upload_size)),
            ),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn list_control_categories(
    pool: Extension<Arc<dyn ControlPool>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = pool.acquire().await?;

    let rows = client
        .ctrl_query(
            &dialect().format_sql(
                "SELECT id, name, description FROM x_file_assemble_control_category ORDER BY id",
            ),
            &[],
        )
        .await;

    let categories: Vec<Value> = match rows {
        Ok(r) => r
            .iter()
            .map(|row| {
                Value::Object(serde_json::Map::from_iter([
                    (
                        "id".to_string(),
                        Value::String(row.get_str("id").to_string()),
                    ),
                    (
                        "name".to_string(),
                        Value::String(row.get_str("name").to_string()),
                    ),
                    (
                        "description".to_string(),
                        Value::String(row.get_str("description").to_string()),
                    ),
                ]))
            })
            .collect(),
        Err(_) => vec![],
    };

    let count = categories.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(categories),
        count,
        0,
    )))
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::file_assemble_control_router(pool)
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn list_files(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(folder_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    // t116：根目录哨兵归一 —— '0' / '' / 'root' 是同一根目录的三种写法。
    // 上传端恒落字面量 "root"（见 upload_file 的 folder_id 归一），桌面
    // ContentFilesView 用 '0' 作根哨兵、H5 用 ''/root；读端三者必须等价，
    // 否则桌面根目录页永远空列表（真机 GET /file/list/0 → 200 空 data）。
    let root_token = folder_id.trim();
    let is_root = root_token.is_empty() || root_token == "0" || root_token == "root";
    // 读侧归属：本人 OR 管理员；creator 为空的历史行仅管理员可见（fail-closed）。
    let admin = shared::middleware::is_admin(&pool, &sess.person_unique).await;

    let rows = client
        .query(
            "SELECT id, name, path, size, creator, create_time, update_time, folder_id \
              FROM x_file WHERE deleted_at IS NULL \
              AND (($4::bool AND (folder_id = 'root' OR folder_id IS NULL OR TRIM(folder_id) = '')) \
                   OR (NOT $4::bool AND folder_id = $1)) \
              AND ($2::bool OR LOWER(TRIM(creator)) = LOWER(TRIM($3))) ORDER BY create_time::timestamp DESC",
            &[&folder_id, &admin, &sess.person_unique, &is_root],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("path").unwrap_or_default()),
                ),
                (
                    "size".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("size").unwrap_or(0),
                    )),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("update_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "folderId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("folder_id")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn get_file(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, path, size, creator, create_time, folder_id \
              FROM x_file WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let owner: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
            shared::middleware::require_owner(&pool, &sess, &owner).await?;
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "path".to_string(),
                    Value::String(row.get::<_, Option<String>>("path").unwrap_or_default()),
                ),
                (
                    "size".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("size").unwrap_or(0),
                    )),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "folderId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("folder_id")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn upload_file(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    // 真实 multipart 字节：复用同 crate 的取字段/落盘校验链，path 列存 BlobStorage key。
    // t47：folderId 与文件字段的先后顺序不定，必须读完整个 multipart 再落库。
    let (name, _mime, bytes, folder_id) = u2_read_multipart_upload(multipart).await?;
    let size = bytes.len() as i64;
    let creator = sess.person_unique.clone();

    let id = uuid::Uuid::new_v4().to_string();
    let key = u2_blob_key(&id, &name)?;
    let client = shared::db::acquire(&pool).await?;
    // 目标目录：缺省/空/root 落根目录（与前端 loadFiles: folderId || 'root' 口径一致）；
    // 自建目录必须存在且归属本人或 admin（复用 require_owner）。不存在选 404：目录是
    // 被引用的既有实体，与同 crate folder rename/delete 的 folder not found 语义一致；
    // 400 留给 multipart/参数格式错误。
    let folder_id = match folder_id {
        Some(fid) if fid != "root" => {
            let row = client
                .query_opt(
                    "SELECT person FROM FILE_FOLDER WHERE id = $1 AND deleted_at IS NULL",
                    &[&fid],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let Some(row) = row else {
                return Err(AppError::NotFound);
            };
            let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
            shared::middleware::require_owner(&pool, &sess, &owner).await?;
            fid
        }
        _ => "root".to_string(),
    };

    let storage = shared::storage::storage_with_pool(pool.0.clone());
    u2_persist_verified(storage.as_ref(), &key, &bytes).await?;
    let path = key;

    client
        .execute(
            "INSERT INTO x_file (id, name, path, size, creator, create_time, update_time, folder_id) \
              VALUES ($1, $2, $3, $4, $5, NOW(), NOW(), $6)",
            &[&id, &name, &path, &size, &creator, &folder_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("name".to_string(), Value::String(name)),
        ("path".to_string(), Value::String(path.clone())),
        (
            "size".to_string(),
            Value::Number(serde_json::Number::from(size)),
        ),
        ("creator".to_string(), Value::String(creator)),
        ("folderId".to_string(), Value::String(folder_id)),
        ("uploaded".to_string(), Value::Bool(true)),
        ("storageKey".to_string(), Value::String(path)),
    ]));

    Ok(Json(ActionResult::success(result)))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn create_file(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let path = body
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let folder_id = body
        .get("folderId")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let creator = sess.person_unique.clone();

    let id = uuid::Uuid::new_v4().to_string();

    client
        .execute(
            "INSERT INTO x_file (id, name, path, size, creator, create_time, update_time, folder_id) \
              VALUES ($1, $2, $3, $4, $5, NOW(), NOW(), $6)",
            &[&id, &name, &path, &size, &creator, &folder_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("id".to_string(), Value::String(id))]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn delete_file(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十六批：软删文件按 x_file.creator 校归属（无会话 401；行不存在保留 not-found）。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT creator FROM x_file WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("file not found")));
    };
    let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
    shared::middleware::require_owner(&pool, &sess, &creator).await?;

    let result = client
        .execute(
            "UPDATE x_file SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("file not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn create_file_entity(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 批3：新建文件实体要求有效会话，creator 落会话身份（否则删除侧 require_owner 会把本人拒成 403）。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let path = body
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let folder_id = body
        .get("folderId")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);

    let id = uuid::Uuid::new_v4().to_string();

    client
        .execute(
            "INSERT INTO x_file (id, name, path, size, creator, create_time, update_time, folder_id) \
              VALUES ($1, $2, $3, $4, $5, NOW(), NOW(), $6)",
            &[&id, &name, &path, &size, &sess.person_unique, &folder_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("path".to_string(), Value::String(path)),
            ("folderId".to_string(), Value::String(folder_id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn update_file_entity(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT creator FROM x_file WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        return Ok(Json(ActionResult::error("file not found")));
    };

    let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &creator).await?;

    let has_name = body.get("name").is_some();
    let has_path = body.get("path").is_some();
    let has_size = body.get("size").is_some();
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let path = body
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(-1);

    let row = if has_name && has_path && has_size {
        client
            .query_opt(
                "UPDATE x_file SET name = NULLIF($2, ''), path = NULLIF($3, ''), size = NULLIF($4, -1), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL RETURNING id, name, path, size",
                &[&id, &name, &path, &size],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else if has_name && has_path {
        client
            .query_opt(
                "UPDATE x_file SET name = NULLIF($2, ''), path = NULLIF($3, ''), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL RETURNING id, name, path",
                &[&id, &name, &path],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else if has_name && has_size {
        client
            .query_opt(
                "UPDATE x_file SET name = NULLIF($2, ''), size = NULLIF($3, -1), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL RETURNING id, name, path, size",
                &[&id, &name, &size],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else if has_path && has_size {
        client
            .query_opt(
                "UPDATE x_file SET path = NULLIF($2, ''), size = NULLIF($3, -1), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL RETURNING id, name, path, size",
                &[&id, &path, &size],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else if has_name {
        client
            .query_opt(
                "UPDATE x_file SET name = NULLIF($2, ''), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL RETURNING id, name, path",
                &[&id, &name],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else if has_path {
        client
            .query_opt(
                "UPDATE x_file SET path = NULLIF($2, ''), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL RETURNING id, name, path",
                &[&id, &path],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else if has_size {
        client
            .query_opt(
                "UPDATE x_file SET size = NULLIF($2, -1), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL RETURNING id, name, path, size",
                &[&id, &size],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query_opt(
                "UPDATE x_file SET update_time = NOW() WHERE id = $1 AND deleted_at IS NULL RETURNING id, name, path",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };

    match row {
        Some(row) => {
            let result_name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
            let result_path: String = row.get::<_, Option<String>>("path").unwrap_or_default();
            let result_size: Option<i64> = row.get("size");

            let mut map = serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("saved".to_string(), Value::Bool(true)),
                ("name".to_string(), Value::String(result_name)),
                ("path".to_string(), Value::String(result_path)),
            ]);
            if let Some(s) = result_size {
                map.insert(
                    "size".to_string(),
                    Value::Number(serde_json::Number::from(s)),
                );
            }

            Ok(Json(ActionResult::success(Value::Object(map))))
        }
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn delete_file_entity(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT creator FROM x_file WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        return Ok(Json(ActionResult::error(
            "file not found or already deleted",
        )));
    };

    let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &creator).await?;

    let result = client
        .execute("DELETE FROM x_file WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error(
            "file not found or already deleted",
        )));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_file_id_download(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    let client = shared::db::acquire(&pool.0).await?;
    let row = client
        .query_opt(
            "SELECT name, mime_type, content FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let content: Option<String> = row.get("content");
            let mime: String = row
                .get::<_, Option<String>>("mime_type")
                .unwrap_or_default();
            let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
            let bytes = match content {
                Some(c) => base64::engine::general_purpose::STANDARD
                    .decode(c)
                    .unwrap_or_default(),
                None => vec![],
            };
            Ok(axum::response::Response::builder()
                .status(axum::http::StatusCode::OK)
                .header("Content-Type", shared::response::sanitize_mime(&mime))
                .header(
                    "Content-Disposition",
                    shared::response::attachment_disposition(&name),
                )
                .body(axum::body::Body::from(bytes))
                .unwrap())
        }
        None => Err(AppError::NotFound),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_file_id_download_stream(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    anonymous_file_id_download(pool, axum::extract::Path(id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_list_editor_owner(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    // t218：PostgreSQL 对 DESC 默认 NULLS FIRST，早期批次只写元数据的空壳附件（create_time
    // 为 NULL、length 0）会恒占「我的附件」首屏；这里补 NULLS LAST 让真实附件排前。
    // 只改这一处排序，投影键/WHERE/信封不动，也不删、不回填历史行。
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE person = $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC NULLS LAST",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_list_folder_folderId(
    pool: Extension<Pool>,
    axum::extract::Path(folder_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE superior = $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[&folder_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_list_share_owner(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE person = $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_list_top(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE deleted_at IS NULL ORDER BY create_time::timestamp DESC LIMIT 20",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_upload_folder_folderId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(folder_id): axum::extract::Path<String>,
    mut form: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let mut file_data: Option<Vec<u8>> = None;
    let mut mime_type: Option<String> = None;
    let mut filename: Option<String> = None;
    let mut name: Option<String> = None;
    while let Some(field) = form
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("multipart parse failed".to_string()))?
    {
        if let Some(fname) = field.file_name() {
            mime_type = field.content_type().map(|s| s.to_string());
            filename = Some(fname.to_string());
            file_data = Some(
                field
                    .bytes()
                    .await
                    .map_err(|_| AppError::BadRequest("file read failed".to_string()))?
                    .to_vec(),
            );
        } else {
            let fn_ = field.name().unwrap_or("").to_string();
            let value = field
                .text()
                .await
                .map_err(|_| AppError::BadRequest("form read failed".to_string()))?;
            if fn_ == "name" {
                name = Some(value);
            }
        }
    }
    let data = match file_data {
        Some(d) => d,
        None => return Ok(Json(ActionResult::error("no file provided"))),
    };
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let name = name.unwrap_or_else(|| filename.clone().unwrap_or_else(|| format!("file-{}", id)));
    let mime = mime_type.as_deref().unwrap_or("");
    let ext = match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "application/pdf" => "pdf",
        "text/plain" => "txt",
        _ => {
            if let Some(ref fname) = filename {
                fname.split('.').next_back().unwrap_or("bin")
            } else {
                "bin"
            }
        }
    };

    if ext.len() > 50 {
        return Ok(Json(ActionResult::error(
            "extension too long (max 50 chars)",
        )));
    }

    let content_b64 = base64::engine::general_purpose::STANDARD.encode(&data);
    let ref_type = String::from("attachment");
    client.execute(
        "INSERT INTO FILE_FILE (id, name, person, reference_id, reference_type, extension, length, mime_type, content, create_time, update_time) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW(), NOW())",
        &[&id, &name, &sess.person_unique, &folder_id, &ref_type, &ext, &(data.len() as i64), &mime, &content_b64],
    ).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("uploaded".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_upload_folder_folderId_callback_callback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((folder_id, _callback)): axum::extract::Path<(String, String)>,
    form: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 透传臂也收会话门：尺子按本函数体判定，直接调用具名门。
    require_session(session.clone())?;
    attachment_upload_folder_folderId(pool, session, axum::extract::Path(folder_id), form).await
}

/// O6：legacy 路径 `/upload/folder/callback/callback/{folderId}` 只有 1 个路径参数，
/// 双参版 handler（Path<(String, String)>）在该注册下恒定 500（Wrong number of
/// path arguments，arity 探针实测）。薄包装：单参提取后委托同一实现
/// （callback 参数在实现里本就未被使用）。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_upload_folder_callback_callback_legacy(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(folder_id): axum::extract::Path<String>,
    form: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 透传臂也收会话门：与双参版同一判定口径。
    require_session(session.clone())?;
    attachment_upload_folder_folderId(pool, session, axum::extract::Path(folder_id), form).await
}

/// O9/t92：FILE_FILE 读面授权闸——owner、admin 或 FILE_PERMISSION.readers 显式授权，
/// 否则 403。与 file crate 的 `file_read_allowed` 同口径（本 crate 不依赖 file，故等价实现）：
/// permissions 约定 `{ "readers": ["<personUnique>", ...] }`，缺字段/空数组/非数组/非法
/// JSON 一律按无授权处理（fail closed）。目录级授权查 FILE_FILE.superior 指向的 folder。
/// `person` 为空（历史脏数据）时只有 admin 或显式 readers 可读。
async fn require_file_read_owner(
    pool: &Pool,
    session: &shared::session::Session,
    row: &deadpool_postgres::tokio_postgres::Row,
) -> Result<(), AppError> {
    let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        return Ok(());
    }
    if session.person_unique == owner {
        return Ok(());
    }
    let file_id: String = row.get::<_, Option<String>>("id").unwrap_or_default();
    let superior: String = row.get::<_, Option<String>>("superior").unwrap_or_default();
    let superior = superior.trim().to_string();
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(
            "SELECT target_type, target_id, permissions::text FROM FILE_PERMISSION \
             WHERE (target_type = 'file' AND target_id = $1) \
                OR (target_type = 'folder' AND target_id = $2)",
            &[&file_id, &superior],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    for perm in rows {
        let target_type: String = perm
            .get::<_, Option<String>>("target_type")
            .unwrap_or_default();
        let target_id: String = perm
            .get::<_, Option<String>>("target_id")
            .unwrap_or_default();
        let Some(text) = perm.get::<_, Option<String>>("permissions") else {
            continue;
        };
        let parsed: serde_json::Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(target_type = %target_type, target_id = %target_id, error = %e, "FILE_PERMISSION.permissions 解析失败，按无授权处理");
                continue;
            }
        };
        let readers = match parsed.get("readers") {
            Some(serde_json::Value::Array(items)) => items,
            _ => continue,
        };
        if readers
            .iter()
            .any(|v| v.as_str() == Some(session.person_unique.as_str()))
        {
            return Ok(());
        }
    }
    Err(AppError::Forbidden)
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_id(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt("SELECT id, name, person, superior, reference_type, extension, length, mime_type, create_time::text FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL", &[&id])
        .await?;
    match row {
        Some(row) => {
            require_file_read_owner(&pool, &session, &row).await?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(row.get("id"))),
                    (
                        "name".to_string(),
                        Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                    ),
                    (
                        "person".to_string(),
                        Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                    ),
                    (
                        "referenceType".to_string(),
                        Value::String(
                            row.get::<_, Option<String>>("reference_type")
                                .unwrap_or_default(),
                        ),
                    ),
                    (
                        "extension".to_string(),
                        Value::String(
                            row.get::<_, Option<String>>("extension")
                                .unwrap_or_default(),
                        ),
                    ),
                    (
                        "length".to_string(),
                        Value::Number(serde_json::Number::from(
                            row.get::<_, Option<i64>>("length").unwrap_or(0),
                        )),
                    ),
                    (
                        "mimeType".to_string(),
                        Value::String(
                            row.get::<_, Option<String>>("mime_type")
                                .unwrap_or_default(),
                        ),
                    ),
                    (
                        "createTime".to_string(),
                        Value::String(
                            row.get::<_, Option<String>>("create_time")
                                .unwrap_or_default(),
                        ),
                    ),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_id_binary_base64(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, superior, content, person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            require_file_read_owner(&pool, &session, &row).await?;
            let content: Option<String> = row.get("content");
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    (
                        "contentBase64".to_string(),
                        Value::String(content.unwrap_or_default()),
                    ),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_id_download(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, superior, name, mime_type, content, person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            require_file_read_owner(&pool, &session, &row).await?;
            let content: Option<String> = row.get("content");
            let mime: String = row
                .get::<_, Option<String>>("mime_type")
                .unwrap_or_default();
            let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
            let bytes = match content {
                Some(c) => base64::engine::general_purpose::STANDARD
                    .decode(c)
                    .unwrap_or_default(),
                None => vec![],
            };
            Ok(axum::response::Response::builder()
                .status(axum::http::StatusCode::OK)
                .header("Content-Type", shared::response::sanitize_mime(&mime))
                .header(
                    "Content-Disposition",
                    shared::response::attachment_disposition(&name),
                )
                .body(axum::body::Body::from(bytes))
                .unwrap())
        }
        None => Err(AppError::NotFound),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_id_download_stream(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    attachment_id_download(pool, session, axum::extract::Path(id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_id_image_scale_scale_binary_base64(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, _scale)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment_id_binary_base64(pool, session, axum::extract::Path(id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_id_image_width_width_height_height_binary_base64(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, _width, _height)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment_id_binary_base64(pool, session, axum::extract::Path(id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_id_update(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("attachment not found")));
    };
    let creator: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &creator).await?;
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let mime_type = body
        .get("mimeType")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    client.execute(
        "UPDATE FILE_FILE SET name = $1, mime_type = $2, update_time = NOW() WHERE id = $3 AND deleted_at IS NULL",
        &[&name, &mime_type, &id],
    ).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment_id_update_callback_callback(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    // O6：本 handler 只注册在单参路径 /update/callback/callback/{id} 上，
    // 原 Path<(String, String)> 双元组与该模式恒定不匹配（提取器 500，
    // 且因必需会话扩展在前失败而对 arity 探针隐形）。callback 参数从未被
    // 委托实现使用，按注册模式收成单参。
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment_id_update(
        pool,
        Extension(session),
        axum::extract::Path(id),
        axum::extract::Json(body),
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_exist_file_fileMd5(
    pool: Extension<Pool>,
    axum::extract::Path(md5): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM FILE_FILE WHERE md5 = $1 AND deleted_at IS NULL",
            &[&md5],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("count");
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("exists".to_string(), Value::Bool(count > 0)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(count)),
            ),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_list_editor_owner(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE person = $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[&session.person_unique],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_list_filter_name(
    pool: Extension<Pool>,
    axum::extract::Path(name): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE name ILIKE $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[&format!("%{}%", shared::db::escape_like(&name))],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_list_folder_folderId(
    pool: Extension<Pool>,
    axum::extract::Path(folder_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE superior = $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[&folder_id],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_list_share_owner(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE person = $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[&session.person_unique],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_list_top(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE deleted_at IS NULL ORDER BY create_time::timestamp DESC LIMIT 20",
            &[],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// attachment2 列表分页量（纯函数，便于单测）：page/size 为路径字符串。
/// page 为 1 基 → offset=(page-1)*limit；size 必须是 `1..=200` 的数字，越界 400。
/// 修复原 `page*size`（page=1 跳过首页 off-by-one）+ size 无上限（无界 LIMIT）。
fn attachment2_limit_offset(page: &str, size: &str) -> Result<(i64, i64), AppError> {
    let size: i64 = size
        .parse()
        .map_err(|_| AppError::BadRequest(format!("size must be a number, got {size}")))?;
    let page: i64 = page.parse().unwrap_or(1);
    shared::response::page_window(page, size)
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_list_type_page_size_size(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((_type, page, size)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (page_size, offset) = attachment2_limit_offset(&page, &size)?;
    // O9：非 admin 仅列本人附件（原全局遍历可枚举他人附件名，矩阵 canary 实证）
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let sql = format!(
        "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE deleted_at IS NULL{} ORDER BY create_time::timestamp DESC LIMIT $1 OFFSET $2",
        owner_clause(admin, 3)
    );
    let mut params: Vec<&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)> =
        vec![&page_size, &offset];
    if !admin {
        params.push(&session.person_unique);
    }
    let rows = client.query(&sql, &params).await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_upload_folder_folderId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(folder_id): axum::extract::Path<String>,
    mut form: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let mut file_data: Option<Vec<u8>> = None;
    let mut mime_type: Option<String> = None;
    let mut filename: Option<String> = None;
    let mut name: Option<String> = None;
    while let Some(field) = form
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("multipart parse failed".to_string()))?
    {
        if let Some(fname) = field.file_name() {
            mime_type = field.content_type().map(|s| s.to_string());
            filename = Some(fname.to_string());
            file_data = Some(
                field
                    .bytes()
                    .await
                    .map_err(|_| AppError::BadRequest("file read failed".to_string()))?
                    .to_vec(),
            );
        } else {
            let fn_ = field.name().unwrap_or("").to_string();
            let value = field
                .text()
                .await
                .map_err(|_| AppError::BadRequest("form read failed".to_string()))?;
            if fn_ == "name" {
                name = Some(value);
            }
        }
    }
    let data = match file_data {
        Some(d) => d,
        None => return Ok(Json(ActionResult::error("no file provided"))),
    };
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let name = name.unwrap_or_else(|| filename.clone().unwrap_or_else(|| format!("file-{}", id)));
    let mime = mime_type.as_deref().unwrap_or("");
    let ext = match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "application/pdf" => "pdf",
        "text/plain" => "txt",
        _ => {
            if let Some(ref fname) = filename {
                fname.split('.').next_back().unwrap_or("bin")
            } else {
                "bin"
            }
        }
    };
    let content_b64 = base64::engine::general_purpose::STANDARD.encode(&data);
    let ref_type = String::from("attachment");
    client.execute(
        "INSERT INTO FILE_FILE (id, name, person, reference_id, reference_type, extension, length, mime_type, content, create_time, update_time) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW(), NOW())",
        &[&id, &name, &sess.person_unique, &folder_id, &ref_type, &ext, &(data.len() as i64), &mime, &content_b64],
    ).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("uploaded".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_user_capacity(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt("SELECT COALESCE(SUM(length), 0)::bigint AS total FROM FILE_FILE WHERE person = $1 AND deleted_at IS NULL", &[&session.person_unique])
        .await?;
    let total: i64 = row.map(|r| r.get("total")).unwrap_or(0);
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "used".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            (
                "limit".to_string(),
                Value::Number(serde_json::Number::from(1073741824i64)),
            ),
            ("success".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_id(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt("SELECT id, name, person, superior, reference_type, extension, length, mime_type, create_time::text FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL", &[&id])
        .await?;
    match row {
        Some(row) => {
            require_file_read_owner(&pool, &session, &row).await?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(row.get("id"))),
                    (
                        "name".to_string(),
                        Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                    ),
                    (
                        "person".to_string(),
                        Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                    ),
                    (
                        "referenceType".to_string(),
                        Value::String(
                            row.get::<_, Option<String>>("reference_type")
                                .unwrap_or_default(),
                        ),
                    ),
                    (
                        "extension".to_string(),
                        Value::String(
                            row.get::<_, Option<String>>("extension")
                                .unwrap_or_default(),
                        ),
                    ),
                    (
                        "length".to_string(),
                        Value::Number(serde_json::Number::from(
                            row.get::<_, Option<i64>>("length").unwrap_or(0),
                        )),
                    ),
                    (
                        "mimeType".to_string(),
                        Value::String(
                            row.get::<_, Option<String>>("mime_type")
                                .unwrap_or_default(),
                        ),
                    ),
                    (
                        "createTime".to_string(),
                        Value::String(
                            row.get::<_, Option<String>>("create_time")
                                .unwrap_or_default(),
                        ),
                    ),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_id_binary_base64(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, superior, content, person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            require_file_read_owner(&pool, &session, &row).await?;
            let content: Option<String> = row.get("content");
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    (
                        "contentBase64".to_string(),
                        Value::String(content.unwrap_or_default()),
                    ),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_id_download(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, superior, name, mime_type, content, person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            require_file_read_owner(&pool, &session, &row).await?;
            let content: Option<String> = row.get("content");
            let mime: String = row
                .get::<_, Option<String>>("mime_type")
                .unwrap_or_default();
            let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
            let bytes = match content {
                Some(c) => base64::engine::general_purpose::STANDARD
                    .decode(c)
                    .unwrap_or_default(),
                None => vec![],
            };
            Ok(axum::response::Response::builder()
                .status(axum::http::StatusCode::OK)
                .header("Content-Type", shared::response::sanitize_mime(&mime))
                .header(
                    "Content-Disposition",
                    shared::response::attachment_disposition(&name),
                )
                .body(axum::body::Body::from(bytes))
                .unwrap())
        }
        None => Err(AppError::NotFound),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_id_download_image_width_width_height_height(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, _width, _height)): axum::extract::Path<(String, String, String)>,
) -> Result<axum::response::Response, AppError> {
    attachment2_id_download(pool, session, axum::extract::Path(id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_id_download_stream(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    attachment2_id_download(pool, session, axum::extract::Path(id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_id_image_scale_scale_binary_base64(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, _scale)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment2_id_binary_base64(pool, session, axum::extract::Path(id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_id_image_width_width_height_height_binary_base64(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, _width, _height)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment2_id_binary_base64(pool, session, axum::extract::Path(id)).await
}

/// .docx 本质是 ZIP 包：解压 word/document.xml，将 <w:p> 段落中的
/// <w:t> 文本提取为简单 HTML（<p> 标签）。表格/图片等复杂内容由调用方降级。
/// .docx 渲染上限（四轮审计 N1，与 XLSX_MAX_ROWS / PPTX_MAX_SLIDES 惯例对齐）：
/// 解压 XML 最多读取 4 MiB（2 MiB zip 源经 deflate 可放大数百倍，`read_to_string`
/// 无上限时单个上传附件即可让一个 worker 常驻百 MB 级字符串），段落最多输出 200 个。
const DOCX_MAX_XML_BYTES: u64 = 4 * 1024 * 1024;
const DOCX_MAX_PARAGRAPHS: usize = 200;

fn docx_to_html(bytes: &[u8]) -> Option<String> {
    let reader = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader).ok()?;
    let xml = archive
        .by_name("word/document.xml")
        .ok()
        .and_then(|mut f| {
            let mut s = String::new();
            // 完全限定 `Read::take`：`Read` 不在作用域时 `f.take(n)` 会被 std prelude
            // 的 `Iterator::take` 抢走方法解析而编译失败。
            let mut limited = std::io::Read::take(&mut f, DOCX_MAX_XML_BYTES);
            std::io::Read::read_to_string(&mut limited, &mut s).ok()?;
            Some(s)
        })?;

    if xml.contains("<w:tbl") || xml.contains("<w:drawing") {
        return None;
    }

    let mut html = String::new();
    let mut rest = xml.as_str();
    let mut paragraphs = 0usize;
    while let Some(start) = rest.find("<w:p") {
        paragraphs += 1;
        if paragraphs > DOCX_MAX_PARAGRAPHS {
            break;
        }
        let Some(close_rel) = rest[start..].find("</w:p>") else {
            break;
        };
        let para = &rest[start..start + close_rel];
        let text = extract_wt_text(para);
        if !text.is_empty() {
            html.push_str("<p>");
            html.push_str(&html_escape(&text));
            html.push_str("</p>");
        }
        rest = &rest[start + close_rel + 6..];
    }

    if html.is_empty() {
        None
    } else {
        Some(html)
    }
}

fn extract_wt_text(para: &str) -> String {
    let mut out = String::new();
    let mut rest = para;
    while let Some(start) = rest.find("<w:t") {
        let Some(gt_rel) = rest[start..].find('>') else {
            break;
        };
        let content_start = start + gt_rel + 1;
        let Some(end_rel) = rest[content_start..].find("</w:t>") else {
            break;
        };
        out.push_str(&xml_unescape(&rest[content_start..content_start + end_rel]));
        rest = &rest[content_start + end_rel + 6..];
    }
    out
}

fn xml_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// .xlsx 渲染上限：最多输出 200 行，防止超大表格生成巨型 HTML。
const XLSX_MAX_ROWS: usize = 200;

/// .xlsx 本质是 ZIP 包：xl/sharedStrings.xml 存共享字符串，
/// xl/worksheets/sheet1.xml 的 <c t="s"><v>索引</v></c> 引用它；
/// 其余 <v> 为字面值。渲染为简单 HTML 表格。
fn xlsx_to_html(bytes: &[u8]) -> Option<String> {
    let reader = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader).ok()?;

    let shared_xml = read_zip_entry(&mut archive, "xl/sharedStrings.xml")?;
    let shared: Vec<String> = {
        let mut out = Vec::new();
        let mut rest = shared_xml.as_str();
        while let Some(start) = rest.find("<si>") {
            let Some(end_rel) = rest[start..].find("</si>") else {
                break;
            };
            let si = &rest[start + 4..start + end_rel];
            let mut text = String::new();
            let mut cur = si;
            while let Some(t_start) = cur.find("<t") {
                let Some(gt_rel) = cur[t_start..].find('>') else {
                    break;
                };
                let cs = t_start + gt_rel + 1;
                let Some(e_rel) = cur[cs..].find("</t>") else {
                    break;
                };
                text.push_str(&xml_unescape(&cur[cs..cs + e_rel]));
                cur = &cur[cs + e_rel + 4..];
            }
            out.push(text);
            rest = &rest[start + end_rel + 5..];
        }
        out
    };

    let sheet_xml = read_zip_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut html = String::from("<table>");
    let mut row_count = 0usize;
    let mut rest = sheet_xml.as_str();
    while let Some(start) = rest.find("<row") {
        let Some(row_end_rel) = rest[start..].find("</row>") else {
            break;
        };
        let row_inner_end = start + row_end_rel;
        let row = &rest[start..row_inner_end];
        html.push_str("<tr>");
        let mut cur = row;
        while let Some(c_start) = cur.find("<c ") {
            let Some(c_end_rel) = cur[c_start..].find("</c>") else {
                break;
            };
            let cell = &cur[c_start..c_start + c_end_rel];
            let is_shared = cell.contains("t=\"s\"");
            let value = match cell.find("<v>") {
                Some(v_rel) => {
                    let vs = v_rel + 3;
                    let ve = cell[vs..].find("</v>").map(|e| vs + e).unwrap_or(vs);
                    &cell[vs..ve]
                }
                None => "",
            };
            let text = if is_shared {
                value
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| shared.get(i).cloned())
                    .unwrap_or_default()
            } else {
                xml_unescape(value)
            };
            html.push_str("<td>");
            html.push_str(&html_escape(&text));
            html.push_str("</td>");
            cur = &cur[c_start + c_end_rel + 4..];
        }
        html.push_str("</tr>");
        row_count += 1;
        if row_count >= XLSX_MAX_ROWS {
            break;
        }
        rest = &rest[row_inner_end + 6..];
    }
    html.push_str("</table>");

    if row_count == 0 {
        None
    } else {
        Some(html)
    }
}

/// .pptx：按编号顺序读取 ppt/slides/slideN.xml，每张幻灯片的
/// <a:t> 文本首行作标题（h2），其余作段落。最多渲染 50 张。
const PPTX_MAX_SLIDES: usize = 50;

fn pptx_to_html(bytes: &[u8]) -> Option<String> {
    let reader = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader).ok()?;

    let mut slide_names: Vec<(u32, String)> = (0..archive.len())
        .filter_map(|i| {
            let name = archive.by_index(i).ok()?.name().ok()?.to_string();
            let num: u32 = name
                .strip_prefix("ppt/slides/slide")?
                .strip_suffix(".xml")?
                .parse()
                .ok()?;
            Some((num, name))
        })
        .collect();
    if slide_names.is_empty() {
        return None;
    }
    slide_names.sort_by_key(|(n, _)| *n);
    slide_names.truncate(PPTX_MAX_SLIDES);

    let mut html = String::new();
    for (_, sname) in &slide_names {
        let xml = read_zip_entry(&mut archive, sname)?;
        let texts = {
            let mut out: Vec<String> = Vec::new();
            let mut rest = xml.as_str();
            while let Some(start) = rest.find("<a:t>") {
                let cs = start + 5;
                let Some(e_rel) = rest[cs..].find("</a:t>") else {
                    break;
                };
                let t = xml_unescape(&rest[cs..cs + e_rel]);
                if !t.trim().is_empty() {
                    out.push(t);
                }
                rest = &rest[cs + e_rel + 6..];
            }
            out
        };
        if texts.is_empty() {
            continue;
        }
        html.push_str("<h2>");
        html.push_str(&html_escape(&texts[0]));
        html.push_str("</h2>");
        for t in &texts[1..] {
            html.push_str("<p>");
            html.push_str(&html_escape(t));
            html.push_str("</p>");
        }
    }

    if html.is_empty() {
        None
    } else {
        Some(html)
    }
}

/// ZIP 条目解压上限（四轮审计 N4-01，与 `DOCX_MAX_XML_BYTES` 同族同值）：
/// XLSX 的 `xl/sharedStrings.xml` 与 PPTX 的每张 `slideN.xml` 都经本函数读取；
/// `XLSX_MAX_ROWS` / `PPTX_MAX_SLIDES` 只在**解压之后**限制输出行数/页数，
/// 不限制驻留内存，zip 炸弹可让单个附件预览直接把 worker 撑到 OOM。
const ZIP_ENTRY_MAX_BYTES: u64 = 4 * 1024 * 1024;

fn read_zip_entry(
    archive: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>,
    name: &str,
) -> Option<String> {
    let mut f = archive.by_name(name).ok()?;
    let mut s = String::new();
    let mut limited = std::io::Read::take(&mut f, ZIP_ENTRY_MAX_BYTES);
    std::io::Read::read_to_string(&mut limited, &mut s).ok()?;
    Some(s)
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn attachment2_id_office_preview_type_type(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((id, _type)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, person, extension, mime_type, content FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        return Ok(Json(ActionResult::error("attachment not found")));
    };

    shared::middleware::require_owner(&pool, &session, &row.get::<_, String>("person")).await?;

    let content: Option<String> = row.get("content");
    let extension: String = row
        .get::<_, Option<String>>("extension")
        .unwrap_or_default();
    let mime: String = row
        .get::<_, Option<String>>("mime_type")
        .unwrap_or_default();
    let id: String = row.get("id");
    let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();

    let bytes = match content {
        Some(c) => base64::engine::general_purpose::STANDARD
            .decode(c)
            .unwrap_or_default(),
        None => vec![],
    };

    let is_docx = extension.eq_ignore_ascii_case("docx") || mime.contains("wordprocessingml");

    if is_docx {
        if let Some(html) = docx_to_html(&bytes) {
            return Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("name".to_string(), Value::String(name)),
                    ("html".to_string(), Value::String(html)),
                    (
                        "contentType".to_string(),
                        Value::String("text/html".to_string()),
                    ),
                ]),
            ))));
        }
    }

    let is_xlsx = extension.eq_ignore_ascii_case("xlsx") || mime.contains("spreadsheetml");
    if is_xlsx {
        if let Some(html) = xlsx_to_html(&bytes) {
            return Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("name".to_string(), Value::String(name)),
                    ("html".to_string(), Value::String(html)),
                    (
                        "contentType".to_string(),
                        Value::String("text/html".to_string()),
                    ),
                ]),
            ))));
        }
    }

    let is_pptx = extension.eq_ignore_ascii_case("pptx") || mime.contains("presentationml");
    if is_pptx {
        if let Some(html) = pptx_to_html(&bytes) {
            return Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("name".to_string(), Value::String(name)),
                    ("html".to_string(), Value::String(html)),
                    (
                        "contentType".to_string(),
                        Value::String("text/html".to_string()),
                    ),
                ]),
            ))));
        }
    }

    // 降级：非 .docx、解析失败或含复杂内容时返回 base64（不抛错）
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            (
                "content".to_string(),
                Value::String(base64::engine::general_purpose::STANDARD.encode(&bytes)),
            ),
            ("contentType".to_string(), Value::String(mime)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn complex_folder_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt("SELECT id, name, person, superior FROM FILE_FOLDER WHERE id = $1 AND deleted_at IS NULL", &[&id])
        .await?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object({
            let mut map = serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
            ]);
            if let Some(superior) = row_opt_json::<String>(&row, "superior") {
                map.insert("superior".to_string(), superior);
            }
            map
        })))),
        None => Ok(Json(ActionResult::error("folder not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn complex_top(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let folder_rows = client
        .query("SELECT id, name, person, superior FROM FILE_FOLDER WHERE (superior IS NULL OR superior = '') AND deleted_at IS NULL ORDER BY name LIMIT 10", &[])
        .await?;
    let folder_list: Vec<Value> = folder_rows
        .iter()
        .map(|row| {
            Value::Object({
                let mut map = serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(row.get("id"))),
                    (
                        "name".to_string(),
                        Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                    ),
                    (
                        "person".to_string(),
                        Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                    ),
                ]);
                if let Some(superior) = row_opt_json::<String>(row, "superior") {
                    map.insert("superior".to_string(), superior);
                }
                map
            })
        })
        .collect();
    let attachment_rows = client
        .query("SELECT id, name, person, reference_type, extension, length FROM FILE_FILE WHERE deleted_at IS NULL ORDER BY name LIMIT 10", &[])
        .await?;
    let attachment_list: Vec<Value> = attachment_rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
            ]))
        })
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("folderList".to_string(), Value::Array(folder_list)),
            ("attachmentList".to_string(), Value::Array(attachment_list)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn config_is_file_manager(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = pool;
    // W12 收敛：对齐 ActionIsManager 契约——Wo extends WrapBoolean，仅 value 键。
    // 既定语义 controlAble(当前人)：登录人（管理员）为 true，匿名会话为 false，
    // 与"已认证即会话存在"一致。
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "value".to_string(),
            Value::Bool(!session.person_unique.is_empty()),
        )]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn config_system_config(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 系统参数读：x_system_config（094 迁移建表）全量未删行。此前为 fail-loud 501 契约，
    // 桌面 Settings 页与 configApi.systemConfig(/config/system) 均指向本能力，实装为真实读；
    // /config/system/config（旧注册形状）与 /config/system（前端契约形状）双路由同 handler。
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id::text, name, value, category, description, update_time::text FROM x_system_config WHERE deleted_at IS NULL ORDER BY category, name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("update_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn editor_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query("SELECT DISTINCT person FROM FILE_FILE WHERE deleted_at IS NULL AND person != '' ORDER BY person", &[])
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([(
                "person".to_string(),
                Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
            )]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_clean_unused_referencetype_cmsdocument_manage(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 批量清理 FILE_FILE（按 reference_type 全删）属管理维护写面：无会话 401、非 admin 403。
    match session {
        None => return Err(AppError::Unauthorized),
        Some(Extension(s)) if !shared::middleware::is_admin(&pool, &s.person_unique).await => {
            return Err(AppError::Forbidden)
        }
        Some(_) => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "DELETE FROM FILE_FILE WHERE reference_type = $1 AND deleted_at IS NULL",
            &[&String::from("cmsdocument_manage")],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "deleted".to_string(),
                Value::Number(serde_json::Number::from(result)),
            ),
            ("success".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_copy_attachment_attachmentId_referencetype_referenceType_reference_reference_scale_scale(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((attachment_id, reference_type, reference, _scale)): axum::extract::Path<(
        String,
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 复制附件会在 FILE_FILE 新建一行（继承源 person）：无会话 401，仅源附件属主或 admin 可复制。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt("SELECT name, person, extension, length, mime_type, content FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL", &[&attachment_id])
        .await?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("attachment not found")));
    };
    let new_id = uuid::Uuid::new_v4().to_string();
    let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
    let person: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    shared::middleware::require_owner(&pool, &sess, &person).await?;
    let ext: String = row
        .get::<_, Option<String>>("extension")
        .unwrap_or_default();
    let length: i64 = row.get("length");
    let mime: String = row
        .get::<_, Option<String>>("mime_type")
        .unwrap_or_default();
    let content: Option<String> = row.get("content");
    client.execute(
        "INSERT INTO FILE_FILE (id, name, person, reference_id, reference_type, extension, length, mime_type, content, create_time, update_time) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW(), NOW())",
        &[&new_id, &name, &person, &reference, &reference_type, &ext, &length, &mime, &content],
    ).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(new_id)),
            ("copied".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_referencetype(
    pool: Extension<Pool>,
    axum::extract::Path(reference_type): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE reference_type = $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[&reference_type],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// O9：list 读面收窄——非 admin 仅列本人附件（FILE_FILE.person = 会话人）。
/// 此前各 list 端点全局遍历：任何登录用户可枚举他人附件名（IDOR 矩阵 canary
/// 实证，2026-11-03）。引用共享场景（按业务实体列附件）需要实体级权限模型，
/// 当前代码不存在该模型；收窄是 fail-loud 方向（共享方看到空列表而非静默泄露）。
fn owner_clause(admin: bool, next_param_idx: usize) -> String {
    if admin {
        String::new()
    } else {
        format!(" AND person = ${next_param_idx}")
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_referencetype_referenceType_reference_reference(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((reference_type, reference)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let sql = format!(
        "SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text
             FROM FILE_FILE WHERE reference_type = $1 AND reference_id = $2{} AND deleted_at IS NULL ORDER BY create_time::timestamp DESC LIMIT 100",
        owner_clause(admin, 3)
    );
    let mut params: Vec<&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)> =
        vec![&reference_type, &reference];
    if !admin {
        params.push(&session.person_unique);
    }
    let rows = client.query(&sql, &params).await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_unused_referencetype_cmsdocument_manage(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query("SELECT id, name, person, reference_type, extension, length FROM FILE_FILE WHERE reference_type = 'cmsdocument_manage' AND deleted_at IS NULL ORDER BY create_time::timestamp DESC", &[])
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_id_next_count(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let sql = format!(
        "SELECT id, name, person, reference_type, extension, length FROM FILE_FILE WHERE id > $1{} AND deleted_at IS NULL ORDER BY id LIMIT 20",
        owner_clause(admin, 2)
    );
    let mut params: Vec<&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)> = vec![&id];
    if !admin {
        params.push(&session.person_unique);
    }
    let rows = client.query(&sql, &params).await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_id_next_count_all(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    file_list_id_next_count(pool, session, axum::extract::Path((id, count))).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_id_next_count_referencetype_referenceType(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((id, _count, reference_type)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let sql = format!(
        "SELECT id, name, person, reference_type, extension, length FROM FILE_FILE WHERE id > $1 AND reference_type = $2{} AND deleted_at IS NULL ORDER BY id LIMIT 20",
        owner_clause(admin, 3)
    );
    let mut params: Vec<&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)> =
        vec![&id, &reference_type];
    if !admin {
        params.push(&session.person_unique);
    }
    let rows = client.query(&sql, &params).await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_id_prev_count(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let sql = format!(
        "SELECT id, name, person, reference_type, extension, length FROM FILE_FILE WHERE id < $1{} AND deleted_at IS NULL ORDER BY id DESC LIMIT 20",
        owner_clause(admin, 2)
    );
    let mut params: Vec<&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)> = vec![&id];
    if !admin {
        params.push(&session.person_unique);
    }
    let rows = client.query(&sql, &params).await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_id_prev_count_all(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    file_list_id_prev_count(pool, session, axum::extract::Path((id, count))).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_id_prev_count_referencetype_referenceType(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((id, _count, reference_type)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let sql = format!(
        "SELECT id, name, person, reference_type, extension, length FROM FILE_FILE WHERE id < $1 AND reference_type = $2{} AND deleted_at IS NULL ORDER BY id DESC LIMIT 20",
        owner_clause(admin, 3)
    );
    let mut params: Vec<&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)> =
        vec![&id, &reference_type];
    if !admin {
        params.push(&session.person_unique);
    }
    let rows = client.query(&sql, &params).await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_upload_referencetype_referenceType_reference_reference_scale_scale(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((reference_type, reference, _scale)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
    mut form: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let mut file_data: Option<Vec<u8>> = None;
    let mut mime_type: Option<String> = None;
    let mut filename: Option<String> = None;
    let mut name: Option<String> = None;
    while let Some(field) = form
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("multipart parse failed".to_string()))?
    {
        if let Some(fname) = field.file_name() {
            mime_type = field.content_type().map(|s| s.to_string());
            filename = Some(fname.to_string());
            file_data = Some(
                field
                    .bytes()
                    .await
                    .map_err(|_| AppError::BadRequest("file read failed".to_string()))?
                    .to_vec(),
            );
        } else {
            let fn_ = field.name().unwrap_or("").to_string();
            let value = field
                .text()
                .await
                .map_err(|_| AppError::BadRequest("form read failed".to_string()))?;
            if fn_ == "name" {
                name = Some(value);
            }
        }
    }
    let data = match file_data {
        Some(d) => d,
        None => return Ok(Json(ActionResult::error("no file provided"))),
    };
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let name = name.unwrap_or_else(|| filename.clone().unwrap_or_else(|| format!("file-{}", id)));
    let mime = mime_type.as_deref().unwrap_or("");
    let ext = match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "application/pdf" => "pdf",
        "text/plain" => "txt",
        _ => {
            if let Some(ref fname) = filename {
                fname.split('.').next_back().unwrap_or("bin")
            } else {
                "bin"
            }
        }
    };
    let content_b64 = base64::engine::general_purpose::STANDARD.encode(&data);
    client.execute(
        "INSERT INTO FILE_FILE (id, name, person, reference_id, reference_type, extension, length, mime_type, content, create_time, update_time) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW(), NOW())",
        &[&id, &name, &session.person_unique, &reference, &reference_type, &ext, &(data.len() as i64), &mime, &content_b64],
    ).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("uploaded".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_upload_referencetype_referenceType_reference_reference_scale_scale_callback_callback(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((reference_type, reference, _scale, _callback)): axum::extract::Path<(
        String,
        String,
        String,
        String,
    )>,
    form: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    file_upload_referencetype_referenceType_reference_reference_scale_scale(
        pool,
        Extension(session),
        axum::extract::Path((reference_type, reference, _scale)),
        form,
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_upload_with_url(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let url = body
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    if url.is_empty() {
        return Err(AppError::BadRequest("url is required".to_string()));
    }

    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let path = body
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let folder_id = body
        .get("folderId")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let mime_type = body
        .get("mimeType")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    // 真拉取远程内容（SSRF 防护见 shared::netguard）。此前这里把 URL 字符串本身
    // base64 当文件内容入库——假实现且污染数据。
    let fetcher = shared::netguard::fetch_client()
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let (final_url, bytes) = shared::netguard::fetch_limited(&fetcher, &url)
        .await
        .map_err(|e| {
            tracing::warn!(url = %url, error = %e, "remote url fetch rejected or failed");
            AppError::BadRequest(format!("remote fetch failed: {e}"))
        })?;

    let name = if name.is_empty() {
        shared::netguard::filename_from_url(&url, &final_url)
    } else {
        name
    };
    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    let creator = sess.person_unique.clone();
    let content_b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let size = bytes.len() as i64;
    let ext = name
        .rsplit('.')
        .next()
        .filter(|e| !e.is_empty() && *e != name)
        .unwrap_or("bin")
        .to_string();

    client
        .execute(
            "INSERT INTO FILE_FILE (id, name, person, reference_id, reference_type, extension, length, mime_type, content, create_time, update_time) \
              VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW(), NOW())",
            &[&id, &name, &creator, &folder_id, &String::from("file"), &ext, &size, &mime_type, &content_b64],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("path".to_string(), Value::String(path)),
            ("folderId".to_string(), Value::String(folder_id)),
            ("url".to_string(), Value::String(url)),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(size)),
            ),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt("SELECT id, name, person, reference_type, extension, length, mime_type, create_time::text FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL", &[&id])
        .await?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_id_binary_base64(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, superior, content, person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            require_file_read_owner(&pool, &session, &row).await?;
            let content: Option<String> = row.get("content");
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    (
                        "contentBase64".to_string(),
                        Value::String(content.unwrap_or_default()),
                    ),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_id_download(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    // t141：x_file（文件空间域）的字节在 BlobStorage（x_file.path 即 storage key），
    // 先按 x_file 归属读取；未命中再回退 FILE_FILE.content（附件域）分支。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let x_row = client
        .query_opt(
            "SELECT id, name, path, creator FROM x_file WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = x_row {
        let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
        // 与 delete_file 同一归属口径：本人或 admin，否则 403。
        shared::middleware::require_owner(&pool, &sess, &creator).await?;
        let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
        let key: String = row.get::<_, Option<String>>("path").unwrap_or_default();
        let storage = shared::storage::storage_with_pool(pool.0.clone());
        // 元数据在、字节读不到：如实 404，绝不回空 body 200。
        let bytes = u2_read_blob(storage.as_ref(), &key).await?;
        return Ok(axum::response::Response::builder()
            .status(axum::http::StatusCode::OK)
            .header("Content-Type", mime_for_file_name(&name))
            .header(
                "Content-Disposition",
                shared::response::attachment_disposition(&name),
            )
            .body(axum::body::Body::from(bytes))
            .unwrap());
    }
    let row = client
        .query_opt(
            "SELECT id, superior, name, mime_type, content, person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            require_file_read_owner(&pool, &sess, &row).await?;
            let content: Option<String> = row.get("content");
            let mime: String = row
                .get::<_, Option<String>>("mime_type")
                .unwrap_or_default();
            let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
            let bytes = match content {
                Some(c) => base64::engine::general_purpose::STANDARD
                    .decode(c)
                    .unwrap_or_default(),
                None => vec![],
            };
            Ok(axum::response::Response::builder()
                .status(axum::http::StatusCode::OK)
                .header("Content-Type", shared::response::sanitize_mime(&mime))
                .header(
                    "Content-Disposition",
                    shared::response::attachment_disposition(&name),
                )
                .body(axum::body::Body::from(bytes))
                .unwrap())
        }
        None => Err(AppError::NotFound),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_id_download_stream(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    file_id_download(pool, Some(session), axum::extract::Path(id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder_list_top(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t116：目录树是他人资产，无会话先 401（读侧与写侧同档，门在首个 DB 访问之前）。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    // 归属：非 admin 只回自己的目录（person = 会话人），admin 全量。
    let admin = shared::middleware::is_admin(&pool, &sess.person_unique).await;
    let rows = client
        .query(
            "SELECT id, name, person, superior FROM FILE_FOLDER \
              WHERE (superior IS NULL OR superior = '') \
                AND ($1::bool OR LOWER(TRIM(person)) = LOWER(TRIM($2))) ORDER BY name",
            &[&admin, &sess.person_unique],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object({
                let mut map = serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(row.get("id"))),
                    (
                        "name".to_string(),
                        Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                    ),
                    (
                        "person".to_string(),
                        Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                    ),
                ]);
                if let Some(superior) = row_opt_json::<String>(row, "superior") {
                    map.insert("superior".to_string(), superior);
                }
                map
            })
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder_list_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t116：子目录列表同样带会话门 + owner 过滤，非 admin 只见自己的子目录。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &sess.person_unique).await;
    let rows = client
        .query(
            "SELECT id, name, person, superior FROM FILE_FOLDER WHERE superior = $1 \
              AND ($2::bool OR LOWER(TRIM(person)) = LOWER(TRIM($3))) ORDER BY name",
            &[&id, &admin, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object({
                let mut map = serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(row.get("id"))),
                    (
                        "name".to_string(),
                        Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                    ),
                    (
                        "person".to_string(),
                        Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                    ),
                ]);
                if let Some(superior) = row_opt_json::<String>(row, "superior") {
                    map.insert("superior".to_string(), superior);
                }
                map
            })
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt("SELECT id, name, person, superior FROM FILE_FOLDER WHERE id = $1 AND deleted_at IS NULL", &[&id])
        .await?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object({
            let mut map = serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
            ]);
            if let Some(superior) = row_opt_json::<String>(&row, "superior") {
                map.insert("superior".to_string(), superior);
            }
            map
        })))),
        None => Ok(Json(ActionResult::error("folder not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder2_batch_download(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<axum::response::Response, AppError> {
    // 既定语义：批量打包下载 —— 无参 GET 版按当前用户全部未删文件打包。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT name, content FROM FILE_FILE WHERE person = $1 AND deleted_at IS NULL ORDER BY name",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let entries: Vec<(String, Vec<u8>)> = rows
        .iter()
        .map(|row| {
            (
                row.get::<_, Option<String>>("name").unwrap_or_default(),
                decode_file_content(row.get("content")),
            )
        })
        .collect();
    let zip_bytes = build_zip_archive(entries)?;
    zip_download_response(zip_bytes, "batch-download.zip")
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder2_list_top(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t116：folder2 与 folder 同一 FILE_FOLDER 表，门禁口径必须一致。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &sess.person_unique).await;
    let rows = client
        .query(
            "SELECT id, name, person, superior FROM FILE_FOLDER \
              WHERE (superior IS NULL OR superior = '') \
                AND ($1::bool OR LOWER(TRIM(person)) = LOWER(TRIM($2))) ORDER BY name LIMIT 20",
            &[&admin, &sess.person_unique],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object({
                let mut map = serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(row.get("id"))),
                    (
                        "name".to_string(),
                        Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                    ),
                    (
                        "person".to_string(),
                        Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                    ),
                ]);
                if let Some(superior) = row_opt_json::<String>(row, "superior") {
                    map.insert("superior".to_string(), superior);
                }
                map
            })
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder2_list_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    folder_list_id(pool, session, axum::extract::Path(id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder2_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    folder_id(pool, axum::extract::Path(id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder2_id_download(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::response::Response, AppError> {
    // 既定语义：文件夹打包下载 —— 把该文件夹内全部文件打包为 zip。
    let client = shared::db::acquire(&pool).await?;
    let folder = client
        .query_opt(
            "SELECT name FROM FILE_FOLDER WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let folder_name: String = match folder {
        Some(row) => row.get("name"),
        None => return Err(AppError::NotFound),
    };
    let rows = client
        .query(
            "SELECT name, content FROM FILE_FILE WHERE superior = $1 AND deleted_at IS NULL ORDER BY name",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let entries: Vec<(String, Vec<u8>)> = rows
        .iter()
        .map(|row| {
            (
                row.get::<_, Option<String>>("name").unwrap_or_default(),
                decode_file_content(row.get("content")),
            )
        })
        .collect();
    let zip_bytes = build_zip_archive(entries)?;
    zip_download_response(zip_bytes, &format!("{}.zip", folder_name))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn recycle_empty(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    // t51：两域同清——文件域按 person，文档域按 creator（与回收站列表口径一致）。
    let result = client
        .execute(
            "DELETE FROM FILE_FILE WHERE deleted_at IS NOT NULL AND person = $1",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let _ = result;
    let result = client
        .execute(
            "DELETE FROM x_cms_data_document WHERE deleted_at IS NOT NULL AND creator = $1",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let _ = result;
    // t193：文件空间域（x_file）软删行同清，口径按 creator。
    let result = client
        .execute(
            "DELETE FROM x_file WHERE deleted_at IS NOT NULL AND creator = $1",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let _ = result;
    // W12 收敛：对齐 ActionEmpty 契约——Wo extends WrapBoolean，成功路径恒回 value=true
    // （即便回收站为空，也先 setValue(true) 再短路返回）
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("value".to_string(), Value::Bool(true))]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn recycle_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, mime_type, deleted_at::text AS deleted_at \
             FROM FILE_FILE WHERE deleted_at IS NOT NULL AND person = $1 \
             UNION ALL \
             SELECT id, COALESCE(NULLIF(title, ''), id) AS name, creator AS person, 'document' AS reference_type, \
                    '' AS extension, 0::bigint AS length, '' AS mime_type, deleted_at::text AS deleted_at \
             FROM x_cms_data_document WHERE deleted_at IS NOT NULL AND creator = $1 \
             UNION ALL \
             SELECT id, name, creator AS person, 'file' AS reference_type, \
                    COALESCE(substring(name from '\\.([^.]+)$'), '') AS extension, \
                    COALESCE(size, 0)::bigint AS length, '' AS mime_type, deleted_at::text AS deleted_at \
             FROM x_file WHERE deleted_at IS NOT NULL AND creator = $1 \
             ORDER BY deleted_at DESC",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "deletedAt".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("deleted_at")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn recycle_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // W-b8：回收站单条读与 delete/resume 同口径——无会话 401，非属主/admin 403。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    // 文件域优先：既有语义不动；未命中再看文档域（t51，与 delete/resume 同口径）。
    let row = client
        .query_opt("SELECT id, name, person, deleted_at::text AS deleted_at FROM FILE_FILE WHERE id = $1 AND deleted_at IS NOT NULL", &[&id])
        .await?;
    if let Some(row) = row {
        let recycle_owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
        shared::middleware::require_owner(&pool, &sess, &recycle_owner).await?;
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "deletedAt".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("deleted_at")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        ))));
    }
    let row = client
        .query_opt(
            "SELECT id, COALESCE(NULLIF(title, ''), id) AS name, creator AS person, \
             deleted_at::text AS deleted_at FROM x_cms_data_document \
             WHERE id = $1 AND deleted_at IS NOT NULL",
            &[&id],
        )
        .await?;
    if let Some(row) = row {
        let recycle_owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
        shared::middleware::require_owner(&pool, &sess, &recycle_owner).await?;
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String("document".to_string()),
                ),
                (
                    "deletedAt".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("deleted_at")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        ))));
    }
    // t193：文件空间域（x_file）第三支，归属校 creator。
    let row = client
        .query_opt(
            "SELECT id, name, creator AS person, deleted_at::text AS deleted_at \
             FROM x_file WHERE id = $1 AND deleted_at IS NOT NULL",
            &[&id],
        )
        .await?;
    if let Some(row) = row {
        let recycle_owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
        shared::middleware::require_owner(&pool, &sess, &recycle_owner).await?;
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String("file".to_string()),
                ),
                (
                    "deletedAt".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("deleted_at")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        ))));
    }
    Ok(Json(ActionResult::error("file not in recycle bin")))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn recycle_id_delete(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    // 文件域优先：既有语义不动；未命中再看文档域（t51）。
    let row = client
        .query_opt(
            "SELECT person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NOT NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = row {
        let creator: String = row.get::<_, Option<String>>("person").unwrap_or_default();
        shared::middleware::require_owner(&pool, &session, &creator).await?;
        let result = client
            .execute(
                "DELETE FROM FILE_FILE WHERE id = $1 AND deleted_at IS NOT NULL",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if result == 0 {
            return Ok(Json(ActionResult::error("file not in recycle bin")));
        }
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(id)),
                ("deleted".to_string(), Value::Bool(true)),
            ]),
        ))));
    }
    // 文档域：归属校 creator（require_owner 的 admin 放开口径与文件域一致）。
    // 永久删除 = 物理删行（与文件域的 DELETE 语义一致）；不级联：审核等按 document_id 独立留痕。
    let row = client
        .query_opt(
            "SELECT creator FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NOT NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = row {
        let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
        shared::middleware::require_owner(&pool, &session, &creator).await?;
        let result = client
            .execute(
                "DELETE FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NOT NULL",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if result == 0 {
            return Ok(Json(ActionResult::error("file not in recycle bin")));
        }
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(id)),
                ("deleted".to_string(), Value::Bool(true)),
            ]),
        ))));
    }
    // t193：文件空间域（x_file）第三支，归属校 creator，永久删除 = 物理删行。
    let row = client
        .query_opt(
            "SELECT creator FROM x_file WHERE id = $1 AND deleted_at IS NOT NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = row {
        let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
        shared::middleware::require_owner(&pool, &session, &creator).await?;
        let result = client
            .execute(
                "DELETE FROM x_file WHERE id = $1 AND deleted_at IS NOT NULL",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if result == 0 {
            return Ok(Json(ActionResult::error("file not in recycle bin")));
        }
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(id)),
                ("deleted".to_string(), Value::Bool(true)),
            ]),
        ))));
    }
    Ok(Json(ActionResult::error("file not in recycle bin")))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn recycle_id_resume(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    // 文件域优先：既有语义不动；未命中再看文档域（t51）。
    let row = client
        .query_opt(
            "SELECT person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NOT NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = row {
        let creator: String = row.get::<_, Option<String>>("person").unwrap_or_default();
        shared::middleware::require_owner(&pool, &session, &creator).await?;
        client
            .execute(
                "UPDATE FILE_FILE SET deleted_at = NULL, update_time = NOW() WHERE id = $1",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(id)),
                ("resumed".to_string(), Value::Bool(true)),
            ]),
        ))));
    }
    // 文档域：归属校 creator（require_owner 的 admin 放开口径与文件域一致）。
    // 恢复即 deleted_at 归 NULL。
    let row = client
        .query_opt(
            "SELECT creator FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NOT NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = row {
        let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
        shared::middleware::require_owner(&pool, &session, &creator).await?;
        client
            .execute(
                "UPDATE x_cms_data_document SET deleted_at = NULL WHERE id = $1 AND deleted_at IS NOT NULL",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(id)),
                ("resumed".to_string(), Value::Bool(true)),
            ]),
        ))));
    }
    // t193：文件空间域（x_file）第三支，恢复即 deleted_at 归 NULL（update_time 是 text 列，不写）。
    let row = client
        .query_opt(
            "SELECT creator FROM x_file WHERE id = $1 AND deleted_at IS NOT NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = row {
        let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
        shared::middleware::require_owner(&pool, &session, &creator).await?;
        client
            .execute(
                "UPDATE x_file SET deleted_at = NULL WHERE id = $1 AND deleted_at IS NOT NULL",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(id)),
                ("resumed".to_string(), Value::Bool(true)),
            ]),
        ))));
    }
    Ok(Json(ActionResult::error("file not in recycle bin")))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn share_download_share_shareId_file_fileId(
    pool: Extension<Pool>,
    axum::extract::Path((share_id, file_id)): axum::extract::Path<(String, String)>,
) -> Result<axum::response::Response, AppError> {
    let _ = share_id;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT name, mime_type, content FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&file_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let content: Option<String> = row.get("content");
            let mime: String = row
                .get::<_, Option<String>>("mime_type")
                .unwrap_or_default();
            let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
            let bytes = match content {
                Some(c) => base64::engine::general_purpose::STANDARD
                    .decode(c)
                    .unwrap_or_default(),
                None => vec![],
            };
            Ok(axum::response::Response::builder()
                .status(axum::http::StatusCode::OK)
                .header("Content-Type", shared::response::sanitize_mime(&mime))
                .header(
                    "Content-Disposition",
                    shared::response::attachment_disposition(&name),
                )
                .body(axum::body::Body::from(bytes))
                .unwrap())
        }
        None => Err(AppError::NotFound),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn share_list(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, create_time::text
             FROM FILE_FILE WHERE person = $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[&session.person_unique],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn share_list_att_share_shareId_folder_folderId(
    pool: Extension<Pool>,
    axum::extract::Path((share_id, folder_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = share_id;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length FROM FILE_FILE WHERE superior = $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[&folder_id],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn share_list_folder_share_shareId_folder_folderId(
    pool: Extension<Pool>,
    axum::extract::Path((share_id, folder_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    share_list_att_share_shareId_folder_folderId(pool, axum::extract::Path((share_id, folder_id)))
        .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn share_list_my(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length, create_time::text
             FROM FILE_FILE WHERE person = $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[&session.person_unique],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn share_list_my2_shareType_fileType(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((_share_type, file_type)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, person, reference_type, extension, length FROM FILE_FILE WHERE person = $1 AND reference_type = $2 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[&session.person_unique, &file_type],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn share_list_to_me(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = (pool, session);
    Ok(Json(ActionResult::legacy_success(
        Value::Array(vec![]),
        0,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn share_list_to_me2_fileType(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(file_type): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = (pool, session, file_type);
    Ok(Json(ActionResult::legacy_success(
        Value::Array(vec![]),
        0,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn share_share_shareId_file_fileId_folder_folderId(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((share_id, file_id, folder_id)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_share_save_to_folder(
        pool,
        Some(Extension(session)),
        axum::extract::Path((share_id, file_id, folder_id)),
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn share_shield_id(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_share_shield(pool, Extension(session), axum::extract::Path(id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn share_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_share_get(pool, axum::extract::Path(id)).await
}

// share 族 GET /{id}/password/{password}（口令入 URL，泄入访问日志）已按
// 九类安全重设计先例删除，改由 POST /file/share/password/verify 承接。

// ════════════ plan002 U2：file 模块端点全量闭合（契约 105 端点对齐） ════════════
// 语义红线（沿用 processplatform_assemble_surface U2-b 先例，禁止假成功壳）：
//   - 新上传 = BlobStorage put + 回读校验。FS 后端真实落盘；STORAGE_BACKEND=db 时
//     DbBlobStorage.put 为 no-op、get 必然 Err → 显式 501 + warn（不写内容必丢的元数据行）。
//     FS 模式下同时回写 FILE_FILE.content(base64)，保证既有下载/预览路径语义不变。
//   - 元数据管理（改名/删除/分享/保存到文件夹）：真实参数化 SQL + IDOR 门禁
//     （require_owner；manager-only 操作用 is_admin）。
//   - 无引擎能力（zip 打包批量下载、文件夹打包下载、系统级配置写入）：
//     显式 501 NotImplemented + tracing::warn（fail loud）。
//
// 跨 crate 裁决记录：GET /file/{id} 已被 cms_assemble_control 以相同方法注册
// （语义为 CMS 文件，不可复用），本模块该端点由既有模块前缀路由
// /file/assemble/control/file/{id} 闭合，不再裸注册以免引入跨 crate 冲突；
// 其余缺口一律按契约真实路径注册（经归一化查重无跨 crate 占用）。

// ── zip 打包下载（folder2 batch / folder2 {id} download）─────────────────────

/// FILE_FILE.content 是 base64 TEXT；解码失败按空字节处理（与 file_id_download 一致）。
fn decode_file_content(content: Option<String>) -> Vec<u8> {
    content
        .as_deref()
        .and_then(|c| base64::engine::general_purpose::STANDARD.decode(c).ok())
        .unwrap_or_default()
}

/// 把 (文件名, 字节) 序列打包为 zip 内存档；重名文件追加序号避免 entry 冲突。
fn build_zip_archive(entries: Vec<(String, Vec<u8>)>) -> Result<Vec<u8>, AppError> {
    use std::io::{Cursor, Write as _};
    use zip::write::SimpleFileOptions;

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut used_names = std::collections::HashSet::new();
    for (index, (name, bytes)) in entries.into_iter().enumerate() {
        let base = if name.is_empty() {
            format!("file-{}", index + 1)
        } else {
            name
        };
        let mut entry = base.clone();
        let mut seq = 1u32;
        while !used_names.insert(entry.clone()) {
            seq += 1;
            let stem_ext: Option<(String, String)> = base
                .rsplit_once('.')
                .filter(|(_, ext)| !ext.is_empty() && !base.starts_with('.'))
                .map(|(stem, ext)| (stem.to_string(), ext.to_string()));
            entry = match stem_ext {
                Some((stem, ext)) => format!("{}-{}.{}", stem, seq, ext),
                None => format!("{}-{}", base, seq),
            };
        }
        writer
            .start_file(entry.as_str(), SimpleFileOptions::default())
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        writer
            .write_all(&bytes)
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    Ok(writer
        .finish()
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .into_inner())
}

fn zip_download_response(
    bytes: Vec<u8>,
    filename: &str,
) -> Result<axum::response::Response, AppError> {
    Ok(axum::response::Response::builder()
        .status(axum::http::StatusCode::OK)
        .header("Content-Type", "application/zip")
        .header(
            "Content-Disposition",
            shared::response::attachment_disposition(filename),
        )
        .body(axum::body::Body::from(bytes))
        .unwrap())
}

async fn u2_require_admin(pool: &Pool, session: &shared::session::Session) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// 规范化 blob key：`attachment/{id}/{filename}`；剥离路径分隔符与控制字符
/// （FsBlobStorage.resolve 还会拒绝 `..` 组件 —— 双保险）。
fn u2_blob_key(id: &str, filename: &str) -> Result<String, AppError> {
    let cleaned: String = filename
        .replace(['\\', '/'], "_")
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '\0')
        .collect();
    let name = cleaned.trim().trim_start_matches('.');
    if name.is_empty() || name == "." || name == ".." {
        return Err(AppError::BadRequest("invalid file name".to_string()));
    }
    Ok(format!("attachment/{id}/{name}"))
}

fn u2_ext_of(filename: &str) -> String {
    filename.rsplit('.').next().unwrap_or("bin").to_string()
}

/// t141：x_file 只存文件名（无 mime 列），下载时按后缀给 Content-Type。
fn mime_for_file_name(name: &str) -> &'static str {
    match u2_ext_of(name).to_ascii_lowercase().as_str() {
        "txt" | "log" => "text/plain; charset=utf-8",
        "md" => "text/markdown; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        "json" => "application/json",
        "xml" => "application/xml",
        "html" | "htm" => "text/html; charset=utf-8",
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "zip" => "application/zip",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

/// 读取 BlobStorage 字节；读不到如实 404（元数据行存在 ≠ 字节存在）。
async fn u2_read_blob(
    storage: &dyn shared::storage::BlobStorage,
    key: &str,
) -> Result<Vec<u8>, AppError> {
    storage.get(key).await.map_err(|e| {
        tracing::warn!(key, error = %e, "blob read failed");
        AppError::NotFound
    })
}

/// put + 回读校验。DB 占位后端 put 无副作用且 get 必然 Err —— 在此显式失败，
/// 避免产生"上传成功但内容丢失"的假成功响应。
async fn u2_persist_verified(
    storage: &dyn shared::storage::BlobStorage,
    key: &str,
    bytes: &[u8],
) -> Result<(), AppError> {
    storage.put(key, bytes).await.map_err(|e| {
        tracing::warn!(key, error = %e, "blob put failed");
        AppError::Internal
    })?;
    if let Err(e) = storage.get(key).await {
        tracing::warn!(key, error = %e,
            "blob backend did not persist upload (STORAGE_BACKEND=db placeholder); \
             set STORAGE_BACKEND=fs to enable binary uploads");
        return Err(AppError::NotImplemented);
    }
    Ok(())
}

async fn u2_read_multipart_file(
    mut multipart: axum::extract::Multipart,
) -> Result<(String, Option<String>, Vec<u8>), AppError> {
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("malformed multipart body".to_string()))?
    {
        let fname = field
            .file_name()
            .map(str::to_string)
            .filter(|s| !s.is_empty());
        let mime = field.content_type().map(str::to_string);
        let data = field
            .bytes()
            .await
            .map_err(|_| AppError::BadRequest("unreadable upload field".to_string()))?;
        if fname.is_some() || !data.is_empty() {
            return Ok((
                fname.unwrap_or_else(|| "upload.bin".to_string()),
                mime,
                data.to_vec(),
            ));
        }
    }
    Err(AppError::BadRequest("no file provided".to_string()))
}

/// t47：上传专用 multipart 读取。folderId 是普通文本字段，位置可能在文件字段前后，
/// 而 u2_read_multipart_file 遇到第一个非空字段就返回；这里遍历全部字段：文件字段沿用
/// 同一启发式（有 filename 或非空内容，取第一个），folderId 单独收集（空值视为未传）。
async fn u2_read_multipart_upload(
    mut multipart: axum::extract::Multipart,
) -> Result<(String, Option<String>, Vec<u8>, Option<String>), AppError> {
    let mut file: Option<(String, Option<String>, Vec<u8>)> = None;
    let mut folder_id: Option<String> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("malformed multipart body".to_string()))?
    {
        let field_name = field.name().map(str::to_string);
        let fname = field
            .file_name()
            .map(str::to_string)
            .filter(|s| !s.is_empty());
        let mime = field.content_type().map(str::to_string);
        let data = field
            .bytes()
            .await
            .map_err(|_| AppError::BadRequest("unreadable upload field".to_string()))?;
        // t42：前端 FormData 有 folderId / folder_id 两种写法，同义都认。
        if matches!(field_name.as_deref(), Some("folderId") | Some("folder_id")) {
            let value = String::from_utf8_lossy(&data).trim().to_string();
            if !value.is_empty() {
                folder_id = Some(value);
            }
            continue;
        }
        if file.is_none() && (fname.is_some() || !data.is_empty()) {
            file = Some((
                fname.unwrap_or_else(|| "upload.bin".to_string()),
                mime,
                data.to_vec(),
            ));
        }
    }
    match file {
        Some((name, mime, bytes)) => Ok((name, mime, bytes, folder_id)),
        None => Err(AppError::BadRequest("no file provided".to_string())),
    }
}

/// 上传统一入口：persist(带回读校验) + 写 FILE_FILE 元数据行。
/// content 列双写 base64：既有下载/预览 handler 直读该列，保持行为基线不变。
#[allow(clippy::too_many_arguments)]
async fn u2_store_new(
    pool: &Pool,
    person: &str,
    id: &str,
    filename: &str,
    mime: Option<&str>,
    bytes: Vec<u8>,
    reference_type: &str,
    reference: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 尺寸护栏：axum 默认 2MB body 上限兜底，但此公共存储口仍需自查——
    // 与 x_file_assemble_control_config.max_upload_size 配置语义对齐（不读取 DB
    // 是因为该配置无默认行时语义未定，硬护栏防误配置归零放行）。
    const MAX_STORE_BYTES: usize = 2 * 1024 * 1024;
    if bytes.len() > MAX_STORE_BYTES {
        return Err(AppError::BadRequest(format!(
            "upload size {} exceeds limit {MAX_STORE_BYTES}",
            bytes.len()
        )));
    }
    let key = u2_blob_key(id, filename)?;
    let storage = shared::storage::storage_with_pool(pool.clone());
    u2_persist_verified(storage.as_ref(), &key, &bytes).await?;

    let client = shared::db::acquire(pool).await?;
    let ext = u2_ext_of(filename);
    let length = bytes.len() as i64;
    let mime_owned = mime.unwrap_or("").to_string();
    let content_b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    client
        .execute(
            "INSERT INTO FILE_FILE (id, name, person, reference_id, reference_type, extension, length, mime_type, content, storage_key, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW(), NOW())",
            &[&id, &filename, &person, &reference, &reference_type, &ext, &length, &mime_owned, &content_b64, &key],
        )
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, attachment = %id, "attachment metadata insert failed after blob write");
            AppError::Internal
        })?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id.to_string())),
            ("name".to_string(), Value::String(filename.to_string())),
            ("extension".to_string(), Value::String(ext)),
            (
                "length".to_string(),
                Value::Number(serde_json::Number::from(length)),
            ),
            ("storageKey".to_string(), Value::String(key)),
            ("uploaded".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── 上传族（multipart / octet-stream → BlobStorage + 元数据行） ─────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_file_upload_octet_stream(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((reference_type, reference, _scale)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
    query: axum::extract::Query<std::collections::HashMap<String, String>>,
    body: axum::body::Bytes,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    if body.is_empty() {
        return Err(AppError::BadRequest("empty request body".to_string()));
    }
    let filename = query
        .get("fileName")
        .or_else(|| query.get("filename"))
        .cloned()
        .unwrap_or_else(|| "upload.bin".to_string());
    let id = uuid::Uuid::new_v4().to_string();
    u2_store_new(
        &pool,
        &sess.person_unique,
        &id,
        &filename,
        None,
        body.to_vec(),
        &reference_type,
        &reference,
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_file_upload_multipart(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((reference_type, reference, _scale)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let (filename, mime, bytes) = u2_read_multipart_file(multipart).await?;
    let id = uuid::Uuid::new_v4().to_string();
    u2_store_new(
        &pool,
        &sess.person_unique,
        &id,
        &filename,
        mime.as_deref(),
        bytes,
        &reference_type,
        &reference,
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_file_upload_callback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((reference_type, reference, _scale, _callback)): axum::extract::Path<(
        String,
        String,
        String,
        String,
    )>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 透传臂也收会话门：尺子按本函数体判定，直接调用具名门。
    require_session(session.clone())?;
    u2_file_upload_multipart(
        pool,
        session,
        axum::extract::Path((reference_type, reference, _scale)),
        multipart,
    )
    .await
}

// ── 内容替换族（PUT /attachment/{id}/update：multipart → BlobStorage 回填） ──

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_attachment_update_content(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("attachment not found")));
    };
    let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;

    let (filename, _mime, bytes) = u2_read_multipart_file(multipart).await?;
    let key = u2_blob_key(&id, &filename)?;
    let storage = shared::storage::storage_with_pool((*pool).clone());
    u2_persist_verified(storage.as_ref(), &key, &bytes).await?;

    let ext = u2_ext_of(&filename);
    let length = bytes.len() as i64;
    let content_b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    client
        .execute(
            "UPDATE FILE_FILE SET storage_key = $1, length = $2, extension = $3, content = $4, update_time = NOW() WHERE id = $5",
            &[&key, &length, &ext, &content_b64, &id],
        )
        .await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(filename)),
            (
                "length".to_string(),
                Value::Number(serde_json::Number::from(length)),
            ),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_attachment_update_content_callback(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((id, _callback)): axum::extract::Path<(String, String)>,
    multipart: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_attachment_update_content(pool, Extension(session), axum::extract::Path(id), multipart).await
}

// ── 元数据管理族（真实 SQL + IDOR 门禁） ────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_attachment_delete(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("attachment not found")));
    };
    let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;
    client
        .execute("UPDATE FILE_FILE SET deleted_at = NOW(), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL", &[&id])
        .await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_attachment2_update(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("attachment not found")));
    };
    let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;

    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let mime_type = body
        .get("mimeType")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    client
        .execute(
            "UPDATE FILE_FILE SET name = $1, mime_type = $2, update_time = NOW() WHERE id = $3 AND deleted_at IS NULL",
            &[&name, &mime_type, &id],
        )
        .await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_attachment2_delete(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("attachment not found")));
    };
    let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;
    client
        .execute("UPDATE FILE_FILE SET deleted_at = NOW(), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL", &[&id])
        .await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_file_delete_by_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t141：先按 x_file（文件空间域）归属软删；未命中再回退 FILE_FILE（附件域）。
    // 两个域各自可删，删 x_file 时绝不触碰 FILE_FILE 的同名 id 行。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let x_row = client
        .query_opt(
            "SELECT creator FROM x_file WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = x_row {
        let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
        shared::middleware::require_owner(&pool, &sess, &creator).await?;
        let deleted = client
            .execute(
                "UPDATE x_file SET deleted_at = NOW(), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL",
                &[&id],
            )
            .await?;
        if deleted == 0 {
            return Ok(Json(ActionResult::error("file not found")));
        }
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(id)),
                ("deleted".to_string(), Value::Bool(true)),
            ]),
        ))));
    }
    let row = client
        .query_opt(
            "SELECT person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("file not found")));
    };
    let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    shared::middleware::require_owner(&pool, &sess, &owner).await?;
    client
        .execute("UPDATE FILE_FILE SET deleted_at = NOW(), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL", &[&id])
        .await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// FileAction.delete(referenceType, reference)：manager-only，按引用批量清除。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_file_delete_by_reference(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((reference_type, reference)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "DELETE FROM FILE_FILE WHERE reference_id = $1 AND reference_type = $2",
            &[&reference, &reference_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("value".to_string(), Value::Bool(true)),
            (
                "deleted".to_string(),
                Value::Number(serde_json::Number::from(result)),
            ),
        ]),
    ))))
}

/// ActionListReferenceType：当前用户各 referenceType 的文件计数。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_file_list_reference_types(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT reference_type AS rtype, COUNT(*) AS cnt FROM FILE_FILE \
             WHERE person = $1 AND deleted_at IS NULL GROUP BY reference_type ORDER BY reference_type",
            &[&session.person_unique],
        )
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "name".to_string(),
                    Value::String(row.get::<_, String>("rtype")),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, String>("rtype")),
                ),
                (
                    "count".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i64>("cnt"))),
                ),
            ]))
        })
        .collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

// ── 文件夹族（FILE_FOLDER 真实 CRUD + IDOR 门禁；folder2 复用同一实现） ─────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_folder_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    if name.is_empty() {
        return Err(AppError::BadRequest("folder name is empty".to_string()));
    }
    let superior = body
        .get("superior")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let id = uuid::Uuid::new_v4().to_string();
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO FILE_FOLDER (id, name, person, superior) VALUES ($1, $2, $3, $4)",
            &[&id, &name, &sess.person_unique, &superior],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut map = serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id.clone())),
        ("name".to_string(), Value::String(name)),
        (
            "person".to_string(),
            Value::String(sess.person_unique.clone()),
        ),
    ]);
    if let Some(sup) = superior {
        map.insert("superior".to_string(), Value::String(sup));
    }
    Ok(Json(ActionResult::success(Value::Object(map))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_folder_rename(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    if name.is_empty() {
        return Err(AppError::BadRequest("folder name is empty".to_string()));
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT person FROM FILE_FOLDER WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("folder not found")));
    };
    let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;
    client
        .execute(
            "UPDATE FILE_FOLDER SET name = $1, update_time = NOW() WHERE id = $2 AND deleted_at IS NULL",
            &[&name, &id],
        )
        .await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_folder_delete(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT person FROM FILE_FOLDER WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("folder not found")));
    };
    let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;
    client
        .execute(
            "UPDATE FILE_FOLDER SET deleted_at = NOW(), update_time = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── 分享族（FILE_SHARE 真实 CRUD；字段对齐 personal.Share 契约） ────────────

fn u2_share_row_to_json(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    let mut map = serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        (
            "person".to_string(),
            Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
        ),
        (
            "name".to_string(),
            Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
        ),
        ("fileId".to_string(), Value::String(row.get("file_id"))),
        (
            "fileType".to_string(),
            Value::String(
                row.get::<_, Option<String>>("file_type")
                    .unwrap_or_default(),
            ),
        ),
        (
            "extension".to_string(),
            Value::String(
                row.get::<_, Option<String>>("extension")
                    .unwrap_or_default(),
            ),
        ),
        (
            "shareType".to_string(),
            Value::String(
                row.get::<_, Option<String>>("share_type")
                    .unwrap_or_default(),
            ),
        ),
    ]);
    if let Some(len) = row.try_get::<_, Option<i64>>("length").ok().flatten() {
        map.insert(
            "length".to_string(),
            Value::Number(serde_json::Number::from(len)),
        );
    }
    Value::Object(map)
}

const U2_SHARE_SELECT: &str =
    "SELECT id, person, name, file_id, file_type, extension, length, share_type FROM FILE_SHARE";

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_share_create(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 输入校验先于任何 DB 访问（与 ActionCreate 契约一致：fileId/shareType 必填，
    // password 型分享必须带密码）。
    let file_id = body
        .get("fileId")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    let share_type = body
        .get("shareType")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    let password = body
        .get("password")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    if file_id.is_empty() {
        return Err(AppError::BadRequest("fileId is empty".to_string()));
    }
    if share_type.is_empty() {
        return Err(AppError::BadRequest("shareType is empty".to_string()));
    }
    if share_type == "password" && password.trim().is_empty() {
        return Err(AppError::BadRequest(
            "password is required for password share".to_string(),
        ));
    }

    let client = shared::db::acquire(&pool).await?;
    // 既定 upsert 语义：同人同文件已有分享则更新，否则新建。
    let existing = client
        .query_opt(
            "SELECT id FROM FILE_SHARE WHERE person = $1 AND file_id = $2",
            &[&session.person_unique, &file_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let meta = client
        .query_opt(
            "SELECT extension, length FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&file_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let (extension, length): (Option<String>, i64) = match &meta {
        Some(m) => (
            m.get("extension"),
            m.get::<_, Option<i64>>("length").unwrap_or(0),
        ),
        None => (None, 0),
    };

    let id = match existing {
        Some(row) => {
            let id: String = row.get("id");
            client
                .execute(
                    "UPDATE FILE_SHARE SET share_type = $1, password = $2, name = $3, extension = $4, length = $5, update_time = NOW() WHERE id = $6",
                    &[&share_type, &password, &name, &extension, &length, &id],
                )
                .await?;
            id
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            client
                .execute(
                    "INSERT INTO FILE_SHARE (id, person, name, file_id, file_type, extension, length, share_type, password) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
                    &[&id, &session.person_unique, &name, &file_id, &share_type, &extension, &length, &share_type, &password],
                )
                .await?;
            id
        }
    };

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("fileId".to_string(), Value::String(file_id)),
            ("shareType".to_string(), Value::String(share_type)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_share_get(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(&format!("{U2_SHARE_SELECT} WHERE id = $1"), &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(u2_share_row_to_json(&row)))),
        None => Ok(Json(ActionResult::error("share not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_share_delete(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt("SELECT person FROM FILE_SHARE WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("share not found")));
    };
    let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;
    client
        .execute("DELETE FROM FILE_SHARE WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// 屏蔽分享：将 validTime 置为过去时刻（shield 语义 = 使分享失效）。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_share_shield(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt("SELECT person FROM FILE_SHARE WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("share not found")));
    };
    let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;
    client
        .execute(
            "UPDATE FILE_SHARE SET valid_time = '1970-01-01 00:00:00'::TIMESTAMP, update_time = NOW() WHERE id = $1",
            &[&id],
        )
        .await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("shielded".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// 密码访问（POST 版）：body {id, password}，校验密码与有效期后返回分享信息（不含密码本身）。
/// 安全重设计：旧 GET /{id}/password/{password} 会把口令泄入访问日志/URL，改为 POST body。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_share_password_verify(
    pool: Extension<Pool>,
    axum::Json(body): axum::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let id = body
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let password = body
        .get("password")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    if id.is_empty() {
        return Ok(Json(ActionResult::error("id is required")));
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "{U2_SHARE_SELECT} WHERE id = $1 AND password = $2 \
                 AND (valid_time IS NULL OR valid_time >= NOW())"
            ),
            &[&id, &password],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(u2_share_row_to_json(&row)))),
        None => Ok(Json(ActionResult::error(
            "share not found or password mismatch",
        ))),
    }
}

/// 保存分享到我的文件夹：复制 FILE_FILE 行归属当前用户（需提供有效 shareId+fileId 对）。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_share_save_to_folder(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((share_id, file_id, folder_id)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let share_valid = client
        .query_opt(
            "SELECT id FROM FILE_SHARE WHERE id = $1 AND file_id = $2 \
             AND (valid_time IS NULL OR valid_time >= NOW())",
            &[&share_id, &file_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if share_valid.is_none() {
        return Ok(Json(ActionResult::error("share not found or expired")));
    }
    let new_id = uuid::Uuid::new_v4().to_string();
    let result = client
        .execute(
            "INSERT INTO FILE_FILE (id, name, person, reference_id, reference_type, extension, length, mime_type, content, storage_key, create_time, update_time) \
             SELECT $1, name, $2, $3, reference_type, extension, length, mime_type, content, storage_key, NOW(), NOW() \
             FROM FILE_FILE WHERE id = $4 AND deleted_at IS NULL",
            &[&new_id, &sess.person_unique, &folder_id, &file_id],
        )
        .await?;
    if result == 0 {
        return Ok(Json(ActionResult::error("file not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(new_id)),
            ("fileId".to_string(), Value::String(file_id)),
            ("folderId".to_string(), Value::String(folder_id)),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── 配置族（无配置存储引擎 → 显式 501 + warn） ─────────────────────────────

/// 契约真实路径为 /list/type/{page}/size/{size}（2 段参数）；既有 handler 为历史
/// 字面路由设计的 3 元组 —— 以适配器复用其查询逻辑，不改动原函数。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_attachment2_list_type_page_size_size(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((page, size)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    attachment2_list_type_page_size_size(
        pool,
        session,
        axum::extract::Path((String::from("all"), page, size)),
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn u2_config_save_system_config(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十六批：系统参数写收 admin 档（无会话 401 / 非 admin 403）。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &sess).await?;
    // 系统参数写：body {"configs":[{name,value,category?}]}，按 name UPSERT（未删行内更新，
    // 否则新插入）；value 接受字符串/数字/布尔，统一落 TEXT。行间独立提交，配置行无事务耦合。
    let client = shared::db::acquire(&pool).await?;
    let items = body
        .get("configs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if items.is_empty() {
        return Ok(Json(ActionResult::error("no configs to save")));
    }
    let mut saved = 0i64;
    for item in &items {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if name.is_empty() {
            continue;
        }
        let value = match item.get("value") {
            Some(Value::String(v)) => v.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        };
        let category = item
            .get("category")
            .and_then(Value::as_str)
            .unwrap_or("system")
            .to_string();
        let updated = client
            .execute(
                "UPDATE x_system_config SET value = $1, category = $2, update_time = NOW() WHERE name = $3 AND deleted_at IS NULL",
                &[&value, &category, &name],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if updated == 0 {
            let id = uuid::Uuid::new_v4().to_string();
            client
                .execute(
                    "INSERT INTO x_system_config (id, name, value, category, create_time, update_time) VALUES ($1, $2, $3, $4, NOW(), NOW())",
                    &[&id, &name, &value, &category],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        }
        saved += 1;
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "saved".to_string(),
            Value::Number(serde_json::Number::from(saved)),
        )]),
    ))))
}

#[cfg(test)]
mod tests_u2;
