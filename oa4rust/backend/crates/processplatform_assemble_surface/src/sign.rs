// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::idtime::IdTimeRow;

#[allow(non_snake_case)]
pub async fn sign_download_scrawlId(
    pool: Extension<Pool>,
    axum::extract::Path(scrawlId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xwork, xtask, xperson, xidentity, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
            &[&scrawlId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("sign not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn sign_list_job_job(
    pool: Extension<Pool>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xtitle, xwork, xtask, xperson, xidentity, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xjob = $1 ORDER BY \"xcreateTime\" DESC",
            &[&job],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}

#[allow(non_snake_case)]
pub async fn sign_save_task_taskId(
    pool: Extension<Pool>,
    axum::extract::Path(taskId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xwork, xtask, xperson, xidentity, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
            &[&taskId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("sign not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn sign_task_taskId(
    pool: Extension<Pool>,
    axum::extract::Path(taskId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xwork, xtask, xperson, xidentity, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
            &[&taskId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("sign not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn sign_task_taskId_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_DOC_SIGN", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM PP_C_DOC_SIGN WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("sign not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM PP_C_DOC_SIGN WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("sign not found")));
    }

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("sign not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn sign_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xwork, xtask, xperson, xidentity, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("sign not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn sign_id_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_DOC_SIGN", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM PP_C_DOC_SIGN WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("sign not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM PP_C_DOC_SIGN WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("sign not found")));
    }

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("sign not found"))),
    }
}
