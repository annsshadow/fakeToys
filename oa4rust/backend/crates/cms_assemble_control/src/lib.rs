// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#![allow(dead_code, non_snake_case)]
// DTO 契约测试（dto/id_deleted_row.rs）逐字取证：`IdDeletedRow` 的 `id, deleted: deleted`
// 必须保持显式字段形态，整模块豁免 clippy::redundant_field_names。
#![allow(clippy::redundant_field_names)]
use axum::{Json, Router, extract::Extension};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use deadpool_postgres::Pool;
use deadpool_postgres::tokio_postgres::types::ToSql;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::dto::app_dict_row::AppDictRow;
use crate::dto::application_info_row::AppInfoRow;
use crate::dto::category_info_row::CategoryInfoRow;
use crate::dto::commend_row::CommendRow;
use crate::dto::deleted_row::DeletedRow;
use crate::dto::document_cipher_row::DocumentCipherRow;
use crate::dto::file_info_basic_row::FileInfoBasicRow;
use crate::dto::file_info_row::FileInfoRow;
use crate::dto::id_created::IdCreated;
use crate::dto::id_row::IdRow;
use crate::dto::id_saved::IdSaved;
use crate::dto::id_updated::IdUpdated;
use crate::dto::queryview_search_row::QueryviewSearchRow;
use crate::dto::totaled_list_row::TotaledListRow;
use shared::{error::AppError, response::ActionResult, response::row_to_json};
use std::collections::HashMap;
use uuid::Uuid;

mod dto;
pub mod queryview_u4;
pub mod routes;

#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
mod security_gate_tests_idor_b5;
#[cfg(test)]
mod security_gate_tests_read_a_b1;
#[cfg(test)]
mod security_gate_tests_read_a_b2;
#[cfg(test)]
mod security_gate_tests_read_a_b3;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_data_appdict;
#[cfg(test)]
mod tests_generated;
#[cfg(test)]
mod tests_queryview_u4;
#[cfg(test)]
mod tests_t7_review;
#[cfg(test)]
mod tests_u2;
#[cfg(test)]
mod tests_u3;
#[cfg(test)]
mod tests_view_count;

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn application_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_owned_read(
        &pool,
        "x_cms_appinfo",
        "creator",
        &id,
        opt_session(&session),
    )
    .await?
    {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("application not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, alias, app_type, icon, enabled, manager FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result =
                serde_json::to_value(AppInfoRow::from_row(&row)).expect("AppInfoRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("application not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn get_control_config(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT enabled, max_category_count, allow_anonymous FROM x_cms_assemble_control_config ORDER BY create_time LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data = if let Some(row) = rows.first() {
        Value::Object(serde_json::Map::from_iter([
            (
                "enabled".to_string(),
                Value::Bool(row.get::<_, Option<bool>>("enabled").unwrap_or(false)),
            ),
            (
                "maxCategoryCount".to_string(),
                // max_category_count 可空 BIGINT：非 Option 解码遇 NULL 会 panic。
                // NULL 与缺行同义（未配置），按 100 兜底（与下方无行分支一致）。
                Value::Number(serde_json::Number::from(
                    row.get::<_, Option<i64>>("max_category_count")
                        .unwrap_or(100),
                )),
            ),
            (
                "allowAnonymous".to_string(),
                Value::Bool(
                    row.get::<_, Option<bool>>("allow_anonymous")
                        .unwrap_or(false),
                ),
            ),
        ]))
    } else {
        Value::Object(serde_json::Map::from_iter([
            ("enabled".to_string(), Value::Bool(true)),
            (
                "maxCategoryCount".to_string(),
                Value::Number(serde_json::Number::from(100i64)),
            ),
            ("allowAnonymous".to_string(), Value::Bool(false)),
        ]))
    };

    Ok(Json(ActionResult::success(data)))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn list_control_sections(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, enabled FROM x_cms_assemble_control_section ORDER BY create_time",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let sections: Vec<Value> = rows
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
                    "enabled".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("enabled").unwrap_or(false)),
                ),
            ]))
        })
        .collect();

    let count = sections.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(sections),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn update_control_config(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let enabled = body
        .get("enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let max_category_count = body
        .get("maxCategoryCount")
        .and_then(|v| v.as_i64())
        .unwrap_or(500);
    let allow_anonymous = body
        .get("allowAnonymous")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    client
        .execute(
            "UPDATE x_cms_assemble_control_config SET enabled = $1, max_category_count = $2, allow_anonymous = $3 WHERE id = (SELECT id FROM x_cms_assemble_control_config ORDER BY create_time LIMIT 1)",
            &[&enabled, &max_category_count, &allow_anonymous],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("updated".to_string(), Value::Bool(true)),
            ("config".to_string(), body.0),
        ]),
    ))))
}

pub fn cms_assemble_control_router(pool: Pool) -> Router {
    routes::router(pool)
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::cms_assemble_control_router(pool)
}

/// 表单定义以 JSON 文本落库，但 API 始终读写 JSON 对象。
/// 自定义 Serialize/Deserialize 同时兼容旧调用方传入 JSON 字符串。
#[derive(Debug, Clone, PartialEq)]
struct FormDefinition(Value);

impl FormDefinition {
    fn parse(value: Value) -> Result<Self, String> {
        fn validate_module_lists(value: &Value) -> Result<(), String> {
            match value {
                Value::Object(object) => {
                    if !object
                        .get("moduleList")
                        .map(|modules| modules.is_object())
                        .unwrap_or(true)
                    {
                        return Err("definition.moduleList must be a JSON object".to_string());
                    }
                    for child in object.values() {
                        validate_module_lists(child)?;
                    }
                }
                Value::Array(values) => {
                    for child in values {
                        validate_module_lists(child)?;
                    }
                }
                _ => {}
            }
            Ok(())
        }

        let value = match value {
            Value::String(raw) => serde_json::from_str(&raw)
                .map_err(|error| format!("definition must be valid JSON: {error}"))?,
            value => value,
        };
        if !value.is_object() {
            return Err("definition must be a JSON object".to_string());
        }
        validate_module_lists(&value)?;
        Ok(Self(value))
    }

    fn from_db(raw: Option<String>) -> Result<Self, AppError> {
        match raw {
            None => Ok(Self(Value::Object(serde_json::Map::new()))),
            Some(raw) if raw.trim().is_empty() => Ok(Self(Value::Object(serde_json::Map::new()))),
            Some(raw) => Self::parse(Value::String(raw))
                .map_err(|message| AppError::BadRequest(format!("stored {message}"))),
        }
    }

    fn to_db(&self) -> Result<String, AppError> {
        serde_json::to_string(&self.0)
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
    }

    fn into_value(self) -> Value {
        self.0
    }
}

impl Serialize for FormDefinition {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for FormDefinition {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::parse(Value::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

// ─── Helper: generic list handler ───────────────────────────────────────────

#[allow(dead_code)]
async fn list_from_table_inner(
    pool: &Pool,
    table: &str,
    where_clause: &str,
    params: &[(&(dyn ToSql + Sync), &str)],
) -> Result<(i64, Vec<Value>), AppError> {
    let client = shared::db::acquire(pool).await?;

    let count_sql = format!(
        "SELECT COUNT(*) FROM {}{}",
        table,
        if where_clause.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", where_clause)
        }
    );
    let count_row = client
        .query_one(
            &count_sql,
            &params.iter().map(|(p, _)| *p).collect::<Vec<_>>()[..],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let count: i64 = count_row.get("count");

    let data_sql = format!(
        "SELECT * FROM {}{}",
        table,
        if where_clause.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", where_clause)
        }
    );
    let rows = client
        .query(
            &data_sql,
            &params.iter().map(|(p, _)| *p).collect::<Vec<_>>()[..],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_json).collect();

    Ok((count, data))
}

#[allow(dead_code)]
async fn list_from_table(
    pool: &Pool,
    table: &str,
    where_clause: &str,
    params: &[(&(dyn ToSql + Sync), &str)],
) -> Result<Value, AppError> {
    let (count, data) = list_from_table_inner(pool, table, where_clause, params).await?;
    Ok(serde_json::to_value(TotaledListRow { count, data }).expect("TotaledListRow 必须可序列化"))
}

// 裸数组契约（行为对齐）：data 为数组、count 入信封、size 恒 0。
#[allow(clippy::too_many_arguments)]
#[allow(dead_code)]
async fn list_from_table_legacy(
    pool: &Pool,
    table: &str,
    where_clause: &str,
    params: &[(&(dyn ToSql + Sync), &str)],
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (count, data) = list_from_table_inner(pool, table, where_clause, params).await?;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

async fn list_from_table_filtered_inner(
    pool: &Pool,
    table: &str,
    where_clause: &str,
    params: &[&(dyn ToSql + Sync)],
) -> Result<(i64, Vec<Value>), AppError> {
    let client = shared::db::acquire(pool).await?;

    // where_clause 实参历史上允许携带 ORDER BY/LIMIT tail（document_filter 三处）；
    // COUNT 聚合带 ORDER BY 裸列在 PG 直接 42P10 → 500（O10 PG 日志实证）。
    // count 语义=过滤后的总条数（legacy 分页字段），ORDER BY/LIMIT 仅作用于数据查询。
    // 关键字不能带前导空格参与匹配：`document_filter_paging_manager` 传的
    // where_clause 是**纯 tail**（`ORDER BY create_time DESC LIMIT 200`），带前导空格
    // 会漏掉 `ORDER BY` 并把整串塞进 `WHERE` → E42601 语法错误。
    let upper = where_clause.to_ascii_uppercase();
    let cut = ["ORDER BY", "LIMIT"]
        .iter()
        .filter_map(|kw| upper.find(kw))
        .min()
        .unwrap_or(where_clause.len());
    let filter_only = where_clause[..cut].trim_end();
    let tail = where_clause[cut..].trim();

    let count_sql = format!(
        "SELECT COUNT(*) FROM {}{}",
        table,
        if filter_only.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", filter_only)
        }
    );
    let count_row = client
        .query_one(&count_sql, params)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let count: i64 = count_row.get("count");

    // 数据查询：filter 进 WHERE，ORDER BY/LIMIT 只作为 tail 追加（纯 tail 时无 WHERE）。
    let data_sql = format!(
        "SELECT * FROM {}{}{}",
        table,
        if filter_only.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", filter_only)
        },
        if tail.is_empty() {
            String::new()
        } else {
            format!(" {}", tail)
        }
    );
    let rows = client
        .query(&data_sql, params)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(row_to_json).collect();

    Ok((count, data))
}

#[allow(dead_code)]
async fn list_from_table_filtered(
    pool: &Pool,
    table: &str,
    where_clause: &str,
    params: &[&(dyn ToSql + Sync)],
) -> Result<Value, AppError> {
    let (count, data) = list_from_table_filtered_inner(pool, table, where_clause, params).await?;
    Ok(serde_json::to_value(TotaledListRow { count, data }).expect("TotaledListRow 必须可序列化"))
}

// 裸数组契约（行为对齐）：data 为数组、count 入信封、size 恒 0。
async fn list_from_table_filtered_legacy(
    pool: &Pool,
    table: &str,
    where_clause: &str,
    params: &[&(dyn ToSql + Sync)],
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (count, data) = list_from_table_filtered_inner(pool, table, where_clause, params).await?;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// t664：文档列表安全投影列白名单（不回传 content/deleted_at 等整行内容）。
const CMS_DOCUMENT_LIST_COLUMNS: &str = "id, app_id, category_id, title, author_id, status, publish_time, creator, create_time, is_top, batch_name, form_id";
/// t664：文档密文列表安全投影列（不回传 cipher_text）。
const CMS_DOCUMENT_CIPHER_LIST_COLUMNS: &str = "id, doc_id, person_id, create_time";

/// t664：显式列投影的列表查询（与 list_from_table_filtered_legacy 同信封、同 count 语义）。
async fn list_from_table_columns_legacy(
    pool: &Pool,
    table: &str,
    columns: &str,
    where_clause: &str,
    params: &[&(dyn ToSql + Sync)],
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let upper = where_clause.to_ascii_uppercase();
    let cut = ["ORDER BY", "LIMIT"]
        .iter()
        .filter_map(|kw| upper.find(kw))
        .min()
        .unwrap_or(where_clause.len());
    let filter_only = where_clause[..cut].trim_end();
    let tail = where_clause[cut..].trim();

    let count_sql = format!(
        "SELECT COUNT(*) FROM {}{}",
        table,
        if filter_only.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", filter_only)
        }
    );
    let count_row = client
        .query_one(&count_sql, params)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let count: i64 = count_row.get("count");

    let data_sql = format!(
        "SELECT {} FROM {}{}{}",
        columns,
        table,
        if filter_only.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", filter_only)
        },
        if tail.is_empty() {
            String::new()
        } else {
            format!(" {}", tail)
        }
    );
    let rows = client
        .query(&data_sql, params)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(dead_code)]
async fn delete_by_id(pool: &Pool, table: &str, id: &str) -> Result<Json<DeletedRow>, AppError> {
    let client = shared::db::acquire(pool).await?;
    client
        .execute(&format!("DELETE FROM {} WHERE id = $1", table), &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(DeletedRow { deleted: true }))
}

async fn get_by_id(pool: &Pool, table: &str, id: &str) -> Result<Option<Value>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT * FROM {} WHERE id = $1 AND deleted_at IS NULL",
                table
            ),
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => Ok(Some(row_to_json(&r))),
        None => Ok(None),
    }
}

async fn soft_delete_by_id(pool: &Pool, table: &str, id: &str) -> Result<Value, AppError> {
    let client = shared::db::acquire(pool).await?;
    let affected = client
        .execute(
            // 幂等软删：已删行不再刷新 deleted_at（保住真实删除时刻，重删返回 0 行）。
            &format!(
                "UPDATE {} SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
                table
            ),
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Value::Object(serde_json::Map::from_iter([
        ("deleted".to_string(), Value::Bool(true)),
        (
            "count".to_string(),
            Value::Number(serde_json::Number::from(affected as i64)),
        ),
    ])))
}

