// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::dto::data_list_row::DataListRow;
use axum::{
    Json, Router,
    extract::{Extension, Path, Query},
};
use deadpool_postgres::Pool;
use serde::Serialize;
use serde_json::Value;
use shared::{error::AppError, middleware::is_admin, response::ActionResult, session::Session};

pub mod dto;
pub mod routes;

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

// --- Request/Response DTOs ---

#[derive(Debug, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminInfo {
    pub id: String,
    pub unit_name: String,
    pub unit_ou: String,
    pub admin_name: String,
    pub admin: String,
    pub admin_level: String,
}

#[derive(Debug, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmployeeConfigInfo {
    pub id: String,
    pub top_unit_name: String,
    pub top_unit_ou: String,
    pub unit_name: String,
    pub unit_ou: String,
    pub employee_name: String,
    pub employee_number: String,
    pub config_type: String,
    pub emp_in_top_unit_time: String,
}

#[derive(Debug, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticalCycleInfo {
    pub id: String,
    pub top_unit_name: String,
    pub unit_name: String,
    pub cycle_year: String,
    pub cycle_month: String,
    pub cycle_start_date_string: String,
    pub cycle_end_date_string: String,
    pub description: String,
}

// --- Handlers ---

/// 考勤管理员判定：x_attendance_admin 登记的 admin（与全局 admin 二选一即过）。
async fn is_attendance_admin(pool: &Pool, person_unique: &str) -> Result<bool, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT 1 FROM x_attendance_admin WHERE admin = $1 LIMIT 1",
            &[&person_unique.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row.is_some())
}

fn require_session(session: Option<Extension<Session>>) -> Result<Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

fn parse_page(query: &std::collections::HashMap<String, String>) -> (i64, i64, i64) {
    let page = query
        .get("page")
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(1)
        .max(1);
    let size = query
        .get("size")
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(20)
        .clamp(1, 200);
    let offset = page.saturating_sub(1).saturating_mul(size);
    (page, size, offset)
}

#[cfg(test)]
mod pagination_tests {
    use super::parse_page;
    use std::collections::HashMap;

    #[test]
    fn defaults_and_clamping() {
        let empty = HashMap::new();
        assert_eq!(parse_page(&empty), (1, 20, 0));

        let invalid = HashMap::from([
            ("page".to_string(), "0".to_string()),
            ("size".to_string(), "-5".to_string()),
        ]);
        assert_eq!(parse_page(&invalid), (1, 1, 0));

        let non_numeric = HashMap::from([
            ("page".to_string(), "abc".to_string()),
            ("size".to_string(), "".to_string()),
        ]);
        assert_eq!(parse_page(&non_numeric), (1, 20, 0));

        let oversized = HashMap::from([
            ("page".to_string(), "99999999999999999999".to_string()),
            ("size".to_string(), "999".to_string()),
        ]);
        let (page, size, offset) = parse_page(&oversized);
        assert_eq!(page, 1, "超出 i64 的 page 收敛到 1");
        assert_eq!(size, 200);
        assert_eq!(offset, page.saturating_sub(1).saturating_mul(size));
    }

    #[test]
    fn page_two_offset_is_exclusive_of_page_one() {
        let query = HashMap::from([
            ("page".to_string(), "2".to_string()),
            ("size".to_string(), "20".to_string()),
        ]);
        let (page, size, offset) = parse_page(&query);
        assert_eq!((page, size, offset), (2, 20, 20));
    }
}

