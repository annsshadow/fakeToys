// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

#[allow(non_snake_case)]
pub async fn control_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xperson, xidentity, create_time AS \"xcreateTime\", update_time AS \"xupdateTime\" FROM PP_C_KEYLOCK WHERE xwork = $1",
            &[&workOrWorkCompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("xid"))),
                (
                    "createTime".to_string(),
                    Value::String(row.get("xcreateTime")),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(row.get("xupdateTime")),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("control not found"))),
    }
}