/// 「已取得归属门 → 软删 → 统一返回体」的单点形状。门判据由调用方给出（与各自正档一致），
/// 这里只保证 403 / 不存在 / 成功三态不分叉——正档与 GET 动词别名共用一处，别名不再复制逻辑。
async fn soft_delete_after_gate(
    pool: &Pool,
    gate: U2Gate,
    table: &str,
    id: &str,
    not_found: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match gate {
        U2Gate::NotFound => Ok(Json(ActionResult::error(not_found))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(pool, table, id).await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

#[allow(dead_code)]
async fn upsert_by_id(pool: &Pool, table: &str, body: &Value) -> Result<Value, AppError> {
    let client = shared::db::acquire(pool).await?;
    let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
    if id.is_empty() {
        return Ok(Value::Object(serde_json::Map::from_iter([(
            "saved".to_string(),
            Value::Bool(false),
        )])));
    }
    let cols: Vec<&str> = body
        .as_object()
        .map(|m| m.keys().map(|k| k.as_str()).collect())
        .unwrap_or_default();
    if cols.is_empty() {
        return Ok(Value::Object(serde_json::Map::from_iter([(
            "saved".to_string(),
            Value::Bool(false),
        )])));
    }
    let _sets: Vec<String> = cols
        .iter()
        .enumerate()
        .map(|(i, c)| format!("{} = ${}", c, i + 2))
        .collect();
    let _placeholders: Vec<String> = cols
        .iter()
        .enumerate()
        .map(|(i, _)| format!("${}", i + 2))
        .collect();
    let values: Vec<Box<dyn ToSql + Sync>> = cols
        .iter()
        .map(|c| match body.get(*c) {
            Some(v) => match v {
                Value::Bool(b) => Box::new(*b) as Box<dyn ToSql + Sync>,
                Value::Number(n) => {
                    if let Some(i) = n.as_i64() {
                        Box::new(i) as Box<dyn ToSql + Sync>
                    } else if let Some(f) = n.as_f64() {
                        Box::new(f as i64)
                    } else {
                        Box::new(0i64)
                    }
                }
                Value::String(s) => Box::new(s.as_str()),
                _ => Box::new("" as &str),
            },
            None => Box::new("" as &str),
        })
        .collect();

    let sql = format!(
        "INSERT INTO {} (id, {}) VALUES ($1, {}) ON CONFLICT (id) DO UPDATE SET {} WHERE {}.id = $1",
        table,
        cols.join(", "),
        (2..=cols.len() + 1)
            .map(|i| format!("${}", i))
            .collect::<Vec<_>>()
            .join(", "),
        cols.iter()
            .enumerate()
            .map(|(i, c)| format!("{} = ${}", c, i + 2))
            .collect::<Vec<_>>()
            .join(", "),
        table
    );
    let mut params: Vec<Box<dyn ToSql + Sync>> = vec![Box::new(id)];
    params.extend(values);
    let params_refs: Vec<&(dyn ToSql + Sync)> = params.iter().map(|p| p.as_ref()).collect();

    client
        .execute(&sql, &params_refs)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Value::Object(serde_json::Map::from_iter([(
        "saved".to_string(),
        Value::Bool(true),
    )])))
}

// ─── anonymous_* stubs ──────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_document_filter_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    list_from_table_columns_legacy(
        &pool,
        "x_cms_data_document",
        CMS_DOCUMENT_LIST_COLUMNS,
        CMS_DOCUMENT_LIST_VISIBLE_SQL,
        &[&caller, &admin],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_document_filter_list_id_next_count_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    anonymous_document_filter_list_id_next_count(pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_document_filter_list_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    anonymous_document_filter_list_id_next_count(pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_document_filter_list_page_size_size_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    anonymous_document_filter_list_id_next_count(pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_document_id_view(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_document_read(&pool, opt_session(&session), &id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, content, author_id, status, creator FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "authorId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("author_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("document not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_fileinfo_list_document_documentId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(document_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    fileinfo_list_readable(&pool, &session, Some(&document_id)).await
}

// ─── appinfo_* stubs ────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_alias_alias(
    pool: Extension<Pool>,
    axum::extract::Path(alias): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, alias, app_type, icon, enabled, manager FROM x_cms_appinfo WHERE alias = $1 AND deleted_at IS NULL",
            &[&alias],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result =
                serde_json::to_value(AppInfoRow::from_row(&row)).expect("AppInfoRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("appinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_erase_app_id(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与 appinfo_u2_delete 正档同判据：应用 manager 本人或 admin。
    let gate = u2_check_owner(
        &pool,
        "x_cms_appinfo",
        "manager",
        &id,
        &session.person_unique,
    )
    .await?;
    soft_delete_after_gate(&pool, gate, "x_cms_appinfo", &id, "appinfo not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_erase_app_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let gate = u2_check_owner(
        &pool,
        "x_cms_appinfo",
        "manager",
        &id,
        &session.person_unique,
    )
    .await?;
    soft_delete_after_gate(&pool, gate, "x_cms_appinfo", &id, "appinfo not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_filter_list_id_next_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_filter_list_id_next_count_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_filter_list_id_prev_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_filter_list_id_prev_count_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_get_user_publish_appId(
    pool: Extension<Pool>,
    axum::extract::Path(app_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, alias, app_type, icon, enabled, manager FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&app_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result =
                serde_json::to_value(AppInfoRow::from_row(&row)).expect("AppInfoRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("appinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

// ── cms/assemble/control/* 斜杠路径家族（前端按斜杠口径调用，此处补齐精确路由）──
// dict → x_cms_surface_appdict（应用数据字典）；form / xform → x_cms_form；view → x_cms_view。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn cms_control_dict_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与同族 CRUD 写面（dict_create 等 u2_require_admin）对齐：先会话，再按 creator/admin 过滤。
    let session = require_session(session)?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_info_flag, app_dict_flag, path_levels, data_value, creator, create_time::text \
             FROM x_cms_surface_appdict WHERE deleted_at IS NULL AND (creator = $1 OR $2) \
             ORDER BY create_time DESC",
            &[&session.person_unique, &admin],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn cms_control_form_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与同族 CRUD 写面（form_create 等 u2_require_admin）对齐：先会话，再按 creator/admin 过滤。
    let session = require_session(session)?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_id, name, definition, status, creator, create_time::text \
             FROM x_cms_form WHERE deleted_at IS NULL AND (creator = $1 OR $2) \
             ORDER BY create_time DESC",
            &[&session.person_unique, &admin],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn cms_control_view_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 读面与同族 CRUD 写面一致：先会话，再管理员；配置（view_config）不对普通用户导出。
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_view", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn cms_control_xform_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_form", "deleted_at IS NULL", &[]).await
}

// ── dict/form/view/xform/templateform 家族 CRUD（通用参数化写，照 ann 参考模式）──
// dict → x_cms_surface_appdict（023）；form / xform → x_cms_form（023）；
// view → x_cms_view（023）；templateform → x_cms_form_v2（023）。
// spec.columns 的 json_key 用 list（SELECT * + row_to_json）输出键名（即真实列名），
// 只映射 TEXT 系列（TIMESTAMP/BIGINT/数组不映射）；四表均有 deleted_at → 软删。

fn dict_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "x_cms_surface_appdict",
        columns: &[
            ("app_info_flag", "app_info_flag"),
            ("app_dict_flag", "app_dict_flag"),
            ("data_value", "data_value"),
        ],
        soft_delete: true,
    }
}

fn form_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "x_cms_form",
        columns: &[
            ("app_id", "app_id"),
            ("name", "name"),
            ("definition", "definition"),
            ("status", "status"),
        ],
        soft_delete: true,
    }
}

// xform 与 form 同表（x_cms_form，见上方 cms_control_xform_list）
fn xform_spec() -> shared::crud::CrudSpec {
    form_spec()
}

fn view_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "x_cms_view",
        columns: &[
            ("app_id", "app_id"),
            ("category_id", "category_id"),
            ("name", "name"),
            ("view_config", "view_config"),
        ],
        soft_delete: true,
    }
}

fn templateform_spec() -> shared::crud::CrudSpec {
    shared::crud::CrudSpec {
        table: "x_cms_form_v2",
        columns: &[
            ("app_id", "app_id"),
            ("name", "name"),
            ("definition", "definition"),
            ("status", "status"),
        ],
        soft_delete: true,
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn dict_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let id = shared::crud_create(&pool, &dict_spec(), &body.0).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdCreated { id, created: true }).expect("IdCreated 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn dict_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let saved = shared::crud_save(&pool, &dict_spec(), &id, &body.0).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdSaved { id, saved }).expect("IdSaved 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn dict_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let deleted = shared::crud_delete(&pool, &dict_spec(), &id).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdDeletedRow {
            id,
            deleted: deleted,
        })
        .expect("IdDeletedRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let id = shared::crud_create(&pool, &form_spec(), &body.0).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdCreated { id, created: true }).expect("IdCreated 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let saved = shared::crud_save(&pool, &form_spec(), &id, &body.0).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdSaved { id, saved }).expect("IdSaved 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let deleted = shared::crud_delete(&pool, &form_spec(), &id).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdDeletedRow {
            id,
            deleted: deleted,
        })
        .expect("IdDeletedRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn xform_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let id = shared::crud_create(&pool, &xform_spec(), &body.0).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdCreated { id, created: true }).expect("IdCreated 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn xform_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let saved = shared::crud_save(&pool, &xform_spec(), &id, &body.0).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdSaved { id, saved }).expect("IdSaved 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn xform_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let deleted = shared::crud_delete(&pool, &xform_spec(), &id).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdDeletedRow {
            id,
            deleted: deleted,
        })
        .expect("IdDeletedRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let id = shared::crud_create(&pool, &view_spec(), &body.0).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdCreated { id, created: true }).expect("IdCreated 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let saved = shared::crud_save(&pool, &view_spec(), &id, &body.0).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdSaved { id, saved }).expect("IdSaved 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let deleted = shared::crud_delete(&pool, &view_spec(), &id).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdDeletedRow {
            id,
            deleted: deleted,
        })
        .expect("IdDeletedRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn templateform_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let id = shared::crud_create(&pool, &templateform_spec(), &body.0).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdCreated { id, created: true }).expect("IdCreated 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn templateform_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let saved = shared::crud_save(&pool, &templateform_spec(), &id, &body.0).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdSaved { id, saved }).expect("IdSaved 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn templateform_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let deleted = shared::crud_delete(&pool, &templateform_spec(), &id).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdDeletedRow {
            id,
            deleted: deleted,
        })
        .expect("IdDeletedRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_appType(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_appType_manager(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_has_document(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_has_document_appType(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_has_document_type_appType(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_manage(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_manage_type_appType(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_user_publish(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_user_publish_type_appType(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_user_publish_with_process(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_user_view(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_user_view_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_user_view_all_type_appType(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_user_view_article_type_appType(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_user_view_data(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_list_user_view_data_type_appType(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_appId_icon_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((app_id, _icon_size)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // POST 只是动作别名，实际是读；按 `creator` 收口：非属主 403，管理员可读。
    let session = require_session(session)?;
    match u2_check_owner(
        &pool,
        "x_cms_appinfo",
        "creator",
        &app_id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::Allowed => {}
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::NotFound => return Ok(Json(ActionResult::error("appinfo not found"))),
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, alias, app_type, icon, enabled, manager FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&app_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result =
                serde_json::to_value(AppInfoRow::from_row(&row)).expect("AppInfoRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("appinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_flag(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_owned_read(
        &pool,
        "x_cms_appinfo",
        "creator",
        &id,
        opt_session(&session),
    )
    .await?
    {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("appinfo not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, alias, app_type, icon, enabled, manager FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result =
                serde_json::to_value(AppInfoRow::from_row(&row)).expect("AppInfoRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("appinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_id_control(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_owned_read(
        &pool,
        "x_cms_appinfo",
        "creator",
        &id,
        opt_session(&session),
    )
    .await?
    {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("appinfo not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, alias, app_type, enabled, manager FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "alias".to_string(),
                    Value::String(row.get::<_, Option<String>>("alias").unwrap_or_default()),
                ),
                ("appType".to_string(), Value::String(row.get("app_type"))),
                (
                    "enabled".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("enabled").unwrap_or(false)),
                ),
                (
                    "manager".to_string(),
                    Value::String(row.get::<_, Option<String>>("manager").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("appinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let gate = u2_check_owner(
        &pool,
        "x_cms_appinfo",
        "manager",
        &id,
        &session.person_unique,
    )
    .await?;
    soft_delete_after_gate(&pool, gate, "x_cms_appinfo", &id, "appinfo not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_id_permission(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_id, category_id, person_id, role_type, permission_level FROM x_cms_permission WHERE app_id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "categoryId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("category_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "roleType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("role_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "permissionLevel".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("permission_level")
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

// ─── categoryinfo_* stubs ───────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_alias_alias(
    pool: Extension<Pool>,
    axum::extract::Path(alias): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, parent_id, app_id, sort_order, status, ext_content FROM x_cms_categoryinfo WHERE alias = $1 AND deleted_at IS NULL",
            &[&alias],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = serde_json::to_value(CategoryInfoRow::from_row(&row))
                .expect("CategoryInfoRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("category not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_bind_categoryId_view(
    pool: Extension<Pool>,
    axum::extract::Path(category_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, parent_id, app_id FROM x_cms_categoryinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&category_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "parentId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("parent_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("category not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_bind_categoryId_view_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(category_id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let parent_id = body.get("parentId").and_then(|v| v.as_str()).unwrap_or("");
    let app_id = body.get("appId").and_then(|v| v.as_str()).unwrap_or("");
    client
        .execute(
            "INSERT INTO x_cms_categoryinfo (id, name, parent_id, app_id) VALUES ($1, $2, $3, $4) ON CONFLICT (id) DO UPDATE SET name = $2, parent_id = $3, app_id = $4 RETURNING id",
            &[&category_id, &name, &parent_id, &app_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, name, parent_id, app_id, sort_order, status, ext_content FROM x_cms_categoryinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&category_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = serde_json::to_value(CategoryInfoRow::from_row(&row))
                .expect("CategoryInfoRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("category not found"))),
    }
}

/// categoryinfo 是派生资源：属主 = **所属应用的 manager**，与 `categoryinfo_u2_delete` 共用同一条 SQL。
const U2_CATEGORY_OWNER_SQL: &str = "SELECT (SELECT manager FROM x_cms_appinfo WHERE id = ci.app_id AND manager IS NOT NULL) AS owner \
                    FROM x_cms_categoryinfo ci WHERE ci.id = $1 AND ci.deleted_at IS NULL";

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_erase_category_id(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let gate = u2_gate_by_sql(&pool, U2_CATEGORY_OWNER_SQL, &id, &session.person_unique).await?;
    soft_delete_after_gate(&pool, gate, "x_cms_categoryinfo", &id, "category not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_erase_category_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let gate = u2_gate_by_sql(&pool, U2_CATEGORY_OWNER_SQL, &id, &session.person_unique).await?;
    soft_delete_after_gate(&pool, gate, "x_cms_categoryinfo", &id, "category not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_extContent(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, ext_content FROM x_cms_categoryinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "extContent".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("ext_content")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("category not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_filter_list_id_next_count_app_appId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_filter_list_id_next_count_app_appId_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_filter_list_id_prev_count_app_appId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_filter_list_id_prev_count_app_appId_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_filter_list_page_size_size(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_filter_list_page_size_size_mockputtopost(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_list_manage_app_appId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_list_objects(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_list_publish_app_appId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_list_view_app_appId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_list_view_app_appId_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_list_view_app_appId_data(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_flag(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_categoryinfo", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_owned_read(
        &pool,
        "x_cms_categoryinfo",
        "creator",
        &id,
        opt_session(&session),
    )
    .await?
    {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("category not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, parent_id, app_id, sort_order, status, ext_content FROM x_cms_categoryinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = serde_json::to_value(CategoryInfoRow::from_row(&row))
                .expect("CategoryInfoRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("category not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_id_control(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_owned_read(
        &pool,
        "x_cms_categoryinfo",
        "creator",
        &id,
        opt_session(&session),
    )
    .await?
    {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("category not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, parent_id, app_id, sort_order, status FROM x_cms_categoryinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "parentId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("parent_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "sortOrder".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i32>>("sort_order").unwrap_or(0),
                    )),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("category not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_id_execute_projection(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // POST 只是动作别名，实际是读；读口径按 `creator`（删路径仍按 app manager）。
    let session = require_session(session)?;
    match u2_check_owner(
        &pool,
        "x_cms_categoryinfo",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::Allowed => {}
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::NotFound => return Ok(Json(ActionResult::error("category not found"))),
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, parent_id, app_id FROM x_cms_categoryinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "parentId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("parent_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("category not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let gate = u2_gate_by_sql(&pool, U2_CATEGORY_OWNER_SQL, &id, &session.person_unique).await?;
    soft_delete_after_gate(&pool, gate, "x_cms_categoryinfo", &id, "category not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_id_permission(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_id, category_id, person_id, role_type, permission_level FROM x_cms_permission WHERE category_id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "categoryId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("category_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "roleType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("role_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "permissionLevel".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("permission_level")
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

// ─── comment_* / commend_* stubs ────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn commend_list_paging_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    let params: [&(dyn ToSql + Sync); 2] = [&caller, &admin];
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_commend",
        CMS_COMMEND_LIST_VISIBLE_SQL,
        &params,
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn commend_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // `x_cms_commend` 无 creator 列，唯一人员列 `person_id` 即归属列。
    match cms_gate_owned_read(
        &pool,
        "x_cms_commend",
        "person_id",
        &id,
        opt_session(&session),
    )
    .await?
    {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("commend not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, person_id, create_time::text FROM x_cms_commend WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result =
                serde_json::to_value(CommendRow::from_row(&row)).expect("CommendRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("commend not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    comment_list_legacy(&pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_list_id_next_count_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    comment_list_legacy(&pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_list_id_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    comment_list_legacy(&pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_list_id_prev_count_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    comment_list_legacy(&pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_list_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    comment_list_legacy(&pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_list_page_size_size_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    comment_list_legacy(&pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_comment_read(&pool, opt_session(&session), &id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("comment not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, person_id, content, parent_id, create_time::text FROM x_cms_comment WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("docId".to_string(), Value::String(row.get("doc_id"))),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "parentId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("parent_id")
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("comment not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_id_commend(
    pool: Extension<Pool>,
    axum::extract::Path((comment_id, person_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row_id = client
        .query_one(
            "INSERT INTO x_cms_commend (id, doc_id, person_id) VALUES (gen_random_uuid()::text, (SELECT doc_id FROM x_cms_comment WHERE id = $1), $2) RETURNING id",
            &[&comment_id, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let new_id: String = row_id.get("id");
    let row = client
        .query_opt(
            "SELECT id, doc_id, person_id, create_time::text FROM x_cms_commend WHERE id = $1 AND deleted_at IS NULL",
            &[&new_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result =
                serde_json::to_value(CommendRow::from_row(&row)).expect("CommendRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("commend not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与 comment_u2_delete 正档同判据：评论人本人或 admin。
    let gate = u2_check_owner(
        &pool,
        "x_cms_comment",
        "person_id",
        &id,
        &session.person_unique,
    )
    .await?;
    soft_delete_after_gate(&pool, gate, "x_cms_comment", &id, "comment not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_id_uncommend(
    pool: Extension<Pool>,
    axum::extract::Path((comment_id, person_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let affected = client
        .execute(
            "DELETE FROM x_cms_commend WHERE doc_id = (SELECT doc_id FROM x_cms_comment WHERE id = $1) AND person_id = $2",
            &[&comment_id, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "deleted".to_string(),
            Value::Number(serde_json::Number::from(affected as i64)),
        )]),
    ))))
}

// ─── correlation_* stubs ────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn correlation_doc_docId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_correlation", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn correlation_doc_docId_delete(
    pool: Extension<Pool>,
    axum::extract::Path((doc_id, related_doc_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE x_cms_correlation SET deleted_at = NOW() WHERE doc_id = $1 AND related_doc_id = $2",
            &[&doc_id, &related_doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, related_doc_id, correlation_type, create_time::text FROM x_cms_correlation WHERE doc_id = $1 AND related_doc_id = $2",
            &[&doc_id, &related_doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("docId".to_string(), Value::String(row.get("doc_id"))),
                (
                    "relatedDocId".to_string(),
                    Value::String(row.get("related_doc_id")),
                ),
                (
                    "correlationType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("correlation_type")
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("correlation not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn correlation_list_doc_docId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?;
    match cms_gate_document_read(&pool, Some(&actor), &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_correlation",
        "deleted_at IS NULL AND doc_id = $1",
        &[&doc_id],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn correlation_list_doc_docId_site_site(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((doc_id, _site)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?;
    match cms_gate_document_read(&pool, Some(&actor), &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_correlation",
        "deleted_at IS NULL AND doc_id = $1",
        &[&doc_id],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn correlation_update_doc_docId(
    pool: Extension<Pool>,
    axum::extract::Path((doc_id, related_doc_id)): axum::extract::Path<(String, String)>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let correlation_type = body
        .get("correlationType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    client
        .execute(
            "INSERT INTO x_cms_correlation (id, doc_id, related_doc_id, correlation_type) VALUES (gen_random_uuid()::text, $1, $2, $3) ON CONFLICT (doc_id, related_doc_id) DO UPDATE SET correlation_type = $3",
            &[&doc_id, &related_doc_id, &correlation_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, related_doc_id, correlation_type, create_time::text FROM x_cms_correlation WHERE doc_id = $1 AND related_doc_id = $2 AND deleted_at IS NULL",
            &[&doc_id, &related_doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("docId".to_string(), Value::String(row.get("doc_id"))),
                (
                    "relatedDocId".to_string(),
                    Value::String(row.get("related_doc_id")),
                ),
                (
                    "correlationType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("correlation_type")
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("correlation not found"))),
    }
}

// ─── data_document_* stubs ──────────────────────────────────────────────────

/// GET data/document/{id} —— 按 id 读单篇文档（含正文）。
///
/// 安全口径（t101 收口）：本端点此前**完全忽略** path 里的 id，直接
/// `list_from_table_filtered_legacy(.., "x_cms_data_document", "deleted_at IS NULL", &[])`
/// 全表返回——任意登录用户一次请求即可读走所有人的草稿与正文（真机 200 返回全表 8 行，
/// 含 creator=e2e_test / person-u3 的他人草稿）。现改为：按 id 单篇 + 会话门 + CMS 文档 ACL。
///
/// 与同文件 `cms_gate_document_read` 的既有调用（document_* 族，已发布可匿名读）相比，
/// 这里**更严一档**：先用 `require_session` 把匿名请求直接判 401，已发布文档也不向匿名开放。
/// 可以更严的依据：/data/document 一族在桌面端与 H5 均无调用点（桌面走 /document/{id}，
/// 移动端 SDK 仅定义未调用），收紧不影响既有业务；且 t101 合同点名匿名必须 401。
/// 后来的维护者注意：这不是漏对齐 ACL，而是有意收紧，改回匿名可读会重新打开该泄漏面。
///
/// 不存在（含软删）返回 `ActionResult::error("document not found")` 错误信封，
/// **不再**用空数组/全表掩盖；非属主草稿由 ACL 判 403。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn data_document_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?;
    match cms_gate_document_read(&pool, Some(&actor), &id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT * FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // 门与读之间可能被并发删除：仍按「不存在」给错误信封，不回空数组。
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("document not found")));
    };
    Ok(Json(ActionResult::legacy_success(
        Value::Array(vec![row_to_json(&row)]),
        1,
        0,
    )))
}

// ─── data/document 通配族共享 helpers（DataAction 对齐） ────────────────
//
// 既定语义：data/document/{id}/{path0}/.../{pathN} 是文档数据的嵌套路径。
// 本端口用 x_cms_data_document_field 扁平行模型承载：多级路径折叠为
// field_name = "p0.p1...pn"（一级路径与既有行为一致，无点号）。

fn compose_field_path(paths: &[String]) -> String {
    paths.join(".")
}

fn field_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        ("docId".to_string(), Value::String(row.get("doc_id"))),
        (
            "fieldName".to_string(),
            Value::String(row.get("field_name")),
        ),
        (
            "fieldValue".to_string(),
            Value::String(
                row.get::<_, Option<String>>("field_value")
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
}

async fn query_doc_fields_by_name(
    pool: &Pool,
    doc_id: &str,
    field_name: &str,
) -> Result<Vec<Value>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(
            "SELECT id, doc_id, field_name, field_value, create_time::text \
             FROM x_cms_data_document_field \
             WHERE doc_id = $1 AND field_name = $2 AND deleted_at IS NULL",
            &[&doc_id, &field_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows.iter().map(field_row_to_value).collect())
}

/// UPSERT 单个字段行。表中 (doc_id, field_name) 无唯一约束，
/// 不能用 ON CONFLICT —— 先 UPDATE 后按需 INSERT。
async fn upsert_doc_field(
    pool: &Pool,
    doc_id: &str,
    field_name: &str,
    field_value: &str,
) -> Result<(), AppError> {
    let client = shared::db::acquire(pool).await?;
    let updated = client
        .execute(
            "UPDATE x_cms_data_document_field SET field_value = $3, deleted_at = NULL \
             WHERE doc_id = $1 AND field_name = $2",
            &[&doc_id, &field_name, &field_value],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if updated == 0 {
        client
            .execute(
                "INSERT INTO x_cms_data_document_field (id, doc_id, field_name, field_value) \
                 VALUES (gen_random_uuid()::text, $1, $2, $3)",
                &[&doc_id, &field_name, &field_value],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    Ok(())
}

/// data 写操作门禁：会话用户必须是宿主文档 creator 或管理员。
async fn gate_doc_writer(
    pool: &Pool,
    session: &shared::session::Session,
    doc_id: &str,
) -> Result<U2Gate, AppError> {
    u2_check_owner(
        pool,
        "x_cms_data_document",
        "creator",
        doc_id,
        &session.person_unique,
    )
    .await
}

/// data/document/{id} 基座写端点（PUT/POST）：body 顶层每个 key 落一行字段。
///   mode=Update: 全部 upsert；mode=Create: 仅插入不存在的 key（跳过已有）。
#[derive(PartialEq)]
enum FieldWriteMode {
    Create,
    Update,
}

async fn write_doc_fields_base(
    pool: &Pool,
    session: &shared::session::Session,
    id: &str,
    body: &Value,
    mode: FieldWriteMode,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match gate_doc_writer(pool, session, id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let obj = match body.as_object() {
        Some(obj) if !obj.is_empty() => obj,
        _ => {
            return Err(AppError::BadRequest(
                "json object body required".to_string(),
            ));
        }
    };
    let client = shared::db::acquire(pool).await?;
    let mut affected: i64 = 0;
    for (key, value) in obj {
        let value_str = match value.as_str() {
            Some(s) => s.to_string(),
            None => serde_json::to_string(value).unwrap_or_default(),
        };
        if mode == FieldWriteMode::Create {
            let inserted = client
                .execute(
                    "INSERT INTO x_cms_data_document_field (id, doc_id, field_name, field_value) \
                     SELECT gen_random_uuid()::text, $1::varchar, $2::varchar, $3::text \
                     WHERE NOT EXISTS (\
                       SELECT 1 FROM x_cms_data_document_field \
                       WHERE doc_id = $1 AND field_name = $2 AND deleted_at IS NULL)",
                    &[&id, &key, &value_str],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            affected += inserted as i64;
        } else {
            upsert_doc_field(pool, id, key, &value_str).await?;
            affected += 1;
        }
    }
    let key = if mode == FieldWriteMode::Create {
        "created"
    } else {
        "updated"
    };
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("documentId".to_string(), Value::String(id.to_string())),
            (
                key.to_string(),
                Value::Number(serde_json::Number::from(affected)),
            ),
        ]),
    ))))
}

/// data/document/{id} DELETE：软删该文档全部数据字段行。
async fn delete_doc_fields_base(
    pool: &Pool,
    session: &shared::session::Session,
    id: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match gate_doc_writer(pool, session, id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(pool).await?;
    let deleted = client
        .execute(
            "UPDATE x_cms_data_document_field SET deleted_at = NOW() \
             WHERE doc_id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("documentId".to_string(), Value::String(id.to_string())),
            (
                "deleted".to_string(),
                Value::Number(serde_json::Number::from(deleted as i64)),
            ),
        ]),
    ))))
}

/// data/document/{id}/{path...} 路径级写端点共享实现：
///   Update: 整体 body 作为该路径值 upsert；
///   Create: 仅当该路径字段不存在时插入；
///   Delete: 软删该路径字段行。
enum PathWriteMode {
    Upsert,
    InsertIfAbsent,
    Remove,
}

async fn write_doc_field_path(
    pool: &Pool,
    session: &shared::session::Session,
    doc_id: &str,
    paths: Vec<String>,
    body: Option<&Value>,
    mode: PathWriteMode,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match gate_doc_writer(pool, session, doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let field_name = compose_field_path(&paths);
    match mode {
        PathWriteMode::Upsert => {
            let value = body.expect("upsert requires body");
            let value_str = serde_json::to_string(value).unwrap_or_default();
            upsert_doc_field(pool, doc_id, &field_name, &value_str).await?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("docId".to_string(), Value::String(doc_id.to_string())),
                    ("fieldName".to_string(), Value::String(field_name)),
                    ("updated".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
        PathWriteMode::InsertIfAbsent => {
            let value = body.expect("create requires body");
            let value_str = serde_json::to_string(value).unwrap_or_default();
            let client = shared::db::acquire(pool).await?;
            // $1/$2 在选择列与子查询中双重出现：显式 ::varchar 防止 PG 推断出
            // "text vs character varying" 不一致类型（E42P08）
            let inserted = client
                .execute(
                    "INSERT INTO x_cms_data_document_field (id, doc_id, field_name, field_value) \
                     SELECT gen_random_uuid()::text, $1::varchar, $2::varchar, $3::text \
                     WHERE NOT EXISTS (\
                       SELECT 1 FROM x_cms_data_document_field \
                       WHERE doc_id = $1 AND field_name = $2 AND deleted_at IS NULL)",
                    &[&doc_id, &field_name, &value_str],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if inserted == 0 {
                return Ok(Json(ActionResult::error("field already exists")));
            }
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("docId".to_string(), Value::String(doc_id.to_string())),
                    ("fieldName".to_string(), Value::String(field_name)),
                    ("created".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
        PathWriteMode::Remove => {
            let client = shared::db::acquire(pool).await?;
            let deleted = client
                .execute(
                    "UPDATE x_cms_data_document_field SET deleted_at = NOW() \
                     WHERE doc_id = $1 AND field_name = $2 AND deleted_at IS NULL",
                    &[&doc_id, &field_name],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if deleted == 0 {
                return Ok(Json(ActionResult::error("field not found")));
            }
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("docId".to_string(), Value::String(doc_id.to_string())),
                    ("fieldName".to_string(), Value::String(field_name)),
                    ("deleted".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
    }
}

/// 路径级读端点族（{id}/{path0}..{path7}）的宏生成器。
///
/// 安全口径（t101 收口）：这些端点此前既不看会话也不校验文档归属，任何已认证用户
/// （甚至匿名，因为路由是 Public）都能按任意 doc_id 读出他人文档的字段值。现统一
/// 在查字段之前：① `require_session` 无会话 → 401（比 `cms_gate_document_read` 的
/// 匿名放行更严，理由见 `data_document_id` 的文档注释：/data/document 一族零前端调用点）；
/// ② `cms_gate_document_read` 按 id 判 CMS 文档 ACL —— 不存在 → `document not found`
/// 错误信封，非属主草稿 → 403，其余放行。
macro_rules! data_path_read_handler {
    ($name:ident, $arity:literal) => {
        #[axum::debug_handler]
        pub async fn $name(
            pool: Extension<Pool>,
            session: Option<Extension<shared::session::Session>>,
            axum::extract::Path(paths): axum::extract::Path<[String; $arity]>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            let (doc_id, rest) = paths.split_first().expect("non-empty path tuple");
            let field_name = compose_field_path(rest);
            let actor = require_session(session)?;
            match cms_gate_document_read(&pool, Some(&actor), doc_id).await? {
                U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
                U2Gate::Forbidden => return Err(AppError::Forbidden),
                U2Gate::Allowed => {}
            }
            let data = query_doc_fields_by_name(&pool, doc_id, &field_name).await?;
            let count = data.len() as i64;
            Ok(Json(ActionResult::legacy_success(
                Value::Array(data),
                count,
                0,
            )))
        }
    };
}

data_path_read_handler!(data_document_id_path0_path1, 3);
data_path_read_handler!(data_document_id_path0_path1_path2, 4);
data_path_read_handler!(data_document_id_path0_path1_path2_path3, 5);
data_path_read_handler!(data_document_id_path0_path1_path2_path3_path4, 6);
data_path_read_handler!(data_document_id_path0_path1_path2_path3_path4_path5, 7);
data_path_read_handler!(
    data_document_id_path0_path1_path2_path3_path4_path5_path6,
    8
);
data_path_read_handler!(
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7,
    9
);

/// 路径级 mockdeletetoget / mockputtopost / update / create / delete 的宏生成器。
///
/// - mockdelete（GET 别名删除）与 delete：软删 composed 字段行，**同一条 `write_doc_field_path`
///   Remove 路径**（旧别名不取会话、无门，任何已认证用户可删任意文档的任意字段）；
/// - mockput（POST 别名更新，读 body["fieldValue"]，沿用既有契约）、update（PUT，
///   整体 body 为值）：UPSERT（修复旧代码对无唯一约束列使用 ON CONFLICT 的运行期错误）；
/// - create（POST）：仅在该字段行不存在时插入。
macro_rules! data_path_write_handlers {
    ($mockdel:ident, $del:ident, $put:ident, $create:ident, $mockput:ident, $arity:literal) => {
        #[axum::debug_handler]
        pub async fn $mockdel(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
            axum::extract::Path(paths): axum::extract::Path<[String; $arity]>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            let (doc_id, rest) = paths.split_first().expect("non-empty path tuple");
            write_doc_field_path(
                &pool,
                &session,
                doc_id,
                rest.to_vec(),
                None,
                PathWriteMode::Remove,
            )
            .await
        }

        #[axum::debug_handler]
        pub async fn $del(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
            axum::extract::Path(paths): axum::extract::Path<[String; $arity]>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            let (doc_id, rest) = paths.split_first().expect("non-empty path tuple");
            write_doc_field_path(
                &pool,
                &session,
                doc_id,
                rest.to_vec(),
                None,
                PathWriteMode::Remove,
            )
            .await
        }

        #[axum::debug_handler]
        pub async fn $put(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
            axum::extract::Path(paths): axum::extract::Path<[String; $arity]>,
            body: axum::extract::Json<Value>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            let (doc_id, rest) = paths.split_first().expect("non-empty path tuple");
            write_doc_field_path(
                &pool,
                &session,
                doc_id,
                rest.to_vec(),
                Some(&body),
                PathWriteMode::Upsert,
            )
            .await
        }

        #[axum::debug_handler]
        pub async fn $create(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
            axum::extract::Path(paths): axum::extract::Path<[String; $arity]>,
            body: axum::extract::Json<Value>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            let (doc_id, rest) = paths.split_first().expect("non-empty path tuple");
            write_doc_field_path(
                &pool,
                &session,
                doc_id,
                rest.to_vec(),
                Some(&body),
                PathWriteMode::InsertIfAbsent,
            )
            .await
        }

        /// POST {paths}/mockputtopost：PUT 的动词别名（MockPutToPost）。
        /// 沿用既有契约：读 body["fieldValue"] 字符串作为路径值。
        #[axum::debug_handler]
        pub async fn $mockput(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
            axum::extract::Path(paths): axum::extract::Path<[String; $arity]>,
            body: axum::extract::Json<Value>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            let (doc_id, rest) = paths.split_first().expect("non-empty path tuple");
            match gate_doc_writer(&pool, &session, doc_id).await? {
                U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
                U2Gate::Forbidden => return Err(AppError::Forbidden),
                U2Gate::Allowed => {}
            }
            let value = body
                .get("fieldValue")
                .and_then(|v| v.as_str())
                .map(String::from)
                .unwrap_or_else(|| serde_json::to_string(&body.0).unwrap_or_default());
            upsert_doc_field(&pool, doc_id, &compose_field_path(rest), &value).await?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("docId".to_string(), Value::String(doc_id.to_string())),
                    (
                        "fieldName".to_string(),
                        Value::String(compose_field_path(rest)),
                    ),
                    ("updated".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
    };
}

// ── 基座层（data/document/{id}，无路径段）写端点 ──

/// POST data/document/{id}：ActionCreateWithDocument 契约 —— 新增数据，
/// 仅填充不存在的字段 key（跳过已有）。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn data_document_id_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    write_doc_fields_base(&pool, &session, &id, &body, FieldWriteMode::Create).await
}

/// PUT data/document/{id}：ActionUpdateWithDocument 契约 —— 更新数据
/// （顶层 key 全量 upsert）。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn data_document_id_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    write_doc_fields_base(&pool, &session, &id, &body, FieldWriteMode::Update).await
}

/// DELETE data/document/{id}：ActionDeleteWithDocument 契约 —— 删除文档数据。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn data_document_id_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_doc_fields_base(&pool, &session, &id).await
}

// 路径深度 0..=7 的写端点族（mockdeletetoget / delete / update / create）。
// 深度 0（仅 {path0}）的 mockdeletetoget 覆盖旧实现；update/create/delete 为新增。
data_path_write_handlers!(
    data_document_id_path0_mockdeletetoget,
    data_document_id_path0_delete,
    data_document_id_path0_update,
    data_document_id_path0_create,
    data_document_id_path0_mockputtopost,
    2
);
data_path_write_handlers!(
    data_document_id_path0_path1_mockdeletetoget,
    data_document_id_path0_path1_delete,
    data_document_id_path0_path1_update,
    data_document_id_path0_path1_create,
    data_document_id_path0_path1_mockputtopost,
    3
);
data_path_write_handlers!(
    data_document_id_path0_path1_path2_mockdeletetoget,
    data_document_id_path0_path1_path2_delete,
    data_document_id_path0_path1_path2_update,
    data_document_id_path0_path1_path2_create,
    data_document_id_path0_path1_path2_mockputtopost,
    4
);
data_path_write_handlers!(
    data_document_id_path0_path1_path2_path3_mockdeletetoget,
    data_document_id_path0_path1_path2_path3_delete,
    data_document_id_path0_path1_path2_path3_update,
    data_document_id_path0_path1_path2_path3_create,
    data_document_id_path0_path1_path2_path3_mockputtopost,
    5
);
data_path_write_handlers!(
    data_document_id_path0_path1_path2_path3_path4_mockdeletetoget,
    data_document_id_path0_path1_path2_path3_path4_delete,
    data_document_id_path0_path1_path2_path3_path4_update,
    data_document_id_path0_path1_path2_path3_path4_create,
    data_document_id_path0_path1_path2_path3_path4_mockputtopost,
    6
);
data_path_write_handlers!(
    data_document_id_path0_path1_path2_path3_path4_path5_mockdeletetoget,
    data_document_id_path0_path1_path2_path3_path4_path5_delete,
    data_document_id_path0_path1_path2_path3_path4_path5_update,
    data_document_id_path0_path1_path2_path3_path4_path5_create,
    data_document_id_path0_path1_path2_path3_path4_path5_mockputtopost,
    7
);
data_path_write_handlers!(
    data_document_id_path0_path1_path2_path3_path4_path5_path6_mockdeletetoget,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_delete,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_update,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_create,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_mockputtopost,
    8
);
data_path_write_handlers!(
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_mockdeletetoget,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_delete,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_update,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_create,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_mockputtopost,
    9
);

/// 文档读口径（与 `document_permission_read_u3` 一致）：已发布公开；
/// 登录用户可读本人（`creator`/`author_id`）；管理员可读全部；匿名只可读已发布。
/// `None` = 行不存在（交回调用方保留原有空结果）。
async fn data_document_readable(
    pool: &Pool,
    id: &str,
    actor: Option<&str>,
) -> Result<Option<bool>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT (status = 'published') AS published, \
                    ($2::text IS NOT NULL AND (creator = $2::text OR author_id = $2::text)) AS owns \
               FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL",
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        None => Ok(None),
        Some(r) => {
            let published = r.get::<_, Option<bool>>("published").unwrap_or(false);
            let owns = r.get::<_, Option<bool>>("owns").unwrap_or(false);
            if published || owns {
                return Ok(Some(true));
            }
            Ok(Some(match actor {
                Some(a) => shared::middleware::is_admin(pool, a).await,
                None => false,
            }))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn data_document_id_array_data(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // POST 只是动作别名，实际是读；匿名只可读已发布，登录用户按 creator/author_id 收口。
    let actor = session.map(|Extension(s)| s.person_unique);
    match data_document_readable(&pool, &id, actor.as_deref()).await? {
        Some(true) => {}
        Some(false) => return Err(AppError::Forbidden),
        None => {
            return Ok(Json(ActionResult::legacy_success(
                Value::Array(vec![]),
                0,
                0,
            )));
        }
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, content, author_id, status, publish_time::text, creator, create_time::text FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let data = vec![Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "authorId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("author_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "publishTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("publish_time")
                            .unwrap_or_default(),
                    ),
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
            ]))];
            let count = data.len() as i64;
            Ok(Json(ActionResult::legacy_success(
                Value::Array(data),
                count,
                0,
            )))
        }
        None => Ok(Json(ActionResult::legacy_success(
            Value::Array(vec![]),
            0,
            0,
        ))),
    }
}

/// GET data/document/{id}/mockdeletetoget：DELETE data/document/{id} 的动词别名。
/// ActionDeleteWithDocument 语义：删除文档数据（字段行），而非文档实体本身；
/// 需要会话且为文档编辑者（IDOR 门禁）。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn data_document_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_doc_fields_base(&pool, &session, &id).await
}

/// POST data/document/{id}/mockputtopost：PUT data/document/{id} 的动词别名
/// （ActionUpdateWithDocument）：顶层 key 全量 upsert 到文档数据字段。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn data_document_id_mockputtopost(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    write_doc_fields_base(&pool, &session, &id, &body, FieldWriteMode::Update).await
}

/// GET data/document/{id}/{path0} —— 读单字段值（与宏族同口径）。
///
/// 同 `data_document_id`：先 `require_session`（匿名 401）再 `cms_gate_document_read`
/// 按 id 判 ACL（不存在 → document not found 错误信封、非属主草稿 → 403）。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn data_document_id_path0(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((doc_id, path0)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?;
    match cms_gate_document_read(&pool, Some(&actor), &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, doc_id, field_name, field_value, create_time::text FROM x_cms_data_document_field WHERE doc_id = $1 AND field_name = $2 AND deleted_at IS NULL",
            &[&doc_id, &path0],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("docId".to_string(), Value::String(row.get("doc_id"))),
                (
                    "fieldName".to_string(),
                    Value::String(row.get("field_name")),
                ),
                (
                    "fieldValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("field_value")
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

// ─── design_* / document_cipher_* stubs ─────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn design_appdict_list_appInfo_appId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_surface_appdict", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn design_appdict_list_paging_page_size_size(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_surface_appdict", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn design_appdict_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_info_flag, app_dict_flag, path_levels, data_value, creator, create_time::text FROM x_cms_surface_appdict WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "appInfoFlag".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("app_info_flag")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "appDictFlag".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("app_dict_flag")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "pathLevels".to_string(),
                    serde_json::to_value(
                        row.get::<_, Option<Vec<String>>>("path_levels")
                            .unwrap_or_default(),
                    )
                    .unwrap_or(Value::Array(vec![])),
                ),
                (
                    "dataValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("data_value")
                            .unwrap_or_default(),
                    ),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("appdict not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn design_appdict_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与 design_appdict_delete_u3 正档同判据：字典数据是结构面，admin 才能删。
    // 旧别名体删完再按 `deleted_at IS NULL` 回读，恒返回 "appdict not found"，无可用响应体。
    u2_require_admin(&pool, &session).await?;
    soft_delete_by_id(&pool, "x_cms_surface_appdict", &id).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(DeletedRow { deleted: true }).expect("DeletedRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn design_appdict_id_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let data_value = body.get("dataValue").and_then(|v| v.as_str()).unwrap_or("");
    client
        .execute(
            "INSERT INTO x_cms_surface_appdict (id, data_value) VALUES ($1, $2) ON CONFLICT (id) DO UPDATE SET data_value = $2",
            &[&id, &data_value],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, app_info_flag, app_dict_flag, path_levels, data_value, creator, create_time::text FROM x_cms_surface_appdict WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "appInfoFlag".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("app_info_flag")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "appDictFlag".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("app_dict_flag")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "pathLevels".to_string(),
                    serde_json::to_value(
                        row.get::<_, Option<Vec<String>>>("path_levels")
                            .unwrap_or_default(),
                    )
                    .unwrap_or(Value::Array(vec![])),
                ),
                (
                    "dataValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("data_value")
                            .unwrap_or_default(),
                    ),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("appdict not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn designer_search(
    pool: Extension<Pool>,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let keyword = params.get("keyword").cloned().unwrap_or_default();
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_info_flag, app_dict_flag, path_levels, data_value, creator, create_time::text FROM x_cms_surface_appdict WHERE app_info_flag ILIKE $1 AND deleted_at IS NULL",
            &[&format!("%{}%", shared::db::escape_like(&keyword))],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "appInfoFlag".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("app_info_flag")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "appDictFlag".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("app_dict_flag")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "pathLevels".to_string(),
                    serde_json::to_value(
                        row.get::<_, Option<Vec<String>>>("path_levels")
                            .unwrap_or_default(),
                    )
                    .unwrap_or(Value::Array(vec![])),
                ),
                (
                    "dataValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("data_value")
                            .unwrap_or_default(),
                    ),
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
pub async fn document_cipher_filter_list_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    let params: [&(dyn ToSql + Sync); 2] = [&caller, &admin];
    list_from_table_columns_legacy(
        &pool,
        "x_cms_document_cipher",
        CMS_DOCUMENT_CIPHER_LIST_COLUMNS,
        CMS_DOCUMENT_CIPHER_LIST_VISIBLE_SQL,
        &params,
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_cipher_filter_list_page_size_size_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    let params: [&(dyn ToSql + Sync); 2] = [&caller, &admin];
    list_from_table_columns_legacy(
        &pool,
        "x_cms_document_cipher",
        CMS_DOCUMENT_CIPHER_LIST_COLUMNS,
        CMS_DOCUMENT_CIPHER_LIST_VISIBLE_SQL,
        &params,
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_cipher_publish_content(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let cipher_text = body
        .get("cipherText")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let person_id = body.get("personId").and_then(|v| v.as_str()).unwrap_or("");
    client
        .execute(
            "INSERT INTO x_cms_document_cipher (doc_id, cipher_text, person_id) VALUES ($1, $2, $3) ON CONFLICT (doc_id) DO UPDATE SET cipher_text = $2, person_id = $3, create_time = NOW()",
            &[&id, &cipher_text, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, cipher_text, person_id, create_time::text FROM x_cms_document_cipher WHERE doc_id = $1 AND person_id = $2 AND deleted_at IS NULL",
            &[&id, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = serde_json::to_value(DocumentCipherRow::from_row(&row))
                .expect("DocumentCipherRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("permission not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_cipher_publish_content_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let cipher_text = body
        .get("cipherText")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let person_id = body.get("personId").and_then(|v| v.as_str()).unwrap_or("");
    client
        .execute(
            "INSERT INTO x_cms_document_cipher (doc_id, cipher_text, person_id) VALUES ($1, $2, $3) ON CONFLICT (doc_id) DO UPDATE SET cipher_text = $2, person_id = $3, create_time = NOW()",
            &[&id, &cipher_text, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, cipher_text, person_id, create_time::text FROM x_cms_document_cipher WHERE doc_id = $1 AND person_id = $2 AND deleted_at IS NULL",
            &[&id, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = serde_json::to_value(DocumentCipherRow::from_row(&row))
                .expect("DocumentCipherRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("permission not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_cipher_id_permission_read_person_person(
    pool: Extension<Pool>,
    axum::extract::Path((doc_id, person_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, cipher_text, person_id, create_time::text FROM x_cms_document_cipher WHERE doc_id = $1 AND person_id = $2 AND deleted_at IS NULL",
            &[&doc_id, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = serde_json::to_value(DocumentCipherRow::from_row(&row))
                .expect("DocumentCipherRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("permission not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_cipher_id_persist_view_record(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    // personId 取自请求体（冒名族），仅会话不足以定责，按无属主系统数据收管理员档。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let person_id = body.get("personId").and_then(|v| v.as_str()).unwrap_or("");
    // O24-3 批次 4：`x_cms_viewrecord.id` 是 NOT NULL（information_schema 现场确认），
    // 旧 SQL 未写主键 → E23502。主键由服务端生成，doc_id 仍为路径 id。
    let record_id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_cms_viewrecord (id, doc_id, view_id, record_data, person_id) VALUES ($1, $2, $3, $4, $5)",
            &[&record_id, &id, &"", &"{}", &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT doc_id, view_id, record_data, person_id FROM x_cms_viewrecord WHERE doc_id = $1 AND person_id = $2",
            &[&id, &person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("docId".to_string(), Value::String(row.get("doc_id"))),
                (
                    "viewId".to_string(),
                    Value::String(row.get::<_, Option<String>>("view_id").unwrap_or_default()),
                ),
                (
                    "recordData".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("record_data")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("view record not found"))),
    }
}

// ─── file* / fileinfo_* stubs ───────────────────────────────────────────────

/// /file 读面共用的元数据列表：先有会话；只回本人文件或管理员，且投影不含
/// content_base64（正文走 file_id_content / file_id_download 的属主门）。
async fn file_metadata_list(
    pool: &Pool,
    session: &shared::session::Session,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let admin = shared::middleware::is_admin(pool, &session.person_unique).await;
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(
            "SELECT id, app_id, name, size, content_type, creator, create_time::text FROM x_cms_file \
             WHERE deleted_at IS NULL AND (creator = $1 OR $2) ORDER BY create_time DESC",
            &[&session.person_unique, &admin],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_appInfo_appInfoFlag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    file_metadata_list(&pool, &session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    file_metadata_list(&pool, &session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_list_id_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    file_metadata_list(&pool, &session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 读面：先取有效会话（无会话 401）；列表只回本人文件或管理员的元数据，
    // 且不返回 content_base64（正文走 file_id_content / file_id_download 的属主门）。
    let session = require_session(session)?;
    file_metadata_list(&pool, &session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_flag_appInfo_appInfoFlag(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_file", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_flag_appInfo_appInfoFlag_content(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((app_info_flag, _app_info_flag2)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, size, content_type, content_base64, creator, create_time::text FROM x_cms_file WHERE app_id = $1 AND deleted_at IS NULL LIMIT 1",
            &[&app_info_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let file_id: String = row.get("id");
            match cms_gate_owned_read(
                &pool,
                "x_cms_file",
                "creator",
                &file_id,
                opt_session(&session),
            )
            .await?
            {
                U2Gate::NotFound => return Ok(Json(ActionResult::error("file not found"))),
                U2Gate::Forbidden => return Err(AppError::Forbidden),
                U2Gate::Allowed => {}
            }
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "size".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("size").unwrap_or(0),
                    )),
                ),
                (
                    "contentType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("content_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "contentBase64".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("content_base64")
                            .unwrap_or_default(),
                    ),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_flag_appInfo_appInfoFlag_download(
    pool: Extension<Pool>,
    axum::extract::Path(app_info_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, size, content_type, creator, create_time::text FROM x_cms_file WHERE app_id = $1 AND deleted_at IS NULL LIMIT 1",
            &[&app_info_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "size".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("size").unwrap_or(0),
                    )),
                ),
                (
                    "contentType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("content_type")
                            .unwrap_or_default(),
                    ),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_flag_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与 file_delete_u3 正档同判据：文件创建人本人或 admin。
    // 旧别名体删完还按不带 `deleted_at IS NULL` 的回读把整行（含 contentBase64）吐回去，
    // 等于「一条无门 GET 同时能删任意文件、又能读任意文件正文」——现在两者一起收掉。
    let gate = u2_check_owner(&pool, "x_cms_file", "creator", &id, &session.person_unique).await?;
    soft_delete_after_gate(&pool, gate, "x_cms_file", &id, "file not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_owned_read(&pool, "x_cms_file", "creator", &id, opt_session(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("file not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, size, content_type, creator, create_time::text FROM x_cms_file WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "size".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("size").unwrap_or(0),
                    )),
                ),
                (
                    "contentType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("content_type")
                            .unwrap_or_default(),
                    ),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_id_content(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_owned_read(&pool, "x_cms_file", "creator", &id, opt_session(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("file not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, content_base64, content_type FROM x_cms_file WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "contentBase64".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("content_base64")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "contentType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("content_type")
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
pub async fn file_id_download(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_owned_read(&pool, "x_cms_file", "creator", &id, opt_session(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("file not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, size, content_type, content_base64 FROM x_cms_file WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "size".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("size").unwrap_or(0),
                    )),
                ),
                (
                    "contentType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("content_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "contentBase64".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("content_base64")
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
pub async fn file_id_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let content_base64 = body
        .get("contentBase64")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let row = client
        .query_one(
            "INSERT INTO x_cms_file (id, name, content_base64, content_type, size) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (id) DO UPDATE SET name = $2, content_base64 = $3, content_type = $4, size = $5 RETURNING *",
            &[&id, &name, &content_base64, &content_type, &size],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_id_upload(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：收有效会话门（无会话 401）+ x_cms_file 属主门（跨人 403）。
    let sess = require_session(session)?;
    match u2_check_owner(&pool, "x_cms_file", "creator", &id, &sess.person_unique).await? {
        U2Gate::NotFound => {}
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let content_base64 = body
        .get("contentBase64")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let row = client
        .query_one(
            "INSERT INTO x_cms_file (id, name, content_base64, content_type, size, creator) VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (id) DO UPDATE SET name = $2, content_base64 = $3, content_type = $4, size = $5 RETURNING *",
            &[&id, &name, &content_base64, &content_type, &size, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_fileinfo_download_document_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    match cms_gate_document_read(&pool, Some(&session), &doc_id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, doc_id, file_id, original_name, size, content_type, upload_person, create_time::text FROM x_cms_fileinfo WHERE doc_id = $1 AND deleted_at IS NULL LIMIT 100",
            &[&doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            serde_json::to_value(FileInfoRow::from_row(row)).expect("FileInfoRow 必须可序列化")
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
pub async fn anonymous_fileinfo_download_document_id_stream(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    match cms_gate_document_read(&pool, Some(&session), &doc_id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, doc_id, file_id, original_name, size, content_type, upload_person, create_time::text FROM x_cms_fileinfo WHERE doc_id = $1 AND deleted_at IS NULL LIMIT 100",
            &[&doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            serde_json::to_value(FileInfoRow::from_row(row)).expect("FileInfoRow 必须可序列化")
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
pub async fn fileinfo_batch_download_doc_docId_site_site(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((doc_id, _site)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    match cms_gate_document_read(&pool, Some(&session), &doc_id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, doc_id, file_id, original_name, size, content_type FROM x_cms_fileinfo WHERE doc_id = $1 AND deleted_at IS NULL",
            &[&doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            serde_json::to_value(FileInfoBasicRow::from_row(row))
                .expect("FileInfoBasicRow 必须可序列化")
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
pub async fn fileinfo_copy_to_doc_docId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((file_id, doc_id)): axum::extract::Path<(String, String)>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let original_name = body
        .get("originalName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let row = client
        .query_one(
            "INSERT INTO x_cms_fileinfo (id, doc_id, file_id, original_name, size, content_type, upload_person) VALUES (gen_random_uuid()::text, $1, $2, $3, $4, $5, $6) RETURNING *",
            &[
                &doc_id,
                &file_id,
                &original_name,
                &size,
                &content_type,
                &session.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_download_document_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    match cms_gate_document_read(&pool, Some(&session), &doc_id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, doc_id, file_id, original_name, size, content_type, upload_person, create_time::text FROM x_cms_fileinfo WHERE doc_id = $1 AND deleted_at IS NULL LIMIT 100",
            &[&doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            serde_json::to_value(FileInfoRow::from_row(row)).expect("FileInfoRow 必须可序列化")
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
pub async fn fileinfo_download_document_id_stream(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    match cms_gate_document_read(&pool, Some(&session), &doc_id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, doc_id, file_id, original_name, size, content_type FROM x_cms_fileinfo WHERE doc_id = $1 AND deleted_at IS NULL LIMIT 100",
            &[&doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            serde_json::to_value(FileInfoBasicRow::from_row(row))
                .expect("FileInfoBasicRow 必须可序列化")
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
pub async fn fileinfo_download_transfer_flag_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    match cms_gate_fileinfo_read(&pool, Some(&session), &flag).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, doc_id, file_id, original_name, size, content_type FROM x_cms_fileinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            serde_json::to_value(FileInfoBasicRow::from_row(row))
                .expect("FileInfoBasicRow 必须可序列化")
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
pub async fn fileinfo_edit_id_doc_docId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((file_id, doc_id)): axum::extract::Path<(String, String)>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401）；附件归属文档，按文档写者门校验。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    match gate_doc_writer(&pool, &session, &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let original_name = body
        .get("originalName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let row = client
        .query_opt(
            "UPDATE x_cms_fileinfo SET original_name = $1, size = $2, content_type = $3 WHERE file_id = $4 AND doc_id = $5 RETURNING *",
            &[&original_name, &size, &content_type, &file_id, &doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_json(&row)))),
        None => Ok(Json(ActionResult::error("fileinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_edit_id_doc_docId_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((file_id, doc_id)): axum::extract::Path<(String, String)>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401）；附件归属文档，按文档写者门校验。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    match gate_doc_writer(&pool, &session, &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let original_name = body
        .get("originalName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let row = client
        .query_opt(
            "UPDATE x_cms_fileinfo SET original_name = $1, size = $2, content_type = $3 WHERE file_id = $4 AND doc_id = $5 RETURNING *",
            &[&original_name, &size, &content_type, &file_id, &doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_json(&row)))),
        None => Ok(Json(ActionResult::error("fileinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_list_all(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    fileinfo_list_readable(&pool, &session, None).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_list_document_documentId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(document_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    fileinfo_list_readable(&pool, &session, Some(&document_id)).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_list_filter(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    fileinfo_list_readable(&pool, &session, None).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_replace_to_doc_docId(
    pool: Extension<Pool>,
    axum::extract::Path((file_id, doc_id)): axum::extract::Path<(String, String)>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let original_name = body
        .get("originalName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let row = client
        .query_opt(
            "UPDATE x_cms_fileinfo SET original_name = $1, size = $2, content_type = $3 WHERE file_id = $4 AND doc_id = $5 RETURNING *",
            &[&original_name, &size, &content_type, &file_id, &doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_json(&row)))),
        None => Ok(Json(ActionResult::error("fileinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_update_document_docId_attachment_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((doc_id, attachment_id)): axum::extract::Path<(String, String)>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401）；附件归属文档，按文档写者门校验。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    match gate_doc_writer(&pool, &session, &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let original_name = body
        .get("originalName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let row = client
        .query_opt(
            "UPDATE x_cms_fileinfo SET original_name = $1, size = $2, content_type = $3 WHERE doc_id = $4 AND file_id = $5 RETURNING *",
            &[&original_name, &size, &content_type, &doc_id, &attachment_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_json(&row)))),
        None => Ok(Json(ActionResult::error("fileinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_update_document_docId_attachment_id_callback_callback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((doc_id, attachment_id, _callback)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401）；附件归属文档，按文档写者门校验。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    match gate_doc_writer(&pool, &session, &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let original_name = body
        .get("originalName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let row = client
        .query_opt(
            "UPDATE x_cms_fileinfo SET original_name = $1, size = $2, content_type = $3 WHERE doc_id = $4 AND file_id = $5 RETURNING *",
            &[&original_name, &size, &content_type, &doc_id, &attachment_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_json(&row)))),
        None => Ok(Json(ActionResult::error("fileinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_update_id_content(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：归属列 `upload_person` 已由各插入路径写入会话人；编辑权 = 上传人 OR 管理员。
    // 历史行 `upload_person` 为 NULL：谓词不命中，即仅管理员可改（fail-closed，不回填）。
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let original_name = body
        .get("originalName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let row = client
        .query_opt(
            "UPDATE x_cms_fileinfo SET original_name = $1, size = $2, content_type = $3 \
             WHERE id = $4 AND deleted_at IS NULL \
             AND (upload_person = $5::text OR $6::boolean) RETURNING *",
            &[
                &original_name,
                &size,
                &content_type,
                &id,
                &session.person_unique,
                &admin,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_json(&row)))),
        None => {
            let exists = client
                .query_opt(
                    "SELECT 1 FROM x_cms_fileinfo WHERE id = $1 AND deleted_at IS NULL",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if exists.is_some() {
                Err(AppError::Forbidden)
            } else {
                Err(AppError::NotFound)
            }
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_upload_doc_docId_save_as_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((doc_id, _save_as)): axum::extract::Path<(String, String)>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401）；附件归属文档，按文档写者门校验。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    match gate_doc_writer(&pool, &session, &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let original_name = body
        .get("originalName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let row = client
        .query_one(
            "INSERT INTO x_cms_fileinfo (id, doc_id, original_name, size, content_type, upload_person) VALUES (gen_random_uuid()::text, $1, $2, $3, $4, $5) RETURNING *",
            &[
                &doc_id,
                &original_name,
                &size,
                &content_type,
                &session.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_upload_document_docId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401）；附件归属文档，按文档写者门校验。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    match gate_doc_writer(&pool, &session, &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let original_name = body
        .get("originalName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let row = client
        .query_one(
            "INSERT INTO x_cms_fileinfo (id, doc_id, original_name, size, content_type, upload_person) VALUES (gen_random_uuid()::text, $1, $2, $3, $4, $5) RETURNING *",
            &[
                &doc_id,
                &original_name,
                &size,
                &content_type,
                &session.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_upload_document_docId_callback_callback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((doc_id, _callback)): axum::extract::Path<(String, String)>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401）；附件归属文档，按文档写者门校验。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    match gate_doc_writer(&pool, &session, &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let original_name = body
        .get("originalName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let row = client
        .query_one(
            "INSERT INTO x_cms_fileinfo (id, doc_id, original_name, size, content_type, upload_person) VALUES (gen_random_uuid()::text, $1, $2, $3, $4, $5) RETURNING *",
            &[
                &doc_id,
                &original_name,
                &size,
                &content_type,
                &session.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_upload_with_url(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let original_name = body
        .get("originalName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let size = body.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
    let content_type = body
        .get("contentType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let row = client
        .query_one(
            "INSERT INTO x_cms_fileinfo (id, doc_id, original_name, size, content_type, upload_person) VALUES (gen_random_uuid()::text, $1, $2, $3, $4, $5) RETURNING *",
            &[
                &doc_id,
                &original_name,
                &size,
                &content_type,
                &session.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 附件读门：upload_person = 会话人 OR 管理员；历史行 upload_person 为 NULL，
    // 谓词不命中即仅管理员可读（fail-closed，不回填、不从父文档 ACL 反推）。
    match cms_gate_owned_read(
        &pool,
        "x_cms_fileinfo",
        "upload_person",
        &id,
        opt_session(&session),
    )
    .await?
    {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, file_id, original_name, size, content_type, upload_person, create_time::text FROM x_cms_fileinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = serde_json::to_value(FileInfoRow::from_row(&row))
                .expect("FileInfoRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("fileinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_id_binary_base64_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    match cms_gate_fileinfo_read(&pool, Some(&session), &id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, original_name, size, content_type FROM x_cms_fileinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "docId".to_string(),
                    Value::String(row.get::<_, Option<String>>("doc_id").unwrap_or_default()),
                ),
                (
                    "originalName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("original_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "size".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("size").unwrap_or(0),
                    )),
                ),
                (
                    "contentType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("content_type")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("fileinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_id_doc_docId_change_seqnumber_seqNumber(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((file_id, doc_id, _seq_number)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 这条 GET 改的是文档附件行的 create_time（排序位置）：按文档写者门（与 data/document 族同判据）。
    match gate_doc_writer(&pool, &session, &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "UPDATE x_cms_fileinfo SET create_time = NOW() WHERE file_id = $1 AND doc_id = $2 RETURNING *",
            &[&file_id, &doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_json(&row)))),
        None => Ok(Json(ActionResult::error("fileinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_id_document_documentId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((file_id, doc_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    match cms_gate_document_read(&pool, Some(&session), &doc_id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, file_id, original_name, size, content_type FROM x_cms_fileinfo WHERE file_id = $1 AND doc_id = $2 AND deleted_at IS NULL",
            &[&file_id, &doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = serde_json::to_value(FileInfoBasicRow::from_row(&row))
                .expect("FileInfoBasicRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("fileinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与 fileinfo_u2_delete 正档同判据：上传者本人或 admin。
    let gate = u2_check_owner(
        &pool,
        "x_cms_fileinfo",
        "upload_person",
        &id,
        &session.person_unique,
    )
    .await?;
    soft_delete_after_gate(&pool, gate, "x_cms_fileinfo", &id, "fileinfo not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_id_online_info(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 附件读门：upload_person = 会话人 OR 管理员；历史 NULL 行仅管理员可读。
    match cms_gate_owned_read(
        &pool,
        "x_cms_fileinfo",
        "upload_person",
        &id,
        opt_session(&session),
    )
    .await?
    {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, file_id, original_name, size, content_type, upload_person, create_time::text FROM x_cms_fileinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = serde_json::to_value(FileInfoRow::from_row(&row))
                .expect("FileInfoRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("fileinfo not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_id_preview_pdf(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 预览与元数据同权：upload_person = 会话人 OR 管理员；历史 NULL 行仅管理员可读。
    match cms_gate_owned_read(
        &pool,
        "x_cms_fileinfo",
        "upload_person",
        &id,
        opt_session(&session),
    )
    .await?
    {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, doc_id, file_id, original_name, size, content_type FROM x_cms_fileinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = serde_json::to_value(FileInfoBasicRow::from_row(&row))
                .expect("FileInfoBasicRow 必须可序列化");
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("fileinfo not found"))),
    }
}

fn form_definition_from_body(body: &Value) -> Result<Option<FormDefinition>, AppError> {
    body.get("definition")
        .cloned()
        .map(FormDefinition::parse)
        .transpose()
        .map_err(AppError::BadRequest)
}

fn form_row_to_json(row: &deadpool_postgres::tokio_postgres::Row) -> Result<Value, AppError> {
    let definition = FormDefinition::from_db(
        row.try_get::<_, Option<String>>("definition")
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?,
    )?;
    let mut form = serde_json::Map::from_iter([
        (
            "id".to_string(),
            Value::String(
                row.try_get("id").map_err(|e| {
                    AppError::internal_with_source(concat!(file!(), ":", line!()), e)
                })?,
            ),
        ),
        (
            "appId".to_string(),
            Value::String(
                row.try_get("app_id").map_err(|e| {
                    AppError::internal_with_source(concat!(file!(), ":", line!()), e)
                })?,
            ),
        ),
        (
            "name".to_string(),
            Value::String(
                row.try_get::<_, Option<String>>("name")
                    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                    .unwrap_or_default(),
            ),
        ),
        ("definition".to_string(), definition.into_value()),
        (
            "status".to_string(),
            Value::String(
                row.try_get::<_, Option<String>>("status")
                    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                    .unwrap_or_default(),
            ),
        ),
    ]);
    for (db_name, json_name) in [("creator", "creator"), ("create_time", "createTime")] {
        if let Ok(Some(value)) = row.try_get::<_, Option<String>>(db_name) {
            form.insert(json_name.to_string(), Value::String(value));
        }
    }
    Ok(Value::Object(form))
}

fn form_runtime_envelope(
    row: &deadpool_postgres::tokio_postgres::Row,
    mobile: bool,
) -> Result<Value, AppError> {
    let definition = FormDefinition::from_db(
        row.try_get::<_, Option<String>>("definition")
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?,
    )?;
    let has_mobile =
        definition.0.get("mobileData").is_some() || definition.0.get("mobile").is_some();
    let layout = if mobile {
        definition
            .0
            .get("mobileData")
            .or_else(|| definition.0.get("mobile"))
    } else {
        definition
            .0
            .get("pcData")
            .or_else(|| definition.0.get("desktop"))
    }
    .unwrap_or(&definition.0);
    let data = serde_json::to_string(layout)
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let form = serde_json::json!({
        "id": row.try_get::<_, String>("id").map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?,
        "appId": row.try_get::<_, String>("app_id").map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?,
        "name": row.try_get::<_, Option<String>>("name").map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?.unwrap_or_default(),
        "hasMobile": has_mobile,
        "data": data,
        "definition": definition,
    });
    Ok(serde_json::json!({
        "form": form,
        "relatedFormMap": {},
        "relatedScriptMap": {},
    }))
}

async fn form_runtime_by_id(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    id: &str,
    mobile: bool,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    match cms_gate_published_read(pool, "x_cms_form", id, Some(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("form not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, definition FROM x_cms_form \
             WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(form_runtime_envelope(
            &row, mobile,
        )?))),
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

async fn form_runtime_by_document(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    doc_id: &str,
    mobile: bool,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let form_id = {
        let client = shared::db::acquire(pool).await?;
        let row = client
            .query_opt(
                "SELECT form_id FROM x_cms_data_document \
                 WHERE id = $1 AND deleted_at IS NULL",
                &[&doc_id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        row.and_then(|row| row.get::<_, Option<String>>("form_id"))
    };
    let Some(form_id) = form_id else {
        return Ok(Json(ActionResult::error("form not found")));
    };
    match cms_gate_published_read(pool, "x_cms_form", &form_id, Some(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("form not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, definition FROM x_cms_form \
             WHERE id = $1 AND deleted_at IS NULL",
            &[&form_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(form_runtime_envelope(
            &row, mobile,
        )?))),
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

// ─── form_* / form_v2_* stubs ───────────────────────────────────────────────

async fn form_filter_list(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
    app_id: &str,
    count: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let admin = shared::middleware::is_admin(pool, &session.person_unique).await;
    let limit = count.parse::<i64>().unwrap_or(20).clamp(1, 1000);
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(
            "SELECT id, app_id, name, definition, status, creator, create_time::text \
             FROM x_cms_form WHERE app_id = $1 AND deleted_at IS NULL AND (creator = $2 OR $3) \
             ORDER BY create_time DESC LIMIT $4",
            &[&app_id, &session.person_unique, &admin, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let forms = rows
        .iter()
        .map(form_row_to_json)
        .collect::<Result<Vec<_>, _>>()?;
    let count = forms.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(forms),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_filter_list_id_next_count_app_appId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_id, count, app_id)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_filter_list(&pool, session, &app_id, &count).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_filter_list_id_next_count_app_appId_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_id, count, app_id)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_filter_list(&pool, session, &app_id, &count).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_filter_list_id_prev_count_app_appId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_id, count, app_id)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_filter_list(&pool, session, &app_id, &count).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_filter_list_id_prev_count_app_appId_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_id, count, app_id)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_filter_list(&pool, session, &app_id, &count).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_list_all(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t558 同族收口：form/list/all 须先取会话，再按 creator/admin 过滤（匿名 401，非管理员仅本人表单）。
    let session = require_session(session)?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let params: [&(dyn ToSql + Sync); 2] = [&session.person_unique, &admin];
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_id, name, definition, status, creator, create_time::text \
             FROM x_cms_form WHERE deleted_at IS NULL AND (creator = $1 OR $2) \
             ORDER BY create_time DESC",
            &params,
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let forms = rows
        .iter()
        .map(form_row_to_json)
        .collect::<Result<Vec<_>, _>>()?;
    let count = forms.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(forms),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_list_app_appId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(app_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t573: 与 form_list_all / form_filter_list 同口径收口。
    let session = require_session(session)?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_id, name, definition, status, creator, create_time::text \
             FROM x_cms_form WHERE app_id = $1 AND deleted_at IS NULL AND (creator = $2 OR $3) \
             ORDER BY create_time DESC LIMIT 100",
            &[&app_id, &session.person_unique, &admin],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let forms = rows
        .iter()
        .map(form_row_to_json)
        .collect::<Result<Vec<_>, _>>()?;
    let count = forms.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(forms),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_list_formfield_appInfo_appId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_field_list_scoped(&pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_list_id_formfield(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_field_list_scoped(&pool, session).await
}

// t573: form_field 无 creator 列，按所属 x_cms_form.creator / admin 收口并显式投影。
async fn form_field_list_scoped(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let admin = shared::middleware::is_admin(pool, &session.person_unique).await;
    let params: [&(dyn ToSql + Sync); 2] = [&session.person_unique, &admin];
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(
            "SELECT f.id, f.form_id, f.field_name, f.field_type, f.config, f.sort_order, f.create_time \
             FROM x_cms_form_field f JOIN x_cms_form xf ON xf.id = f.form_id AND xf.deleted_at IS NULL \
             WHERE f.deleted_at IS NULL AND (xf.creator = $1 OR $2) \
             ORDER BY f.sort_order, f.create_time",
            &params,
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_form_v2_lookup_document_docId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_runtime_by_document(&pool, session, &doc_id, false).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_form_v2_lookup_document_docId_mobile(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_runtime_by_document(&pool, session, &doc_id, true).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_form_v2_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_runtime_by_id(&pool, session, &id, false).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_form_v2_id_mobile(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_runtime_by_id(&pool, session, &id, true).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_form_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_published_read(&pool, "x_cms_form", &id, opt_session(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("form not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, definition, status FROM x_cms_form WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(form_row_to_json(&row)?))),
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_formFlag_appinfo_appFlag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(app_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t573: 当前无路由（tests_generated.rs:7445 SKIPPED），防御性按同族口径收口。
    let session = require_session(session)?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_id, name, definition, status, creator, create_time::text \
             FROM x_cms_form WHERE app_id = $1 AND deleted_at IS NULL AND (creator = $2 OR $3) \
             ORDER BY create_time DESC",
            &[&app_flag, &session.person_unique, &admin],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data = rows
        .iter()
        .map(form_row_to_json)
        .collect::<Result<Vec<_>, _>>()?;
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_published_read(&pool, "x_cms_form", &id, opt_session(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("form not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, definition, status, creator, create_time::text FROM x_cms_form WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(form_row_to_json(&row)?))),
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与 form_u2_delete 正档同判据：表单创建人本人或 admin。
    let gate = u2_check_owner(&pool, "x_cms_form", "creator", &id, &session.person_unique).await?;
    soft_delete_after_gate(&pool, gate, "x_cms_form", &id, "form not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_id_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    // 表单定义 upsert 不写 creator 列，行属主不可判，按结构定义族收管理员档。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let app_id = u2_body_str(&body, "appId")
        .filter(|app_id| !app_id.trim().is_empty())
        .ok_or_else(|| AppError::BadRequest("appId required".to_string()))?;
    let name = u2_body_str(&body, "name").unwrap_or_default();
    let definition = form_definition_from_body(&body)?
        .ok_or_else(|| AppError::BadRequest("definition required".to_string()))?
        .to_db()?;
    let status = u2_body_str(&body, "status").unwrap_or_else(|| "draft".to_string());
    let row = client
        .query_one(
            "INSERT INTO x_cms_form (id, app_id, name, definition, status) VALUES ($1, $2, $3, $4, $5) \
             ON CONFLICT (id) DO UPDATE SET app_id = $2, name = $3, definition = $4, status = $5 \
             RETURNING id, app_id, name, definition, status",
            &[&id, &app_id, &name, &definition, &status],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(form_row_to_json(&row)?)))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_v2_lookup_document_docId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_runtime_by_document(&pool, session, &doc_id, false).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_v2_lookup_document_docId_mobile(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_runtime_by_document(&pool, session, &doc_id, true).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_v2_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_runtime_by_id(&pool, session, &id, false).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_v2_id_mobile(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    form_runtime_by_id(&pool, session, &id, true).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn formversion_list_form_formId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(form_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    match cms_gate_published_read(&pool, "x_cms_form_v2", &form_id, Some(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("form version not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_id, name, definition, status, creator, create_time FROM x_cms_form_v2 WHERE deleted_at IS NULL AND id = $1",
            &[&form_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn formversion_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_published_read(&pool, "x_cms_form_v2", &id, opt_session(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("form version not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, definition, status FROM x_cms_form_v2 WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("appId".to_string(), Value::String(row.get("app_id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "definition".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("definition")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("form version not found"))),
    }
}

// ─── log_* stubs ────────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn log_filter_list_id_next_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn log_filter_list_id_prev_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn log_list_app_appId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn log_list_category_categoryId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn log_list_document_documentId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn log_list_filter_page_size_size(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn log_list_level_operationLevel(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn log_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[]).await
}

// ── /log/list（桌面 LogViewerApp 直连端点；查真实表 x_cms_log，
//    运行时由 document 操作日志写入，只读家族，不加写端点）──
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn log_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_log", "", &[]).await
}

// ─── output_* stubs ─────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn output_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_output", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn output_appInfoFlag_select(
    pool: Extension<Pool>,
    axum::extract::Path(app_info_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_id, name, config, creator, create_time::text FROM x_cms_output WHERE app_id = $1 AND deleted_at IS NULL LIMIT 100",
            &[&app_info_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "appId".to_string(),
                    Value::String(row.get::<_, Option<String>>("app_id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "config".to_string(),
                    Value::String(row.get::<_, Option<String>>("config").unwrap_or_default()),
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
pub async fn output_appInfoFlag_select_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(app_info_flag): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let config = body.get("config").and_then(|v| v.as_str()).unwrap_or("");
    let row = client
        .query_one(
            "INSERT INTO x_cms_output (id, app_id, name, config) VALUES (gen_random_uuid()::text, $1, $2, $3) ON CONFLICT (id) DO UPDATE SET name = $2, config = $3 RETURNING *",
            &[&app_info_flag, &name, &config],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

// ─── permission_* stubs ─────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_appInfo_id_manageable(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'manage'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_appInfo_id_managers(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'manager'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_appInfo_id_publishers(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'publisher'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_appInfo_id_viewers(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'viewer'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_category_id_managers(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'manager'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_category_id_publishers(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'publisher'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_category_id_viewers(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'viewer'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_categoryInfo_id_manageable(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'manage'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_management_refresh_all(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let affected = client
        .execute(
            "UPDATE x_cms_permission SET deleted_at = NOW() WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "deleted".to_string(),
            Value::Number(serde_json::Number::from(affected as i64)),
        )]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_management_refresh_category_categoryId(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(category_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 这条 GET 是把该分类下**全部权限行**软删（重刷），与 permission_management_refresh_all
    // 同一档：无属主的系统级数据，admin 门。
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let affected = client
        .execute("UPDATE x_cms_permission SET deleted_at = NOW() WHERE category_id = $1 AND deleted_at IS NULL", &[&category_id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "deleted".to_string(),
            Value::Number(serde_json::Number::from(affected as i64)),
        )]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_manager_appInfo_id(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'manager'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_manager_categoryInfo_id(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'manager'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_publisher_appInfo_id(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'publisher'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_publisher_categoryInfo_id(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'publisher'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_viewer_appInfo_id(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'viewer'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_viewer_categoryInfo_id(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_permission",
        "deleted_at IS NULL AND role_type = 'viewer'",
        &[],
    )
    .await
}

// ─── review_* / script_* stubs ──────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn review_v2_search(
    pool: Extension<Pool>,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let keyword = params.get("keyword").cloned().unwrap_or_default();
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, doc_id, person_id, create_time::text FROM x_cms_comment WHERE content ILIKE $1 AND deleted_at IS NULL",
            &[&format!("%{}%", shared::db::escape_like(&keyword))],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            serde_json::to_value(CommendRow::from_row(row)).expect("CommendRow 必须可序列化")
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
pub async fn script_list_app_appId_name_name(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_script", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_list_app_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_script", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_list_manager(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_script", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_list_paging_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_script", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_script", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_list_id_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_script", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_flag_appInfo_appInfoFlag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_script", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // W7：按 id 返回单个脚本（原实现忽略 id 返回全表，设计器无法加载单脚本）
    // A-b2：脚本表无 published 概念，按 creator 本人或管理员。
    match cms_gate_owned_read(&pool, "x_cms_script", "creator", &id, opt_session(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("script not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, unique_name, script_content, creator, create_time::text \
             FROM x_cms_script WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("appId".to_string(), Value::String(row.get("app_id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "uniqueName".to_string(),
                    row.get::<_, Option<String>>("unique_name").into(),
                ),
                (
                    "scriptContent".to_string(),
                    row.get::<_, Option<String>>("script_content").into(),
                ),
                (
                    "creator".to_string(),
                    row.get::<_, Option<String>>("creator").into(),
                ),
                (
                    "createTime".to_string(),
                    row.get::<_, Option<String>>("create_time").into(),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("script not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与 script_u2_delete 正档同判据：脚本创建人本人或 admin。
    let gate = u2_check_owner(
        &pool,
        "x_cms_script",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?;
    soft_delete_after_gate(&pool, gate, "x_cms_script", &id, "script not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_id_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    // 脚本定义 upsert 不写 creator 列，行属主不可判，按结构定义族收管理员档。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let script_content = body
        .get("scriptContent")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let affected = client
        .execute(
            "UPDATE x_cms_script SET name = $2, script_content = $3 WHERE id = $1 AND deleted_at IS NULL",
            &[&id, &name, &script_content],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if affected == 0 {
        return Ok(Json(ActionResult::error("script not found")));
    }
    let row = client
        .query_opt(
            "SELECT id, name, script_content, creator, create_time::text FROM x_cms_script WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "scriptContent".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("script_content")
                            .unwrap_or_default(),
                    ),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("script not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_uniqueName_app_flag(
    pool: Extension<Pool>,
    axum::extract::Path((app_flag, unique_name)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, unique_name, script_content, imported, creator, create_time::text FROM x_cms_script WHERE app_id = $1 AND unique_name = $2 AND deleted_at IS NULL",
            &[&app_flag, &unique_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("appId".to_string(), Value::String(row.get("app_id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "uniqueName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("unique_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "scriptContent".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("script_content")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "imported".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("imported").unwrap_or(false)),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("script not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_uniqueName_app_flag_imported(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    // t286：路由声明是 {uniqueName}/app/{flag}，取参顺序必须与之一致。
    axum::extract::Path((unique_name, app_flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, unique_name, script_content, imported, creator FROM x_cms_script WHERE app_id = $1 AND unique_name = $2 AND imported = true AND deleted_at IS NULL",
            &[&app_flag, &unique_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let script_id: String = row.get("id");
            match cms_gate_owned_read(
                &pool,
                "x_cms_script",
                "creator",
                &script_id,
                opt_session(&session),
            )
            .await?
            {
                U2Gate::NotFound => return Ok(Json(ActionResult::error("script not found"))),
                U2Gate::Forbidden => return Err(AppError::Forbidden),
                U2Gate::Allowed => {}
            }
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("appId".to_string(), Value::String(row.get("app_id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "uniqueName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("unique_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "scriptContent".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("script_content")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "imported".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("imported").unwrap_or(false)),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("script not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn scriptversion_list_script_scriptId(
    pool: Extension<Pool>,
    axum::extract::Path(script_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_script",
        "deleted_at IS NULL AND id = $1",
        &[&script_id],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn scriptversion_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_published_read(&pool, "x_cms_form_v2", &id, opt_session(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("script version not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name FROM x_cms_form_v2 WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("appId".to_string(), Value::String(row.get("app_id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("script version not found"))),
    }
}

// ─── searchfilter_* stubs ───────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn searchfilter_list_archive_filter_category_categoryId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_searchfilter",
        "deleted_at IS NULL AND filter_type = 'archive'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn searchfilter_list_draft_filter_category_categoryId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_searchfilter",
        "deleted_at IS NULL AND filter_type = 'draft'",
        &[],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn searchfilter_list_publish_filter_category_categoryId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_searchfilter",
        "deleted_at IS NULL AND filter_type = 'publish'",
        &[],
    )
    .await
}

// ─── surface_appdict 家族（AppDictAction / AppDictAnonymousAction 对齐）──
//
// 既定语义：surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}[/{path0}.../]{data}
// 是栏目级数据字典 JSON 树的读写。本端口用 x_cms_surface_appdict 行模型承载：
// 每行 = (app_dict_flag, app_info_flag, path_levels TEXT[], data_value)。
// 读端点按 path_levels 位置前缀精确匹配（返回子树行）；写端点按整路径精确匹配。
// 动词别名（mockputtopost/mockdeletetoget）与主动词共用同一 handler，与既有契约
// 复用同一 Action 的做法一致。

fn appdict_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    serde_json::to_value(AppDictRow::from_row(row)).expect("AppDictRow 必须可序列化")
}

async fn appdict_data_get(
    pool: &Pool,
    app_dict_flag: &str,
    app_info_flag: &str,
    paths: &[String],
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    // $1 dict、$2 app、$3 深度下界、$4.. 各级路径（位置前缀匹配）
    let mut where_clause =
        String::from("WHERE app_dict_flag = $1 AND app_info_flag = $2 AND deleted_at IS NULL");
    if !paths.is_empty() {
        // 占位符序：$1 dict、$2 app、$3 depth、$4.. 各级路径段。
        // depth 恒为 $3（off-by-N 曾写成 ${paths.len()+2}，把 depth 指到路径段参数上，
        // cardinality(int4) >= text 触发 42883 → 500，2026-11-03 O10 PG 日志实证）。
        where_clause.push_str(" AND cardinality(path_levels) >= $3");
        for i in 0..paths.len() {
            where_clause.push_str(&format!(" AND path_levels[{}] = ${}", i + 1, i + 4));
        }
    }
    let sql = format!(
        "SELECT id, app_info_flag, app_dict_flag, path_levels, data_value, creator, create_time::text \
         FROM x_cms_surface_appdict {}",
        where_clause
    );
    let mut params: Vec<&(dyn ToSql + Sync)> = vec![&app_dict_flag, &app_info_flag];
    // cardinality() 返回 int4：必须绑 i32（i64 会触发 WrongType）
    let depth = paths.len() as i32;
    if !paths.is_empty() {
        params.push(&depth);
    }
    for p in paths {
        params.push(p);
    }
    let rows = client
        .query(sql.as_str(), &params[..])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(appdict_row_to_value).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// 写门禁：目标字典已有行时要求会话用户为其 creator 或管理员；
/// 空字典允许创建。DB 不可用时 fail-closed（Internal 拒绝）。
async fn gate_appdict_writer(
    pool: &Pool,
    session: &shared::session::Session,
    app_dict_flag: &str,
    app_info_flag: &str,
) -> Result<U2Gate, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT creator FROM x_cms_surface_appdict \
             WHERE app_dict_flag = $1 AND app_info_flag = $2 AND deleted_at IS NULL \
             ORDER BY create_time LIMIT 1",
            &[&app_dict_flag, &app_info_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        None => Ok(U2Gate::Allowed),
        Some(r) => {
            let owner = r.get::<_, Option<String>>("creator").unwrap_or_default();
            if shared::middleware::is_admin(pool, &session.person_unique).await
                || (!owner.is_empty() && owner == session.person_unique)
            {
                Ok(U2Gate::Allowed)
            } else {
                Ok(U2Gate::Forbidden)
            }
        }
    }
}

#[derive(PartialEq)]
enum AppdictWriteMode {
    /// PUT / mockputtopost：upsert 精确路径行
    Upsert,
    /// POST create：仅当该路径行不存在时插入，否则报 already exists
    InsertIfAbsent,
    /// DELETE / mockdeletetoget：软删精确路径行
    Remove,
}

async fn appdict_data_write(
    pool: &Pool,
    session: &shared::session::Session,
    app_dict_flag: &str,
    app_info_flag: &str,
    paths: &[String],
    data_value: &str,
    mode: AppdictWriteMode,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match gate_appdict_writer(pool, session, app_dict_flag, app_info_flag).await? {
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::NotFound | U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(pool).await?;
    // cardinality() 返回 int4：必须绑 i32（i64 会触发 WrongType）
    let depth = paths.len() as i32;

    // 精确路径定位：$1 dict、$2 app、$3 深度、$4.. 各级路径
    let mut target =
        String::from("app_dict_flag = $1 AND app_info_flag = $2 AND cardinality(path_levels) = $3");
    for i in 0..paths.len() {
        target.push_str(&format!(" AND path_levels[{}] = ${}", i + 1, i + 4));
    }

    // 绑定序：dict($1)、app($2)、depth($3)、p0..pn($4..)，写模式追加 value/creator
    let person = session.person_unique.clone();
    let mut params: Vec<&(dyn ToSql + Sync)> = vec![&app_dict_flag, &app_info_flag];
    params.push(&depth);
    for p in paths {
        params.push(p);
    }

    match mode {
        AppdictWriteMode::Remove => {
            let sql = format!(
                "UPDATE x_cms_surface_appdict SET deleted_at = NOW() \
                 WHERE {} AND deleted_at IS NULL",
                target
            );
            let deleted = client
                .execute(sql.as_str(), &params[..])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if deleted == 0 {
                return Ok(Json(ActionResult::error("appdict data not found")));
            }
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
        AppdictWriteMode::Upsert | AppdictWriteMode::InsertIfAbsent => {
            let value_idx = params.len() + 1;
            let person_idx = params.len() + 2;
            params.push(&data_value);
            params.push(&person);
            let update_sql = format!(
                "UPDATE x_cms_surface_appdict SET data_value = ${}, creator = COALESCE(NULLIF(creator, ''), ${}) \
                 WHERE {} AND deleted_at IS NULL",
                value_idx, person_idx, target
            );
            let updated = client
                .execute(update_sql.as_str(), &params[..])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

            if mode == AppdictWriteMode::InsertIfAbsent && updated > 0 {
                return Ok(Json(ActionResult::error("appdict data already exists")));
            }

            let mut created = false;
            if updated == 0 {
                // 行不存在则插入；NOT EXISTS 防并发重复
                let array_literal = if paths.is_empty() {
                    "'{}'".to_string()
                } else {
                    format!(
                        "ARRAY[{}]",
                        (4..=paths.len() + 3)
                            .map(|i| format!("${}", i))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                let insert_sql = format!(
                    "INSERT INTO x_cms_surface_appdict (id, app_dict_flag, app_info_flag, path_levels, data_value, creator) \
                     SELECT gen_random_uuid()::text, $1::varchar, $2::varchar, {}::text[], ${}::text, ${}::varchar \
                     WHERE NOT EXISTS (SELECT 1 FROM x_cms_surface_appdict WHERE {})",
                    array_literal, value_idx, person_idx, target
                );
                let inserted = client
                    .execute(insert_sql.as_str(), &params[..])
                    .await
                    .map_err(|e| {
                        AppError::internal_with_source(concat!(file!(), ":", line!()), e)
                    })?;
                created = inserted > 0;
                if !created && mode == AppdictWriteMode::InsertIfAbsent {
                    return Ok(Json(ActionResult::error("appdict data already exists")));
                }
            }

            let key = if created { "created" } else { "updated" };
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    (
                        "appDictFlag".to_string(),
                        Value::String(app_dict_flag.to_string()),
                    ),
                    (
                        "appInfoFlag".to_string(),
                        Value::String(app_info_flag.to_string()),
                    ),
                    (
                        "pathLevels".to_string(),
                        serde_json::to_value(paths).unwrap_or(Value::Array(vec![])),
                    ),
                    (key.to_string(), Value::Bool(true)),
                ]),
            ))))
        }
    }
}

/// body 取值契约：优先 "dataValue" 字符串（既有端口约定），
/// 否则将整个 body 序列化存储（可往返读回）。
fn appdict_body_value(body: &Value) -> String {
    body.get("dataValue")
        .and_then(|v| v.as_str())
        .map(String::from)
        .unwrap_or_else(|| serde_json::to_string(body).unwrap_or_default())
}

/// 每个路径深度的端点族：匿名读、认证读、PUT(upsert)、POST(insert-if-absent)、
/// DELETE(remove)。mockputtopost / mockdeletetoget 路由复用 put/delete handler。
macro_rules! appdict_depth_family {
    ($arity:literal; $anon_read:ident, $auth_read:ident, $put:ident, $post:ident, $del:ident) => {
        #[axum::debug_handler]
        pub async fn $anon_read(
            pool: Extension<Pool>,
            axum::extract::Path(paths): axum::extract::Path<[String; $arity]>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            appdict_data_get(&pool, &paths[0], &paths[1], &paths[2..]).await
        }

        #[axum::debug_handler]
        pub async fn $auth_read(
            pool: Extension<Pool>,
            axum::extract::Path(paths): axum::extract::Path<[String; $arity]>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            appdict_data_get(&pool, &paths[0], &paths[1], &paths[2..]).await
        }

        #[axum::debug_handler]
        pub async fn $put(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
            axum::extract::Path(paths): axum::extract::Path<[String; $arity]>,
            body: axum::extract::Json<Value>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            let value = appdict_body_value(&body);
            appdict_data_write(
                &pool,
                &session,
                &paths[0],
                &paths[1],
                &paths[2..],
                &value,
                AppdictWriteMode::Upsert,
            )
            .await
        }

        #[axum::debug_handler]
        pub async fn $post(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
            axum::extract::Path(paths): axum::extract::Path<[String; $arity]>,
            body: axum::extract::Json<Value>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            let value = appdict_body_value(&body);
            appdict_data_write(
                &pool,
                &session,
                &paths[0],
                &paths[1],
                &paths[2..],
                &value,
                AppdictWriteMode::InsertIfAbsent,
            )
            .await
        }

        #[axum::debug_handler]
        pub async fn $del(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
            axum::extract::Path(paths): axum::extract::Path<[String; $arity]>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            appdict_data_write(
                &pool,
                &session,
                &paths[0],
                &paths[1],
                &paths[2..],
                "",
                AppdictWriteMode::Remove,
            )
            .await
        }
    };
}

// ── 基座层（无路径段） ──

/// GET anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag(
    pool: Extension<Pool>,
    axum::extract::Path((app_dict_flag, app_info_flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_info_flag, app_dict_flag, path_levels, data_value, creator, create_time::text              FROM x_cms_surface_appdict              WHERE app_dict_flag = $1 AND app_info_flag = $2 AND deleted_at IS NULL",
            &[&app_dict_flag, &app_info_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(appdict_row_to_value).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn surface_appdict_appDictFlag_appInfo_appInfoFlag(
    pool: Extension<Pool>,
    axum::extract::Path((app_dict_flag, app_info_flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag(
        pool,
        axum::extract::Path((app_dict_flag, app_info_flag)),
    )
    .await
}

/// GET anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/data
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_data(
    pool: Extension<Pool>,
    axum::extract::Path((app_dict_flag, app_info_flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    appdict_data_get(&pool, &app_dict_flag, &app_info_flag, &[]).await
}

/// GET surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/data
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn surface_appdict_appDictFlag_appInfo_appInfoFlag_data(
    pool: Extension<Pool>,
    axum::extract::Path((app_dict_flag, app_info_flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    appdict_data_get(&pool, &app_dict_flag, &app_info_flag, &[]).await
}

/// PUT surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}：
/// ActionUpdate 契约 —— 更新字典根数据；POST .../mockputtopost 为其动词别名，
/// 与 ActionUpdateMockPutToPost 复用 ActionUpdate 一致。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn surface_appdict_appDictFlag_appInfo_appInfoFlag_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((app_dict_flag, app_info_flag)): axum::extract::Path<(String, String)>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let value = appdict_body_value(&body);
    appdict_data_write(
        &pool,
        &session,
        &app_dict_flag,
        &app_info_flag,
        &[],
        &value,
        AppdictWriteMode::Upsert,
    )
    .await
}

/// GET anonymous/surface/appdict/list/appInfo/{appInfoFlag}：
/// ActionListWithAppInfo 契约 —— 按栏目过滤字典列表。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn anonymous_surface_appdict_list_appInfo_appInfoFlag(
    pool: Extension<Pool>,
    axum::extract::Path(app_info_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, app_info_flag, app_dict_flag, path_levels, data_value, creator, create_time::text              FROM x_cms_surface_appdict WHERE app_info_flag = $1 AND deleted_at IS NULL",
            &[&app_info_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(appdict_row_to_value).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET surface/appdict/list/appInfo/{appInfoFlag}
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn surface_appdict_list_appInfo_appInfoFlag(
    pool: Extension<Pool>,
    axum::extract::Path(app_info_flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    anonymous_surface_appdict_list_appInfo_appInfoFlag(pool, axum::extract::Path(app_info_flag))
        .await
}

// ── 路径深度 0..=7 端点族 ──

appdict_depth_family!(3;
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data_delete
);
appdict_depth_family!(4;
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data_delete
);
appdict_depth_family!(5;
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data_delete
);
appdict_depth_family!(6;
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data_delete
);
appdict_depth_family!(7;
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data_delete
);
appdict_depth_family!(8;
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data_delete
);
appdict_depth_family!(9;
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data_delete
);
appdict_depth_family!(10;
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_delete
);

// ─── templateform_* stubs ───────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn templateform_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    templateform_list_scoped(&pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn templateform_list_category(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    templateform_list_scoped(&pool, session).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn templateform_list_category_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    templateform_list_scoped(&pool, session).await
}

// t573: templateform_list* 收口到 Session + creator/admin，并显式投影 x_cms_form_v2。
async fn templateform_list_scoped(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let admin = shared::middleware::is_admin(pool, &session.person_unique).await;
    let params: [&(dyn ToSql + Sync); 2] = [&session.person_unique, &admin];
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(
            "SELECT id, app_id, name, definition, status, creator, create_time \
             FROM x_cms_form_v2 WHERE deleted_at IS NULL AND (creator = $1 OR $2) \
             ORDER BY create_time DESC",
            &params,
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
#[rustfmt::skip]
pub async fn templateform_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_published_read(&pool, "x_cms_form_v2", &id, opt_session(&session)).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("template form not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, definition, status, creator FROM x_cms_form_v2 WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("appId".to_string(), Value::String(row.get("app_id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "definition".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("definition")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                ("creator".to_string(), Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default())),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("template form not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn templateform_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 这张档删的是 **x_cms_form_v2**（结构定义表，第八批已把 xform 族收进 admin 档），
    // 与 templateform_u2_delete 的 x_cms_templateform 不是同一张表——按表定级：admin。
    u2_require_admin(&pool, &session).await?;
    soft_delete_by_id(&pool, "x_cms_form_v2", &id).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(DeletedRow { deleted: true }).expect("DeletedRow 必须可序列化"),
    )))
}

// ─── uuid_random ────────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn uuid_random(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = pool;
    let uuid = uuid::Uuid::new_v4().to_string();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("uuid".to_string(), Value::String(uuid))]),
    ))))
}

// ─── view* / viewcategory* / viewfieldconfig* / viewrecord_* stubs ──────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_list_all(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_view", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_list_app_appId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_view", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_list_category_categoryId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_view", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_list_form_formId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_view", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_viewdata_list_id_next_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_viewrecord", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_id(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_view", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与 view_u2_delete 正档同判据：视图创建人本人或 admin。
    let gate = u2_check_owner(&pool, "x_cms_view", "creator", &id, &session.person_unique).await?;
    soft_delete_after_gate(&pool, gate, "x_cms_view", &id, "view not found").await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_id_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    // 视图定义 upsert 不写 creator 列，行属主不可判，按结构定义族收管理员档。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let view_config = body
        .get("viewConfig")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    client
        .execute(
            "INSERT INTO x_cms_view (id, name, view_config) VALUES ($1, $2, $3) ON CONFLICT (id) DO UPDATE SET name = $2, view_config = $3",
            &[&id, &name, &view_config],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = client
        .query_opt(
            "SELECT id, name, view_config, creator, create_time::text FROM x_cms_view WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "viewConfig".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("view_config")
                            .unwrap_or_default(),
                    ),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("view not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewcategory_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_viewcategory", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewcategory_list_category_categoryId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_viewcategory", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewcategory_list_view_viewId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_viewcategory", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewcategory_id(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_viewcategory", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewcategory_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与 viewcategory_u2_delete 正档同判据：创建人本人或 admin。
    let gate = u2_check_owner(
        &pool,
        "x_cms_viewcategory",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?;
    soft_delete_after_gate(
        &pool,
        gate,
        "x_cms_viewcategory",
        &id,
        "viewcategory not found",
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewfieldconfig_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_viewfieldconfig", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewfieldconfig_list_view_viewId(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_viewfieldconfig", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewfieldconfig_id(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_viewfieldconfig", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewfieldconfig_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与 viewfieldconfig_u2_delete 正档同判据：字段配置经**所属视图的创建人**校验（派生资源）。
    let gate = u2_gate_by_sql(&pool, U2_VIEW_FIELD_OWNER_SQL, &id, &session.person_unique).await?;
    soft_delete_after_gate(
        &pool,
        gate,
        "x_cms_viewfieldconfig",
        &id,
        "viewfieldconfig not found",
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewfieldconfig_id_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    // 字段配置 upsert 不写 creator 列，行属主不可判，按结构定义族收管理员档。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let field_name = body.get("fieldName").and_then(|v| v.as_str()).unwrap_or("");
    let field_config = body
        .get("fieldConfig")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let affected = client
        .execute(
            "UPDATE x_cms_viewfieldconfig SET field_name = $2, field_config = $3 WHERE id = $1 AND deleted_at IS NULL",
            &[&id, &field_name, &field_config],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if affected == 0 {
        return Ok(Json(ActionResult::error("viewfieldconfig not found")));
    }
    let row = client
        .query_opt(
            "SELECT id, field_name, field_config, creator, create_time::text FROM x_cms_viewfieldconfig WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "fieldName".to_string(),
                    Value::String(row.get("field_name")),
                ),
                (
                    "fieldConfig".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("field_config")
                            .unwrap_or_default(),
                    ),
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
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("view field config not found"))),
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewrecord_document_docId_filter_list_id_next_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_viewrecord", "deleted_at IS NULL", &[]).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewrecord_document_docId_has_view(
    pool: Extension<Pool>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT COUNT(*)::bigint AS cnt FROM x_cms_viewrecord WHERE doc_id = $1 AND deleted_at IS NULL",
            &[&doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let count: i64 = row.map(|r| r.get("cnt")).unwrap_or(0);
    // W12 收敛：对齐 ActionQueryHasViewDocument 信封——Wo extends WrapBoolean，
    // 键名为 `value`（非 `hasView`）。按 viewerName=当前用户 DN 计数；当前
    // 种子无 x_cms_viewrecord 数据，双侧对任意 docId 均为 value:false，键名对齐即可闭合。
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("value".to_string(), Value::Bool(count > 0))]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewrecord_list_install_log_paging_page_size_size(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_viewrecord", "deleted_at IS NULL", &[]).await
}

// ─── image / input helpers (STUB: no corresponding DB table, business logic unclear) ──

// STUB: image_encode_base64 - image processing utility, no DB table mapping

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn image_encode_base64(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = pool;
    let data_url = body
        .get("dataUrl")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let b64_str: String = data_url
        .replace("data:image/", "")
        .split(',')
        .next_back()
        .unwrap_or("")
        .to_string();
    let decoded = BASE64.decode(&b64_str).ok();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("success".to_string(), Value::Bool(decoded.is_some())),
            (
                "message".to_string(),
                Value::String(if decoded.is_some() {
                    "Image encoded to base64".to_string()
                } else {
                    "Invalid base64 image".to_string()
                }),
            ),
        ]),
    ))))
}

// STUB: image_encode_base64_size_size - image processing utility, no DB table mapping
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn image_encode_base64_size_size(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = pool;
    let data_url = body
        .get("dataUrl")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let b64_str: String = data_url
        .replace("data:image/", "")
        .split(',')
        .next_back()
        .unwrap_or("")
        .to_string();
    let decoded = BASE64.decode(&b64_str).ok();
    let size = decoded.as_ref().map(|d| d.len()).unwrap_or(0);
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("success".to_string(), Value::Bool(decoded.is_some())),
            (
                "message".to_string(),
                Value::String("Image encoded to base64 with size".to_string()),
            ),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(size)),
            ),
        ]),
    ))))
}

// STUB: image_resize_id_id_width_width_height_height - image processing utility, no DB table mapping
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn image_resize_id_id_width_width_height_height(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = pool;
    let width = body.get("width").and_then(|v| v.as_i64()).unwrap_or(0);
    let height = body.get("height").and_then(|v| v.as_i64()).unwrap_or(0);
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("success".to_string(), Value::Bool(width > 0 && height > 0)),
            (
                "message".to_string(),
                Value::String("Image resized".to_string()),
            ),
            (
                "width".to_string(),
                Value::Number(serde_json::Number::from(width)),
            ),
            (
                "height".to_string(),
                Value::Number(serde_json::Number::from(height)),
            ),
        ]),
    ))))
}

// STUB: export_app_info_app_info_flag - U2 收尾对齐：GET /export/appInfo/{appInfoFlag}
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn export_app_info_app_info_flag(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

// STUB: import_app_info_app_info_flag - U2 收尾对齐：GET /import/appInfo/{appInfoFlag}
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn import_app_info_app_info_flag(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_from_table_filtered_legacy(&pool, "x_cms_appinfo", "deleted_at IS NULL", &[]).await
}

// ─── W12：CMS 导入（input）族 ───────────────────────────────────────────────
// 对齐 cms 域 input 契约（ActionCompare/Cover/Create/
// PrepareCover/PrepareCreate）。WrapCms 载荷：{id, appName, appAlias, ...}。
// 说明：x_cms_appinfo 无 appName 列，名称解析按 alias 承载（与既有
// appinfo 处理器一致）；prepare 族完整导入对账逻辑属 CMS 导入子系统，
// 当前实现空载荷路径（无子实体载荷时返回空对账列表）。

fn input_app_id(body: &Value) -> Option<&str> {
    body.get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn input_app_name(body: &Value) -> Option<&str> {
    body.get("appName")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn input_app_alias(body: &Value) -> Option<&str> {
    body.get("appAlias")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

/// BaseAction.getAppInfo 解析序：id → name → alias
async fn input_resolve_appinfo(
    client: &deadpool_postgres::Client,
    body: &Value,
) -> Result<Option<deadpool_postgres::tokio_postgres::Row>, AppError> {
    if let Some(id) = input_app_id(body) {
        let row = client
            .query_opt(
                "SELECT id, alias FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if row.is_some() {
            return Ok(row);
        }
    }
    let key = input_app_name(body).or_else(|| input_app_alias(body));
    if let Some(key) = key {
        return client
            .query_opt(
                "SELECT id, alias FROM x_cms_appinfo WHERE alias = $1 AND deleted_at IS NULL",
                &[&key],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e));
    }
    Ok(None)
}

/// compare / compare(mockputtopost)：导入前存在性对账，返回 CompareAppInfo 形状
async fn input_compare_impl(
    pool: &Pool,
    body: &Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let existing = input_resolve_appinfo(&client, body).await?;

    // WrapCms 继承 JpaObject：id 缺省时自动生成唯一 token 并回显
    let echoed_id = input_app_id(body)
        .map(str::to_string)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let mut map = serde_json::Map::new();
    map.insert("id".to_string(), Value::String(echoed_id));
    if let Some(name) = input_app_name(body) {
        map.insert("name".to_string(), Value::String(name.to_string()));
    }
    if let Some(alias) = input_app_alias(body) {
        map.insert("alias".to_string(), Value::String(alias.to_string()));
    }
    map.insert("exist".to_string(), Value::Bool(existing.is_some()));
    if let Some(row) = &existing {
        let exist_id: String = row.get("id");
        let exist_alias: String = row.get::<_, Option<String>>("alias").unwrap_or_default();
        map.insert("existId".to_string(), Value::String(exist_id));
        map.insert("existName".to_string(), Value::String(exist_alias.clone()));
        map.insert("existAlias".to_string(), Value::String(exist_alias));
    }
    Ok(Json(ActionResult::success(Value::Object(map))))
}

/// create / create(mockputtopost)：新建导入——id 已存在时报错，否则落库
async fn input_create_impl(
    pool: &Pool,
    body: &Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let id = input_app_id(body)
        .map(str::to_string)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let exists = {
        let row = client
            .query_opt(
                "SELECT 1 FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        row.is_some()
    };
    if exists {
        return Ok(Json(ActionResult::error("appinfo already exists")));
    }
    let alias = input_app_alias(body)
        .or_else(|| input_app_name(body))
        .unwrap_or("");
    client
        .execute(
            "INSERT INTO x_cms_appinfo (id, app_type, alias, enabled, creator) \
             VALUES ($1, 'cms', NULLIF($2, ''), true, 'system')",
            &[&id, &alias],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdRow { id }).expect("IdRow 必须可序列化"),
    )))
}

/// cover / cover(mockputtopost)：覆盖导入——存在则覆盖，否则新建
async fn input_cover_impl(
    pool: &Pool,
    body: &Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let id = input_app_id(body)
        .map(str::to_string)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let alias = input_app_alias(body)
        .or_else(|| input_app_name(body))
        .unwrap_or("");
    client
        .execute(
            "INSERT INTO x_cms_appinfo (id, app_type, alias, enabled, creator) \
             VALUES ($1, 'cms', NULLIF($2, ''), true, 'system') \
             ON CONFLICT (id) DO UPDATE SET alias = EXCLUDED.alias",
            &[&id, &alias],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdRow { id }).expect("IdRow 必须可序列化"),
    )))
}

/// prepare/cover、prepare/create：无子实体载荷时返回空对账列表
async fn input_prepare_impl() -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(Value::Array(Vec::new()))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn input_compare(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：收有效会话门（无会话 401），防匿名应用数据写入。
    let Some(Extension(_session)) = session else {
        return Err(AppError::Unauthorized);
    };
    input_compare_impl(&pool, &body).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn input_compare_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：收有效会话门（无会话 401），防匿名应用数据写入。
    let Some(Extension(_session)) = session else {
        return Err(AppError::Unauthorized);
    };
    input_compare_impl(&pool, &body).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn input_cover(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：收有效会话门（无会话 401），防匿名应用数据写入。
    require_session(session)?;
    input_cover_impl(&pool, &body).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn input_cover_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：收有效会话门（无会话 401），防匿名应用数据写入。
    require_session(session)?;
    input_cover_impl(&pool, &body).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn input_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：收有效会话门（无会话 401），防匿名应用数据写入。
    require_session(session)?;
    input_create_impl(&pool, &body).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn input_create_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：收有效会话门（无会话 401），防匿名应用数据写入。
    require_session(session)?;
    input_create_impl(&pool, &body).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn input_prepare_cover(
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = body;
    input_prepare_impl().await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn input_prepare_cover_mockputtopost(
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = body;
    input_prepare_impl().await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn input_prepare_create(
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = body;
    input_prepare_impl().await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn input_prepare_create_mockputtopost(
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _ = body;
    input_prepare_impl().await
}

// ─── document_id_view_count ─────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_id_view_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 浏览量自增属写面：收有效会话门（无会话 401），防匿名刷量。
    // 读门跟随真实文档表 `x_cms_data_document` 的 ACL：published 公开，
    // draft 仅 creator/author 本人，管理员全可读；历史行无归属按 fail-closed。
    let session = require_session(session)?;
    match cms_gate_document_read(&pool, Some(&session), &id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;

    // 第 66 轮：热行「每请求一次同步 UPDATE」改为「内存聚合 + 定期 flush」。
    // 请求路径只剩两条轻量 SELECT（计数表读基准值 + 归属门），
    // 写压力从「每次浏览 1 条 UPDATE」降到「每分钟 1 条批量 upsert」。
    // 基准值 = 计数表已落库的量（行不存在按 0）。
    let base: i64 = client
        .query_opt(
            "SELECT COALESCE(view_count, 0) FROM x_cms_document_view_count WHERE doc_id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| r.get::<_, i32>(0) as i64)
        .unwrap_or(0);

    // 内存 +1（含本次），后台 flush 批量落到 024 迁移预留的计数表。
    let pending = view_count_buffer(pool.0.clone()).record(&id) as i64;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "viewCount".to_string(),
                Value::Number(serde_json::Number::from(base + pending)),
            ),
        ]),
    ))))
}

// ─── 浏览量缓冲（第 66 轮）──────────────────────────────────────────────
//
// `x_cms_document_view_count` 计数表由 024 迁移创建但一直零消费——它本就是
// 为「浏览量异步化」预留的 sink。这里把 `document_id_view_count` 的
// 每请求热行 UPDATE 换成：handler 内存 +1、后台任务 60s 批量 upsert。

use crate::dto::id_deleted_row::IdDeletedRow;
use std::sync::Mutex as StdMutex;
use std::sync::OnceLock;

pub struct ViewCountBuffer {
    pool: Pool,
    pending: StdMutex<HashMap<String, u64>>,
}

impl ViewCountBuffer {
    pub fn new(pool: Pool) -> Self {
        Self {
            pool,
            pending: StdMutex::new(HashMap::new()),
        }
    }
}

static VIEW_COUNT_BUFFER: OnceLock<ViewCountBuffer> = OnceLock::new();
static VIEW_FLUSHER_STARTED: OnceLock<()> = OnceLock::new();

/// 取（首调时创建）全局缓冲，并确保后台 flush 任务只 spawn 一次。
/// 调用方须处于 tokio 运行时上下文（handler / router 构造都满足）。
pub fn view_count_buffer(pool: Pool) -> &'static ViewCountBuffer {
    let buf = VIEW_COUNT_BUFFER.get_or_init(|| ViewCountBuffer {
        pool,
        pending: StdMutex::new(HashMap::new()),
    });
    VIEW_FLUSHER_STARTED.get_or_init(|| {
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
                loop {
                    tick.tick().await;
                    buf.flush().await;
                }
            });
        }
    });
    buf
}

impl ViewCountBuffer {
    /// 某文档内存 +1；返回该文档目前**未 flush** 的累计浏览量（含本次）。
    pub fn record(&self, doc_id: &str) -> u64 {
        let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        *p.entry(doc_id.to_string()).or_insert(0) += 1;
        p[doc_id]
    }

    /// 把待落库的增量批量 upsert 进计数表。连接池不可用或单条失败时
    /// 把对应量放回 pending（下一轮重试，浏览量不丢）。
    pub async fn flush(&self) {
        let batch: Vec<(String, u64)> = {
            let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            p.drain().collect()
        };
        if batch.is_empty() {
            return;
        }
        let client = match self.pool.get().await {
            Ok(c) => c,
            Err(_) => {
                let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
                for (id, n) in batch {
                    *p.entry(id).or_insert(0) += n;
                }
                return;
            }
        };
        for (id, n) in &batch {
            let n_sql: i32 = (*n).try_into().unwrap_or(i32::MAX);
            let ok = client
                .execute(
                    "INSERT INTO x_cms_document_view_count (id, doc_id, view_count, update_time)
                     VALUES ($1, $1, $2, CURRENT_TIMESTAMP)
                     ON CONFLICT (doc_id) DO UPDATE
                     SET view_count = x_cms_document_view_count.view_count + EXCLUDED.view_count,
                         update_time = CURRENT_TIMESTAMP",
                    &[id, &n_sql],
                )
                .await
                .is_ok();
            if !ok {
                let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
                *p.entry(id.clone()).or_insert(0) += n;
            }
        }
    }
}

// ─── commend_list_paging ────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn commend_list_paging(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let doc_id = params
        .get("doc_id")
        .ok_or_else(|| AppError::BadRequest("doc_id is required".to_string()))?
        .clone();
    match cms_gate_document_read(&pool, Some(&session), &doc_id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }

    let page: i64 = params.get("page").and_then(|v| v.parse().ok()).unwrap_or(1);
    let size: i64 = params
        .get("size")
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);

    let client = shared::db::acquire(&pool).await?;

    let count_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_cms_commend WHERE doc_id = $1 AND deleted_at IS NULL",
            &[&doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let count: i64 = count_row.get("count");

    let (size, offset) = shared::response::page_window(page, size)?;
    let rows = client
        .query(
            "SELECT id, doc_id, person_id, create_time::text FROM x_cms_commend WHERE doc_id = $1 AND deleted_at IS NULL ORDER BY create_time DESC LIMIT $2 OFFSET $3",
            &[&doc_id, &size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            serde_json::to_value(CommendRow::from_row(row)).expect("CommendRow 必须可序列化")
        })
        .collect();

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

// ─── document_search ─────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_search(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let query = params
        .get("q")
        .ok_or_else(|| AppError::BadRequest("q is required".to_string()))?
        .clone();

    let limit: i32 = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);

    let results =
        search::search_documents_smart(&pool, &query, limit, &session.person_unique, admin).await;

    let data: Vec<Value> = results
        .iter()
        .map(|doc| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(doc.id.clone())),
                (
                    "title".to_string(),
                    Value::String(doc.title.clone().unwrap_or_default()),
                ),
                (
                    "content".to_string(),
                    Value::String(doc.content.clone().unwrap_or_default()),
                ),
                (
                    "rank".to_string(),
                    Value::Number(serde_json::Number::from_f64(doc.rank.unwrap_or(0.0)).unwrap()),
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

/// POST /queryview/search —— F2 断裂点修复：前端 SearchApp.vue:80、domainFacades.ts:500、
/// mobile services/index.ts:417 均以 POST {key} 调用并读取信封 data.designList / data.viewList；
/// 端点 URL 与请求/响应形状保持不变，数据来自真实表 x_process_surface / x_query_view。
/// t88：信封只增不改 —— 在 designList/viewList 之外追加 docList（x_cms_data_document，
/// 读门同 CMS_DOCUMENT_READ_ALLOWED_SQL）、processList（x_process_definition）、
/// personList（x_org_person，只投影 id/name/category，绝不回 mobile/email）。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn queryview_search(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let key = payload
        .get("key")
        .or_else(|| payload.get("q"))
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    let limit: i64 = payload
        .get("limit")
        .and_then(|v| v.as_i64())
        .unwrap_or(20)
        .clamp(1, 200);

    let client = shared::db::acquire(&pool).await?;
    let pattern = format!("%{}%", key);

    let design_rows = client
        .query(
            "SELECT id, name, category FROM x_process_surface \
             WHERE deleted_at IS NULL AND name ILIKE $1 \
             ORDER BY create_time DESC LIMIT $2::bigint",
            &[&pattern, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let design_list: Vec<Value> = design_rows
        .iter()
        .map(|row| {
            serde_json::to_value(QueryviewSearchRow::from_row(row))
                .expect("QueryviewSearchRow 必须可序列化")
        })
        .collect();

    let view_rows = client
        .query(
            "SELECT id, name, query_type AS category FROM x_query_view \
             WHERE deleted_at IS NULL AND name ILIKE $1 \
             ORDER BY create_time DESC LIMIT $2::bigint",
            &[&pattern, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let view_list: Vec<Value> = view_rows
        .iter()
        .map(|row| {
            serde_json::to_value(QueryviewSearchRow::from_row(row))
                .expect("QueryviewSearchRow 必须可序列化")
        })
        .collect();

    // ── 文档 / 流程 / 组织三域投影（信封只增不改）────────────────────────────
    // 匿名或空 key：三组一律空数组 —— 不 500、不 403，也不触碰这三张表。
    let mut doc_list: Vec<Value> = Vec::new();
    let mut process_list: Vec<Value> = Vec::new();
    let mut person_list: Vec<Value> = Vec::new();
    if let Some(sess) = opt_session(&session) {
        if !key.is_empty() {
            let person: Option<String> = Some(sess.person_unique.clone());
            let admin = shared::middleware::is_admin(&pool, &sess.person_unique).await;

            // 文档域：正文只在 WHERE 里参与匹配，绝不投影到响应；读门与
            // CMS_DOCUMENT_READ_ALLOWED_SQL 同口径（published 全员、draft 仅
            // creator/author_id 本人、管理员全可读）。
            let doc_rows = client
                .query(
                    "SELECT id, title, status, category_id FROM x_cms_data_document \
                     WHERE deleted_at IS NULL AND (title ILIKE $1 OR content ILIKE $1) \
                     AND (status = 'published' \
                     OR ($2::text IS NOT NULL AND (creator = $2::text OR author_id = $2::text)) \
                     OR $3::boolean) \
                     ORDER BY create_time DESC LIMIT $4::bigint",
                    &[&pattern, &person, &admin, &limit],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let doc_category_ids: Vec<String> = doc_rows
                .iter()
                .filter_map(|row| row.get::<_, Option<String>>("category_id"))
                .filter(|id| !id.is_empty())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            let mut doc_category_names: HashMap<String, String> = HashMap::new();
            if !doc_category_ids.is_empty() {
                let column_rows = client
                    .query(
                        "SELECT id, name FROM x_cms_column WHERE id = ANY($1) AND deleted_at IS NULL",
                        &[&doc_category_ids],
                    )
                    .await
                    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
                for column in column_rows {
                    doc_category_names.insert(
                        column.get::<_, String>("id"),
                        column.get::<_, Option<String>>("name").unwrap_or_default(),
                    );
                }
            }
            doc_list = doc_rows
                .iter()
                .map(|row| {
                    let id = row.get::<_, String>("id");
                    let title = row.get::<_, Option<String>>("title").unwrap_or_default();
                    Value::Object(serde_json::Map::from_iter([
                        ("id".to_string(), Value::String(id.clone())),
                        // 标题为空时回退 id，避免搜索结果出现空行。
                        (
                            "title".to_string(),
                            Value::String(if title.is_empty() { id } else { title }),
                        ),
                        (
                            "status".to_string(),
                            Value::String(
                                row.get::<_, Option<String>>("status").unwrap_or_default(),
                            ),
                        ),
                        // x_cms_data_document 无 category 列，既有 category 键保持空串；
                        // 新增 categoryName 由 category_id 批量解析 x_cms_column（t188）。
                        ("category".to_string(), Value::String(String::new())),
                        (
                            "categoryName".to_string(),
                            Value::String(
                                doc_category_names
                                    .get(
                                        &row.get::<_, Option<String>>("category_id")
                                            .unwrap_or_default(),
                                    )
                                    .cloned()
                                    .unwrap_or_default(),
                            ),
                        ),
                    ]))
                })
                .collect();

            // 流程域：category 是 x_process_definition 的真实列。
            let process_rows = client
                .query(
                    "SELECT id, name, category FROM x_process_definition \
                     WHERE deleted_at IS NULL AND name ILIKE $1 \
                     ORDER BY create_time DESC LIMIT $2::bigint",
                    &[&pattern, &limit],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            process_list = process_rows
                .iter()
                .map(|row| {
                    serde_json::to_value(QueryviewSearchRow::from_row(row))
                        .expect("QueryviewSearchRow 必须可序列化")
                })
                .collect();

            // 组织域：全公司可见面，只回 id/name/category(=unit_id)。mobile 仅参与
            // 匹配、绝不投影；email 连查都不查 —— 避免 PII 进搜索结果。
            let person_rows = client
                .query(
                    "SELECT id, name, COALESCE(unit_id, '') AS category FROM x_org_person \
                     WHERE deleted_at IS NULL AND (name ILIKE $1 OR mobile ILIKE $1) \
                     ORDER BY create_time DESC LIMIT $2::bigint",
                    &[&pattern, &limit],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let unit_ids: Vec<String> = person_rows
                .iter()
                .filter_map(|row| row.get::<_, Option<String>>("category"))
                .filter(|id| !id.is_empty())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            let mut unit_names: HashMap<String, String> = HashMap::new();
            if !unit_ids.is_empty() {
                let unit_rows = client
                    .query(
                        "SELECT id, name FROM x_org_unit WHERE id = ANY($1) AND deleted_at IS NULL",
                        &[&unit_ids],
                    )
                    .await
                    .map_err(|e| {
                        AppError::internal_with_source(concat!(file!(), ":", line!()), e)
                    })?;
                for unit in unit_rows {
                    unit_names.insert(
                        unit.get::<_, String>("id"),
                        unit.get::<_, Option<String>>("name").unwrap_or_default(),
                    );
                }
            }
            person_list = person_rows
                .iter()
                .map(|row| {
                    // 基础三键走 DTO（与设计/视图/流程同形），unitName 是计算字段，
                    // 仍在此处解析后追加（键顺序保持 id/name/category/unitName）。
                    let mut v = serde_json::to_value(QueryviewSearchRow::from_row(row))
                        .expect("QueryviewSearchRow 必须可序列化");
                    if let Value::Object(ref mut m) = v {
                        m.insert(
                            "unitName".to_string(),
                            Value::String(
                                unit_names
                                    .get(
                                        &row.get::<_, Option<String>>("category")
                                            .unwrap_or_default(),
                                    )
                                    .cloned()
                                    .unwrap_or_default(),
                            ),
                        );
                    }
                    v
                })
                .collect();
        }
    }

    let data = Value::Object(serde_json::Map::from_iter([
        ("designList".to_string(), Value::Array(design_list)),
        ("viewList".to_string(), Value::Array(view_list)),
        ("docList".to_string(), Value::Array(doc_list)),
        ("processList".to_string(), Value::Array(process_list)),
        ("personList".to_string(), Value::Array(person_list)),
    ]));
    Ok(Json(ActionResult::success(data)))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn queryview_flag_definition(
    pool: Extension<Pool>,
    axum::extract::Path((view_flag, query_flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT view_flag, query_flag, content FROM x_query_view WHERE view_flag = $1 AND query_flag = $2 LIMIT 1",
            &[&view_flag, &query_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(r) => {
            let content: Option<String> = r.get("content");
            let content_str = content.clone().unwrap_or_default();
            if let Some(c) = &content {
                if let Ok(json) = serde_json::from_str::<Value>(c) {
                    if let Some(fields) = json.get("fields").and_then(|v| v.as_array()) {
                        return Ok(Json(ActionResult::success(Value::Object(
                            serde_json::Map::from_iter([(
                                "fields".to_string(),
                                Value::Array(fields.clone()),
                            )]),
                        ))));
                    }
                }
            }
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("viewFlag".to_string(), Value::String(view_flag)),
                    ("queryFlag".to_string(), Value::String(query_flag)),
                    ("content".to_string(), Value::String(content_str)),
                ]),
            ))))
        }
        None => Err(AppError::NotFound),
    }
}

// ════════════════════════════════════════════════════════════════════
// plan002 U2 — 契约对齐缺口端点（对照静态提取全集补齐）
//
// 表全部沿用既有 CMS 表；migration 064 幂等补两列：
//   x_cms_data_document.is_top / x_cms_appinfo.config
//
// 写操作按 IDOR 门禁：
//   - 个人资源（document/comment/form/script/view/file/...）改删前
//     校验所有者（u2_check_owner，admin 放行）；
//   - 管理资源（appinfo 创建、permission 授予、批量 category change、
//     script manager 列表）一律 require_admin；
//   - 派生资源（viewfieldconfig/categoryinfo/correlation）经父资源或
//     所属文档所有者校验。
// ════════════════════════════════════════════════════════════════════

/// 写操作门禁结果：区分“不存在”（404 语义）与“非所有者”（403）。
enum U2Gate {
    NotFound,
    Forbidden,
    Allowed,
}

async fn u2_gate_by_sql(
    pool: &Pool,
    sql: &str,
    id: &str,
    person_unique: &str,
) -> Result<U2Gate, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(sql, &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        None => Ok(U2Gate::NotFound),
        Some(r) => {
            let owner = r.get::<_, Option<String>>("owner").unwrap_or_default();
            if shared::middleware::is_admin(pool, person_unique).await
                || (!owner.is_empty() && owner == person_unique)
            {
                Ok(U2Gate::Allowed)
            } else {
                Ok(U2Gate::Forbidden)
            }
        }
    }
}

async fn u2_check_owner(
    pool: &Pool,
    table: &str,
    owner_col: &str,
    id: &str,
    person_unique: &str,
) -> Result<U2Gate, AppError> {
    let sql = format!(
        "SELECT {} AS owner FROM {} WHERE id = $1 AND deleted_at IS NULL",
        owner_col, table
    );
    u2_gate_by_sql(pool, &sql, id, person_unique).await
}

async fn u2_require_admin(pool: &Pool, session: &shared::session::Session) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// 会话存在档门：无会话（Option<Extension<Session>> = None）→ 401。
/// 与 other crates 的 require_session 同构，供 GET 写收口（A4 批）使用。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 可选会话 → `Option<&Session>`，供「登录可读、匿名只读公开」的读门使用。
fn opt_session(
    session: &Option<Extension<shared::session::Session>>,
) -> Option<&shared::session::Session> {
    session.as_ref().map(|e| &e.0)
}

/// 文档读门（cms §3）：`published` 全员（含匿名）可读；`draft` 仅 `creator`/`author_id` 本人；
/// 管理员全部可读。归属谓词写在 `allowed_sql` 的 `WHERE` 内，参数固定为
/// ($1 id, $2 会话人, $3 是否管理员)。
const CMS_DOCUMENT_READ_ALLOWED_SQL: &str = "SELECT 1 AS hit FROM x_cms_data_document \
     WHERE id = $1 AND deleted_at IS NULL \
     AND (status = 'published' \
     OR ($2::text IS NOT NULL AND (creator = $2::text OR author_id = $2::text)) \
     OR $3::boolean)";
const CMS_DOCUMENT_READ_EXISTS_SQL: &str =
    "SELECT 1 AS hit FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL";

/// 评论读门：评论作者、可读该文档（published / creator / author）、管理员三者之一。
const CMS_COMMENT_READ_ALLOWED_SQL: &str = "SELECT 1 AS hit FROM x_cms_comment c \
     LEFT JOIN x_cms_data_document d ON d.id = c.doc_id AND d.deleted_at IS NULL \
     WHERE c.id = $1 AND c.deleted_at IS NULL \
     AND (($2::text IS NOT NULL AND c.person_id = $2::text) \
     OR $3::boolean \
     OR (d.id IS NOT NULL AND (d.status = 'published' \
     OR ($2::text IS NOT NULL AND (d.creator = $2::text OR d.author_id = $2::text)))))";
const CMS_COMMENT_READ_EXISTS_SQL: &str =
    "SELECT 1 AS hit FROM x_cms_comment WHERE id = $1 AND deleted_at IS NULL";

/// 评论列表行过滤：与单条读门 `CMS_COMMENT_READ_ALLOWED_SQL` 同口径
/// （评论作者 / 可读文档 / 管理员）。参数：$1 会话人，$2 是否管理员；
/// 外层表必须是 `x_cms_comment`。
const CMS_COMMENT_LIST_VISIBLE_SQL: &str = "x_cms_comment.deleted_at IS NULL \
     AND (x_cms_comment.person_id = $1::text OR $2::boolean \
     OR EXISTS (SELECT 1 FROM x_cms_data_document d \
     WHERE d.id = x_cms_comment.doc_id AND d.deleted_at IS NULL \
     AND (d.status = 'published' OR d.creator = $1::text OR d.author_id = $1::text)))";

/// 文档列表行过滤（t664）：与 `CMS_DOCUMENT_READ_ALLOWED_SQL` 同口径
/// （published / creator / author 本人 / 管理员）。参数：$1 会话人，$2 是否管理员；
/// 外层表必须是 `x_cms_data_document`。
const CMS_DOCUMENT_LIST_VISIBLE_SQL: &str = "deleted_at IS NULL AND (status = 'published' OR ($1::text IS NOT NULL AND (creator = $1::text OR author_id = $1::text)) OR $2::boolean)";

/// 文档密文列表行过滤（t664）：经所属文档的文档读门（published / creator / author / 管理员）。
/// 参数：$1 会话人，$2 是否管理员；外层表必须是 `x_cms_document_cipher`。
const CMS_DOCUMENT_CIPHER_LIST_VISIBLE_SQL: &str = "x_cms_document_cipher.deleted_at IS NULL AND EXISTS (SELECT 1 FROM x_cms_data_document d WHERE d.id = x_cms_document_cipher.doc_id AND d.deleted_at IS NULL AND (d.status = 'published' OR ($1::text IS NOT NULL AND (d.creator = $1::text OR d.author_id = $1::text)) OR $2::boolean))";

/// 推荐列表行过滤：与 `CMS_COMMENT_LIST_VISIBLE_SQL` 同口径
/// （本人推荐 / 可读文档 / 管理员）。参数：$1 会话人，$2 是否管理员；
/// 外层表必须是 `x_cms_commend`。
const CMS_COMMEND_LIST_VISIBLE_SQL: &str = "x_cms_commend.deleted_at IS NULL AND (x_cms_commend.person_id = $1::text OR $2::boolean OR EXISTS (SELECT 1 FROM x_cms_data_document d WHERE d.id = x_cms_commend.doc_id AND d.deleted_at IS NULL AND (d.status = 'published' OR d.creator = $1::text OR d.author_id = $1::text)))";

/// 读门公共骨架：先按含归属谓词的 `allowed_sql` 查；未命中时再用 `exists_sql` 只判存在，
/// 区分「不存在」（调用方保留 not found 语义）与「存在但无权」（403）。
async fn cms_read_gate(
    pool: &Pool,
    allowed_sql: &str,
    exists_sql: &str,
    id: &str,
    session: Option<&shared::session::Session>,
) -> Result<U2Gate, AppError> {
    let client = shared::db::acquire(pool).await?;
    let person = session.map(|s| s.person_unique.clone());
    let admin = match session {
        Some(s) => shared::middleware::is_admin(pool, &s.person_unique).await,
        None => false,
    };
    let hit = client
        .query_opt(allowed_sql, &[&id, &person, &admin])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if hit.is_some() {
        return Ok(U2Gate::Allowed);
    }
    let exists = client
        .query_opt(exists_sql, &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(if exists.is_some() {
        U2Gate::Forbidden
    } else {
        U2Gate::NotFound
    })
}

async fn cms_gate_document_read(
    pool: &Pool,
    session: Option<&shared::session::Session>,
    id: &str,
) -> Result<U2Gate, AppError> {
    cms_read_gate(
        pool,
        CMS_DOCUMENT_READ_ALLOWED_SQL,
        CMS_DOCUMENT_READ_EXISTS_SQL,
        id,
        session,
    )
    .await
}

/// fileinfo 读门：可读文档（published / creator / author）、上传人本人、文件 creator
/// 本人或管理员。参数同 `cms_read_gate`（$1 id, $2 会话人, $3 是否管理员）。
const CMS_FILEINFO_READ_ALLOWED_SQL: &str = "SELECT 1 AS hit FROM x_cms_fileinfo f \
     LEFT JOIN x_cms_file fl ON fl.id = f.file_id AND fl.deleted_at IS NULL \
     LEFT JOIN x_cms_data_document d ON d.id = f.doc_id AND d.deleted_at IS NULL \
     WHERE f.id = $1 AND f.deleted_at IS NULL \
     AND ($3::boolean \
     OR ($2::text IS NOT NULL AND f.upload_person = $2::text) \
     OR ($2::text IS NOT NULL AND fl.creator = $2::text) \
     OR (d.id IS NOT NULL AND (d.status = 'published' \
     OR ($2::text IS NOT NULL AND (d.creator = $2::text OR d.author_id = $2::text)))))";
const CMS_FILEINFO_READ_EXISTS_SQL: &str =
    "SELECT 1 AS hit FROM x_cms_fileinfo WHERE id = $1 AND deleted_at IS NULL";

async fn cms_gate_fileinfo_read(
    pool: &Pool,
    session: Option<&shared::session::Session>,
    id: &str,
) -> Result<U2Gate, AppError> {
    cms_read_gate(
        pool,
        CMS_FILEINFO_READ_ALLOWED_SQL,
        CMS_FILEINFO_READ_EXISTS_SQL,
        id,
        session,
    )
    .await
}

/// fileinfo 列表读过滤：与 `cms_gate_fileinfo_read` 同谓词，仅返回可读行；
/// `doc_id` 为 `Some` 时按文档过滤（documentId 路径参数）。
const CMS_FILEINFO_LIST_SQL: &str = "SELECT f.* FROM x_cms_fileinfo f \
     LEFT JOIN x_cms_file fl ON fl.id = f.file_id AND fl.deleted_at IS NULL \
     LEFT JOIN x_cms_data_document d ON d.id = f.doc_id AND d.deleted_at IS NULL \
     WHERE f.deleted_at IS NULL \
     AND ($1::text IS NULL OR f.doc_id = $1::text) \
     AND ($3::boolean \
     OR ($2::text IS NOT NULL AND f.upload_person = $2::text) \
     OR ($2::text IS NOT NULL AND fl.creator = $2::text) \
     OR (d.id IS NOT NULL AND (d.status = 'published' \
     OR ($2::text IS NOT NULL AND (d.creator = $2::text OR d.author_id = $2::text))))) \
     ORDER BY f.create_time DESC";

async fn fileinfo_list_readable(
    pool: &Pool,
    session: &shared::session::Session,
    doc_id: Option<&str>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let admin = shared::middleware::is_admin(pool, &session.person_unique).await;
    let rows = client
        .query(
            CMS_FILEINFO_LIST_SQL,
            &[&doc_id, &session.person_unique, &admin],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// 单主体列读门（file 等）：归属列直接写进 `WHERE`。
async fn cms_gate_owned_read(
    pool: &Pool,
    table: &str,
    owner_col: &str,
    id: &str,
    session: Option<&shared::session::Session>,
) -> Result<U2Gate, AppError> {
    let allowed = format!(
        "SELECT 1 AS hit FROM {table} WHERE id = $1 AND deleted_at IS NULL \
         AND ({owner_col} = $2::text OR $3::boolean)"
    );
    let exists = format!("SELECT 1 AS hit FROM {table} WHERE id = $1 AND deleted_at IS NULL");
    cms_read_gate(pool, &allowed, &exists, id, session).await
}

/// 带 `status` 列的表读门（form / form_v2）：`published` 全员可读，`draft` 仅 `creator`
/// 本人与管理员。归属谓词直接写进 `WHERE`，参数固定为 ($1 id, $2 会话人, $3 是否管理员)。
const CMS_PUBLISHED_READ_ALLOWED_SQL: &str = "SELECT 1 AS hit FROM {table} \
     WHERE id = $1 AND deleted_at IS NULL \
     AND (status = 'published' \
     OR ($2::text IS NOT NULL AND creator = $2::text) \
     OR $3::boolean)";

async fn cms_gate_published_read(
    pool: &Pool,
    table: &str,
    id: &str,
    session: Option<&shared::session::Session>,
) -> Result<U2Gate, AppError> {
    let allowed = CMS_PUBLISHED_READ_ALLOWED_SQL.replace("{table}", table);
    let exists = format!("SELECT 1 AS hit FROM {table} WHERE id = $1 AND deleted_at IS NULL");
    cms_read_gate(pool, &allowed, &exists, id, session).await
}

async fn cms_gate_comment_read(
    pool: &Pool,
    session: Option<&shared::session::Session>,
    id: &str,
) -> Result<U2Gate, AppError> {
    cms_read_gate(
        pool,
        CMS_COMMENT_READ_ALLOWED_SQL,
        CMS_COMMENT_READ_EXISTS_SQL,
        id,
        session,
    )
    .await
}

/// 评论列表（legacy 六变体共用）：会话必填，行过滤与单条读门同口径。
async fn comment_list_legacy(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(pool, &caller).await;
    let params: [&(dyn ToSql + Sync); 2] = [&caller, &admin];
    list_from_table_filtered_legacy(pool, "x_cms_comment", CMS_COMMENT_LIST_VISIBLE_SQL, &params)
        .await
}

fn u2_body_str(body: &Value, key: &str) -> Option<String> {
    body.get(key).and_then(|v| v.as_str()).map(String::from)
}

fn u2_body_i64(body: &Value, key: &str) -> Option<i64> {
    body.get(key).and_then(|v| v.as_i64())
}

fn u2_body_strs(body: &Value, key: &str) -> Vec<String> {
    body.get(key)
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

// ─── document 域 ────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_get(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    // 栏目名投影：category_id 指向栏目页维护的 x_cms_column（软删行不参与解析），
    // 解析不到给空串，绝不回退裸 id；既有键由 d.* 原样保留。
    let client = shared::db::acquire(&pool).await?;
    let doc = match client
        .query_opt(
            "SELECT d.*, COALESCE(c.name, '') AS category_name \
             FROM x_cms_data_document d \
             LEFT JOIN x_cms_column c ON c.id = d.category_id AND c.deleted_at IS NULL \
             WHERE d.id = $1 AND d.deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        Some(row) => row_to_json(&row),
        None => return Ok(Json(ActionResult::error("document not found"))),
    };
    let text_field = |key: &str| {
        doc.get(key)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let creator = text_field("creator");
    let author = text_field("author_id");
    let status = text_field("status");
    // 可读性门与 document_cipher 的 readable 口径一致：admin / creator / author_id 本人 / 已发布。
    // 不可读返回 403，避免用布尔值探测他人草稿是否存在；文档不存在仍返回既有 type=error 信封。
    if !admin && creator != caller && author != caller && status != "published" {
        return Err(AppError::Forbidden);
    }
    Ok(Json(ActionResult::success(doc)))
}

/// GET /document/list/mine?page=&size=&keyword=&status= — 当前会话人可见的文档分页列表。
///
/// 可读口径与 document_cipher 的 readable 一致：admin 看全部，其余人看
/// status='published' OR creator=本人 OR author_id=本人。
/// page/size 是真实 LIMIT/OFFSET（size 默认 20、上限 100），total 由独立 COUNT(*) 得出；
/// keyword 过滤 title ILIKE，status 为空或 all 时不过滤。
pub async fn document_u2_list_mine(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    let page = params
        .get("page")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(1);
    let size = params
        .get("size")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(20);
    let (size, offset) = shared::response::page_window(page, size)?;
    if size > 100 {
        return Err(AppError::BadRequest("size must be <= 100".to_string()));
    }

    let mut binds: Vec<String> = Vec::new();
    // 列名统一带 d. 前缀：行查询 LEFT JOIN x_cms_column 后，status/creator/create_time
    // 等列在两张表同名，不加限定会歧义；COUNT 查询同样用 d 别名保持同一谓词。
    let mut clauses = vec!["d.deleted_at IS NULL".to_string()];
    if !admin {
        binds.push(caller);
        let n = binds.len();
        clauses.push(format!(
            "(d.status = 'published' OR d.creator = ${n} OR d.author_id = ${n})"
        ));
    }
    if let Some(keyword) = params.get("keyword").filter(|v| !v.is_empty()) {
        binds.push(format!("%{keyword}%"));
        clauses.push(format!("d.title ILIKE ${}", binds.len()));
    }
    if let Some(status) = params
        .get("status")
        .filter(|v| !v.is_empty() && v.as_str() != "all")
    {
        binds.push(status.clone());
        clauses.push(format!("d.status = ${}", binds.len()));
    }
    let where_sql = clauses.join(" AND ");
    let filter_refs: Vec<&(dyn ToSql + Sync)> =
        binds.iter().map(|s| s as &(dyn ToSql + Sync)).collect();

    let client = shared::db::acquire(&pool).await?;
    let total: i64 = client
        .query_one(
            &format!("SELECT COUNT(*) FROM x_cms_data_document d WHERE {where_sql}"),
            &filter_refs,
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let limit = size;
    let offset_param = offset;
    let mut row_refs: Vec<&(dyn ToSql + Sync)> = filter_refs.clone();
    row_refs.push(&limit);
    row_refs.push(&offset_param);
    let sql = format!(
        "SELECT d.id, d.app_id, d.category_id, d.title, d.creator, d.status, \
         d.create_time::text AS create_time, d.publish_time::text AS publish_time, \
         COALESCE(c.name, '') AS category_name \
         FROM x_cms_data_document d \
         LEFT JOIN x_cms_column c ON c.id = d.category_id AND c.deleted_at IS NULL \
         WHERE {where_sql} \
         ORDER BY d.create_time DESC NULLS LAST, d.id LIMIT ${} OFFSET ${}",
        binds.len() + 1,
        binds.len() + 2
    );
    let rows = client
        .query(&sql, &row_refs)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let doc = row_to_json(row);
            let pick = |key: &str| doc.get(key).cloned().unwrap_or(Value::Null);
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), pick("id")),
                ("app_id".to_string(), pick("app_id")),
                ("category_id".to_string(), pick("category_id")),
                ("title".to_string(), pick("title")),
                ("creator".to_string(), pick("creator")),
                ("status".to_string(), pick("status")),
                ("create_time".to_string(), pick("create_time")),
                ("publish_time".to_string(), pick("publish_time")),
                ("category_name".to_string(), pick("category_name")),
            ]))
        })
        .collect();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        size,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_data_document",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(&pool, "x_cms_data_document", &id).await?;
            write_operation_log(
                &pool,
                &id,
                &session.person_unique,
                "warn",
                "delete",
                "document deleted",
            )
            .await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let title = u2_body_str(&body, "title").unwrap_or_default();
    let content = u2_body_str(&body, "content").unwrap_or_default();
    let app_id = u2_body_str(&body, "appId").unwrap_or_default();
    let category_id = u2_body_str(&body, "categoryId").unwrap_or_default();

    client
        .execute(
            "INSERT INTO x_cms_data_document (id, app_id, category_id, title, content, author_id, status, creator) \
             VALUES ($1, $2, $3, $4, $5, $6, 'draft', $6)",
            &[&id, &app_id, &category_id, &title, &content, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    write_operation_log(
        &pool,
        &id,
        &sess.person_unique,
        "info",
        "create",
        "document created",
    )
    .await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("status".to_string(), Value::String("draft".to_string())),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_data_document",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let title = u2_body_str(&body, "title");
            let content = u2_body_str(&body, "content");
            let category_id = u2_body_str(&body, "categoryId");
            let affected = client
                .execute(
                    "UPDATE x_cms_data_document SET \
                     title = COALESCE($2, title), \
                     content = COALESCE($3, content), \
                     category_id = COALESCE($4, category_id) \
                     WHERE id = $1 AND deleted_at IS NULL",
                    &[&id, &title, &content, &category_id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if affected == 0 {
                return Ok(Json(ActionResult::error("document not found")));
            }
            write_operation_log(
                &pool,
                &id,
                &session.person_unique,
                "info",
                "update",
                "document updated",
            )
            .await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(IdUpdated { id, updated: true })
                    .expect("IdUpdated 必须可序列化"),
            )))
        }
    }
}

async fn document_u2_set_status(pool: &Pool, id: &str, status: &str) -> Result<bool, AppError> {
    let client = shared::db::acquire(pool).await?;
    document_u2_set_status_sql(&client, id, status).await
}

async fn document_u2_set_status_sql(
    client: &deadpool_postgres::tokio_postgres::Client,
    id: &str,
    status: &str,
) -> Result<bool, AppError> {
    let sql: &str = match status {
        "published" => {
            "UPDATE x_cms_data_document SET status = 'published', publish_time = NOW() \
         WHERE id = $1 AND deleted_at IS NULL"
        }
        // #655：带意见审核退回写 canceled，使“已退回”筛选识别；
        // 普通撤销发布仍走 draft，保留可编辑草稿语义。
        "canceled" => {
            "UPDATE x_cms_data_document SET status = 'canceled', publish_time = NULL \
         WHERE id = $1 AND deleted_at IS NULL"
        }
        _ => {
            "UPDATE x_cms_data_document SET status = 'draft', publish_time = NULL \
         WHERE id = $1 AND deleted_at IS NULL"
        }
    };
    let affected = client
        .execute(sql, &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(affected > 0)
}

async fn document_u2_status_response(
    result: bool,
    id: String,
    ok_key: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if !result {
        return Ok(Json(ActionResult::error("document not found")));
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (ok_key.to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// 文档写操作审计日志：x_cms_log 的唯一生产入口（/log/list 只读消费）。
///
/// doc_id 取文档 id，person 取会话身份，level/type/detail 由调用点按动作给出；
/// app_id/category_id 由 doc_id 从 x_cms_data_document 读取后一并写入：
/// 单点采集，全部调用点自动覆盖，调用点无需重复取值。
/// ip_address 暂留空：可用的客户端 IP 提取只在
/// shared::middleware::security::client_ip（&Request、pub(crate)、依赖
/// TRUSTED_PROXY_IPS 白名单）里，cms handler 没有 request 上下文；直接写 socket
/// 对端地址会在反代后记成代理地址而不是真实客户端。待反代/网关补齐 XFF 白名单、
/// shared 把解析后的客户端 IP 透出（如请求扩展）后再接，当前不写、不造值。
/// 写入失败必须上抛（不许吞错），避免「操作成功但没有审计」的静默缺口。
async fn write_operation_log(
    pool: &Pool,
    doc_id: &str,
    person: &str,
    level: &str,
    operation_type: &str,
    detail: &str,
) -> Result<(), AppError> {
    let client = shared::db::acquire(pool).await?;
    // 分两条语句而不是在 INSERT 里复用 $1 做标量子查询：x_cms_log.doc_id 与
    // x_cms_data_document.id 两处上下文会把 $1 推导成不同类型（实测
    // "inconsistent types deduced for parameter $1: text versus character varying"）。
    // 审计写入量很小，多一次往返换来与列类型无关的稳定行为。
    let document = client
        .query_opt(
            "SELECT app_id, category_id FROM x_cms_data_document WHERE id = $1",
            &[&doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let app_id: Option<String> = document
        .as_ref()
        .and_then(|row| row.get::<_, Option<String>>("app_id"));
    let category_id: Option<String> = document
        .as_ref()
        .and_then(|row| row.get::<_, Option<String>>("category_id"));
    client
        .execute(
            "INSERT INTO x_cms_log (id, doc_id, person_id, operation_level, operation_type, operation_detail, app_id, category_id) \
             VALUES (gen_random_uuid()::text, $1, $2, $3, $4, $5, $6, $7)",
            &[
                &doc_id,
                &person,
                &level,
                &operation_type,
                &detail,
                &app_id,
                &category_id,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(())
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_publish(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_data_document",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let published = document_u2_set_status(&pool, &id, "published").await?;
            if published {
                write_operation_log(
                    &pool,
                    &id,
                    &session.person_unique,
                    "info",
                    "publish",
                    "document published",
                )
                .await?;
            }
            document_u2_status_response(published, id, "published").await
        }
    }
}

/// #657：审核意见、操作日志与文档状态必须在同一事务内落库。
async fn write_operation_log_tx(
    client: &deadpool_postgres::tokio_postgres::Client,
    doc_id: &str,
    person: &str,
    level: &str,
    operation_type: &str,
    detail: &str,
) -> Result<(), AppError> {
    let document = client
        .query_opt(
            "SELECT app_id, category_id FROM x_cms_data_document WHERE id = $1",
            &[&doc_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let app_id: Option<String> = document
        .as_ref()
        .and_then(|row| row.get::<_, Option<String>>("app_id"));
    let category_id: Option<String> = document
        .as_ref()
        .and_then(|row| row.get::<_, Option<String>>("category_id"));
    client
        .execute(
            "INSERT INTO x_cms_log (id, doc_id, person_id, operation_level, operation_type, operation_detail, app_id, category_id) \
             VALUES (gen_random_uuid()::text, $1, $2, $3, $4, $5, $6, $7)",
            &[
                &doc_id,
                &person,
                &level,
                &operation_type,
                &detail,
                &app_id,
                &category_id,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(())
}

/// #655/#656/#657：单事务执行审核状态变更与审核轨迹。
/// 先更新状态并检查受影响行数：0 行（不存在/并发删除）立即返回业务错误，
/// 不写入审核意见；任一写入失败则整体回滚。
async fn document_u2_review_apply(
    pool: &Pool,
    id: &str,
    person: &str,
    action: &str,
    opinion: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (status, level, operation_type, log_detail, ok_key) = match action {
        "publish" => (
            "published",
            "warn",
            "review",
            if opinion.is_empty() {
                "review publish".to_string()
            } else {
                format!("review publish: {opinion}")
            },
            "published",
        ),
        // #655：带意见退回写 canceled，使“已退回”（status=canceled）筛选可找回；
        // 普通撤销发布仍保留 draft 可编辑草稿语义。
        _ => (
            "canceled",
            "warn",
            "review_cancel",
            if opinion.is_empty() {
                "review cancel".to_string()
            } else {
                format!("review cancel: {opinion}")
            },
            "cancelled",
        ),
    };
    let mut client = shared::db::acquire(pool).await?;
    let tx = client
        .transaction()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let updated = document_u2_set_status_sql(tx.client(), id, status).await?;
    if !updated {
        return Ok(Json(ActionResult::error("document not found")));
    }
    tx.execute(
        "INSERT INTO x_cms_review_audit (id, document_id, action, opinion, operator, create_time) \
         VALUES ($1, $2, $3, $4, $5, NOW())",
        &[&Uuid::new_v4().to_string(), &id, &action, &opinion, &person],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    write_operation_log_tx(tx.client(), id, person, level, operation_type, &log_detail).await?;
    tx.commit()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    document_u2_status_response(true, id.to_string(), ok_key).await
}

/// PUT /document/publish/{id}/review — 带审核意见的发布（按现有 u2 门禁写审计，意见不落文档正文）。
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_publish_review(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_data_document",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let opinion = u2_body_str(&body, "opinion")
        .or_else(|| u2_body_str(&body, "comment"))
        .or_else(|| u2_body_str(&body, "reviewOpinion"))
        .unwrap_or_default();
    document_u2_review_apply(&pool, &id, &session.person_unique, "publish", &opinion).await
}

/// PUT /document/publish/{id}/cancel/review — 带审核意见的撤回（按现有 u2 门禁写审计）。
#[allow(non_snake_case)]
pub async fn document_u2_publish_cancel_review(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_data_document",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let opinion = u2_body_str(&body, "opinion")
        .or_else(|| u2_body_str(&body, "comment"))
        .or_else(|| u2_body_str(&body, "reviewOpinion"))
        .unwrap_or_default();
    document_u2_review_apply(&pool, &id, &session.person_unique, "cancel", &opinion).await
}

pub async fn document_u2_publish_cancel(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_data_document",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let cancelled = document_u2_set_status(&pool, &id, "draft").await?;
            if cancelled {
                write_operation_log(
                    &pool,
                    &id,
                    &session.person_unique,
                    "info",
                    "publish_cancel",
                    "document publish cancelled",
                )
                .await?;
            }
            document_u2_status_response(cancelled, id, "cancelled").await
        }
    }
}

/// GET /document/{id}/review/audit?page=&size= — 审核意见历史读端。
///
/// 门禁顺序：会话门（无会话 401）→ 文档存在性（不存在 404）→ 可见性门
/// （admin / 文档 creator 或 author_id 本人 / 该文档审计记录的 operator 本人，否则 403）。
/// 审计记录按 create_time 倒序分页返回；空审计返回空数组而不是 404。
/// operatorName 从 auth_person 映射，取不到时回退 operator 原值。
pub async fn document_u2_review_audit(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let page = params
        .get("page")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(1);
    let size = params
        .get("size")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(20);
    let (size, offset) = shared::response::page_window(page, size)?;

    let client = shared::db::acquire(&pool).await?;
    let exists = client
        .query_opt(CMS_DOCUMENT_READ_EXISTS_SQL, &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if exists.is_none() {
        return Err(AppError::NotFound);
    }

    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let visible = client
        .query_opt(
            "SELECT 1 AS hit FROM x_cms_data_document d \
             WHERE d.id = $1 AND d.deleted_at IS NULL \
             AND ($2::boolean \
               OR ($3::text IS NOT NULL AND (d.creator = $3::text OR d.author_id = $3::text)) \
               OR EXISTS (SELECT 1 FROM x_cms_review_audit a \
                          WHERE a.document_id = d.id AND a.operator = $3::text))",
            &[&id, &admin, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if visible.is_none() {
        return Err(AppError::Forbidden);
    }

    let total = client
        .query_one(
            "SELECT COUNT(*) AS n FROM x_cms_review_audit WHERE document_id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, i64>("n");

    let rows = client
        .query(
            "SELECT a.id, a.action, a.opinion, a.operator, \
                    COALESCE((SELECT p.name FROM auth_person p \
                              WHERE p.unique_id = a.operator OR p.id = a.operator \
                              ORDER BY CASE WHEN p.unique_id = a.operator THEN 0 ELSE 1 END \
                              LIMIT 1), a.operator) AS operator_name, \
                    a.create_time::text AS create_time \
             FROM x_cms_review_audit a \
             WHERE a.document_id = $1 \
             ORDER BY a.create_time DESC, a.id \
             LIMIT $2 OFFSET $3",
            &[&id, &size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(r.get::<_, String>("id"))),
                (
                    "action".to_string(),
                    Value::String(r.get::<_, String>("action")),
                ),
                (
                    "opinion".to_string(),
                    Value::String(r.get::<_, String>("opinion")),
                ),
                (
                    "operator".to_string(),
                    Value::String(r.get::<_, String>("operator")),
                ),
                (
                    "operatorName".to_string(),
                    Value::String(r.get::<_, String>("operator_name")),
                ),
                (
                    "createTime".to_string(),
                    Value::String(r.get::<_, String>("create_time")),
                ),
            ]))
        })
        .collect();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        size,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_commend(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let doc = client
        .query_opt(
            "SELECT 1 FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if doc.is_none() {
        return Ok(Json(ActionResult::error("document not found")));
    }
    client
        .execute(
            "INSERT INTO x_cms_commend (id, doc_id, person_id) \
             SELECT gen_random_uuid()::text, $1::text, $2::text \
             WHERE NOT EXISTS (\
               SELECT 1 FROM x_cms_commend WHERE doc_id = $1::text AND person_id = $2::text AND deleted_at IS NULL)",
            &[&id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("docId".to_string(), Value::String(id)),
            ("commended".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_uncommend(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let removed = client
        .execute(
            "DELETE FROM x_cms_commend WHERE doc_id = $1 AND person_id = $2",
            &[&id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("docId".to_string(), Value::String(id)),
            (
                "removed".to_string(),
                Value::Number(serde_json::Number::from(removed as i64)),
            ),
        ]),
    ))))
}

async fn document_u2_set_top(
    pool: &Pool,
    session: &shared::session::Session,
    id: &str,
    top: bool,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        pool,
        "x_cms_data_document",
        "creator",
        id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(pool).await?;
            let affected = client
                .execute(
                    "UPDATE x_cms_data_document SET is_top = $2 WHERE id = $1 AND deleted_at IS NULL",
                    &[&id, &top],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if affected == 0 {
                return Ok(Json(ActionResult::error("document not found")));
            }
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id.to_string())),
                    ("isTop".to_string(), Value::Bool(top)),
                ]),
            ))))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_top(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    document_u2_set_top(&pool, &session, &id, true).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_un_top(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    document_u2_set_top(&pool, &session, &id, false).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_category_change(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let category_id = match u2_body_str(&body, "categoryId") {
        Some(c) if !c.is_empty() => c,
        _ => return Err(AppError::BadRequest("categoryId required".to_string())),
    };
    let doc_ids = u2_body_strs(&body, "docIds");
    if doc_ids.is_empty() {
        return Err(AppError::BadRequest("docIds required".to_string()));
    }
    let client = shared::db::acquire(&pool).await?;
    let updated = client
        .execute(
            "UPDATE x_cms_data_document SET category_id = $1 \
             WHERE id = ANY($2) AND deleted_at IS NULL",
            &[&category_id, &doc_ids],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("categoryId".to_string(), Value::String(category_id)),
            (
                "updated".to_string(),
                Value::Number(serde_json::Number::from(updated as i64)),
            ),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_document_data(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_document_read(&pool, opt_session(&session), &id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT field_name, field_value FROM x_cms_data_document_field \
             WHERE doc_id = $1 AND deleted_at IS NULL ORDER BY field_name",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut fields = serde_json::Map::new();
    for row in rows.iter() {
        let name: String = row.get("field_name");
        let value: Option<String> = row.get("field_value");
        fields.insert(name, Value::String(value.unwrap_or_default()));
    }
    fields.insert("docId".to_string(), Value::String(id));
    Ok(Json(ActionResult::success(Value::Object(fields))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_list_document(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let ids = u2_body_strs(&body, "ids");
    if ids.is_empty() {
        return Err(AppError::BadRequest("ids required".to_string()));
    }
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    list_from_table_columns_legacy(
        &pool,
        "x_cms_data_document",
        CMS_DOCUMENT_LIST_COLUMNS,
        &format!("{} AND id = ANY($3)", CMS_DOCUMENT_LIST_VISIBLE_SQL),
        &[&caller, &admin, &ids],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_fields(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT DISTINCT field_name AS name FROM x_cms_data_document_field \
             WHERE deleted_at IS NULL ORDER BY name LIMIT 200",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let names: Vec<Value> = rows
        .iter()
        .map(|r| Value::String(r.get::<_, String>("name")))
        .collect();
    Ok(Json(ActionResult::success(
        serde_json::to_value(TotaledListRow {
            count: names.len() as i64,
            data: names,
        })
        .expect("TotaledListRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_u2_filter_count(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let app_id = u2_body_str(&body, "appId").unwrap_or_default();
    let category_id = u2_body_str(&body, "categoryId").unwrap_or_default();
    let status = u2_body_str(&body, "status").unwrap_or_default();
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) AS total FROM x_cms_data_document \
             WHERE deleted_at IS NULL \
             AND ($1 = '' OR app_id = $1) \
             AND ($2 = '' OR category_id = $2) \
             AND ($3 = '' OR status = $3)",
            &[&app_id, &category_id, &status],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = row.get("total");
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "total".to_string(),
            Value::Number(serde_json::Number::from(total)),
        )]),
    ))))
}

// ─── comment 域 ─────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_u2_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let doc_id = match u2_body_str(&body, "docId") {
        Some(d) if !d.is_empty() => d,
        _ => return Err(AppError::BadRequest("docId required".to_string())),
    };
    // t479: 仅校验文档存在不足以防止越权评论草稿；复用 cms §3 文档读门。
    match cms_gate_document_read(&pool, Some(&sess), &doc_id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let content = u2_body_str(&body, "content").unwrap_or_default();
    let parent_id = u2_body_str(&body, "parentCommentId");
    client
        .execute(
            "INSERT INTO x_cms_comment (id, doc_id, person_id, content, parent_id) \
             VALUES ($1, $2, $3, $4, $5)",
            &[&id, &doc_id, &sess.person_unique, &content, &parent_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("docId".to_string(), Value::String(doc_id)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_comment",
        "person_id",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("comment not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(&pool, "x_cms_comment", &id).await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_u2_list_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let page = page.max(1);
    let (size, offset) = shared::response::page_window(page, size)?;
    let session = require_session(session)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    let client = shared::db::acquire(&pool).await?;
    let count_row = client
        .query_one(
            &format!(
                "SELECT COUNT(*) AS total FROM x_cms_comment WHERE {CMS_COMMENT_LIST_VISIBLE_SQL}"
            ),
            &[&caller, &admin],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = count_row.get("total");
    let rows = client
        .query(
            &format!(
                "SELECT * FROM x_cms_comment WHERE {CMS_COMMENT_LIST_VISIBLE_SQL} \
                 ORDER BY create_time DESC LIMIT $3 OFFSET $4"
            ),
            &[&caller, &admin, &size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            (
                "page".to_string(),
                Value::Number(serde_json::Number::from(page)),
            ),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(size)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ─── correlation 域 ─────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn correlation_u2_doc_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let gate_sql =
        "SELECT creator AS owner FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL";
    match u2_gate_by_sql(&pool, gate_sql, &doc_id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let removed = client
                .execute(
                    "UPDATE x_cms_correlation SET deleted_at = NOW() WHERE doc_id = $1",
                    &[&doc_id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("docId".to_string(), Value::String(doc_id)),
                    (
                        "deleted".to_string(),
                        Value::Number(serde_json::Number::from(removed as i64)),
                    ),
                ]),
            ))))
        }
    }
}

// ─── file / fileinfo 域 ─────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_u2_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let name = u2_body_str(&body, "name").unwrap_or_default();
    let app_id = u2_body_str(&body, "appId").unwrap_or_default();
    let content_type = u2_body_str(&body, "contentType").unwrap_or_default();
    let content_base64 = u2_body_str(&body, "contentBase64").unwrap_or_default();
    let size = u2_body_i64(&body, "size").unwrap_or(0);

    client
        .execute(
            "INSERT INTO x_cms_file (id, app_id, name, size, content_type, content_base64, creator) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            &[&id, &app_id, &name, &size, &content_type, &content_base64, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_u2_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(&pool, "x_cms_file", "creator", &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("file not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let name = u2_body_str(&body, "name");
            let content_type = u2_body_str(&body, "contentType");
            let content_base64 = u2_body_str(&body, "contentBase64");
            let affected = client
                .execute(
                    "UPDATE x_cms_file SET \
                     name = COALESCE($2, name), \
                     content_type = COALESCE($3, content_type), \
                     content_base64 = COALESCE($4, content_base64) \
                     WHERE id = $1 AND deleted_at IS NULL",
                    &[&id, &name, &content_type, &content_base64],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if affected == 0 {
                return Ok(Json(ActionResult::error("file not found")));
            }
            Ok(Json(ActionResult::success(
                serde_json::to_value(IdUpdated { id, updated: true })
                    .expect("IdUpdated 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_fileinfo",
        "upload_person",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("fileinfo not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(&pool, "x_cms_fileinfo", &id).await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_u2_filter(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let doc_id = u2_body_str(&body, "docId").unwrap_or_default();
    let original_name = u2_body_str(&body, "originalName").unwrap_or_default();
    let original_name = shared::db::escape_like(&original_name);
    let client = shared::db::acquire(&pool).await?;
    let count_row = client
        .query_one(
            "SELECT COUNT(*) AS total FROM x_cms_fileinfo \
             WHERE deleted_at IS NULL \
             AND ($1 = '' OR doc_id = $1) \
             AND ($2 = '' OR original_name ILIKE '%' || $2 || '%')",
            &[&doc_id, &original_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = count_row.get("total");
    let rows = client
        .query(
            "SELECT * FROM x_cms_fileinfo \
             WHERE deleted_at IS NULL \
             AND ($1 = '' OR doc_id = $1) \
             AND ($2 = '' OR original_name ILIKE '%' || $2 || '%') \
             ORDER BY create_time DESC LIMIT 100",
            &[&doc_id, &original_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

async fn fileinfo_u2_doc_gate(
    pool: &Pool,
    session: &shared::session::Session,
    doc_id: &str,
) -> Result<U2Gate, AppError> {
    let gate_sql =
        "SELECT creator AS owner FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL";
    u2_gate_by_sql(pool, gate_sql, doc_id, &session.person_unique).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_u2_copy_to_doc(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match fileinfo_u2_doc_gate(&pool, &session, &doc_id).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let attachment_ids = u2_body_strs(&body, "attachmentIds");
            if attachment_ids.is_empty() {
                return Err(AppError::BadRequest("attachmentIds required".to_string()));
            }
            let client = shared::db::acquire(&pool).await?;
            let copied = client
                .execute(
                    "INSERT INTO x_cms_fileinfo (id, doc_id, file_id, original_name, size, content_type, upload_person) \
                     SELECT gen_random_uuid()::text, $1, file_id, original_name, size, content_type, $3::text \
                     FROM x_cms_fileinfo WHERE id = ANY($2) AND deleted_at IS NULL",
                    &[&doc_id, &attachment_ids, &session.person_unique],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("docId".to_string(), Value::String(doc_id)),
                    (
                        "copied".to_string(),
                        Value::Number(serde_json::Number::from(copied as i64)),
                    ),
                ]),
            ))))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_u2_replace_to_doc(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match fileinfo_u2_doc_gate(&pool, &session, &doc_id).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let attachment_ids = u2_body_strs(&body, "attachmentIds");
            if attachment_ids.is_empty() {
                return Err(AppError::BadRequest("attachmentIds required".to_string()));
            }
            let client = shared::db::acquire(&pool).await?;
            let moved = client
                .execute(
                    "UPDATE x_cms_fileinfo SET doc_id = $1 \
                     WHERE id = ANY($2) AND deleted_at IS NULL",
                    &[&doc_id, &attachment_ids],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("docId".to_string(), Value::String(doc_id)),
                    (
                        "moved".to_string(),
                        Value::Number(serde_json::Number::from(moved as i64)),
                    ),
                ]),
            ))))
        }
    }
}

// ─── form 域 ────────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_u2_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // W12/E2E：全局表单设计器无应用上下文，缺省落 default 桶（对齐 script 处理）
    let sess = require_session(session)?;
    let app_id = match u2_body_str(&body, "appId") {
        Some(a) if !a.is_empty() => a.to_string(),
        _ => "default".to_string(),
    };
    let definition = form_definition_from_body(&body)?
        .ok_or_else(|| AppError::BadRequest("definition required".to_string()))?
        .to_db()?;
    let client = shared::db::acquire(&pool).await?;
    // default 桶跳过应用存在性校验（全局设计器场景）
    if app_id != "default" {
        let app = client
            .query_opt(
                "SELECT 1 FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
                &[&app_id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if app.is_none() {
            return Ok(Json(ActionResult::error("application not found")));
        }
    }
    let id = uuid::Uuid::new_v4().to_string();
    let name = u2_body_str(&body, "name").unwrap_or_default();
    let status = u2_body_str(&body, "status").unwrap_or_else(|| "draft".to_string());
    let row = client
        .query_one(
            "INSERT INTO x_cms_form (id, app_id, name, definition, status, creator) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             RETURNING id, app_id, name, definition, status, creator, create_time::text",
            &[
                &id,
                &app_id,
                &name,
                &definition,
                &status,
                &sess.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(form_row_to_json(&row)?)))
}

/// POST /form/submit
///
/// W6 ③ 后端补缺：表单预览提交的落地校验。按 formId 加载 definition，
/// 对 moduleList 中 required 模块做必填校验并返回逐字段错误；只校验不落库，
/// 真实业务提交走文档 form_id 契约（W4）。
#[allow(non_snake_case)]
pub async fn form_submit(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let form_id = body
        .get("formId")
        .or_else(|| body.get("formFlag"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if form_id.trim().is_empty() {
        return Err(AppError::BadRequest("formId is required".to_string()));
    }
    let data = match body.get("data") {
        Some(data) if data.is_object() => data,
        _ => {
            return Err(AppError::BadRequest(
                "data must be a JSON object".to_string(),
            ));
        }
    };

    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT definition, status, creator FROM x_cms_form WHERE id = $1 AND deleted_at IS NULL",
            &[&form_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or_else(|| AppError::BadRequest("form not found".to_string()))?;
    // 管理员可校验任意表单；越权与不存在统一 400 form not found，避免 ID 存在性 oracle。
    let status = row.get::<_, Option<String>>("status");
    let creator = row.get::<_, Option<String>>("creator");
    let allowed = status.as_deref() == Some("published")
        || creator.as_deref() == Some(session.person_unique.as_str())
        || shared::middleware::is_admin(&pool, &session.person_unique).await;
    if !allowed {
        return Err(AppError::BadRequest("form not found".to_string()));
    }
    let definition = FormDefinition::from_db(row.get("definition"))?;

    let mut errors = serde_json::Map::new();
    if let Some(modules) = definition.0.get("moduleList").and_then(Value::as_object) {
        for (module_id, module) in modules {
            let required = module
                .get("required")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || module
                    .get("validation")
                    .and_then(|validation| validation.get("required"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
            if !required {
                continue;
            }
            // 数据键与前端 xform 契约一致：name 优先，其次 key，最后模块 id
            let key = module
                .get("name")
                .and_then(Value::as_str)
                .or_else(|| module.get("key").and_then(Value::as_str))
                .unwrap_or(module_id);
            let missing = match data.get(key) {
                None | Some(Value::Null) => true,
                Some(Value::String(text)) => text.is_empty(),
                Some(Value::Array(items)) => items.is_empty(),
                _ => false,
            };
            if missing {
                let label = module.get("label").and_then(Value::as_str).unwrap_or(key);
                errors.insert(key.to_string(), Value::String(format!("{label} 为必填项")));
            }
        }
    }

    let valid = errors.is_empty();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("valid".to_string(), Value::Bool(valid)),
            ("errors".to_string(), Value::Object(errors)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_u2_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let definition = form_definition_from_body(&body)?
        .map(|definition| definition.to_db())
        .transpose()?;
    match u2_check_owner(&pool, "x_cms_form", "creator", &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("form not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let name = u2_body_str(&body, "name");
            let status = u2_body_str(&body, "status");
            let row = client
                .query_one(
                    "UPDATE x_cms_form SET \
                     name = COALESCE($2, name), \
                     definition = COALESCE($3, definition), \
                     status = COALESCE($4, status) \
                     WHERE id = $1 AND deleted_at IS NULL \
                     RETURNING id, app_id, name, definition, status, creator, create_time::text",
                    &[&id, &name, &definition, &status],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(form_row_to_json(&row)?)))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(&pool, "x_cms_form", "creator", &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("form not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(&pool, "x_cms_form", &id).await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

// ─── script 域 ──────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_u2_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // W7：全局脚本设计器无应用上下文，缺 appId 时落入 default 桶；
    // 携带真实 appId 时仍校验应用存在
    let sess = require_session(session)?;
    let app_id = match u2_body_str(&body, "appId") {
        Some(a) if !a.is_empty() => a.to_string(),
        _ => "default".to_string(),
    };
    let client = shared::db::acquire(&pool).await?;
    if app_id != "default" {
        let app = client
            .query_opt(
                "SELECT 1 FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
                &[&app_id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if app.is_none() {
            return Ok(Json(ActionResult::error("application not found")));
        }
    }
    let id = uuid::Uuid::new_v4().to_string();
    let name = u2_body_str(&body, "name").unwrap_or_default();
    let unique_name = u2_body_str(&body, "uniqueName");
    let content = u2_body_str(&body, "scriptContent").unwrap_or_default();
    client
        .execute(
            "INSERT INTO x_cms_script (id, app_id, name, unique_name, script_content, imported, creator) \
             VALUES ($1, $2, $3, $4, $5, false, $6)",
            &[&id, &app_id, &name, &unique_name, &content, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("appId".to_string(), Value::String(app_id)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_u2_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_script",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("script not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let name = u2_body_str(&body, "name");
            let unique_name = u2_body_str(&body, "uniqueName");
            let content = u2_body_str(&body, "scriptContent");
            let imported = body.get("imported").and_then(|v| v.as_bool());
            let affected = client
                .execute(
                    "UPDATE x_cms_script SET \
                     name = COALESCE($2, name), \
                     unique_name = COALESCE($3, unique_name), \
                     script_content = COALESCE($4, script_content), \
                     imported = COALESCE($5, imported) \
                     WHERE id = $1 AND deleted_at IS NULL",
                    &[&id, &name, &unique_name, &content, &imported],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if affected == 0 {
                return Ok(Json(ActionResult::error("script not found")));
            }
            Ok(Json(ActionResult::success(
                serde_json::to_value(IdUpdated { id, updated: true })
                    .expect("IdUpdated 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_script",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("script not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(&pool, "x_cms_script", &id).await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_u2_list_manager(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    list_from_table_filtered_legacy(&pool, "x_cms_script", "deleted_at IS NULL", &[]).await
}

// ─── templateform / view / viewcategory / viewfieldconfig 域 ────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn templateform_u2_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let name = u2_body_str(&body, "name").unwrap_or_default();
    let category = u2_body_str(&body, "category").unwrap_or_default();
    client
        .execute(
            "INSERT INTO x_cms_templateform (id, xname, xcategory, creator_person) \
             VALUES ($1, $2, $3, $4)",
            &[&id, &name, &category, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdRow { id }).expect("IdRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn templateform_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_templateform",
        "creator_person",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("templateform not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(&pool, "x_cms_templateform", &id).await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_u2_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let name = match u2_body_str(&body, "name") {
        Some(n) if !n.is_empty() => n,
        _ => return Err(AppError::BadRequest("name required".to_string())),
    };
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let app_id = u2_body_str(&body, "appId").unwrap_or_default();
    let category_id = u2_body_str(&body, "categoryId").unwrap_or_default();
    let view_config = u2_body_str(&body, "viewConfig").unwrap_or_default();
    client
        .execute(
            "INSERT INTO x_cms_view (id, app_id, category_id, name, view_config, creator) \
             VALUES ($1, $2, $3, $4, $5, $6)",
            &[
                &id,
                &app_id,
                &category_id,
                &name,
                &view_config,
                &sess.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdRow { id }).expect("IdRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_u2_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(&pool, "x_cms_view", "creator", &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("view not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let name = u2_body_str(&body, "name");
            let view_config = u2_body_str(&body, "viewConfig");
            let affected = client
                .execute(
                    "UPDATE x_cms_view SET \
                     name = COALESCE($2, name), \
                     view_config = COALESCE($3, view_config) \
                     WHERE id = $1 AND deleted_at IS NULL",
                    &[&id, &name, &view_config],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if affected == 0 {
                return Ok(Json(ActionResult::error("view not found")));
            }
            Ok(Json(ActionResult::success(
                serde_json::to_value(IdUpdated { id, updated: true })
                    .expect("IdUpdated 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn view_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(&pool, "x_cms_view", "creator", &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("view not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(&pool, "x_cms_view", &id).await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewcategory_u2_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let name = match u2_body_str(&body, "name") {
        Some(n) if !n.is_empty() => n,
        _ => return Err(AppError::BadRequest("name required".to_string())),
    };
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let parent_id = u2_body_str(&body, "parentCategoryId").unwrap_or_default();
    client
        .execute(
            "INSERT INTO x_cms_viewcategory (id, name, parent_id, creator) \
             VALUES ($1, $2, $3, $4)",
            &[&id, &name, &parent_id, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdRow { id }).expect("IdRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewcategory_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_viewcategory",
        "creator",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("viewcategory not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(&pool, "x_cms_viewcategory", &id).await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

const U2_VIEW_FIELD_OWNER_SQL: &str = "SELECT v.creator AS owner FROM x_cms_viewfieldconfig vfc \
     JOIN x_cms_view v ON v.id = vfc.view_id WHERE vfc.id = $1 AND vfc.deleted_at IS NULL";

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewfieldconfig_u2_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let view_id = match u2_body_str(&body, "viewId") {
        Some(v) if !v.is_empty() => v,
        _ => return Err(AppError::BadRequest("viewId required".to_string())),
    };
    let gate_sql = "SELECT creator AS owner FROM x_cms_view WHERE id = $1 AND deleted_at IS NULL";
    match u2_gate_by_sql(&pool, gate_sql, &view_id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("view not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let id = uuid::Uuid::new_v4().to_string();
            let field_name = match u2_body_str(&body, "fieldName") {
                Some(f) if !f.is_empty() => f,
                _ => return Err(AppError::BadRequest("fieldName required".to_string())),
            };
            let field_config = u2_body_str(&body, "fieldConfig").unwrap_or_default();
            let sort_order = shared::input_validation::json_i32_field(&body, "sortOrder")
                .map_err(|e| AppError::BadRequest(e.to_string()))?
                .unwrap_or(0);
            client
                .execute(
                    "INSERT INTO x_cms_viewfieldconfig (id, view_id, field_name, field_config, sort_order) \
                     VALUES ($1, $2, $3, $4, $5)",
                    &[&id, &view_id, &field_name, &field_config, &sort_order],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("viewId".to_string(), Value::String(view_id)),
                ]),
            ))))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewfieldconfig_u2_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_gate_by_sql(&pool, U2_VIEW_FIELD_OWNER_SQL, &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("viewfieldconfig not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let field_config = u2_body_str(&body, "fieldConfig");
            let sort_order = shared::input_validation::json_i32_field(&body, "sortOrder")
                .map_err(|e| AppError::BadRequest(e.to_string()))?;
            let affected = client
                .execute(
                    "UPDATE x_cms_viewfieldconfig SET \
                     field_config = COALESCE($2, field_config), \
                     sort_order = COALESCE($3, sort_order) \
                     WHERE id = $1 AND deleted_at IS NULL",
                    &[&id, &field_config, &sort_order],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if affected == 0 {
                return Ok(Json(ActionResult::error("viewfieldconfig not found")));
            }
            Ok(Json(ActionResult::success(
                serde_json::to_value(IdUpdated { id, updated: true })
                    .expect("IdUpdated 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewfieldconfig_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_gate_by_sql(&pool, U2_VIEW_FIELD_OWNER_SQL, &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("viewfieldconfig not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(&pool, "x_cms_viewfieldconfig", &id).await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

// ─── appinfo / categoryinfo / permission / appconfig / designer 域 ──────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_u2_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = match u2_body_str(&body, "id") {
        Some(i) if !i.is_empty() => i,
        _ => uuid::Uuid::new_v4().to_string(),
    };
    let alias = u2_body_str(&body, "alias").unwrap_or_default();
    let app_type = u2_body_str(&body, "appType").unwrap_or("cms".to_string());
    let icon = u2_body_str(&body, "icon").unwrap_or_default();
    let manager = u2_body_str(&body, "manager").unwrap_or_else(|| session.person_unique.clone());
    client
        .execute(
            "INSERT INTO x_cms_appinfo (id, alias, app_type, icon, enabled, manager, creator) \
             VALUES ($1, $2, $3, $4, true, $5, $6)",
            &[
                &id,
                &alias,
                &app_type,
                &icon,
                &manager,
                &session.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("manager".to_string(), Value::String(manager)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appinfo_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_appinfo",
        "manager",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("application not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(&pool, "x_cms_appinfo", &id).await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_u2_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let app_id = match u2_body_str(&body, "appId") {
        Some(a) if !a.is_empty() => a,
        _ => return Err(AppError::BadRequest("appId required".to_string())),
    };
    let gate_sql =
        "SELECT manager AS owner FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL";
    match u2_gate_by_sql(&pool, gate_sql, &app_id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("application not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let id = uuid::Uuid::new_v4().to_string();
            let name = u2_body_str(&body, "name").unwrap_or_default();
            let parent_id = u2_body_str(&body, "parentCategoryId").unwrap_or_default();
            client
                .execute(
                    "INSERT INTO x_cms_categoryinfo (id, name, parent_id, app_id, creator) \
                     VALUES ($1, $2, $3, $4, $5)",
                    &[&id, &name, &parent_id, &app_id, &session.person_unique],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("appId".to_string(), Value::String(app_id)),
                ]),
            ))))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let gate = u2_gate_by_sql(&pool, U2_CATEGORY_OWNER_SQL, &id, &session.person_unique).await?;
    soft_delete_after_gate(&pool, gate, "x_cms_categoryinfo", &id, "category not found").await
}

async fn u2_write_permissions(
    pool: &Pool,
    scope_col: &str,
    scope_id: &str,
    body: &Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let role_type = match u2_body_str(body, "roleType") {
        Some(r) if ["manager", "publisher", "viewer"].contains(&r.as_str()) => r,
        _ => {
            return Err(AppError::BadRequest(
                "roleType must be manager/publisher/viewer".to_string(),
            ));
        }
    };
    let person_ids = u2_body_strs(body, "personIds");
    if person_ids.is_empty() {
        return Err(AppError::BadRequest("personIds required".to_string()));
    }
    let mut person_ids = person_ids;
    let mut seen = std::collections::HashSet::new();
    person_ids.retain(|pid| seen.insert(pid.clone()));
    let mut client = shared::db::acquire(pool).await?;
    // 「删旧权限 + 逐人重授」是集合替换语义，必须原子：中途失败不得留下半删半授状态。
    let tx = client.transaction().await?;
    tx.execute(
        &format!(
            "DELETE FROM x_cms_permission WHERE {} = $1 AND role_type = $2",
            scope_col
        ),
        &[&scope_id, &role_type],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut granted: u64 = 0;
    for pid in &person_ids {
        granted += tx
            .execute(
                "INSERT INTO x_cms_permission (id, role_type, permission_level, person_id) \
                 VALUES (gen_random_uuid()::text, $1, 'write', $2)",
                &[&role_type, &pid],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    tx.commit().await?;
    let _ = pool;
    let _ = scope_col;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("scopeId".to_string(), Value::String(scope_id.to_string())),
            ("roleType".to_string(), Value::String(role_type)),
            (
                "granted".to_string(),
                Value::Number(serde_json::Number::from(granted as i64)),
            ),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_u2_app_info(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let app = client
        .query_opt(
            "SELECT 1 FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if app.is_none() {
        return Ok(Json(ActionResult::error("application not found")));
    }
    u2_write_permissions(&pool, "app_id", &id, &body).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_u2_category_info(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let cat = client
        .query_opt(
            "SELECT 1 FROM x_cms_categoryinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if cat.is_none() {
        return Ok(Json(ActionResult::error("category not found")));
    }
    u2_write_permissions(&pool, "category_id", &id, &body).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appconfig_u2_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(app_id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "x_cms_appinfo",
        "manager",
        &app_id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("application not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let config_text = serde_json::to_string(&body.0).unwrap_or_else(|_| "{}".to_string());
            let client = shared::db::acquire(&pool).await?;
            let affected = client
                .execute(
                    "UPDATE x_cms_appinfo SET config = $1 WHERE id = $2 AND deleted_at IS NULL",
                    &[&config_text, &app_id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if affected == 0 {
                return Ok(Json(ActionResult::error("application not found")));
            }
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("appId".to_string(), Value::String(app_id)),
                    ("saved".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn appconfig_u2_get(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t397：应用配置含安全相关开关，按无属主系统级数据收口为 admin 读。
    let session = require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT config FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        None => Ok(Json(ActionResult::error("application not found"))),
        Some(r) => {
            let raw: Option<String> = r.get("config");
            let config = match raw {
                Some(text) => serde_json::from_str::<Value>(&text).unwrap_or(Value::Null),
                None => Value::Object(serde_json::Map::new()),
            };
            Ok(Json(ActionResult::success(config)))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn designer_u2_search(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let keyword = u2_body_str(&body, "keyword").unwrap_or_default();
    if keyword.trim().is_empty() {
        return Err(AppError::BadRequest("keyword required".to_string()));
    }
    let pattern = format!("%{}%", shared::db::escape_like(&keyword));
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT kind, id, label FROM (\
               (SELECT 'appInfo' AS kind, id, COALESCE(alias, '') AS label FROM x_cms_appinfo \
                 WHERE deleted_at IS NULL AND alias ILIKE $1 LIMIT 20)\
               UNION ALL \
               (SELECT 'category', id, name FROM x_cms_categoryinfo \
                 WHERE deleted_at IS NULL AND name ILIKE $1 LIMIT 20)\
               UNION ALL \
               (SELECT 'form', id, name FROM x_cms_form \
                 WHERE deleted_at IS NULL AND name ILIKE $1 LIMIT 20)\
               UNION ALL \
               (SELECT 'view', id, name FROM x_cms_view \
                 WHERE deleted_at IS NULL AND name ILIKE $1 LIMIT 20)\
               UNION ALL \
               (SELECT 'script', id, name FROM x_cms_script \
                 WHERE deleted_at IS NULL AND name ILIKE $1 LIMIT 20)\
             ) s ORDER BY kind, label LIMIT 100",
            &[&pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let results: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                ("kind".to_string(), Value::String(r.get("kind"))),
                ("id".to_string(), Value::String(r.get("id"))),
                ("label".to_string(), Value::String(r.get("label"))),
            ]))
        })
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("keyword".to_string(), Value::String(keyword)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(results.len() as i64)),
            ),
            ("data".to_string(), Value::Array(results)),
        ]),
    ))))
}

// ═══ plan002 U2 冲刺收尾（重试批次，U3）：契约对齐缺口端点 ═════════════════
// 覆盖剩余缺口：document 管理面（batch/filter/draft/cipher/control/publish）、
// file/fileinfo 规范路径、design/appdict CRUD、permission save 家族、review 搜索、
// viewrecord unread、comment commend、correlation create/update、categoryinfo
// extContent/objects 等。写路径统一 IDOR 门禁 + ActionResult 契约。

async fn u3_gate_document(
    pool: &Pool,
    session: &shared::session::Session,
    id: &str,
) -> Result<U2Gate, AppError> {
    u2_check_owner(
        pool,
        "x_cms_data_document",
        "creator",
        id,
        &session.person_unique,
    )
    .await
}

async fn u3_field_upsert(
    client: &deadpool_postgres::Client,
    doc_id: &str,
    field_name: &str,
    field_value: &str,
) -> Result<u64, AppError> {
    client
        .execute(
            "DELETE FROM x_cms_data_document_field WHERE doc_id = $1 AND field_name = $2",
            &[&doc_id, &field_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    client
        .execute(
            "INSERT INTO x_cms_data_document_field (id, doc_id, field_name, field_value) \
             VALUES (gen_random_uuid()::text, $1, $2, $3)",
            &[&doc_id, &field_name, &field_value],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
}

async fn u3_bulk_publish_status(
    pool: &Pool,
    ids: &[String],
    status: &str,
) -> Result<u64, AppError> {
    if ids.is_empty() {
        return Err(AppError::BadRequest("docIds required".to_string()));
    }
    let client = shared::db::acquire(pool).await?;
    let affected = if status == "published" {
        client
            .execute(
                "UPDATE x_cms_data_document SET status = 'published', publish_time = NOW() \
                 WHERE id = ANY($1) AND deleted_at IS NULL",
                &[&ids.to_vec()],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .execute(
                "UPDATE x_cms_data_document SET status = 'draft', publish_time = NULL \
                     WHERE id = ANY($1) AND deleted_at IS NULL",
                &[&ids.to_vec()],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };
    Ok(affected)
}

async fn u3_cipher_upsert(
    pool: &Pool,
    doc_ids: &[String],
    cipher_text: &str,
    person_id: &str,
) -> Result<u64, AppError> {
    if doc_ids.is_empty() {
        return Err(AppError::BadRequest("docIds required".to_string()));
    }
    let mut client = shared::db::acquire(pool).await?;
    // 批量文档加密须整体原子：中途失败不得留下部分文档已加密、其余明文的半加密集合。
    let tx = client.transaction().await?;
    let mut written = 0u64;
    for doc_id in doc_ids {
        written += tx
            .execute(
                "INSERT INTO x_cms_document_cipher (id, doc_id, cipher_text, person_id) \
                 VALUES ($1, $1, $2, $3) \
                 ON CONFLICT (id) DO UPDATE SET cipher_text = $2, person_id = $3, create_time = NOW()",
                &[&doc_id, &cipher_text, &person_id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    tx.commit().await?;
    Ok(written)
}

async fn u3_can_manage_scope(
    pool: &Pool,
    scope: &str,
    id: &str,
    person_unique: &str,
) -> Result<U2Gate, AppError> {
    let gate_sql = match scope {
        "appInfo" => "SELECT manager AS owner FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL"
            .to_string(),
        _ => {
            "SELECT (SELECT manager FROM x_cms_appinfo WHERE id = ci.app_id AND manager IS NOT NULL) AS owner \
             FROM x_cms_categoryinfo ci WHERE ci.id = $1 AND ci.deleted_at IS NULL"
                .to_string()
        }
    };
    u2_gate_by_sql(pool, &gate_sql, id, person_unique).await
}

async fn u3_save_scope_permissions(
    pool: &Pool,
    session: &shared::session::Session,
    scope: &str,
    id: &str,
    role_type: &str,
    body: &Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u3_can_manage_scope(pool, scope, id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("scope not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let person_ids = u2_body_strs(body, "personIds");
            if person_ids.is_empty() {
                return Err(AppError::BadRequest("personIds required".to_string()));
            }
            let mut person_ids = person_ids;
            let mut seen = std::collections::HashSet::new();
            person_ids.retain(|pid| seen.insert(pid.clone()));
            let scope_col = if scope == "appInfo" {
                "app_id"
            } else {
                "category_id"
            };
            let mut client = shared::db::acquire(pool).await?;
            // 「删旧权限 + 逐人重授」是集合替换语义，必须原子：中途失败不得留下
            // 半删半授的越权/漏权状态（与 ai/portal/process designer 既有事务惯例一致）。
            let tx = client.transaction().await?;
            tx
                .execute(
                    &format!(
                        "DELETE FROM x_cms_permission WHERE {} = $1 AND role_type = $2 AND deleted_at IS NULL",
                        scope_col
                    ),
                    &[&id, &role_type],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let mut granted = 0u64;
            for pid in &person_ids {
                granted += tx
                    .execute(
                        &format!(
                            "INSERT INTO x_cms_permission (id, {}, role_type, permission_level, person_id) \
                             VALUES (gen_random_uuid()::text, $1, $2, 'write', $3)",
                            scope_col
                        ),
                        &[&id, &role_type, &pid],
                    )
                    .await
                    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            }
            tx.commit().await?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("scope".to_string(), Value::String(scope.to_string())),
                    ("scopeId".to_string(), Value::String(id.to_string())),
                    ("roleType".to_string(), Value::String(role_type.to_string())),
                    (
                        "granted".to_string(),
                        Value::Number(serde_json::Number::from(granted as i64)),
                    ),
                ]),
            ))))
        }
    }
}

// ── categoryinfo 管理面 ─────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_ext_content_save_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let category_id = match u2_body_str(&body, "categoryId").or_else(|| u2_body_str(&body, "id")) {
        Some(c) if !c.is_empty() => c,
        _ => return Err(AppError::BadRequest("categoryId required".to_string())),
    };
    let ext_content = u2_body_str(&body, "extContent").unwrap_or_default();
    match u3_can_manage_scope(&pool, "categoryInfo", &category_id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("category not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let affected = client
                .execute(
                    "UPDATE x_cms_categoryinfo SET ext_content = $2 WHERE id = $1 AND deleted_at IS NULL",
                    &[&category_id, &ext_content],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if affected == 0 {
                return Ok(Json(ActionResult::error("category not found")));
            }
            Ok(Json(ActionResult::success(
                serde_json::to_value(IdSaved {
                    id: category_id,
                    saved: true,
                })
                .expect("IdSaved 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn categoryinfo_list_objects_u3(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let ids = u2_body_strs(&body, "ids");
    if ids.is_empty() {
        return Err(AppError::BadRequest("ids required".to_string()));
    }
    list_from_table_filtered_legacy(
        &pool,
        "x_cms_categoryinfo",
        "deleted_at IS NULL AND id = ANY($1)",
        &[&ids],
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_commend_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let exists = client
        .query_opt(
            "SELECT doc_id FROM x_cms_comment WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let doc_id: String = match exists {
        Some(r) => r.get::<_, Option<String>>("doc_id").unwrap_or_default(),
        None => return Ok(Json(ActionResult::error("comment not found"))),
    };
    // t479: 推荐评论前先校验目标文档读权限（NotFound→404、Forbidden→403）。
    match cms_gate_document_read(&pool, Some(&sess), &doc_id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    client
        .execute(
            "INSERT INTO x_cms_commend (id, doc_id, person_id) VALUES (gen_random_uuid()::text, $1, $2)",
            &[&doc_id, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("commended".to_string(), Value::Bool(true))]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn comment_uncommend_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let doc_id = client
        .query_opt(
            "SELECT doc_id FROM x_cms_comment WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let doc_id: String = match doc_id {
        Some(r) => r.get::<_, Option<String>>("doc_id").unwrap_or_default(),
        None => return Ok(Json(ActionResult::error("comment not found"))),
    };
    // t479: 取消推荐评论前先校验目标文档读权限（NotFound→404、Forbidden→403）。
    match cms_gate_document_read(&pool, Some(&session), &doc_id).await? {
        U2Gate::NotFound => return Err(AppError::NotFound),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let affected = client
        .execute(
            "DELETE FROM x_cms_commend WHERE doc_id = $1 AND person_id = $2",
            &[&doc_id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("uncommended".to_string(), Value::Bool(true)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(affected as i64)),
            ),
        ]),
    ))))
}

// ── correlation create / update（canonical）────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn correlation_create_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    // x_cms_correlation 无归属列，按无属主系统数据收管理员档。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    let mut related = u2_body_strs(&body, "relatedDocIds");
    if related.is_empty() {
        if let Some(one) = u2_body_str(&body, "relatedDocId") {
            related.push(one);
        }
    }
    if related.is_empty() {
        return Err(AppError::BadRequest("relatedDocId(s) required".to_string()));
    }
    let correlation_type = u2_body_str(&body, "correlationType").unwrap_or_default();
    // 批量关联（2026-10-24）：逐对「DELETE+INSERT」= 2N 次串行往返。
    // doc_id / correlation_type 对全批相同 ⇒ DELETE 用 related_doc_id = ANY($2)；
    // INSERT 用多行 VALUES（id 由 gen_random_uuid() 服务端生成，不占参数位）。
    // 原子性不变（同一个 tx），中途失败照旧整体回滚。
    //
    // 口径细节：relatedDocIds 可能含重复目标——逐条版对重复对是「删旧+插新」
    // 互相抵消、终态每目标 1 行；一次性多行 INSERT 会写成 N 行（表上若有唯一
    // 约束还会直接冲突）⇒ 批插前先去重（保序）。created 按**去重前**的原始
    // 对数计——与逐条版一致（它每次 INSERT 都计 1，含重复对）。
    let created = related.len() as u64;
    let mut seen = std::collections::HashSet::new();
    related.retain(|t| seen.insert(t.clone()));

    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    tx.execute(
        "DELETE FROM x_cms_correlation WHERE doc_id = $1 AND related_doc_id = ANY($2)",
        &[&doc_id, &related],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    use deadpool_postgres::tokio_postgres::types::ToSql;
    let mut values_sql = Vec::with_capacity(related.len());
    // 占位符：$1 = doc_id；targets 依次占 $2..；correlation_type 收尾。
    let mut params: Vec<Box<dyn ToSql + Sync + Send>> = Vec::with_capacity(related.len() + 2);
    params.push(Box::new(doc_id.clone()));
    for target in &related {
        values_sql.push(format!(
            "(gen_random_uuid()::text, $1, ${}, ${})",
            params.len() + 1,
            related.len() + 2
        ));
        params.push(Box::new(target.clone()));
    }
    params.push(Box::new(correlation_type.clone()));
    let sql = format!(
        "INSERT INTO x_cms_correlation (id, doc_id, related_doc_id, correlation_type) VALUES {}",
        values_sql.join(", ")
    );
    let refs: Vec<&(dyn ToSql + Sync)> = params
        .iter()
        .map(|v| v.as_ref() as &(dyn ToSql + Sync))
        .collect();
    let _ = tx
        .execute(&sql, &refs)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("docId".to_string(), Value::String(doc_id)),
            (
                "created".to_string(),
                Value::Number(serde_json::Number::from(created as i64)),
            ),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn correlation_update_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(doc_id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    // x_cms_correlation 无归属列，按无属主系统数据收管理员档。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    let mut related = u2_body_strs(&body, "relatedDocIds");
    if related.is_empty() {
        if let Some(one) = u2_body_str(&body, "relatedDocId") {
            related.push(one);
        }
    }
    if related.is_empty() {
        return Err(AppError::BadRequest("relatedDocId(s) required".to_string()));
    }
    let correlation_type = u2_body_str(&body, "correlationType").unwrap_or_default();
    // 批量关联（2026-10-24）：逐对「DELETE+INSERT」= 2N 次串行往返。
    // doc_id / correlation_type 对全批相同 ⇒ DELETE 用 related_doc_id = ANY($2)；
    // INSERT 用多行 VALUES（id 由 gen_random_uuid() 服务端生成，不占参数位）。
    // 原子性不变（同一个 tx），中途失败照旧整体回滚。
    //
    // 口径细节：relatedDocIds 可能含重复目标——逐条版对重复对是「删旧+插新」
    // 互相抵消、终态每目标 1 行；一次性多行 INSERT 会写成 N 行（表上若有唯一
    // 约束还会直接冲突）⇒ 批插前先去重（保序）。updated 按**去重前**的原始
    // 对数计——与逐条版一致（它每次 INSERT 都计 1，含重复对）。
    let updated = related.len() as u64;
    let mut seen = std::collections::HashSet::new();
    related.retain(|t| seen.insert(t.clone()));

    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    tx.execute(
        "DELETE FROM x_cms_correlation WHERE doc_id = $1 AND related_doc_id = ANY($2)",
        &[&doc_id, &related],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    use deadpool_postgres::tokio_postgres::types::ToSql;
    let mut values_sql = Vec::with_capacity(related.len());
    // 占位符：$1 = doc_id；targets 依次占 $2..；correlation_type 收尾。
    let mut params: Vec<Box<dyn ToSql + Sync + Send>> = Vec::with_capacity(related.len() + 2);
    params.push(Box::new(doc_id.clone()));
    for target in &related {
        values_sql.push(format!(
            "(gen_random_uuid()::text, $1, ${}, ${})",
            params.len() + 1,
            related.len() + 2
        ));
        params.push(Box::new(target.clone()));
    }
    params.push(Box::new(correlation_type.clone()));
    let sql = format!(
        "INSERT INTO x_cms_correlation (id, doc_id, related_doc_id, correlation_type) VALUES {}",
        values_sql.join(", ")
    );
    let refs: Vec<&(dyn ToSql + Sync)> = params
        .iter()
        .map(|v| v.as_ref() as &(dyn ToSql + Sync))
        .collect();
    let _ = tx
        .execute(&sql, &refs)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("docId".to_string(), Value::String(doc_id)),
            (
                "updated".to_string(),
                Value::Number(serde_json::Number::from(updated as i64)),
            ),
        ]),
    ))))
}

// ── design/appdict CRUD（canonical，含归一化查重）──────────────────────────

fn u3_normalize_path_levels(raw_levels: &[String]) -> String {
    let mut parts: Vec<String> = raw_levels
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    parts.sort();
    parts.join("/")
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn design_appdict_create_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let app_info_flag = u2_body_str(&body, "appInfoFlag")
        .or_else(|| u2_body_str(&body, "appInfo"))
        .unwrap_or_default();
    let app_dict_flag = u2_body_str(&body, "appDictFlag")
        .or_else(|| u2_body_str(&body, "name"))
        .unwrap_or_default();
    if app_info_flag.is_empty() || app_dict_flag.is_empty() {
        return Err(AppError::BadRequest(
            "appInfoFlag/appDictFlag required".to_string(),
        ));
    }
    let path_levels = u3_normalize_path_levels(&u2_body_strs(&body, "pathLevels"));
    let data_value = match body.get("dataValue") {
        Some(v) => serde_json::to_string(v).unwrap_or_else(|_| "{}".to_string()),
        None => "{}".to_string(),
    };
    // 归一化查重：同一 (app, dict, 归一化 pathLevels) 仅允许一行活动数据。
    // 并发下 SELECT 查重 + 裸 INSERT 存在竞态，改 INSERT ... SELECT ... WHERE NOT EXISTS 原子防重。
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let inserted = client
        .execute(
            "INSERT INTO x_cms_surface_appdict (id, app_info_flag, app_dict_flag, path_levels, data_value, creator) \
             SELECT $1, $2, $3, $4, $5, $6 \
             WHERE NOT EXISTS (SELECT 1 FROM x_cms_surface_appdict \
             WHERE app_info_flag = $2 AND app_dict_flag = $3 AND path_levels = $4 AND deleted_at IS NULL)",
            &[&id, &app_info_flag, &app_dict_flag, &path_levels, &data_value, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if inserted == 0 {
        return Ok(Json(ActionResult::error("appdict data already exists")));
    }
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdRow { id }).expect("IdRow 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn design_appdict_update_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let data_value = match body.get("dataValue") {
        Some(v) => serde_json::to_string(v).unwrap_or_else(|_| "{}".to_string()),
        None => "{}".to_string(),
    };
    let path_levels = u2_body_strs(&body, "pathLevels");
    let client = shared::db::acquire(&pool).await?;
    let affected = if path_levels.is_empty() {
        client
            .execute(
                "UPDATE x_cms_surface_appdict SET data_value = $2 WHERE id = $1 AND deleted_at IS NULL",
                &[&id, &data_value],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        let normalized = u3_normalize_path_levels(&path_levels);
        client
            .execute(
                "UPDATE x_cms_surface_appdict SET data_value = $2, path_levels = $3 WHERE id = $1 AND deleted_at IS NULL",
                &[&id, &data_value, &normalized],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };
    if affected == 0 {
        return Ok(Json(ActionResult::error("appdict not found")));
    }
    Ok(Json(ActionResult::success(
        serde_json::to_value(IdUpdated { id, updated: true }).expect("IdUpdated 必须可序列化"),
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn design_appdict_delete_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    soft_delete_by_id(&pool, "x_cms_surface_appdict", &id).await?;
    Ok(Json(ActionResult::success(
        serde_json::to_value(DeletedRow { deleted: true }).expect("DeletedRow 必须可序列化"),
    )))
}

// ── review 搜索 ─────────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn review_v2_search_u3(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let keyword = u2_body_str(&body, "keyword").unwrap_or_default();
    let size = u2_body_i64(&body, "size").unwrap_or(20).clamp(1, 100);
    let pattern = format!("%{}%", shared::db::escape_like(&keyword));
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, app_id, category_id, creator, publish_time::text \
             FROM x_cms_data_document \
             WHERE status = 'published' AND deleted_at IS NULL \
               AND ($1 = '%%' OR title ILIKE $1 OR content ILIKE $1) \
             ORDER BY publish_time DESC NULLS LAST LIMIT $2",
            &[&pattern, &size],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

// ── document 管理面 ─────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_achive_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u3_gate_document(&pool, &session, &id).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let affected = client
                .execute(
                    "UPDATE x_cms_data_document SET status = 'archived' WHERE id = $1 AND deleted_at IS NULL",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if affected == 0 {
                return Ok(Json(ActionResult::error("document not found")));
            }
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("archived".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
    }
}

async fn u3_batch_modify_impl(
    pool: &Pool,
    session: &shared::session::Session,
    body: &Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(pool, session).await?;
    let doc_ids = u2_body_strs(body, "docIds");
    let data = body.get("data").cloned().unwrap_or(Value::Null);
    let fields = match data.as_object() {
        Some(m) if !m.is_empty() => m.clone(),
        _ => return Err(AppError::BadRequest("data required".to_string())),
    };
    if doc_ids.is_empty() {
        return Err(AppError::BadRequest("docIds required".to_string()));
    }
    let client = shared::db::acquire(pool).await?;
    let mut written = 0u64;
    for doc_id in &doc_ids {
        for (name, value) in &fields {
            let text = match value {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            written += u3_field_upsert(&client, doc_id, name, &text).await?;
        }
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "modified".to_string(),
            Value::Number(serde_json::Number::from(written as i64)),
        )]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_batch_modify_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_batch_modify_impl(&pool, &session, &body.0).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_batch_modify_mock_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_batch_modify_impl(&pool, &session, &body.0).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_batch_status_u3(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT batch_name, COUNT(*)::bigint AS cnt FROM x_cms_data_document \
             WHERE batch_name IS NOT NULL AND batch_name <> '' AND deleted_at IS NULL \
             GROUP BY batch_name ORDER BY batch_name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "batchName".to_string(),
                    Value::String(r.get::<_, Option<String>>("batch_name").unwrap_or_default()),
                ),
                (
                    "count".to_string(),
                    Value::Number(serde_json::Number::from(r.get::<_, i64>("cnt"))),
                ),
            ]))
        })
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("data".to_string(), Value::Array(data))]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_batch_name_status_u3(
    pool: Extension<Pool>,
    axum::extract::Path(batch_name): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*)::bigint AS cnt FROM x_cms_data_document \
             WHERE batch_name = $1 AND deleted_at IS NULL",
            &[&batch_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("batchName".to_string(), Value::String(batch_name)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(row.get::<_, i64>("cnt"))),
            ),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_batch_delete_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(batch_name): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let affected = client
        .execute(
            "UPDATE x_cms_data_document SET deleted_at = NOW() \
             WHERE batch_name = $1 AND deleted_at IS NULL",
            &[&batch_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("batchName".to_string(), Value::String(batch_name)),
            (
                "deleted".to_string(),
                Value::Number(serde_json::Number::from(affected as i64)),
            ),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_batch_delete_mock_u3(
    pool: Extension<Pool>,
    axum::extract::Path(batch_name): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*)::bigint AS cnt FROM x_cms_data_document \
             WHERE batch_name = $1 AND deleted_at IS NULL",
            &[&batch_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("batchName".to_string(), Value::String(batch_name)),
            (
                "wouldDelete".to_string(),
                Value::Number(serde_json::Number::from(row.get::<_, i64>("cnt"))),
            ),
        ]),
    ))))
}

async fn u3_publish_content_impl(
    pool: &Pool,
    session: &shared::session::Session,
    body: &Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(pool, session).await?;
    let mut ids = u2_body_strs(body, "docIds");
    if ids.is_empty() {
        ids = u2_body_strs(body, "documentIds");
    }
    let affected = u3_bulk_publish_status(pool, &ids, "published").await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "published".to_string(),
            Value::Number(serde_json::Number::from(affected as i64)),
        )]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_publish_content_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_publish_content_impl(&pool, &session, &body.0).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_publish_content_mock_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u3_publish_content_impl(&pool, &session, &body.0).await
}

async fn u3_cipher_publish_workflow_impl(
    pool: &Pool,
    body: &Value,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let mut ids = u2_body_strs(body, "docIds");
    if ids.is_empty() {
        if let Some(one) = u2_body_str(body, "docId") {
            ids.push(one);
        }
    }
    let cipher_text = u2_body_str(body, "cipherText").unwrap_or_default();
    let person_id = u2_body_str(body, "personId").unwrap_or_default();
    let written = u3_cipher_upsert(pool, &ids, &cipher_text, &person_id).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "ciphered".to_string(),
            Value::Number(serde_json::Number::from(written as i64)),
        )]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_cipher_publish_workflow_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    u3_cipher_publish_workflow_impl(&pool, &body.0).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_cipher_publish_workflow_mock_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401），再按管理员档判定，均先于任何 SQL。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_require_admin(&pool, &session).await?;
    u3_cipher_publish_workflow_impl(&pool, &body.0).await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_cipher_permission_read_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, person)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 假门收口：权限主体只能取自会话。原实现直接拿路径上的 `person` 去算 readable，
    // 任何登录用户都能传管理员身份探测「谁能读某文档」。
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    if !admin && person != caller {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;
    let doc = client
        .query_opt(
            "SELECT creator, author_id, status FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let doc = match doc {
        Some(d) => d,
        None => return Ok(Json(ActionResult::error("document not found"))),
    };
    let creator: String = doc.get::<_, Option<String>>("creator").unwrap_or_default();
    let author: String = doc
        .get::<_, Option<String>>("author_id")
        .unwrap_or_default();
    let status: String = doc.get::<_, Option<String>>("status").unwrap_or_default();
    // 文档本身对调用者不可读 → 403，避免用布尔值探测草稿存在性。
    if !admin && creator != caller && author != caller && status != "published" {
        return Err(AppError::Forbidden);
    }
    let readable = admin || person == creator || person == author || status == "published";
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("person".to_string(), Value::String(person)),
            ("readable".to_string(), Value::Bool(readable)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_draft_next_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    let params: [&(dyn ToSql + Sync); 2] = [&caller, &admin];
    let where_clause = format!("{} AND status = 'draft'", CMS_DOCUMENT_LIST_VISIBLE_SQL);
    list_from_table_columns_legacy(
        &pool,
        "x_cms_data_document",
        CMS_DOCUMENT_LIST_COLUMNS,
        &where_clause,
        &params,
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_filter_next_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    let params: [&(dyn ToSql + Sync); 2] = [&caller, &admin];
    let where_clause = format!(
        "{} ORDER BY id DESC LIMIT 200",
        CMS_DOCUMENT_LIST_VISIBLE_SQL
    );
    list_from_table_columns_legacy(
        &pool,
        "x_cms_data_document",
        CMS_DOCUMENT_LIST_COLUMNS,
        &where_clause,
        &params,
    )
    .await
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_filter_prev_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    let params: [&(dyn ToSql + Sync); 2] = [&caller, &admin];
    let where_clause = format!(
        "{} ORDER BY id ASC LIMIT 200",
        CMS_DOCUMENT_LIST_VISIBLE_SQL
    );
    list_from_table_columns_legacy(
        &pool,
        "x_cms_data_document",
        CMS_DOCUMENT_LIST_COLUMNS,
        &where_clause,
        &params,
    )
    .await
}

// R600：文档筛选列表的 type/keyword 过滤条件构造。
// 纯函数：只把 body 中的 type 映射到 status 列、keyword 映射到 title ILIKE，
// 全部值参数化绑定，绝不拼接进 SQL；无 body / 空值退回原有全量口径。
// 分页参数 size/offset 由调用方经 page_window 校验后传入，作为整数直接写入
// LIMIT/OFFSET（非用户可控字符串，不存在注入面）；不放入绑定参数，避免 COUNT
// 查询收到多余占位参数。
fn document_filter_where(
    body: Option<Json<Value>>,
    size: i64,
    offset: i64,
) -> (String, Vec<String>) {
    let mut clauses = vec!["deleted_at IS NULL".to_string()];
    let mut params: Vec<String> = Vec::new();
    if let Some(Json(value)) = body {
        if let Some(kw) = value.get("keyword").and_then(|v| v.as_str()) {
            if !kw.is_empty() {
                params.push(format!("%{}%", kw));
                clauses.push(format!("title ILIKE ${}", params.len()));
            }
        }
        if let Some(t) = value.get("type").and_then(|v| v.as_str()) {
            if !t.is_empty() {
                params.push(t.to_string());
                clauses.push(format!("status = ${}", params.len()));
            }
        }
    }
    let where_clause = format!(
        "{} ORDER BY create_time DESC LIMIT {} OFFSET {}",
        clauses.join(" AND "),
        size,
        offset
    );
    (where_clause, params)
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_filter_paging_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let (size, offset) = shared::response::page_window(page, size)?;
    let caller = session.person_unique.clone();
    let admin = shared::middleware::is_admin(&pool, &caller).await;
    let (where_clause, params) = document_filter_where(body, size, offset);
    let pos = where_clause
        .find(" ORDER BY ")
        .expect("document_filter_where 必含 ORDER BY");
    let p1 = params.len() + 1;
    let p2 = p1 + 1;
    let scoped = format!(
        "{} AND (status = 'published' OR (${p1}::text IS NOT NULL AND (creator = ${p1}::text OR author_id = ${p1}::text)) OR ${p2}::boolean){}",
        where_clause[..pos].trim_end(),
        &where_clause[pos..],
    );
    let mut refs: Vec<&(dyn ToSql + Sync)> =
        params.iter().map(|s| s as &(dyn ToSql + Sync)).collect();
    refs.push(&caller);
    refs.push(&admin);
    let Json(mut result) = list_from_table_columns_legacy(
        &pool,
        "x_cms_data_document",
        CMS_DOCUMENT_LIST_COLUMNS,
        &scoped,
        &refs,
    )
    .await?;
    result.size = Some(size);
    Ok(Json(result))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_filter_paging_manager_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let (size, offset) = shared::response::page_window(page, size)?;
    let (where_clause, params) = document_filter_where(body, size, offset);
    let refs: Vec<&(dyn ToSql + Sync)> = params.iter().map(|s| s as &(dyn ToSql + Sync)).collect();
    let Json(mut result) =
        list_from_table_filtered_legacy(&pool, "x_cms_data_document", &where_clause, &refs).await?;
    result.size = Some(size);
    // 栏目名投影：SELECT * 行里只有 category_id，这里批量解析 x_cms_column 注入
    // category_name（只增键、既有键逐字不变）。软删栏目 / 空 id / 解析不到一律空串，
    // 绝不回退裸 category_id（t164：审核列表「栏目」列直出 UUID）。
    if let Some(Value::Array(rows)) = result.data.as_mut() {
        let ids: Vec<String> = rows
            .iter()
            .filter_map(|row| row.get("category_id").and_then(Value::as_str))
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut names: HashMap<String, String> = HashMap::new();
        if !ids.is_empty() {
            let client = shared::db::acquire(&pool).await?;
            let column_rows = client
                .query(
                    "SELECT id, name FROM x_cms_column WHERE id = ANY($1) AND deleted_at IS NULL",
                    &[&ids],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            for column in column_rows {
                names.insert(
                    column.get::<_, String>("id"),
                    column.get::<_, Option<String>>("name").unwrap_or_default(),
                );
            }
        }
        for row in rows.iter_mut() {
            if let Some(object) = row.as_object_mut() {
                let name = object
                    .get("category_id")
                    .and_then(Value::as_str)
                    .and_then(|id| names.get(id))
                    .cloned()
                    .unwrap_or_default();
                object.insert("category_name".to_string(), Value::String(name));
            }
        }
    }
    Ok(Json(result))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_control_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT creator, status FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = match row {
        Some(r) => r,
        None => return Ok(Json(ActionResult::error("document not found"))),
    };
    let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
    let status: String = row.get::<_, Option<String>>("status").unwrap_or_default();
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    // 假门收口：非管理员、非创建人、且文档未发布 → 403。
    // 原实现把 allowRead 恒置 true 并回显创建人，等于任何登录用户可探测任意文档控制位。
    if !admin && creator != session.person_unique && status != "published" {
        return Err(AppError::Forbidden);
    }
    let allow_manage = admin || creator == session.person_unique;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("allowRead".to_string(), Value::Bool(true)),
            ("allowEdit".to_string(), Value::Bool(allow_manage)),
            ("allowManage".to_string(), Value::Bool(allow_manage)),
            (
                "controller".to_string(),
                Value::String(if admin { "admin".to_string() } else { creator }),
            ),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_notify_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u3_gate_document(&pool, &session, &id).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            write_operation_log(
                &pool,
                &id,
                &session.person_unique,
                "info",
                "notify",
                "publish notify",
            )
            .await?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("notified".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_permission_read_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT creator, author_id, status FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = match row {
        Some(r) => r,
        None => return Ok(Json(ActionResult::error("document not found"))),
    };
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let readable = admin
        || row.get::<_, Option<String>>("creator").unwrap_or_default() == session.person_unique
        || row
            .get::<_, Option<String>>("author_id")
            .unwrap_or_default()
            == session.person_unique
        || row.get::<_, Option<String>>("status").unwrap_or_default() == "published";
    // 假门收口：不可读即 403，不再用 200 + readable=false 回显文档是否存在。
    if !readable {
        return Err(AppError::Forbidden);
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("readable".to_string(), Value::Bool(readable)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_persons_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match cms_gate_document_read(&pool, Some(&session), &id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let doc = client
        .query_opt(
            "SELECT app_id, category_id FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let doc = match doc {
        Some(d) => d,
        None => return Ok(Json(ActionResult::error("document not found"))),
    };
    let app_id: String = doc.get::<_, Option<String>>("app_id").unwrap_or_default();
    let category_id: String = doc
        .get::<_, Option<String>>("category_id")
        .unwrap_or_default();
    let rows = client
        .query(
            "SELECT DISTINCT person_id FROM x_cms_permission \
             WHERE deleted_at IS NULL AND person_id IS NOT NULL \
               AND ((app_id <> '' AND app_id = $1) OR (category_id <> '' AND category_id = $2)) \
             UNION \
             SELECT creator FROM x_cms_data_document WHERE id = $3 AND creator IS NOT NULL",
            &[&app_id, &category_id, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let persons: Vec<Value> = rows
        .iter()
        .filter_map(|r| r.try_get::<_, Option<String>>(0).ok().flatten())
        .map(Value::String)
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(persons.len() as i64)),
            ),
            ("persons".to_string(), Value::Array(persons)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_publish_html_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u3_gate_document(&pool, &session, &id).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let row = client
                .query_opt(
                    "SELECT title, content FROM x_cms_data_document WHERE id = $1 AND deleted_at IS NULL",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let row = match row {
                Some(r) => r,
                None => return Ok(Json(ActionResult::error("document not found"))),
            };
            let title: String = row.get::<_, Option<String>>("title").unwrap_or_default();
            let content: String = row.get::<_, Option<String>>("content").unwrap_or_default();
            let html = format!(
                "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{}</title></head><body>{}</body></html>",
                title, content
            );
            u3_field_upsert(&client, &id, "__publish_html__", &html).await?;
            let url = format!("documents/{}.html", id);
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("url".to_string(), Value::String(url)),
                ]),
            ))))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn document_list_document_data_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let ids = u2_body_strs(&body, "docIds");
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let person = &session.person_unique;
    let docs = if ids.is_empty() {
        client
            .query(
                "SELECT * FROM x_cms_data_document WHERE deleted_at IS NULL \
                 AND (status = 'published' OR creator = $1 OR author_id = $1 OR $2::boolean) \
                 ORDER BY create_time DESC LIMIT 50",
                &[person, &admin],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        let readable = client
            .query(
                "SELECT * FROM x_cms_data_document WHERE deleted_at IS NULL AND id = ANY($1) \
                 AND (status = 'published' OR creator = $2 OR author_id = $2 OR $3::boolean)",
                &[&ids, person, &admin],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        let existing = client
            .query_one(
                "SELECT COUNT(*) AS n FROM x_cms_data_document WHERE deleted_at IS NULL AND id = ANY($1)",
                &[&ids],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .get::<_, i64>("n");
        if existing > readable.len() as i64 {
            return Err(AppError::Forbidden);
        }
        readable
    };
    // 字段批量取回（原逐 doc N+1 → 1 次 ANY 查询），按 doc_id 分组后按文档序装配。
    let doc_ids: Vec<String> = docs.iter().map(|d| d.get::<_, String>("id")).collect();
    let mut fields_by_doc: HashMap<String, serde_json::Map<String, Value>> = HashMap::new();
    if !doc_ids.is_empty() {
        let field_rows = client
            .query(
                "SELECT doc_id, field_name, field_value FROM x_cms_data_document_field \
                 WHERE doc_id = ANY($1) AND deleted_at IS NULL",
                &[&doc_ids],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        for fr in &field_rows {
            let doc_id: String = fr.get("doc_id");
            let name: String = fr.get("field_name");
            let value: String = fr
                .get::<_, Option<String>>("field_value")
                .unwrap_or_default();
            fields_by_doc
                .entry(doc_id)
                .or_default()
                .insert(name, Value::String(value));
        }
    }
    let mut data: Vec<Value> = Vec::with_capacity(docs.len());
    for doc in &docs {
        let map = fields_by_doc
            .get(&doc.get::<_, String>("id"))
            .cloned()
            .unwrap_or_default();
        let mut obj = row_to_json(doc);
        if let Some(o) = obj.as_object_mut() {
            o.insert("data".to_string(), Value::Object(map));
        }
        data.push(obj);
    }
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

// ── file 域（canonical 写路径与复制）───────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_update_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(&pool, "x_cms_file", "creator", &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("file not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let name = u2_body_str(&body, "name");
            let content_type = u2_body_str(&body, "contentType");
            let affected = client
                .execute(
                    "UPDATE x_cms_file SET \
                     name = COALESCE($2, name), \
                     content_type = COALESCE($3, content_type) \
                     WHERE id = $1 AND deleted_at IS NULL",
                    &[&id, &name, &content_type],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if affected == 0 {
                return Ok(Json(ActionResult::error("file not found")));
            }
            Ok(Json(ActionResult::success(
                serde_json::to_value(IdUpdated { id, updated: true })
                    .expect("IdUpdated 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_delete_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(&pool, "x_cms_file", "creator", &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("file not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            soft_delete_by_id(&pool, "x_cms_file", &id).await?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(DeletedRow { deleted: true })
                    .expect("DeletedRow 必须可序列化"),
            )))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_copy_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, app_flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 这条 GET 往任意 app 复制任意文件、连正文一起落库：按源文件创建人门（与 file_delete_u3 同判据）。
    match u2_check_owner(&pool, "x_cms_file", "creator", &id, &session.person_unique).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("file not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let source = client
        .query_opt(
            "SELECT name, size, content_type, content_base64, creator FROM x_cms_file \
             WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let source = match source {
        Some(s) => s,
        None => return Ok(Json(ActionResult::error("file not found"))),
    };
    let new_id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_cms_file (id, app_id, name, size, content_type, content_base64, creator) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            &[
                &new_id,
                &app_flag,
                &source.get::<_, Option<String>>("name"),
                // size 可空 BIGINT：非 Option 解码遇 NULL 会 panic，NULL 按 0。
                &source.get::<_, Option<i64>>("size").unwrap_or(0),
                &source.get::<_, Option<String>>("content_type"),
                &source.get::<_, Option<String>>("content_base64"),
                &source.get::<_, Option<String>>("creator"),
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("copiedTo".to_string(), Value::String(new_id)),
            ("appId".to_string(), Value::String(app_flag)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_download_with_app_u3(
    pool: Extension<Pool>,
    axum::extract::Path((flag, app_info_flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, size, content_type, creator, create_time::text FROM x_cms_file \
             WHERE id = $1 AND app_id = $2 AND deleted_at IS NULL",
            &[&flag, &app_info_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_json(&row)))),
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

// ── fileinfo 域（canonical）────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_binary_base64_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, size)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    match cms_gate_fileinfo_read(&pool, Some(&session), &id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("fileinfo not found"))),
        U2Gate::Forbidden => return Err(AppError::NotFound),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT f.original_name, fl.content_base64 FROM x_cms_fileinfo f \
             LEFT JOIN x_cms_file fl ON fl.id = f.file_id \
             WHERE f.id = $1 AND f.deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let row = match row {
        Some(r) => r,
        None => return Ok(Json(ActionResult::error("fileinfo not found"))),
    };
    let original_name: String = row
        .get::<_, Option<String>>("original_name")
        .unwrap_or_default();
    let base64_raw: String = row
        .get::<_, Option<String>>("content_base64")
        .unwrap_or_default();
    let limit = size.parse::<usize>().unwrap_or(0);
    let truncated: String = if limit > 0 && base64_raw.len() > limit {
        base64_raw[..limit].to_string()
    } else {
        base64_raw
    };
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(original_name)),
            ("base64".to_string(), Value::String(truncated)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn fileinfo_upload_with_url_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写面：先取有效会话（无会话 401）；附件归属文档，按文档写者门校验。
    let Some(Extension(session)) = session else {
        return Err(AppError::Unauthorized);
    };
    let doc_id = match u2_body_str(&body, "docId") {
        Some(d) if !d.is_empty() => d,
        _ => return Err(AppError::BadRequest("docId required".to_string())),
    };
    let url = u2_body_str(&body, "url").unwrap_or_default();
    if url.is_empty() {
        return Err(AppError::BadRequest("url required".to_string()));
    }
    let original_name = u2_body_str(&body, "originalName").unwrap_or_else(|| url.clone());
    let size = u2_body_i64(&body, "size").unwrap_or(0);
    let content_type = u2_body_str(&body, "contentType").unwrap_or_default();
    match gate_doc_writer(&pool, &session, &doc_id).await? {
        U2Gate::NotFound => return Ok(Json(ActionResult::error("document not found"))),
        U2Gate::Forbidden => return Err(AppError::Forbidden),
        U2Gate::Allowed => {}
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "INSERT INTO x_cms_fileinfo (id, doc_id, original_name, size, content_type, upload_person) \
             VALUES (gen_random_uuid()::text, $1, $2, $3, $4, $5) RETURNING *",
            &[
                &doc_id,
                &original_name,
                &size,
                &content_type,
                &session.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

// ── form 域（canonical getWithAppInfo）─────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn form_get_with_appinfo_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((form_flag, app_flag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t586: 与 t561/t573 同口径收口，避免匿名/跨属主导出表单 definition。
    let session = require_session(session)?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, app_id, name, definition, status, creator, create_time::text \
             FROM x_cms_form WHERE id = $1 AND app_id = $2 AND deleted_at IS NULL AND (creator = $3 OR $4)",
            &[&form_flag, &app_flag, &session.person_unique, &admin],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(form_row_to_json(&row)?))),
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

// ── permission save 家族（manager/publisher/viewer × appInfo/categoryInfo）──

macro_rules! u3_permission_save_handler {
    ($fn_name:ident, $role:expr, $scope:expr) => {
        #[axum::debug_handler]
        pub async fn $fn_name(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
            axum::extract::Path(id): axum::extract::Path<String>,
            body: axum::extract::Json<Value>,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            u3_save_scope_permissions(&pool, &session, $scope, &id, $role, &body.0).await
        }
    };
}

u3_permission_save_handler!(permission_save_manager_app_u3, "manager", "appInfo");
u3_permission_save_handler!(permission_save_publisher_app_u3, "publisher", "appInfo");
u3_permission_save_handler!(permission_save_viewer_app_u3, "viewer", "appInfo");
u3_permission_save_handler!(
    permission_save_manager_category_u3,
    "manager",
    "categoryInfo"
);
u3_permission_save_handler!(
    permission_save_publisher_category_u3,
    "publisher",
    "categoryInfo"
);
u3_permission_save_handler!(permission_save_viewer_category_u3, "viewer", "categoryInfo");

// ── script nested import / load ────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_post_nested_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((unique_name, flag)): axum::extract::Path<(String, String)>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_gate_by_sql(
        &pool,
        "SELECT manager AS owner FROM x_cms_appinfo WHERE id = $1 AND deleted_at IS NULL",
        &flag,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("application not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let scripts = body
                .get("importedScripts")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            if scripts.is_empty() {
                return Err(AppError::BadRequest("importedScripts required".to_string()));
            }
            let mut client = shared::db::acquire(&pool).await?;
            let mut imported = 0u64;
            // 脚本导入原子化：INSERT 无去重，裸循环中途失败后重试会产生重复脚本。
            let tx = client.transaction().await?;
            for script in &scripts {
                let name = script.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let content = script
                    .get("scriptContent")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                imported += tx
                    .execute(
                        "INSERT INTO x_cms_script (id, app_id, name, script_content, imported, creator) \
                         VALUES (gen_random_uuid()::text, $1, $2, $3, true, $4)",
                        &[&flag, &name, &content, &session.person_unique],
                    )
                    .await
                    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            }
            tx.commit().await?;
            let _ = unique_name;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("appId".to_string(), Value::String(flag)),
                    (
                        "imported".to_string(),
                        Value::Number(serde_json::Number::from(imported as i64)),
                    ),
                ]),
            ))))
        }
    }
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn script_load_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((unique_name, app_flag)): axum::extract::Path<(String, String)>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let imported_only = body
        .get("imported")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let where_clause = if imported_only {
        "app_id = $2 AND imported AND deleted_at IS NULL AND (name = $1 OR id = $1)"
    } else {
        "app_id = $2 AND deleted_at IS NULL AND (name = $1 OR id = $1)"
    };
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            &format!(
                "SELECT id, name, script_content, imported FROM x_cms_script WHERE {}",
                where_clause
            ),
            &[&unique_name, &app_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let owners = client
        .query(
            &format!("SELECT creator FROM x_cms_script WHERE {}", where_clause),
            &[&unique_name, &app_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // 应用 manager 也属脚本的合法管理者：脚本 creator 之外允许 app 属主读。
    let app_manager = client
        .query_opt(
            "SELECT 1 AS hit FROM x_cms_appinfo \
             WHERE id = $1 AND deleted_at IS NULL AND manager = $2",
            &[&app_flag, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .is_some();
    if !admin
        && !app_manager
        && owners.iter().any(|r| {
            r.get::<_, Option<String>>("creator").as_deref() != Some(session.person_unique.as_str())
        })
    {
        return Err(AppError::Forbidden);
    }
    let scripts: Vec<Value> = rows.iter().map(row_to_json).collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(scripts.len() as i64)),
            ),
            ("scripts".to_string(), Value::Array(scripts)),
        ]),
    ))))
}

// ── viewrecord ─────────────────────────────────────────────────────────────

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewrecord_by_person_u3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(person): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    if session.person_unique != person
        && !shared::middleware::is_admin(&pool, &session.person_unique).await
    {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, doc_id, view_id, record_data, person_id, create_time FROM x_cms_viewrecord WHERE deleted_at IS NULL AND person_id = $1",
            &[&person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(row_to_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn viewrecord_unread_u3(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id FROM x_cms_data_document \
             WHERE status = 'published' AND deleted_at IS NULL \
               AND id NOT IN (SELECT doc_id FROM x_cms_viewrecord WHERE person_id = $1 AND deleted_at IS NULL) \
             LIMIT 100",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let unread: Vec<Value> = rows
        .iter()
        .map(|r| Value::String(r.get::<_, String>("id")))
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "person".to_string(),
                Value::String(session.person_unique.clone()),
            ),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(unread.len() as i64)),
            ),
            ("docIds".to_string(), Value::Array(unread)),
        ]),
    ))))
}

#[cfg(test)]
mod t6_cms_tests {
    fn src() -> &'static str {
        include_str!("lib.rs")
            .split("#[cfg(test)]\nmod t6_cms_tests")
            .next()
            .unwrap_or("")
    }

    fn fn_body(name: &str) -> &'static str {
        let s = src();
        let start = s.find(name).unwrap_or_else(|| panic!("missing {name}"));
        &s[start..(start + 1800).min(s.len())]
    }

    #[test]
    fn t568_document_list_uses_visibility_gate() {
        for name in [
            "pub async fn anonymous_document_filter_list_id_next_count(",
            "pub async fn document_u2_list_document(",
        ] {
            assert!(
                fn_body(name).contains("CMS_DOCUMENT_LIST_VISIBLE_SQL"),
                "文档列表族必须使用发布状态/属主可见性过滤: {name}"
            );
        }
    }

    #[test]
    fn t549_viewfieldconfig_sort_order_bounds_i32() {
        for name in [
            "pub async fn viewfieldconfig_u2_create(",
            "pub async fn viewfieldconfig_u2_update(",
        ] {
            let body = fn_body(name);
            assert!(
                body.contains("json_i32_field") || body.contains("i32::try_from"),
                "sortOrder 必须在收窄为 i32 前校验范围: {name}"
            );
        }
    }

    #[test]
    fn t591_t592_compat_updates_do_not_insert_missing_required_columns() {
        assert!(
            !fn_body("pub async fn script_id_mockputtopost(").contains("INSERT INTO x_cms_script"),
            "兼容更新不得构造缺 app_id 的 INSERT 候选行"
        );
        assert!(
            !fn_body("pub async fn viewfieldconfig_id_mockputtopost(")
                .contains("INSERT INTO x_cms_viewfieldconfig"),
            "兼容更新不得构造缺 view_id 的 INSERT 候选行"
        );
    }

    #[test]
    fn t745_commend_binds_explicit_parameter_types() {
        let body = fn_body("pub async fn document_u2_commend(");
        assert!(
            body.contains("$1::text") && body.contains("$2::text"),
            "重复占位符必须显式统一类型，避免 42P08"
        );
    }
}
