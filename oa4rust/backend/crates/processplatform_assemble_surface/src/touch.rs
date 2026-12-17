// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

// 这三处没有 Row：count 是 UPDATE 的受影响行数，响应用字面量 Map 构造，
// 字段清单靠该字面量维持 count 键可见（改成 DTO 后它整块从快照里消失）。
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

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count as i64)),
        )]),
    ))))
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

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count as i64)),
        )]),
    ))))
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

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "count".to_string(),
            Value::Number(serde_json::Number::from(count as i64)),
        )]),
    ))))
}
