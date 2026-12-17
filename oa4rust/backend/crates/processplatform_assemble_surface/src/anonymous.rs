// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::count_row::CountRow;

#[allow(non_snake_case)]
pub(crate) async fn anonymous_read_count_credential_core(
    pool: Extension<Pool>,
    credential: String,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) FROM PP_C_READ WHERE xperson = $1",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(CountRow::from_row(&row))))
}

#[allow(non_snake_case)]
pub async fn anonymous_read_count_credential(
    pool: Extension<Pool>,
    axum::extract::Path(credential): axum::extract::Path<String>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    anonymous_read_count_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub async fn anonymous_read_count_credential_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, credential)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    anonymous_read_count_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub(crate) async fn anonymous_task_count_credential_core(
    pool: Extension<Pool>,
    credential: String,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) FROM PP_C_TASK WHERE xperson = $1",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(CountRow::from_row(&row))))
}

#[allow(non_snake_case)]
pub async fn anonymous_task_count_credential(
    pool: Extension<Pool>,
    axum::extract::Path(credential): axum::extract::Path<String>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    anonymous_task_count_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub async fn anonymous_task_count_credential_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, credential)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    anonymous_task_count_credential_core(pool, credential).await
}
