// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

// 这三处没有 Row：count 是 UPDATE 的受影响行数，因此不写 from_row，只构造
// CountRow 字面量（t896）；字段清单工具（t885）会把字面量构造的 DTO 键计入，
// 所以快照里的 count 键不丢。
#[allow(non_snake_case)]
pub async fn touch_expire(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_touch_auth(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let count = client
        .execute("UPDATE pp_c_touch_expire SET xupdatetime = NOW()", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data = serde_json::to_value(crate::dto::count_row::CountRow {
        count: count as i64,
    })
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn touch_passexpired(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_touch_auth(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let count = client
        .execute("UPDATE pp_c_touch_passexpired SET xupdatetime = NOW()", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data = serde_json::to_value(crate::dto::count_row::CountRow {
        count: count as i64,
    })
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn touch_touchdetained(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_touch_auth(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let count = client
        .execute("UPDATE pp_c_touch_detained SET xupdatetime = NOW()", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data = serde_json::to_value(crate::dto::count_row::CountRow {
        count: count as i64,
    })
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(data)))
}
