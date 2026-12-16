// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::idtime::IdTimeRow;

#[allow(non_snake_case)]
pub async fn job_latest_work_workcompleted_serial_serial(
    pool: Extension<Pool>,
    axum::extract::Path(serial): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xapplication, \"xapplicationName\", xprocess, \"xprocessName\", xperson, xidentity, xunit, \"xcreatorPerson\", \"xcreatorIdentity\", \"xcreatorUnit\", \"xstartTime\", \"xcompletedTime\", xstatus, \"xcreateTime\", \"xupdateTime\" FROM PP_C_JOB WHERE xid = $1",
            &[&serial],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("job not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn job_v2_job_projection(
    pool: Extension<Pool>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xapplication, \"xapplicationName\", xprocess, \"xprocessName\", xperson, xidentity, xunit, \"xcreatorPerson\", \"xcreatorIdentity\", \"xcreatorUnit\", \"xstartTime\", \"xcompletedTime\", xstatus, \"xcreateTime\", \"xupdateTime\" FROM PP_C_JOB WHERE xid = $1",
            &[&job],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("job not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn job_job_allow_visit_person_person(
    pool: Extension<Pool>,
    axum::extract::Path((job, _person)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xapplication, \"xapplicationName\", xprocess, \"xprocessName\", xperson, xidentity, xunit, \"xcreatorPerson\", \"xcreatorIdentity\", \"xcreatorUnit\", \"xstartTime\", \"xcompletedTime\", xstatus, \"xcreateTime\", \"xupdateTime\" FROM PP_C_JOB WHERE xid = $1",
            &[&job],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("job not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn job_job_find_work_workcompleted(
    pool: Extension<Pool>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xapplication, \"xapplicationName\", xprocess, \"xprocessName\", xperson, xidentity, xunit, \"xcreatorPerson\", \"xcreatorIdentity\", \"xcreatorUnit\", \"xstartTime\", \"xcompletedTime\", xstatus, \"xcreateTime\", \"xupdateTime\" FROM PP_C_JOB WHERE xid = $1",
            &[&job],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("job not found"))),
    }
}