#[allow(non_snake_case)]
pub async fn list_admins(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, unit_name, unit_ou, admin_name, admin, admin_level FROM x_attendance_admin ORDER BY create_time LIMIT 200",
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
                    "unitName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("unit_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitOu".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_ou").unwrap_or_default()),
                ),
                (
                    "adminName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("admin_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "admin".to_string(),
                    Value::String(row.get::<_, Option<String>>("admin").unwrap_or_default()),
                ),
                (
                    "adminLevel".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("admin_level")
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
pub async fn list_employee_configs(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, top_unit_name, top_unit_ou, unit_name, unit_ou, employee_name, employee_number, config_type, emp_in_top_unit_time FROM x_attendance_employee_config ORDER BY create_time LIMIT 200",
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
                    "topUnitName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("top_unit_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "topUnitOu".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("top_unit_ou")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("unit_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitOu".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_ou").unwrap_or_default()),
                ),
                (
                    "employeeName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("employee_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "employeeNumber".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("employee_number")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "configType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("config_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "empInTopUnitTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("emp_in_top_unit_time")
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
pub async fn list_statistical_cycles(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, top_unit_name, unit_name, COALESCE(cycle_year, year) AS cycle_year, \
             COALESCE(cycle_month, month) AS cycle_month, cycle_start_date_string, \
             cycle_end_date_string, description FROM x_attendance_statistical_cycle \
             ORDER BY create_time LIMIT 200",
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
                    "topUnitName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("top_unit_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("unit_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "cycleYear".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("cycle_year")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "cycleMonth".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("cycle_month")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "cycleStartDateString".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("cycle_start_date_string")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "cycleEndDateString".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("cycle_end_date_string")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(
        serde_json::to_value(DataListRow {
            count: data.len(),
            data,
        })
        .expect("DataListRow 必须可序列化"),
    )))
}

pub fn attendance_router(pool: Pool) -> Router {
    routes::attendance_router(pool)
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::attendance_router(pool)
}

#[allow(non_snake_case)]
pub async fn list_check_in_records(
    pool: Extension<Pool>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (_page, size, offset) = parse_page(&query);

    let total: i64 = client
        .query_one("SELECT COUNT(*) AS n FROM x_attendance_record", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("n");

    let rows = client
        .query(
            "SELECT id, user_id, check_in_time, check_out_time, status FROM x_attendance_record \
             ORDER BY check_in_time DESC, id DESC LIMIT $1 OFFSET $2",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("userId".to_string(), Value::String(row.get("user_id"))),
                (
                    "checkInTime".to_string(),
                    Value::String(row.get("check_in_time")),
                ),
                (
                    "checkOutTime".to_string(),
                    row.get::<_, Option<String>>("check_out_time")
                        .map(Value::String)
                        .unwrap_or_default(),
                ),
                ("status".to_string(), Value::String(row.get("status"))),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        size,
    )))
}

#[allow(non_snake_case)]
pub async fn list_schedule_rules(
    pool: Extension<Pool>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (_page, size, offset) = parse_page(&query);

    let total: i64 = client
        .query_one("SELECT COUNT(*) AS n FROM x_attendance_rule", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("n");

    let rows = client
        .query(
            "SELECT id, name, start_time, end_time FROM x_attendance_rule \
             ORDER BY name, id LIMIT $1 OFFSET $2",
            &[&size, &offset],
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
                    "startTime".to_string(),
                    Value::String(row.get("start_time")),
                ),
                ("endTime".to_string(), Value::String(row.get("end_time"))),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        size,
    )))
}

#[allow(non_snake_case)]
pub async fn list_appeal_records(
    pool: Extension<Pool>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (_page, size, offset) = parse_page(&query);

    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) AS n FROM x_attendance_appeal_info",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("n");

    let rows = client
        .query(
            "SELECT id, person_id, COALESCE(NULLIF(audit_status,''), appeal_status) AS appeal_status, creator, create_time \
             FROM x_attendance_appeal_info ORDER BY create_time DESC LIMIT $1 OFFSET $2",
            &[&size, &offset],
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
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("appeal_status")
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

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        size,
    )))
}

#[allow(non_snake_case)]
pub async fn submit_appeal(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    // 申诉人/创建者以会话登录人为事实源：客户端 personId 可伪造（替别人提申诉）
    let person_id = sess.person_unique.clone();
    let appeal_date = payload
        .get("appealDate")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let reason = payload
        .get("reason")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let creator = sess.person_unique.clone();

    let new_id = uuid::Uuid::new_v4().to_string();

    let result = client
        .execute(
            "INSERT INTO x_attendance_appeal_info (id, person_id, appeal_date, reason, appeal_status, creator, create_time) VALUES ($1, $2, $3, $4, 'appealed', $5, NOW())",
            &[&new_id, &person_id, &appeal_date, &reason, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(new_id)),
            ("personId".to_string(), Value::String(person_id)),
            ("appealDate".to_string(), Value::String(appeal_date)),
            ("status".to_string(), Value::String("appealed".to_string())),
            (
                "submitted".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn audit_appeal(
    pool: Extension<Pool>,
    session: Extension<Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 审核（批/驳）=考勤管理员动作：此前任何登录人可批任意申诉
    if !is_admin(&pool.0, &session.person_unique).await
        && !is_attendance_admin(&pool, &session.person_unique).await?
    {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;

    let id = payload
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let audit_status = payload
        .get("auditStatus")
        .and_then(|v| v.as_str())
        .unwrap_or("approved");

    let result = client
        .execute(
            "UPDATE x_attendance_appeal_info SET audit_status = $1, update_time = NOW() WHERE id = $2",
            &[&audit_status, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("attendance appeal not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "audited".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn archive_appeal(
    pool: Extension<Pool>,
    session: Extension<Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归档=考勤管理员动作（同 audit_appeal 口径）
    if !is_admin(&pool.0, &session.person_unique).await
        && !is_attendance_admin(&pool, &session.person_unique).await?
    {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_attendance_appeal_info SET archived = true, update_time = NOW() WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("attendance appeal not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "archived".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}
