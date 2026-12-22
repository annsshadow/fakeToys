// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::idtime::IdTimeRow;

#[allow(non_snake_case)]
pub async fn keylock_lock(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // t227 F4：锁信息属于流程业务数据；无会话 401，避免匿名按 id 枚举存在性与时间戳。
    let _sess = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, create_time AS \"xcreateTime\", update_time AS \"xupdateTime\" FROM PP_C_KEYLOCK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("keylock not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn keylock_lock_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // t227 F4：写臂先取会话，再按持有者判定；pp_c_keylock.xperson 是持有者
    // （u2_keylock_lock 写入）。遗留行没有持有者时无法归属，只允许 admin 改动。
    let sess = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let holder = client
        .query_opt("SELECT xperson FROM PP_C_KEYLOCK WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match holder {
        None => return Ok(Json(ActionResult::error("keylock not found"))),
        Some(row) => {
            let holder: Option<String> = row.get("xperson");
            let holder = holder.as_deref().map(str::trim).filter(|s| !s.is_empty());
            let mine = holder.is_some_and(|h| h.eq_ignore_ascii_case(&sess.person_unique));
            if !mine && !shared::middleware::is_admin(&pool.0, &sess.person_unique).await {
                return Err(AppError::Forbidden);
            }
        }
    }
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
            let data = IdTimeRow::from_row(&row);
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
