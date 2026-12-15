// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

#[allow(non_snake_case)]
pub async fn keylock_lock(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xtitle, xperson, xidentity, create_time AS \"xcreateTime\", update_time AS \"xupdateTime\" FROM PP_C_KEYLOCK WHERE xid = $1",
            &[&id],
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
        None => Ok(Json(ActionResult::error("keylock not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn keylock_lock_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_KEYLOCK SET update_time = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("keylock not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, create_time AS \"xcreateTime\", update_time AS \"xupdateTime\" FROM PP_C_KEYLOCK WHERE xid = $1",
            &[&id],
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
        None => Ok(Json(ActionResult::error("keylock not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn keylock_u2_lock(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(wi): Json<U2KeylockLockWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = u4_require_session(session)?;
    u2_keylock_lock(&pool, &sess, wi).await
}

#[allow(non_snake_case)]
pub async fn keylock_u2_lock_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(wi): Json<U2KeylockLockWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = u4_require_session(session)?;
    u2_keylock_lock(&pool, &sess, wi).await
}
#[derive(Debug, Default, Deserialize)]
#[allow(non_snake_case)]
pub struct U2KeylockLockWi {
    #[serde(default)]
    pub key: Option<String>,
}
