// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[allow(dead_code, non_snake_case)]
use axum::{extract::Extension, Json, Router};
use base64::Engine as _;
use deadpool_postgres::Pool;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::{
    db::keyset::{next_where, KeyColumn, KeySet, SortDir},
    error::AppError,
    response::ActionResult,
};

pub const API_BASE: &str = "/api/meeting_assemble_control";
pub mod routes;

// O33：会议列表的 keyset 游标（id）必须与排序键 create_time 一致。
// create_time 为 TIMESTAMP（见 006 migration），NULL 归一为同型最小值 -infinity。
const CREATED_AT_COL: &[KeyColumn] = &[KeyColumn::timestamp("create_time")];

fn created_at_keyset(table: &'static str) -> KeySet<'static> {
    KeySet {
        table,
        columns: CREATED_AT_COL,
        dir: SortDir::Desc,
        tiebreak: "id",
    }
}

/// O10：`$n::timestamp` cast / timestamp 列比较会把 PG 参数类型定死为 timestamp，
/// tokio_postgres 的 String 无法序列化到 timestamp（WrongType 客户端侧 500，PG 无日志，
/// 矩阵实测实证）。统一在 Rust 侧解析：非法输入 → 400 指认字段（入参缺陷，不进 DB），
/// 合法 → 绑 NaiveDateTime。
fn parse_ts_param(s: &str, field: &str) -> Result<chrono::NaiveDateTime, AppError> {
    chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S")
        .or_else(|_| {
            chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map(|d| d.and_hms_opt(0, 0, 0).expect("00:00:00 恒合法"))
        })
        .map_err(|_| {
            AppError::BadRequest(format!("{field} 需为 YYYY-MM-DD[ HH:MM:SS]，实收 {s:?}"))
        })
}

/// 年月 → [月首 00:00:00, 次月首 00:00:00)（NaiveDateTime，直绑 timestamp 列）。
/// 非法年月（month=0/13、负数）→ 400 指认字段。
fn month_range(
    year: i32,
    month: i32,
) -> Result<(chrono::NaiveDateTime, chrono::NaiveDateTime), AppError> {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let start = chrono::NaiveDate::from_ymd_opt(year, month as u32, 1);
    let end = chrono::NaiveDate::from_ymd_opt(ny, nm as u32, 1);
    match (start, end) {
        (Some(s), Some(e)) => Ok((
            s.and_hms_opt(0, 0, 0).expect("00:00:00 恒合法"),
            e.and_hms_opt(0, 0, 0).expect("00:00:00 恒合法"),
        )),
        _ => Err(AppError::BadRequest(format!("非法年月: {year}-{month}"))),
    }
}

/// 年月日 → [当日 00:00:00, 当日 23:59:59]（NaiveDateTime）。非法日期 → 400 指认字段。
fn day_range(
    year: i32,
    month: i32,
    day: i32,
) -> Result<(chrono::NaiveDateTime, chrono::NaiveDateTime), AppError> {
    chrono::NaiveDate::from_ymd_opt(year, month as u32, day as u32)
        .map(|d| {
            (
                d.and_hms_opt(0, 0, 0).expect("00:00:00 恒合法"),
                d.and_hms_opt(23, 59, 59).expect("23:59:59 恒合法"),
            )
        })
        .ok_or_else(|| AppError::BadRequest(format!("非法日期: {year}-{month}-{day}")))
}

#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;
#[cfg(test)]
mod tests_u2;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingControl {
    pub id: String,
    pub meeting_id: String,
    pub control_type: String,
    pub enabled: bool,
    pub config: Option<String>,
}

#[allow(non_snake_case)]
pub async fn list_meeting_controls(
    pool: Extension<Pool>,
    axum::extract::Path(meeting_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, meeting_id, control_type, enabled, config FROM x_meeting_assemble_control WHERE meeting_id = $1 ORDER BY create_time LIMIT 100",
            &[&meeting_id],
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
                    "meetingId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("meeting_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "controlType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("control_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "enabled".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("enabled").unwrap_or(false)),
                ),
                (
                    "config".to_string(),
                    Value::String(row.get::<_, Option<String>>("config").unwrap_or_default()),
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

#[allow(non_snake_case)]
pub async fn create_meeting_control(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十四批：控制配置新增=管理动作（与 delete_meeting_control 同档），无会话 401、非 admin 403。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    if !shared::middleware::is_admin(&pool.0, &sess.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;

    let meeting_id = payload
        .get("meetingId")
        .and_then(|v| v.as_str())
        .ok_or(AppError::BadRequest("meetingId is required".to_string()))?;
    let control_type = payload
        .get("controlType")
        .and_then(|v| v.as_str())
        .ok_or(AppError::BadRequest("controlType is required".to_string()))?;
    let enabled: bool = payload
        .get("enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let config = payload
        .get("config")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let id: String = uuid::Uuid::new_v4().to_string();

    client
        .execute(
            "INSERT INTO x_meeting_assemble_control (id, meeting_id, control_type, enabled, config) VALUES ($1, $2, $3, $4, $5)",
            &[&id, &meeting_id, &control_type, &enabled, &config],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "meetingId".to_string(),
                Value::String(meeting_id.to_string()),
            ),
            (
                "controlType".to_string(),
                Value::String(control_type.to_string()),
            ),
            ("enabled".to_string(), Value::Bool(enabled)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn delete_meeting_control(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 控制级删除=管理动作：此前无守卫物理删，调试面板手输 id 即可越权删配置
    if !shared::middleware::is_admin(&pool.0, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;

    let count = client
        .execute(
            "UPDATE x_meeting_assemble_control SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(count > 0)),
        ]),
    ))))
}

pub fn meeting_assemble_control_router(pool: Pool) -> Router {
    routes::meeting_assemble_control_routes(pool)
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::routes::meeting_assemble_control_routes(pool)
}

#[allow(non_snake_case)]
pub async fn building_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, pinyin, pinyin_initial, address, description, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_building ORDER BY create_time",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "pinyin".to_string(),
                    Value::String(row.get::<_, Option<String>>("pinyin").unwrap_or_default()),
                ),
                (
                    "pinyinInitial".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("pinyin_initial")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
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

#[allow(non_snake_case)]
pub async fn building_list_like_pinyin_key(
    pool: Extension<Pool>,
    axum::extract::Path(key): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let pattern = format!("%{}%", shared::db::escape_like(&key));
    let rows = client
        .query(
            "SELECT id, name, pinyin, pinyin_initial, address, description, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_building WHERE pinyin ILIKE $1 ORDER BY create_time",
            &[&pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "pinyin".to_string(),
                    Value::String(row.get::<_, Option<String>>("pinyin").unwrap_or_default()),
                ),
                (
                    "pinyinInitial".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("pinyin_initial")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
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

#[allow(non_snake_case)]
pub async fn building_list_like_key(
    pool: Extension<Pool>,
    axum::extract::Path(key): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let pattern = format!("%{}%", shared::db::escape_like(&key));
    let rows = client
        .query(
            "SELECT id, name, pinyin, pinyin_initial, address, description, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_building WHERE name ILIKE $1 OR address ILIKE $1 ORDER BY create_time",
            &[&pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "pinyin".to_string(),
                    Value::String(row.get::<_, Option<String>>("pinyin").unwrap_or_default()),
                ),
                (
                    "pinyinInitial".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("pinyin_initial")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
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

#[allow(non_snake_case)]
pub async fn building_list_pinyininitial_key(
    pool: Extension<Pool>,
    axum::extract::Path(key): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, pinyin, pinyin_initial, address, description, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_building WHERE pinyin_initial ILIKE $1 ORDER BY create_time",
            &[&key],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "pinyin".to_string(),
                    Value::String(row.get::<_, Option<String>>("pinyin").unwrap_or_default()),
                ),
                (
                    "pinyinInitial".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("pinyin_initial")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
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

#[allow(non_snake_case)]
pub async fn building_list_start_start_completed_completed(
    pool: Extension<Pool>,
    axum::extract::Path((start, completed)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // o2server 语义：按 [start, completed] 时段列会议（codegen 把 Action 前缀
    // 误写为 building，但 building 表无时段列——数据源是 x_meeting）。
    let start_ts = parse_ts_param(&start, "start")?;
    let completed_ts = parse_ts_param(&completed, "completed")?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, title, status, room_id, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= $1 AND end_time <= $2 ORDER BY start_time",
            &[&start_ts, &completed_ts],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(meeting_row_json).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn building_list_start_start_completed_completed_allmeeting(
    pool: Extension<Pool>,
    axum::extract::Path((start, completed)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let start_ts = parse_ts_param(&start, "start")?;
    let completed_ts = parse_ts_param(&completed, "completed")?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, title, status, room_id, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= $1 AND end_time <= $2 ORDER BY start_time",
            &[&start_ts, &completed_ts],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(meeting_row_json).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn building_list_start_start_completed_completed_room_room_meeting_meeting(
    pool: Extension<Pool>,
    axum::extract::Path((start, completed, room, meeting)): axum::extract::Path<(
        String,
        String,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let start_ts = parse_ts_param(&start, "start")?;
    let completed_ts = parse_ts_param(&completed, "completed")?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, title, status, room_id, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= $1 AND end_time <= $2 AND room_id = $3 AND id = $4 ORDER BY start_time",
            &[&start_ts, &completed_ts, &room, &meeting],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(meeting_row_json).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

fn meeting_row_json(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        (
            "title".to_string(),
            Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
        ),
        (
            "status".to_string(),
            Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
        ),
        (
            "roomId".to_string(),
            Value::String(row.get::<_, Option<String>>("room_id").unwrap_or_default()),
        ),
        (
            "startTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("start_time")
                    .unwrap_or_default(),
            ),
        ),
        (
            "completedTime".to_string(),
            Value::String(row.get::<_, Option<String>>("end_time").unwrap_or_default()),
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
}

#[allow(non_snake_case)]
pub async fn building_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, pinyin, pinyin_initial, address, description, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_building WHERE id = $1",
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
                    "pinyin".to_string(),
                    Value::String(row.get::<_, Option<String>>("pinyin").unwrap_or_default()),
                ),
                (
                    "pinyinInitial".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("pinyin_initial")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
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
        None => Ok(Json(ActionResult::error("building not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn config_system_config(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT config_key, config_value FROM x_meeting_config WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    // Build config object: o2server returns single MeetingConfigProperties object
    // (not an array of rows). Map key-value rows to object fields.
    let mut config_map: serde_json::Map<String, Value> = serde_json::Map::new();
    for row in &rows {
        let key: String = row
            .get::<_, Option<String>>("config_key")
            .unwrap_or_default();
        let value: String = row
            .get::<_, Option<String>>("config_value")
            .unwrap_or_default();
        config_map.insert(key, Value::String(value));
    }

    // Ensure required fields exist with defaults (matching o2server MeetingConfigProperties)
    config_map
        .entry("weekBegin".to_string())
        .or_insert(Value::String("1".to_string()));
    config_map
        .entry("mobileCreateEnable".to_string())
        .or_insert(Value::Bool(true));
    config_map
        .entry("enableOnline".to_string())
        .or_insert(Value::Bool(false));
    config_map
        .entry("onlineProduct".to_string())
        .or_insert(Value::String("其他".to_string()));
    config_map
        .entry("toDayViewName".to_string())
        .or_insert(Value::String("".to_string()));
    config_map
        .entry("toListViewName".to_string())
        .or_insert(Value::String("".to_string()));
    config_map
        .entry("toMonthViewName".to_string())
        .or_insert(Value::String("".to_string()));
    config_map
        .entry("toMyMeetingViewName".to_string())
        .or_insert(Value::String("".to_string()));
    config_map
        .entry("toRoomViewName".to_string())
        .or_insert(Value::String("".to_string()));
    config_map
        .entry("toWeekViewName".to_string())
        .or_insert(Value::String("".to_string()));
    config_map
        .entry("meetingViewer".to_string())
        .or_insert(Value::Array(vec![]));
    config_map
        .entry("typeList".to_string())
        .or_insert(Value::Array(vec![]));
    config_map
        .entry("disableViewList".to_string())
        .or_insert(Value::Array(vec![]));

    let data = Value::Object(config_map);
    Ok(Json(ActionResult::legacy_success(data, 1, 1)))
}

#[allow(non_snake_case)]
pub async fn config_system_config_manage(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 安全审计（2026-10 二轮）：系统会议配置写（UPDATE x_meeting_config）为管理操作。
    // 路由前缀 /config/system 须保持匿名可达（o2server 对齐的未登录读），故在
    // handler 内拦截：未认证 401、非 admin 403，杜绝匿名篡改会议模块全局配置。
    u2_require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let config_key = payload
        .get("configKey")
        .and_then(|v| v.as_str())
        .ok_or(AppError::BadRequest("configKey is required".to_string()))?;
    let config_value = payload
        .get("configValue")
        .and_then(|v| v.as_str())
        .ok_or(AppError::BadRequest("configValue is required".to_string()))?;
    let description = payload
        .get("description")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let result = client
        .execute(
            "UPDATE x_meeting_config SET config_value = $1, description = $2 WHERE config_key = $3",
            &[&config_value, &description, &config_key],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("config not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "configKey".to_string(),
                Value::String(config_key.to_string()),
            ),
            (
                "configValue".to_string(),
                Value::String(config_value.to_string()),
            ),
            ("updated".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

/// 「我申请的会议」列表归属谓词模板（`{actor}` 替换为 SQL 占位符，如 `$1` / `$3`）。
/// `creator` 为申请人=会话身份，或调用者管理员；NULL fail-closed。
const APPLIED_CREATOR_READ_PREDICATE: &str = "creator = {actor} OR EXISTS(\
    SELECT 1 FROM auth_person p \
      JOIN auth_person_role pr ON pr.person_id = p.id \
      JOIN auth_role r ON r.id = pr.role_id \
     WHERE (p.unique_id = {actor} OR p.id = {actor}) \
       AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false)";

/// 「我受邀的会议」列表归属谓词模板（`{actor}` 替换为 SQL 占位符）。
/// 两源并集：`creator`（我发起的）、`x_meeting_invite` 邀请边（我作为受邀人）、
/// `invited` 标记（历史全局标记），外加管理员兜底。
/// 零重叠样本下单一来源都可能挡掉受邀人，并集只漏放不误挡；真实数据出来后再收敛。
const INVITED_READ_PREDICATE: &str = "creator = {actor} \
    OR EXISTS(SELECT 1 FROM x_meeting_invite i \
       WHERE i.meeting_id = x_meeting.id AND i.invitee = {actor} \
         AND i.deleted_at IS NULL) \
    OR invited = true \
    OR EXISTS(SELECT 1 FROM auth_person p \
        JOIN auth_person_role pr ON pr.person_id = p.id \
        JOIN auth_role r ON r.id = pr.role_id \
       WHERE (p.unique_id = {actor} OR p.id = {actor}) \
         AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false)";

/// `invited/*` 两源命中计数（DEBUG 级；关闭 DEBUG 时不产生额外查询）。
/// 分别统计 `creator` / `x_meeting_invite` 邀请边 / `invited` 标记各命中多少行，
/// 用于真实数据出来后判定哪一源是权威来源。
async fn log_invited_source_counts(
    client: &deadpool_postgres::Client,
    actor: &str,
    status: Option<&str>,
) {
    if !tracing::enabled!(tracing::Level::DEBUG) {
        return;
    }
    let status_param: Option<&str> = status;
    let row = client
        .query_one(
            "SELECT count(*) FILTER (WHERE creator = $1) AS creator_hits, \
                    count(*) FILTER (WHERE EXISTS(SELECT 1 FROM x_meeting_invite i \
                       WHERE i.meeting_id = x_meeting.id AND i.invitee = $1 \
                         AND i.deleted_at IS NULL)) AS invite_edge_hits, \
                    count(*) FILTER (WHERE invited = true) AS invited_flag_hits \
               FROM x_meeting WHERE ($2::text IS NULL OR status = $2)",
            &[&actor, &status_param],
        )
        .await;
    if let Ok(row) = row {
        tracing::debug!(
            actor,
            status = status.unwrap_or("(all)"),
            creator = row.get::<_, i64>("creator_hits"),
            invite_edge = row.get::<_, i64>("invite_edge_hits"),
            invited_flag = row.get::<_, i64>("invited_flag_hits"),
            "invited 列表来源命中计数"
        );
    }
}

#[allow(non_snake_case)]
pub async fn meeting_list_applied_completed(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!(
                "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, \
                 to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, \
                 to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time \
                 FROM x_meeting WHERE status = 'completed' AND applied = true \
                 AND ({}) ORDER BY create_time DESC",
                APPLIED_CREATOR_READ_PREDICATE.replace("{actor}", "$1")
            ),
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_applied_processing(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!(
                "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, \
                 to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, \
                 to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time \
                 FROM x_meeting WHERE status = 'processing' AND applied = true \
                 AND ({}) ORDER BY create_time DESC",
                APPLIED_CREATOR_READ_PREDICATE.replace("{actor}", "$1")
            ),
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_applied_wait(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!(
                "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, \
                 to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, \
                 to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time \
                 FROM x_meeting WHERE status = 'wait' AND applied = true \
                 AND ({}) ORDER BY create_time DESC",
                APPLIED_CREATOR_READ_PREDICATE.replace("{actor}", "$1")
            ),
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

/// R326 D1：把前端 statusFilter(0/1/2) 与 key 映射为 SQL 过滤片段。
/// status 值与 meetingStatus.ts::statusTone 同源：0=pending(NULL/未识别)、
/// 1=active('1'/processing/accepted/confirmed)、2=ended('2'/completed/denied/rejected)。
/// 返回 (附加 WHERE 片段, key 的 ILIKE pattern, status 值)；三者全参数化($4/$5)，
/// 无值时传 None→PG NULL→片段里的 IS NULL 分支保证不过滤（向后兼容）。
pub fn meeting_list_filter_clause(
    key: &str,
    status: &str,
) -> (String, Option<String>, Option<String>) {
    fn escape_like(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        for ch in s.chars() {
            match ch {
                '\\' => out.push_str("\\\\"),
                '%' | '_' => {
                    out.push('\\');
                    out.push(ch);
                }
                _ => out.push(ch),
            }
        }
        out
    }
    let pattern = if key.trim().is_empty() {
        None
    } else {
        Some(format!("%{}%", escape_like(key.trim())))
    };
    let status_value = if status.is_empty() {
        None
    } else {
        Some(status.to_string())
    };
    // 统一片段：$4/$5 为 NULL 时不过滤；非法 status 走末尾兜底不过滤。
    // tone 与 meetingStatus.ts::statusTone 同源，统一片段不按调用方分支生成，避免注入。
    let extra = String::from(
        " AND ($4::text IS NULL OR title ILIKE $4 ESCAPE '\\' OR content ILIKE $4 ESCAPE '\\') \
         AND ($5::text IS NULL \
           OR ($5 = '0' AND (status IS NULL OR status NOT IN ('1','processing','accepted','confirmed','2','completed','denied','rejected'))) \
           OR ($5 = '1' AND status IN ('1','processing','accepted','confirmed')) \
           OR ($5 = '2' AND status IN ('2','completed','denied','rejected')) \
           OR ($5 <> '0' AND $5 <> '1' AND $5 <> '2'))"
    );
    (extra, pattern, status_value)
}

#[allow(non_snake_case)]
pub async fn meeting_list_apply_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let (limit, offset) = shared::response::page_window(page, size)?;
    // R326 D1：key/status 过滤。tone 映射与 meetingStatus.ts::statusTone 同源，
    // NULL/$4/$5 不匹配时不过滤；归属谓词与分页/R309 两修复保持不变。
    let (extra, key_pattern, status_value) = meeting_list_filter_clause(
        params.get("key").map(String::as_str).unwrap_or(""),
        params.get("status").map(String::as_str).unwrap_or(""),
    );

    let rows = client
        .query(
            &format!(
                "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, \
                 to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, \
                 to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time \
                 FROM x_meeting WHERE applied = true AND ({}) {} ORDER BY create_time DESC LIMIT $1 OFFSET $2",
                APPLIED_CREATOR_READ_PREDICATE.replace("{actor}", "$3"),
                extra
            ),
            &[&limit, &offset, &session.person_unique, &key_pattern, &status_value],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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
        size,
    )))
}

#[allow(non_snake_case)]
pub async fn meeting_list_coming_day_count(
    pool: Extension<Pool>,
    axum::extract::Path(count): axum::extract::Path<i64>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = match client
        .query(
            // INTERVAL * $1：PG 将 $1 定为 float8，i64 客户端序列化炸（WrongType，
            // PG 无日志，O10 实证）——绑 f64 对齐。
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= NOW() AND start_time <= NOW() + INTERVAL '1 day' * $1 ORDER BY start_time ASC",
            &[&(count as f64)],
        )
        .await
    {
        Ok(rows) => rows,
        Err(e) => {
            eprintln!("DIAG meeting_coming_day query err: {:?}", e);
            return Ok(Json(ActionResult::legacy_success(Value::Array(vec![]), 0, 0)));
        }
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
async fn meeting_list_coming_month_count_core(
    pool: Extension<Pool>,
    count: i64,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= NOW() AND start_time <= NOW() + INTERVAL '1 month' * $1 ORDER BY start_time ASC",
            &[&(count as f64)],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_coming_month_count(
    pool: Extension<Pool>,
    axum::extract::Path(count): axum::extract::Path<i64>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    meeting_list_coming_month_count_core(pool, count).await
}

#[allow(non_snake_case)]
pub async fn meeting_list_coming_month_count_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    meeting_list_coming_month_count_core(pool, count).await
}

#[allow(non_snake_case)]
pub async fn meeting_list_forward_monthcount_monthCount(
    pool: Extension<Pool>,
    axum::extract::Path(month_count): axum::extract::Path<i64>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= NOW() AND start_time <= NOW() + INTERVAL '1 month' * $1 ORDER BY start_time ASC",
            &[&(month_count as f64)],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_forward_monthcount_monthCount_all(
    pool: Extension<Pool>,
    axum::extract::Path(month_count): axum::extract::Path<i64>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= NOW() AND start_time <= NOW() + INTERVAL '1 month' * $1 ORDER BY start_time ASC",
            &[&(month_count as f64)],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
async fn meeting_list_invite_page_size_size_core(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let (limit, offset) = shared::response::page_window(page, size)?;

    let actor = session.person_unique.clone();
    log_invited_source_counts(&client, &actor, None).await;

    let rows = client
        .query(
            &format!(
                "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, \
                 to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, \
                 to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time \
                 FROM x_meeting WHERE ({}) ORDER BY create_time DESC LIMIT $1 OFFSET $2",
                INVITED_READ_PREDICATE.replace("{actor}", "$3")
            ),
            &[&limit, &offset, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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
        size,
    )))
}

#[allow(non_snake_case)]
pub async fn meeting_list_invite_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    meeting_list_invite_page_size_size_core(pool, session, page, size).await
}

#[allow(non_snake_case)]
pub async fn meeting_list_invite_page_size_size_p3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    meeting_list_invite_page_size_size_core(pool, session, page, size).await
}

#[allow(non_snake_case)]
pub async fn meeting_list_invited_completed(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    log_invited_source_counts(&client, &session.person_unique, Some("completed")).await;

    let rows = client
        .query(
            &format!(
                "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, \
                 to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, \
                 to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time \
                 FROM x_meeting WHERE status = 'completed' AND ({}) ORDER BY create_time DESC",
                INVITED_READ_PREDICATE.replace("{actor}", "$1")
            ),
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_invited_processing(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    log_invited_source_counts(&client, &session.person_unique, Some("processing")).await;

    let rows = client
        .query(
            &format!(
                "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, \
                 to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, \
                 to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time \
                 FROM x_meeting WHERE status = 'processing' AND ({}) ORDER BY create_time DESC",
                INVITED_READ_PREDICATE.replace("{actor}", "$1")
            ),
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_invited_rejected(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    log_invited_source_counts(&client, &session.person_unique, Some("rejected")).await;

    let rows = client
        .query(
            &format!(
                "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, \
                 to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, \
                 to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time \
                 FROM x_meeting WHERE status = 'rejected' AND ({}) ORDER BY create_time DESC",
                INVITED_READ_PREDICATE.replace("{actor}", "$1")
            ),
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_invited_wait(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    log_invited_source_counts(&client, &session.person_unique, Some("wait")).await;

    let rows = client
        .query(
            &format!(
                "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, \
                 to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, \
                 to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time \
                 FROM x_meeting WHERE status = 'wait' AND ({}) ORDER BY create_time DESC",
                INVITED_READ_PREDICATE.replace("{actor}", "$1")
            ),
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_wait_accept(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE status = 'wait_accept' ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_wait_confirm(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE status = 'wait_confirm' ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_year_year_month_month(
    pool: Extension<Pool>,
    axum::extract::Path((year, month)): axum::extract::Path<(i32, i32)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let (start_ts, end_ts) = month_range(year, month)?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= $1 AND start_time < $2 ORDER BY start_time ASC",
            &[&start_ts, &end_ts],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_year_year_month_month_all(
    pool: Extension<Pool>,
    axum::extract::Path((year, month)): axum::extract::Path<(i32, i32)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let (start_ts, end_ts) = month_range(year, month)?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= $1 AND start_time < $2 ORDER BY start_time ASC",
            &[&start_ts, &end_ts],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_year_year_month_month_day_day(
    pool: Extension<Pool>,
    axum::extract::Path((year, month, day)): axum::extract::Path<(i32, i32, i32)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let (start_ts, end_ts) = day_range(year, month, day)?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= $1 AND start_time <= $2 ORDER BY start_time ASC",
            &[&start_ts, &end_ts],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_year_year_month_month_day_day_all(
    pool: Extension<Pool>,
    axum::extract::Path((year, month, day)): axum::extract::Path<(i32, i32, i32)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let (start_ts, end_ts) = day_range(year, month, day)?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= $1 AND start_time <= $2 ORDER BY start_time ASC",
            &[&start_ts, &end_ts],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
async fn meeting_list_year_year_month_month_day_day_roomId_core(
    pool: Extension<Pool>,
    year: i32,
    month: i32,
    day: i32,
    room_id: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let (start_ts, end_ts) = day_range(year, month, day)?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE start_time >= $1 AND start_time <= $2 AND room_id = $3 ORDER BY start_time ASC LIMIT 100",
            &[&start_ts, &end_ts, &room_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_year_year_month_month_day_day_roomId(
    pool: Extension<Pool>,
    axum::extract::Path((year, month, day, room_id)): axum::extract::Path<(i32, i32, i32, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    meeting_list_year_year_month_month_day_day_roomId_core(pool, year, month, day, room_id).await
}

#[allow(non_snake_case)]
pub async fn meeting_list_year_year_month_month_day_day_roomId_p7(
    pool: Extension<Pool>,
    axum::extract::Path((year, _s1, month, _s3, day, _s5, room_id)): axum::extract::Path<(
        i32,
        String,
        i32,
        String,
        i32,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    meeting_list_year_year_month_month_day_day_roomId_core(pool, year, month, day, room_id).await
}

#[allow(non_snake_case)]
async fn meeting_list_id_next_count_core(
    pool: Extension<Pool>,
    flag: String,
    count: i64,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count = count.max(1);

    let rows = if flag.is_empty() {
        client
            .query(
                &format!(
                    "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting ORDER BY {} LIMIT $1",
                    created_at_keyset("x_meeting").order_by(false),
                ),
                &[&count],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query(
                &format!(
                    "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE {} ORDER BY {} LIMIT $2",
                    next_where(&created_at_keyset("x_meeting")),
                    created_at_keyset("x_meeting").order_by(false),
                ),
                &[&flag, &count],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((flag, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    meeting_list_id_next_count_core(pool, flag, count).await
}

#[allow(non_snake_case)]
pub async fn meeting_list_id_next_count_p3(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, flag, count)): axum::extract::Path<(String, String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    meeting_list_id_next_count_core(pool, flag, count).await
}

#[allow(non_snake_case)]
pub async fn meeting_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let count = count.max(1);

    let mut rows = client
        .query(
            &format!(
                "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting WHERE {} ORDER BY {} LIMIT $2",
                created_at_keyset("x_meeting").predicate(false),
                created_at_keyset("x_meeting").order_by(true),
            ),
            &[&id, &count],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    // prev 取「游标之前最近一页」，查询按反向键取窗口，这里还原显示顺序。
    rows.reverse();

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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

#[allow(non_snake_case)]
pub async fn meeting_list_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let (limit, offset) = shared::response::page_window(page, size)?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting ORDER BY create_time DESC LIMIT $1 OFFSET $2",
            &[&limit, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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
        size,
    )))
}

#[allow(non_snake_case)]
async fn meeting_list_page_size_size_manage_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let (limit, offset) = shared::response::page_window(page, size)?;

    let rows = client
        .query(
            "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting ORDER BY create_time DESC LIMIT $1 OFFSET $2",
            &[&limit, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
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
        size,
    )))
}

#[allow(non_snake_case)]
pub async fn meeting_list_page_size_size_manage(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    meeting_list_page_size_size_manage_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn meeting_list_page_size_size_manage_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    meeting_list_page_size_size_manage_core(pool, page, size).await
}

/// 会议读归属谓词（`$2` = 会话身份）：`creator` 为本人，或调用者管理员。
/// 谓词写进 SQL WHERE，不做「先查后判」；`creator` 为 NULL 时不命中（fail-closed）。
const MEETING_CREATOR_READ_PREDICATE: &str = "creator = $2 OR EXISTS(\
    SELECT 1 FROM auth_person p \
      JOIN auth_person_role pr ON pr.person_id = p.id \
      JOIN auth_role r ON r.id = pr.role_id \
     WHERE (p.unique_id = $2 OR p.id = $2) \
       AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false)";

#[allow(non_snake_case)]
pub async fn meeting_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, title, content, to_char(start_time, 'YYYY-MM-DD HH24:MI:SS') AS start_time, \
                 to_char(end_time, 'YYYY-MM-DD HH24:MI:SS') AS end_time, creator, \
                 to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time \
                 FROM x_meeting WHERE id = $1 AND ({MEETING_CREATOR_READ_PREDICATE})"
            ),
            &[&id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        // 谓词已拒绝：区分「行不存在」与「无权读」。此读不参与授权判定。
        let exists = client
            .query_opt("SELECT 1 FROM x_meeting WHERE id = $1", &[&id])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .is_some();
        if exists {
            return Err(AppError::Forbidden);
        }
        return Ok(Json(ActionResult::error("meeting not found")));
    };

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        ("title".to_string(), Value::String(row.get("title"))),
        (
            "content".to_string(),
            Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
        ),
        (
            "startTime".to_string(),
            Value::String(row.get("start_time")),
        ),
        ("endTime".to_string(), Value::String(row.get("end_time"))),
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

/// 四轮 A3-N3 归属门：会议审批 / 邀请 / 改单写此前连 session 都不取（GET 注册还同时绕开
/// csrf 与 requires_admin 兜底）。此处先读 x_meeting.creator 再走 require_owner
/// （admin 旁路；行不存在放行以保既有 not-found 语义）。
async fn u2_meeting_owner_gate(
    pool: &Pool,
    session: &shared::session::Session,
    meeting_id: &str,
) -> Result<(), AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT creator FROM x_meeting WHERE id = $1",
            &[&meeting_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => {
            let creator: String = r.get::<_, Option<String>>("creator").unwrap_or_default();
            shared::middleware::require_owner(pool, session, &creator).await
        }
        // 行不存在：交由后续 SQL 的 0 行结果走既有 not-found 分支
        None => Ok(()),
    }
}

#[allow(non_snake_case)]
pub async fn create_meeting(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let title = payload
        .get("title")
        .and_then(|v| v.as_str())
        .ok_or(AppError::BadRequest("title is required".to_string()))?;
    let content = payload
        .get("content")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let start_time = payload
        .get("startTime")
        .and_then(|v| v.as_str())
        .ok_or(AppError::BadRequest("startTime is required".to_string()))?;
    let end_time = payload
        .get("endTime")
        .and_then(|v| v.as_str())
        .ok_or(AppError::BadRequest("endTime is required".to_string()))?;
    // 四轮 A3-N3：creator 不再取请求体（原可任意冒名 / 落 "system"），改以会话身份为权威
    let creator = sess.person_unique.as_str();
    // roomId 落 x_meeting.room_id（前端选择会议室；buildingId 仅用于筛选会议室，可由 room 反查，不单独落库）
    let room_id = payload
        .get("roomId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let id = uuid::Uuid::new_v4().to_string();

    client
        .execute(
            "INSERT INTO x_meeting (id, title, content, room_id, start_time, end_time, creator, create_time, applied) VALUES ($1, $2, $3, $4, $5::text::timestamp, $6::text::timestamp, $7, NOW(), TRUE)",
            &[&id, &title, &content, &room_id, &start_time, &end_time, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("title".to_string(), Value::String(title.to_string())),
            ("creator".to_string(), Value::String(creator.to_string())),
            (
                "startTime".to_string(),
                Value::String(start_time.to_string()),
            ),
            ("endTime".to_string(), Value::String(end_time.to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn save_meeting(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_meeting_owner_gate(&pool.0, &session, &id).await?;
    let client = shared::db::acquire(&pool).await?;

    let title = payload
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let content = payload
        .get("content")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let start_time = payload
        .get("startTime")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let end_time = payload
        .get("endTime")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    // O10：start_time/end_time 是 timestamp 列，String 直绑 WrongType 500（PG 无日志）。
    // 请求校验：空/非法 → 400 指认字段；合法 → NaiveDateTime 绑定。
    let start_ts = parse_ts_param(start_time, "startTime")?;
    let end_ts = parse_ts_param(end_time, "endTime")?;

    let result = client
        .execute(
            "UPDATE x_meeting SET title = $1, content = $2, start_time = $3, end_time = $4 WHERE id = $5",
            &[&title, &content, &start_ts, &end_ts, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("meeting not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(result > 0)),
            ("title".to_string(), Value::String(title.to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn delete_meeting(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 属主/管理员门禁 + 软删幂等（对齐 u2_meeting_delete_owned 口径；
    // 原 无守卫物理删=任何登录人可删任意会议）
    let client = shared::db::acquire(&pool).await?;
    let creator = u2_meeting_creator(&client, &id).await?;
    let Some(creator) = creator else {
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(id)),
                ("deleted".to_string(), Value::Bool(false)),
            ]),
        ))));
    };
    shared::middleware::require_owner(&pool.0, &session, &creator).await?;

    let result = client
        .execute(
            "UPDATE x_meeting SET deleted_at = NOW() WHERE id = $1 AND creator = $2 AND deleted_at IS NULL",
            &[&id, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("meeting not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn meeting_id_accept(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 会议级状态翻转（accept）收会议属主或 admin 门（u2_meeting_owner_gate）——
    // 拍板「accept/reject/complete 属会议级、归属主/admin」（账本 §三.33 收口待拍）。
    u2_meeting_owner_gate(&pool.0, &session, &id).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_meeting SET status = 'accepted' WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("accepted".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn meeting_id_add_invite(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_meeting_owner_gate(&pool.0, &session, &id).await?;
    let client = shared::db::acquire(&pool).await?;

    let invitee = payload
        .get("invitee")
        .and_then(|v| v.as_str())
        .ok_or(AppError::BadRequest("invitee is required".to_string()))?;
    let invite_id = uuid::Uuid::new_v4().to_string();

    let result = client
        .execute(
            "INSERT INTO x_meeting_invite (id, meeting_id, invitee, status, create_time) VALUES ($1, $2, $3, 'wait', NOW())",
            &[&invite_id, &id, &invitee],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(invite_id)),
            ("meetingId".to_string(), Value::String(id)),
            ("invitee".to_string(), Value::String(invitee.to_string())),
            ("added".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn meeting_id_checkin(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(_payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    // 四轮 A3-N3：签到人不再取请求体（原可以他人身份打卡），改以会话身份为权威
    let person = sess.person_unique.as_str();
    let checkin_id = uuid::Uuid::new_v4().to_string();

    let result = client
        .execute(
            "INSERT INTO x_meeting_checkin (id, meeting_id, person, checkin_time) VALUES ($1, $2, $3, NOW())",
            &[&checkin_id, &id, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(checkin_id)),
            ("meetingId".to_string(), Value::String(id)),
            ("person".to_string(), Value::String(person.to_string())),
            ("checkedIn".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn meeting_id_checkin_code(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT checkin_code, to_char(expire_time, 'YYYY-MM-DD HH24:MI:SS') AS expire_time FROM x_meeting_checkin_code WHERE meeting_id = $1 ORDER BY create_time DESC LIMIT 1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("meetingId".to_string(), Value::String(id)),
                (
                    "checkinCode".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("checkin_code")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "expireTime".to_string(),
                    Value::String(row.get("expire_time")),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("checkin code not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn meeting_id_confirm_allow(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_meeting_owner_gate(&pool.0, &session, &id).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_meeting SET status = 'confirmed' WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("confirmed".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn meeting_id_confirm_deny(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_meeting_owner_gate(&pool.0, &session, &id).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_meeting SET status = 'denied' WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("denied".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn meeting_id_delete_invite(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十四批：删除邀请=改会议，按会议属主或 admin 门；无会话 401。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_meeting_owner_gate(&pool.0, &sess, &id).await?;
    let client = shared::db::acquire(&pool).await?;

    let invitee = payload
        .get("invitee")
        .and_then(|v| v.as_str())
        .ok_or(AppError::BadRequest("invitee is required".to_string()))?;

    let result = client
        .execute(
            "DELETE FROM x_meeting_invite WHERE meeting_id = $1 AND invitee = $2",
            &[&id, &invitee],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("invitee".to_string(), Value::String(invitee.to_string())),
            ("deleted".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn meeting_id_manual_completed(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 会议级状态翻转（manual completed）收会议属主或 admin 门；无会话 401。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_meeting_owner_gate(&pool.0, &sess, &id).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_meeting SET status = 'completed' WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("completed".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn meeting_id_modify_completedtime(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十四批：改完成时间=改会议，按会议属主或 admin 门；无会话 401。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_meeting_owner_gate(&pool.0, &sess, &id).await?;
    let client = shared::db::acquire(&pool).await?;

    let completed_time = payload
        .get("completedTime")
        .and_then(|v| v.as_str())
        .ok_or(AppError::BadRequest(
            "completedTime is required".to_string(),
        ))?;

    let result = client
        .execute(
            "UPDATE x_meeting SET completed_time = $1 WHERE id = $2",
            &[&completed_time, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "completedTime".to_string(),
                Value::String(completed_time.to_string()),
            ),
            ("modified".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn meeting_id_modify_starttime(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第五十四批：改开始/结束时间=改会议，按会议属主或 admin 门；无会话 401。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_meeting_owner_gate(&pool.0, &sess, &id).await?;
    let client = shared::db::acquire(&pool).await?;

    let start_time = payload
        .get("startTime")
        .and_then(|v| v.as_str())
        .ok_or(AppError::BadRequest("startTime is required".to_string()))?;
    let end_time = payload.get("endTime").and_then(|v| v.as_str());

    let result = if let Some(end_time) = end_time {
        client
            .execute(
                "UPDATE x_meeting SET start_time = $1, end_time = $2 WHERE id = $3",
                &[&start_time, &end_time, &id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .execute(
                "UPDATE x_meeting SET start_time = $1 WHERE id = $2",
                &[&start_time, &id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "startTime".to_string(),
                Value::String(start_time.to_string()),
            ),
            ("modified".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn meeting_id_reject(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 会议级状态翻转（reject）收会议属主或 admin 门；无会话 401。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    u2_meeting_owner_gate(&pool.0, &sess, &id).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_meeting SET status = 'rejected' WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("rejected".to_string(), Value::Bool(result > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn openmeeting_list_room(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, pinyin, pinyin_initial, address, description, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_room WHERE open_meeting = true ORDER BY create_time",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "pinyin".to_string(),
                    Value::String(row.get::<_, Option<String>>("pinyin").unwrap_or_default()),
                ),
                (
                    "pinyinInitial".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("pinyin_initial")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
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

#[allow(non_snake_case)]
pub async fn room_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, pinyin, pinyin_initial, address, description, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_room ORDER BY create_time",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "pinyin".to_string(),
                    Value::String(row.get::<_, Option<String>>("pinyin").unwrap_or_default()),
                ),
                (
                    "pinyinInitial".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("pinyin_initial")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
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

#[allow(non_snake_case)]
pub async fn room_list_like_pinyin_key(
    pool: Extension<Pool>,
    axum::extract::Path(key): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let pattern = format!("%{}%", shared::db::escape_like(&key));
    let rows = client
        .query(
            "SELECT id, name, pinyin, pinyin_initial, address, description, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_room WHERE pinyin ILIKE $1 ORDER BY create_time",
            &[&pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "pinyin".to_string(),
                    Value::String(row.get::<_, Option<String>>("pinyin").unwrap_or_default()),
                ),
                (
                    "pinyinInitial".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("pinyin_initial")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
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

#[allow(non_snake_case)]
pub async fn room_list_like_key(
    pool: Extension<Pool>,
    axum::extract::Path(key): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let pattern = format!("%{}%", shared::db::escape_like(&key));
    let rows = client
        .query(
            "SELECT id, name, pinyin, pinyin_initial, address, description, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_room WHERE name ILIKE $1 OR address ILIKE $1 ORDER BY create_time",
            &[&pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "pinyin".to_string(),
                    Value::String(row.get::<_, Option<String>>("pinyin").unwrap_or_default()),
                ),
                (
                    "pinyinInitial".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("pinyin_initial")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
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

#[allow(non_snake_case)]
pub async fn room_list_pinyininitial_key(
    pool: Extension<Pool>,
    axum::extract::Path(key): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, pinyin, pinyin_initial, address, description, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_room WHERE pinyin_initial ILIKE $1 ORDER BY create_time",
            &[&key],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "pinyin".to_string(),
                    Value::String(row.get::<_, Option<String>>("pinyin").unwrap_or_default()),
                ),
                (
                    "pinyinInitial".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("pinyin_initial")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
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

#[allow(non_snake_case)]
pub async fn room_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, pinyin, pinyin_initial, address, description, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_room WHERE id = $1",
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
                    "pinyin".to_string(),
                    Value::String(row.get::<_, Option<String>>("pinyin").unwrap_or_default()),
                ),
                (
                    "pinyinInitial".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("pinyin_initial")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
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
        None => Ok(Json(ActionResult::error("room not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn room_id_photo(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT photo_url, photo_name, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time FROM x_meeting_room_photo WHERE room_id = $1 ORDER BY create_time DESC LIMIT 1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("roomId".to_string(), Value::String(id)),
                (
                    "photoUrl".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("photo_url")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "photoName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("photo_name")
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
        None => Ok(Json(ActionResult::error("photo not found"))),
    }
}

// ════════════ plan002 U2：meeting 模块端点全量闭合（o2server o2server 76 端点对齐） ════════════
// 语义红线（沿用 file_assemble_control U2 先例，禁止假成功壳）：
//   - 附件上传 = BlobStorage put + 回读校验。FS 后端真实落盘；STORAGE_BACKEND=db 时
//     DbBlobStorage.get 必然 Err -> 显式 501 + warn，不落“内容必丢”的元数据行。
//     FS 模式下 content 列双写 base64，保证下载端点不依赖 blob 后端即可回放。
//   - IDOR 门禁：meeting 写操作 require_owner(meeting.creator)；attachment 写操作经
//     meeting 关联 creator 校验；building/room 编辑对应 o2server buildingEditAvailable
//     （manager 或 MeetingManager 角色）-> is_admin 近似。
//   - 归一化查重：building/room 创建与改名时 normalize(name) 冲突检测。
//
// 跨 crate 裁决记录：全部缺口路由均挂 /api/meeting/assemble/control 前缀
// （本 crate 专属前缀），经归一化查重无跨 crate 占用。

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

/// 可选会话版 admin 门禁：无会话 401、非 admin 403。
/// 用于挂在 o2server 对齐豁免前缀下的破坏性写 handler（前缀须保持匿名可达供
/// 只读端点使用，写操作只能在 handler 内拦截，未认证请求拿不到会话即 401）。
async fn u2_require_admin_opt(
    pool: &Pool,
    session: Option<&shared::session::Session>,
) -> Result<(), AppError> {
    let session = session.ok_or(AppError::Unauthorized)?;
    u2_require_admin(pool, session).await
}

/// 归一化查重键：trim + 小写 + 折叠内部空白。同名不同形视为冲突。
fn u2_normalize_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// 规范化附件 blob key：`meeting-attachment/{id}/{filename}`；剥离路径分隔符、
/// 控制字符与穿越形态（双保险：FsBlobStorage.resolve 还会拒绝 `..` 组件）。
fn u2_attachment_blob_key(id: &str, filename: &str) -> Result<String, AppError> {
    let cleaned: String = filename
        .replace(['\\', '/'], "_")
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '\0')
        .collect();
    let name = cleaned.trim().trim_start_matches('.');
    if name.is_empty() || name == "." || name == ".." {
        return Err(AppError::BadRequest("invalid file name".to_string()));
    }
    Ok(format!("meeting-attachment/{id}/{name}"))
}

/// put + 回读校验。DB 占位后端 get 必然 Err —— 在此显式失败，
/// 避免产生“上传成功但内容丢失”的假成功响应。
async fn u2_persist_blob_verified(pool: &Pool, key: &str, bytes: &[u8]) -> Result<(), AppError> {
    let storage = shared::storage::storage_with_pool(pool.clone());
    storage.put(key, bytes).await.map_err(|e| {
        tracing::warn!(key, error = %e, "blob put failed");
        AppError::Internal
    })?;
    if let Err(e) = storage.get(key).await {
        tracing::warn!(key, error = %e,
            "blob backend did not persist upload; check STORAGE_BACKEND / DB connectivity");
        return Err(AppError::Internal);
    }
    Ok(())
}

/// meeting.creator 查询（IDOR 门禁前置）。None = 会议不存在。
async fn u2_meeting_creator(
    client: &deadpool_postgres::tokio_postgres::Client,
    id: &str,
) -> Result<Option<String>, AppError> {
    let row = client
        .query_opt("SELECT creator FROM x_meeting WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row.map(|r| r.get::<_, Option<String>>("creator").unwrap_or_default()))
}

/// attachment -> meeting.creator 的 IDOR 门禁（admin 豁免）。
async fn u2_attachment_guard(
    client: &deadpool_postgres::Client,
    pool: &Pool,
    session: &shared::session::Session,
    attachment_id: &str,
) -> Result<String, AppError> {
    let row = client
        .query_opt(
            "SELECT m.creator FROM x_meeting_attachment a JOIN x_meeting m ON m.id = a.meeting_id WHERE a.id = $1",
            &[&attachment_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
    if shared::middleware::is_admin(pool, &session.person_unique).await
        || session.person_unique == creator
    {
        Ok(creator)
    } else {
        Err(AppError::Forbidden)
    }
}

const U2_ATTACHMENT_COLS: &str =
    "id, meeting_id, person, file_name, extension, mime_type, length, summary, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time";

fn u2_attachment_json(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        (
            "meetingId".to_string(),
            Value::String(
                row.get::<_, Option<String>>("meeting_id")
                    .unwrap_or_default(),
            ),
        ),
        (
            "person".to_string(),
            Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
        ),
        (
            "fileName".to_string(),
            Value::String(
                row.get::<_, Option<String>>("file_name")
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
                row.get::<_, Option<i64>>("length").unwrap_or_default(),
            )),
        ),
        (
            "summary".to_string(),
            Value::Bool(row.get::<_, Option<bool>>("summary").unwrap_or_default()),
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

/// multipart 上传统一入口：blob put（带回读校验）+ 元数据行；content 双写 base64。
async fn u2_attachment_store_new(
    pool: &Pool,
    session: &shared::session::Session,
    meeting_id: &str,
    summary: bool,
    filename: &str,
    mime: Option<&str>,
    bytes: Vec<u8>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    if u2_meeting_creator(&client, meeting_id).await?.is_none() {
        return Err(AppError::BadRequest("meeting not found".to_string()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    let key = u2_attachment_blob_key(&id, filename)?;
    u2_persist_blob_verified(pool, &key, &bytes).await?;

    let ext = filename.rsplit('.').next().unwrap_or("bin").to_string();
    let length = bytes.len() as i64;
    let mime_owned = mime.unwrap_or("").to_string();
    let person = session.person_unique.clone();
    let content_b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);

    client
        .execute(
            "INSERT INTO x_meeting_attachment (id, meeting_id, person, file_name, extension, mime_type, length, summary, content, storage_key, create_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW())",
            &[&id, &meeting_id, &person, &filename, &ext, &mime_owned, &length, &summary, &content_b64, &key],
        )
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, attachment = %id, "attachment metadata insert failed after blob write");
            AppError::Internal
        })?;

    drop(client);
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "meetingId".to_string(),
                Value::String(meeting_id.to_string()),
            ),
            ("fileName".to_string(), Value::String(filename.to_string())),
            ("extension".to_string(), Value::String(ext)),
            (
                "length".to_string(),
                Value::Number(serde_json::Number::from(length)),
            ),
            ("uploaded".to_string(), Value::Bool(true)),
        ]),
    ))))
}

async fn u2_extract_multipart(
    mut form: axum::extract::Multipart,
) -> Result<(Option<String>, Option<String>, Vec<u8>), AppError> {
    while let Some(field) = form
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
            return Ok((fname, mime, data.to_vec()));
        }
    }
    Err(AppError::BadRequest("no file provided".to_string()))
}

// ── Attachment 族（11 端点）──────────────────────────────────────────────────

#[allow(non_snake_case)]
pub async fn u2_attachment_list_with_meeting(
    pool: Extension<Pool>,
    axum::extract::Path(meeting_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            &format!("SELECT {U2_ATTACHMENT_COLS} FROM x_meeting_attachment WHERE meeting_id = $1 ORDER BY create_time"),
            &[&meeting_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(u2_attachment_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// 附件读归属谓词（`$2` = 会话身份）：上传者 `person`、所属会议 `creator`，或调用者管理员。
/// 谓词写进 SQL WHERE，不做「先查后判」；归属列为 NULL 时不命中（fail-closed）。
const U2_ATTACHMENT_READ_PREDICATE: &str = "(person = $2 OR EXISTS(\
    SELECT 1 FROM x_meeting m WHERE m.id = x_meeting_attachment.meeting_id AND m.creator = $2) \
    OR EXISTS(\
    SELECT 1 FROM auth_person p \
      JOIN auth_person_role pr ON pr.person_id = p.id \
      JOIN auth_role r ON r.id = pr.role_id \
     WHERE (p.unique_id = $2 OR p.id = $2) \
       AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false))";

#[allow(non_snake_case)]
pub async fn u2_attachment_get(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT {U2_ATTACHMENT_COLS} FROM x_meeting_attachment WHERE id = $1 AND ({U2_ATTACHMENT_READ_PREDICATE})"
            ),
            &[&id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        // 谓词已拒绝：区分「行不存在」与「无权读」。此读不参与授权判定。
        let exists = client
            .query_opt("SELECT 1 FROM x_meeting_attachment WHERE id = $1", &[&id])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .is_some();
        return Err(if exists {
            AppError::Forbidden
        } else {
            AppError::NotFound
        });
    };
    Ok(Json(ActionResult::success(u2_attachment_json(&row))))
}

#[allow(non_snake_case)]
pub async fn u2_attachment_download(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((id, _stream)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    u2_attachment_guard(&client, &pool, &session, &id).await?;
    let row = client
        .query_opt(
            "SELECT file_name, mime_type, content FROM x_meeting_attachment WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    let content_b64: Option<String> = row.get("content");
    match content_b64 {
        Some(b64) if !b64.is_empty() => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(id)),
                (
                    "fileName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("file_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "contentType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                ("contentBase64".to_string(), Value::String(b64)),
                (
                    "stream".to_string(),
                    Value::Bool(_stream.eq_ignore_ascii_case("true") || _stream == "1"),
                ),
            ]),
        )))),
        _ => Err(AppError::NotFound),
    }
}

#[allow(non_snake_case)]
pub async fn u2_attachment_update(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: Option<axum::extract::Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_attachment_update_inner(pool, session, id, body).await
}

#[allow(non_snake_case)]
pub async fn u2_attachment_update_callback(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path((id, callback)): axum::extract::Path<(String, String)>,
    body: Option<axum::extract::Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    tracing::debug!(callback, attachment = %id, "attachment update via callback route");
    u2_attachment_update_inner(pool, session, id, body).await
}

async fn u2_attachment_update_inner(
    pool: Extension<Pool>,
    session: shared::session::Session,
    id: String,
    body: Option<axum::extract::Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    u2_attachment_guard(&client, &pool, &session, &id).await?;

    let payload = body.map(|Json(v)| v).unwrap_or(Value::Null);
    let file_name = payload.get("fileName").and_then(|v| v.as_str());
    let content_b64 = payload.get("contentBase64").and_then(|v| v.as_str());

    // 内容更新走同一 fail-loud 通道：先 blob 校验再落元数据。
    let new_length: Option<i64> = if let Some(b64) = content_b64 {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|_| AppError::BadRequest("contentBase64 is not valid base64".to_string()))?;
        let row = client
            .query_opt(
                "SELECT file_name FROM x_meeting_attachment WHERE id = $1",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        let current_name: String = row
            .map(|r| r.get::<_, Option<String>>("file_name").unwrap_or_default())
            .unwrap_or_default();
        let key = u2_attachment_blob_key(&id, file_name.unwrap_or(&current_name))?;
        u2_persist_blob_verified(&pool, &key, &bytes).await?;
        Some(bytes.len() as i64)
    } else {
        None
    };

    let count = client
        .execute(
            "UPDATE x_meeting_attachment SET \
                file_name = COALESCE($2, file_name), \
                content = COALESCE($3, content), \
                length = COALESCE($4, length), \
                update_time = NOW() \
             WHERE id = $1",
            &[&id, &file_name, &content_b64, &new_length],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if count == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("updated".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn u2_attachment_create_from_processplatform(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let meeting_id = payload
        .get("meetingId")
        .or_else(|| payload.get("meetingId"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::BadRequest("meetingId is required".to_string()))?;
    let site = payload
        .get("site")
        .or_else(|| payload.get("site"))
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let title = payload
        .get("title")
        .or_else(|| payload.get("title"))
        .and_then(|v| v.as_str())
        .unwrap_or("processplatform attachment");

    let client = shared::db::acquire(&pool).await?;
    if u2_meeting_creator(&client, meeting_id).await?.is_none() {
        return Err(AppError::BadRequest("meeting not found".to_string()));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let person = sess.person_unique.clone();
    client
        .execute(
            "INSERT INTO x_meeting_attachment (id, meeting_id, person, file_name, extension, length, summary, content, storage_key, create_time) \
             VALUES ($1, $2, $3, $4, '', 0, FALSE, NULL, NULL, NOW())",
            &[&id, &meeting_id, &person, &title],
        )
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "processplatform attachment reference insert failed");
            AppError::Internal
        })?;
    drop(client);
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "meetingId".to_string(),
                Value::String(meeting_id.to_string()),
            ),
            ("site".to_string(), Value::String(site.to_string())),
            ("title".to_string(), Value::String(title.to_string())),
        ]),
    ))))
}

async fn u2_attachment_paged(
    pool: Extension<Pool>,
    id: String,
    count: i64,
    backward: bool,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if count <= 0 || count > 200 {
        return Err(AppError::BadRequest(
            "count must be within 1..=200".to_string(),
        ));
    }
    let client = shared::db::acquire(&pool).await?;
    let exists = client
        .query_opt("SELECT id FROM x_meeting_attachment WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .is_some();
    if !exists {
        return Err(AppError::NotFound);
    }
    let op: &str = if backward { "<" } else { ">" };
    let order: &str = if backward { "DESC" } else { "ASC" };
    let sql = format!(
        "SELECT {U2_ATTACHMENT_COLS} FROM x_meeting_attachment \
         WHERE create_time {op} (SELECT create_time FROM x_meeting_attachment WHERE id = $1) \
         ORDER BY create_time {order} LIMIT $2"
    );
    let rows = client
        .query(&sql, &[&id, &count])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<Value> = rows.iter().map(u2_attachment_json).collect();
    // O2 next/prev 语义均按时间正序呈现窗口内容
    if backward {
        data.reverse();
    }
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn u2_attachment_list_next(
    pool: Extension<Pool>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let count: i64 = count
        .parse()
        .map_err(|_| AppError::BadRequest("invalid count".to_string()))?;
    u2_attachment_paged(pool, id, count, false).await
}

#[allow(non_snake_case)]
pub async fn u2_attachment_list_prev(
    pool: Extension<Pool>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let count: i64 = count
        .parse()
        .map_err(|_| AppError::BadRequest("invalid count".to_string()))?;
    u2_attachment_paged(pool, id, count, true).await
}

#[allow(non_snake_case)]
pub async fn u2_attachment_upload(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((meeting_id, summary)): axum::extract::Path<(String, String)>,
    form: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let summary = matches!(summary.as_str(), "true" | "1");
    let (fname, mime, data) = u2_extract_multipart(form).await?;
    let filename = fname.unwrap_or_else(|| "upload.bin".to_string());
    u2_attachment_store_new(
        &pool,
        &sess,
        &meeting_id,
        summary,
        &filename,
        mime.as_deref(),
        data,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn u2_attachment_upload_callback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((meeting_id, summary, callback)): axum::extract::Path<(
        String,
        String,
        String,
    )>,
    form: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    tracing::debug!(callback, meeting = %meeting_id, "attachment upload via callback route");
    let summary = matches!(summary.as_str(), "true" | "1");
    let (fname, mime, data) = u2_extract_multipart(form).await?;
    let filename = fname.unwrap_or_else(|| "upload.bin".to_string());
    u2_attachment_store_new(
        &pool,
        &sess,
        &meeting_id,
        summary,
        &filename,
        mime.as_deref(),
        data,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn u2_attachment_delete(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    u2_attachment_guard(&client, &pool, &session, &id).await?;
    let key_row = client
        .query_opt(
            "SELECT storage_key FROM x_meeting_attachment WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let count = client
        .execute("DELETE FROM x_meeting_attachment WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if count == 0 {
        return Err(AppError::NotFound);
    }
    if let Some(row) = key_row {
        if let Some(key) = row.get::<_, Option<String>>("storage_key") {
            if let Err(e) = shared::storage::storage_with_pool((*pool).clone())
                .delete(&key)
                .await
            {
                tracing::warn!(key, error = %e, "blob delete failed after attachment delete");
            }
        }
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── Building 族补齐（create / delete / edit：o2server buildingEditAvailable ≈ is_admin）──

async fn u2_building_name_taken(
    client: &deadpool_postgres::tokio_postgres::Client,
    raw_name: &str,
    exclude_id: Option<&str>,
) -> Result<bool, AppError> {
    let target = u2_normalize_name(raw_name);
    if target.is_empty() {
        return Ok(false);
    }
    let rows = client
        .query(
            "SELECT name FROM x_meeting_building WHERE ($1::text IS NULL OR id != $1)",
            &[&exclude_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows
        .iter()
        .any(|r| u2_normalize_name(&r.get::<_, String>("name")) == target))
}

#[allow(non_snake_case)]
pub async fn u2_building_create(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    u2_require_admin(&pool.0, &session).await?;

    let name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("name is required".to_string()))?;
    if u2_building_name_taken(&client, name, None).await? {
        return Err(AppError::BadRequest(format!(
            "building already exists: {}",
            name
        )));
    }

    let address = payload.get("address").and_then(|v| v.as_str());
    let description = payload.get("description").and_then(|v| v.as_str());
    let id = uuid::Uuid::new_v4().to_string();

    client
        .execute(
            "INSERT INTO x_meeting_building (id, name, address, description, create_time) VALUES ($1, $2, $3, $4, NOW())",
            &[&id, &name, &address, &description],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name.to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn u2_building_edit(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    u2_require_admin(&pool.0, &session).await?;

    let exists = client
        .query_opt("SELECT id FROM x_meeting_building WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .is_some();
    if !exists {
        return Err(AppError::NotFound);
    }

    let name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(name) = name {
        if u2_building_name_taken(&client, name, Some(&id)).await? {
            return Err(AppError::BadRequest(format!(
                "building already exists: {}",
                name
            )));
        }
    }
    let address = payload.get("address").and_then(|v| v.as_str());
    let description = payload.get("description").and_then(|v| v.as_str());

    let count = client
        .execute(
            "UPDATE x_meeting_building SET \
                name = COALESCE($2, name), address = COALESCE($3, address), description = COALESCE($4, description) \
             WHERE id = $1",
            &[&id, &name, &address, &description],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("updated".to_string(), Value::Bool(count > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn u2_building_delete(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    u2_require_admin(&pool.0, &session).await?;

    let in_use: i64 = client
        .query_one(
            "SELECT COUNT(*) AS n FROM x_meeting_room WHERE building_id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("n");
    if in_use > 0 {
        return Err(AppError::BadRequest(format!(
            "building still referenced by {in_use} room(s)"
        )));
    }
    let count = client
        .execute("DELETE FROM x_meeting_building WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if count == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── Config 族补齐（POST save + GET manage 读视图）────────────────────────────

#[allow(non_snake_case)]
pub async fn u2_config_save(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    u2_require_admin(&pool.0, &session).await?;

    let config_key = payload
        .get("configKey")
        .or_else(|| payload.get("configKey"))
        .or_else(|| payload.get("key"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::BadRequest("configKey is required".to_string()))?
        .to_string();
    let config_value = payload
        .get("configValue")
        .or_else(|| payload.get("configValue"))
        .or_else(|| payload.get("value"))
        .map(|v| match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })
        .ok_or_else(|| AppError::BadRequest("configValue is required".to_string()))?;

    let updated = client
        .execute(
            "UPDATE x_meeting_config SET config_value = $2, update_time = NOW() WHERE config_key = $1",
            &[&config_key, &config_value],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if updated == 0 {
        client
            .execute(
                "INSERT INTO x_meeting_config (id, config_key, config_value, create_time, update_time) \
                 VALUES ($1, $2, $3, NOW(), NOW())",
                &[&uuid::Uuid::new_v4().to_string(), &config_key, &config_value],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("configKey".to_string(), Value::String(config_key)),
            ("configValue".to_string(), Value::String(config_value)),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn u2_config_manage_get(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            // update_time 列是 TEXT（o2 风格格式化时间串），to_char(text, ...) 在 PG 不存在
            // 该重载（42883 → 500，O10 实证）；文本列直接 SELECT 即是展示格式。
            "SELECT config_key, config_value, update_time FROM x_meeting_config ORDER BY config_key",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "configKey".to_string(),
                    Value::String(row.get("config_key")),
                ),
                (
                    "configValue".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("config_value")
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

// ── Meeting 族补齐（IDOR 删除 / modify / PUT save / GET checkin）────────────

#[allow(non_snake_case)]
pub async fn u2_meeting_delete_owned(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let mut client = shared::db::acquire(&pool).await?;
    let creator = u2_meeting_creator(&client, &id).await?;
    let Some(creator) = creator else {
        return Err(AppError::NotFound);
    };
    shared::middleware::require_owner(&pool.0, &session, &creator).await?;

    // 级联删除：邀请与会议两写必须原子，中途失败留「会议在而邀请全失」的幽灵会议。
    let tx = client.transaction().await?;
    tx.execute("DELETE FROM x_meeting_invite WHERE meeting_id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute("DELETE FROM x_meeting WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn u2_meeting_modify(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let creator = u2_meeting_creator(&client, &id).await?;
    let Some(creator) = creator else {
        return Err(AppError::NotFound);
    };
    shared::middleware::require_owner(&pool.0, &session, &creator).await?;

    let title = payload
        .get("title")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let content = payload.get("content").and_then(|v| v.as_str());
    let room_id = payload
        .get("roomId")
        .or_else(|| payload.get("roomId"))
        .and_then(|v| v.as_str());

    let count = client
        .execute(
            "UPDATE x_meeting SET \
                title = COALESCE($2, title), content = COALESCE($3, content), room_id = COALESCE($4, room_id) \
             WHERE id = $1",
            &[&id, &title, &content, &room_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("modified".to_string(), Value::Bool(count > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn u2_meeting_put_save(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let creator = u2_meeting_creator(&client, &id).await?;
    let Some(creator) = creator else {
        return Err(AppError::NotFound);
    };
    shared::middleware::require_owner(&pool.0, &session, &creator).await?;

    let title = payload
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let content = payload.get("content").and_then(|v| v.as_str());
    let start_time = payload
        .get("startTime")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let end_time = payload
        .get("endTime")
        .and_then(|v| v.as_str())
        .unwrap_or_default();

    let count = client
        .execute(
            "UPDATE x_meeting SET title = $2, content = $3, start_time = $4, end_time = $5 WHERE id = $1",
            &[&id, &title, &content, &start_time, &end_time],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if count == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// o2server ActionCheckIn.execute(effectivePerson, id)：以当前登录人签到。
#[allow(non_snake_case)]
pub async fn u2_meeting_checkin_get(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    if u2_meeting_creator(&client, &id).await?.is_none() {
        return Err(AppError::NotFound);
    }
    let person = sess.person_unique.clone();
    let checkin_id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_meeting_checkin (id, meeting_id, person, checkin_time) VALUES ($1, $2, $3, NOW())",
            &[&checkin_id, &id, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(checkin_id)),
            ("meetingId".to_string(), Value::String(id)),
            ("person".to_string(), Value::String(person)),
            ("checkedIn".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── OpenMeeting 根端点（开放会议服务器配置读视图）────────────────────────────

#[allow(non_snake_case)]
pub async fn u2_openmeeting_get(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT config_key, config_value FROM x_meeting_config WHERE config_key LIKE 'openmeeting%' ORDER BY config_key",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut map = serde_json::Map::new();
    map.insert("enable".to_string(), Value::Bool(false));
    for row in &rows {
        let key: String = row.get("config_key");
        let val: String = row
            .get::<_, Option<String>>("config_value")
            .unwrap_or_default();
        let short = key.trim_start_matches("openmeeting.").to_string();
        if short == "enable" {
            map.insert(
                "enable".to_string(),
                Value::Bool(val.eq_ignore_ascii_case("true") || val == "1"),
            );
        } else {
            map.insert(short, Value::String(val));
        }
    }
    Ok(Json(ActionResult::success(Value::Object(map))))
}

// ── Room 族补齐（create / delete / edit / setPhoto）─────────────────────────

async fn u2_room_name_taken(
    client: &deadpool_postgres::tokio_postgres::Client,
    raw_name: &str,
    exclude_id: Option<&str>,
) -> Result<bool, AppError> {
    let target = u2_normalize_name(raw_name);
    if target.is_empty() {
        return Ok(false);
    }
    let rows = client
        .query(
            "SELECT name FROM x_meeting_room WHERE ($1::text IS NULL OR id != $1)",
            &[&exclude_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows
        .iter()
        .any(|r| u2_normalize_name(&r.get::<_, String>("name")) == target))
}

#[allow(non_snake_case)]
pub async fn u2_room_create(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    u2_require_admin(&pool.0, &session).await?;

    let name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("name is required".to_string()))?;
    if u2_room_name_taken(&client, name, None).await? {
        return Err(AppError::BadRequest(format!(
            "room already exists: {}",
            name
        )));
    }

    let building_id = payload
        .get("buildingId")
        .or_else(|| payload.get("buildingId"))
        .and_then(|v| v.as_str());
    let floor = payload.get("floor").and_then(|v| v.as_str());
    let capacity = payload
        .get("capacity")
        .and_then(|v| v.as_i64())
        .map(|v| v as i32)
        .unwrap_or(0);
    let equipment = payload
        .get("equipment")
        .map(|v| v.to_string())
        .unwrap_or_else(|| "{}".to_string());
    let description = payload.get("description").and_then(|v| v.as_str());
    let id = uuid::Uuid::new_v4().to_string();

    client
        .execute(
            "INSERT INTO x_meeting_room (id, name, building_id, floor, capacity, equipment, description, create_time) \
             VALUES ($1, $2, $3, $4, $5, to_jsonb($6::text), $7, NOW())",
            &[&id, &name, &building_id, &floor, &capacity, &equipment, &description],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name.to_string())),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn u2_room_edit(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    u2_require_admin(&pool.0, &session).await?;

    let exists = client
        .query_opt("SELECT id FROM x_meeting_room WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .is_some();
    if !exists {
        return Err(AppError::NotFound);
    }

    let name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(name) = name {
        if u2_room_name_taken(&client, name, Some(&id)).await? {
            return Err(AppError::BadRequest(format!(
                "room already exists: {}",
                name
            )));
        }
    }
    let capacity = payload
        .get("capacity")
        .and_then(|v| v.as_i64())
        .map(|v| v as i32);
    let description = payload.get("description").and_then(|v| v.as_str());

    let count = client
        .execute(
            "UPDATE x_meeting_room SET \
                name = COALESCE($2, name), capacity = COALESCE($3, capacity), description = COALESCE($4, description) \
             WHERE id = $1",
            &[&id, &name, &capacity, &description],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("updated".to_string(), Value::Bool(count > 0)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn u2_room_delete(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    u2_require_admin(&pool.0, &session).await?;

    let count = client
        .execute("DELETE FROM x_meeting_room WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if count == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// o2server ActionSetPhoto：multipart 上传照片字节。落地为 x_meeting_room_photo 行
/// （photo_url 存 base64 回放数据，photo_name 存文件名）。
#[allow(non_snake_case)]
pub async fn u2_room_set_photo(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    form: axum::extract::Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    let (_fname, _mime, data) = u2_extract_multipart(form).await?;
    if data.is_empty() {
        return Err(AppError::BadRequest("empty photo upload".to_string()));
    }
    let client = shared::db::acquire(&pool).await?;
    let exists = client
        .query_opt("SELECT id FROM x_meeting_room WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .is_some();
    if !exists {
        return Err(AppError::NotFound);
    }
    let photo_id = uuid::Uuid::new_v4().to_string();
    let photo_name = _fname.unwrap_or_else(|| "photo.bin".to_string());
    let b64 = base64::engine::general_purpose::STANDARD.encode(&data);
    client
        .execute(
            "INSERT INTO x_meeting_room_photo (id, room_id, photo_name, photo_url, create_time) \
             VALUES ($1, $2, $3, $4, NOW())",
            &[&photo_id, &id, &photo_name, &b64],
        )
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, room = %id, "room photo insert failed");
            AppError::Internal
        })?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(photo_id)),
            ("roomId".to_string(), Value::String(id)),
            ("photoName".to_string(), Value::String(photo_name)),
            (
                "size".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
        ]),
    ))))
}
