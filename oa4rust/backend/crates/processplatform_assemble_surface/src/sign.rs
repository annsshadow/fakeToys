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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xjob = $1 ORDER BY \"xcreateTime\" DESC",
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
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(taskId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // t440：写方法却只 SELECT 一行就返回成功，且无会话门。
    // 最小闭环：归属门（u4_require_ppc_person 内含会话门，PP_C_DOC_SIGN 行缺失/空归属 →
    // fail-closed 403，admin 放行）→ 存在性校验（行缺失 404）→ 写库路径=UPDATE
    // "xupdateTime"（PP_C_DOC_SIGN 无签名内容列，无真实签名写路径，与 correlation 对称；
    // 写语义与同族 data.rs/correlation.rs 的 update 一致）→ 读回 IdTimeRow。绝不假成功。
    crate::u4_require_ppc_person(&pool.0, session, "PP_C_DOC_SIGN", &taskId).await?;
    let client = shared::db::acquire(&pool.0).await?;
    if client
        .execute(
            "UPDATE PP_C_DOC_SIGN SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&taskId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        == 0
    {
        return Err(AppError::NotFound);
    }
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
            &[&taskId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(IdTimeRow::from_row(&row)))),
        None => Err(AppError::NotFound),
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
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
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if row.is_none() {
        return Ok(Json(ActionResult::error("sign not found")));
    }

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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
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
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_DOC_SIGN WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if row.is_none() {
        return Ok(Json(ActionResult::error("sign not found")));
    }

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
