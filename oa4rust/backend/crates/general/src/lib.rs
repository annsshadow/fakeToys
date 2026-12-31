// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

mod routes;

use axum::{Json, extract::Extension};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

pub async fn area_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, level, parent_id FROM district WHERE level = $1 ORDER BY name",
            &[&"province"],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut district_map = serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "level".to_string(),
                    Value::String(row.get::<_, Option<String>>("level").unwrap_or_default()),
                ),
            ]);
            if let Some(parent_id) = row.get::<_, Option<String>>("parent_id") {
                district_map.insert("parentId".to_string(), Value::String(parent_id));
            }
            Value::Object(district_map)
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

pub async fn security_clearance_enable(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) as cnt FROM GEN_DICT WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let count: i64 = row.get("cnt");

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("enable".to_string(), Value::Bool(count > 0))]),
    ))))
}

pub async fn is_workday(
    pool: Extension<Pool>,
    axum::extract::Path(date): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if date.is_empty() {
        return Ok(Json(ActionResult::error("date is required")));
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT is_workday FROM x_general_assemble_worktime WHERE date = $1 LIMIT 1",
            &[&date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let configured = row.and_then(|r| r.get::<_, Option<bool>>("is_workday"));
    let is_work = workday_value(configured, &date);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("date".to_string(), Value::String(date)),
            ("value".to_string(), Value::Bool(is_work)),
        ]),
    ))))
}

/// 工作日判定：优先 `x_general_assemble_worktime` 显式配置，无配置时按真实星期回退（周一至周五）。
pub fn workday_value(configured: Option<bool>, date: &str) -> bool {
    if let Some(flag) = configured {
        return flag;
    }
    // 与 general_assemble_control::worktime_fallback_weekday 同一真日历星期回退：
    // Sakamoto 算法，0=Mon..6=Sun，周一至周五为工作日；非法日期 fail-closed 为 false。
    if date.len() != 10
        || !date.is_ascii()
        || date.as_bytes()[4] != b'-'
        || date.as_bytes()[7] != b'-'
    {
        return false;
    }
    let y: i32 = date[0..4].parse().unwrap_or(2000);
    let m: u32 = date[5..7].parse().unwrap_or(1);
    let d: u32 = date[8..10].parse().unwrap_or(1);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return false;
    }
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut yy = y;
    if m < 3 {
        yy -= 1;
    }
    let raw = (yy + yy / 4 - yy / 100 + yy / 400 + T[(m - 1) as usize] + d as i32).rem_euclid(7);
    ((raw + 6) % 7) < 5
}

pub use routes::general_router;

#[cfg(test)]
mod issue734_tests {
    use super::workday_value;

    #[test]
    fn issue734_is_workday_uses_config_then_weekday_fallback() {
        // 2026-01-03 周六调休上班；2026-01-05 周一放假
        assert!(workday_value(Some(true), "2026-01-03"));
        assert!(!workday_value(Some(false), "2026-01-05"));
        // 无配置时按真实星期：2026-01-05 周一为工作日，2026-01-03 周六休息
        assert!(workday_value(None, "2026-01-05"));
        assert!(!workday_value(None, "2026-01-03"));
        assert!(!workday_value(None, "invalid-date"));
    }
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::general_router(pool)
}
