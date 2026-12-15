// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

#[allow(non_snake_case)]
pub async fn service_work_id_touch(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    // 四轮 R4-2：按 ID 直接 UPDATE PP_C_WORK."xupdateTime" 的 touch，原先不取会话也不校归属，
    // 任一有效会话可 touch 他人 work 并回读其 create/updateTime。先读发起人再校归属。
    let owner = client
        .query_opt(
            "SELECT \"xcreatorPerson\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| {
            r.get::<_, Option<String>>("xcreatorPerson")
                .unwrap_or_default()
        });
    require_actor_opt(&pool.0, &session, owner.as_deref()).await?;
    let result = client
        .execute(
            "UPDATE PP_C_WORK SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn service_work_id_touch_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    // 与 service_work_id_touch 同一 handler 的 mockputtopost 别名，同批同口径收归属门。
    let owner = client
        .query_opt(
            "SELECT \"xcreatorPerson\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| {
            r.get::<_, Option<String>>("xcreatorPerson")
                .unwrap_or_default()
        });
    require_actor_opt(&pool.0, &session, owner.as_deref()).await?;
    let result = client
        .execute(
            "UPDATE PP_C_WORK SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}
