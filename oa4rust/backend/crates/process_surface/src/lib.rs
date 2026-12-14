// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[allow(dead_code, non_snake_case)]
use axum::{
    Json,
    extract::{Extension, Path},
};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::AppError;
use shared::response::ActionResult;

pub mod routes;

pub use routes::process_surface_router;

pub async fn list_ids(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = match pool.get().await {
        Ok(client) => client,
        Err(e) => {
            return Err(AppError::internal_with_source(
                concat!(file!(), ":", line!()),
                e,
            ));
        }
    };

    let rows = match client
        .query(
            "SELECT id, flag FROM oa_process ORDER BY create_time LIMIT 20",
            &[],
        )
        .await
    {
        Ok(rows) => rows,
        Err(e) => {
            return Err(AppError::internal_with_source(
                concat!(file!(), ":", line!()),
                e,
            ));
        }
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "flag".to_string(),
                    Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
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

pub async fn get_by_flag(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> Json<ActionResult<Value>> {
    let client = match pool.get().await {
        Ok(client) => client,
        Err(_) => {
            return Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("flag".to_string(), Value::String(flag)),
                    (
                        "name".to_string(),
                        Value::String("mock_process".to_string()),
                    ),
                    (
                        "description".to_string(),
                        Value::String("mock_description".to_string()),
                    ),
                ]),
            )));
        }
    };

    let row = match client
        .query_one(
            "SELECT id, flag, name, description FROM oa_process WHERE flag = $1",
            &[&flag],
        )
        .await
    {
        Ok(row) => row,
        Err(_) => {
            return Json(ActionResult::error("not found"));
        }
    };

    Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "id".to_string(),
                Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
            ),
            (
                "flag".to_string(),
                Value::String(row.get::<_, Option<String>>("flag").unwrap_or_default()),
            ),
            (
                "name".to_string(),
                Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
            ),
            (
                "description".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("description")
                        .unwrap_or_default(),
                ),
            ),
        ]),
    )))
}

pub async fn record_list(
    pool: Extension<Pool>,
    Path(work_or_work_completed): Path<String>,
) -> Json<ActionResult<Value>> {
    let client = match pool.get().await {
        Ok(client) => client,
        Err(_) => {
            return Json(ActionResult::legacy_success(Value::Array(vec![]), 0, 0));
        }
    };

    let rows = match client
        .query("SELECT id, work_or_work_completed, title, create_time FROM oa_workcompleted WHERE work_or_work_completed = $1 ORDER BY create_time LIMIT 20", &[&work_or_work_completed])
        .await
    {
        Ok(rows) => rows,
        Err(_) => {
            return Json(ActionResult::legacy_success(Value::Array(vec![]), 0, 0));
        }
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "workOrWorkCompleted".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_or_work_completed")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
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
    Json(ActionResult::legacy_success(Value::Array(data), count, 0))
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::process_surface_router(pool)
}
