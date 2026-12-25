// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::id_deleted_row::IdDeletedRow;
use crate::dto::snap::SnapRow;
use crate::guards::{u4_require_session, u4_work_read_access};
use crate::u2_support::{u2_snap_cursor_filtered_access_filtered, u2_snap_page_access_filtered};

/// t688：与 `u4_work_read_access` 同源的归属 SQL 谓词（只绑定 $1 = actor）。
/// 在分页 SQL 的 WHERE 里下推，保证「先过滤归属再 LIMIT」。
const SNAP_WORK_ACCESS_SQL: &str = "EXISTS(SELECT 1 FROM x_work w WHERE w.id = \"pp_c_snap\".\"xwork\" \
    AND w.deleted_at IS NULL AND LOWER(TRIM(w.creator)) = LOWER(TRIM($1))) \
    OR EXISTS(SELECT 1 FROM x_task t WHERE t.work = \"pp_c_snap\".\"xwork\" \
    AND t.deleted_at IS NULL AND LOWER(TRIM(t.person)) = LOWER(TRIM($1)))";

/// t460：快照行读门。`xwork` 可空（065 迁移），空值无归属可判，只允许 admin。
async fn snap_work_read_access<C: deadpool_postgres::GenericClient>(
    pool: &Pool,
    client: Option<&C>,
    session: &shared::session::Session,
    work_id: Option<&str>,
) -> Result<(), AppError> {
    match work_id.map(str::trim).filter(|w| !w.is_empty()) {
        Some(work_id) => {
            u4_work_read_access(
                pool,
                client.expect("work-bound snap must have db client"),
                session,
                work_id,
            )
            .await
        }
        None => {
            if shared::middleware::is_admin(pool, &session.person_unique).await {
                Ok(())
            } else {
                Err(AppError::Forbidden)
            }
        }
    }
}

/// t688：游标列表的锚点归属门，复用 `snap_work_read_access` 口径。
/// 锚点不存在或 `xwork` 为空时非 admin fail-closed 403，避免无归属行被列举。
async fn snap_anchor_read_access<C: deadpool_postgres::GenericClient>(
    pool: &Pool,
    client: &C,
    session: &shared::session::Session,
    anchor_id: &str,
) -> Result<(), AppError> {
    let work_id: Option<String> = client
        .query_opt(
            "SELECT \"xwork\" FROM \"pp_c_snap\" WHERE id = $1",
            &[&anchor_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|row| row.get("xwork"));
    snap_work_read_access(pool, Some(client), session, work_id.as_deref()).await
}

/// t688：非 admin 返回下推到 SQL 的归属谓词与 actor；admin 返回 None 表示全量放行。
async fn snap_access_predicate(
    pool: &Pool,
    session: &shared::session::Session,
) -> Result<Option<(&'static str, String)>, AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(None)
    } else {
        Ok(Some((SNAP_WORK_ACCESS_SQL, session.person_unique.clone())))
    }
}

#[allow(non_snake_case)]
pub async fn snap_u2_get(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<SnapRow>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!("SELECT {} FROM \"pp_c_snap\" WHERE id = $1", U2_SNAP_COLS),
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            // 065 迁移中 pp_c_snap."xwork" 可空（对外 JSON 键才是 work），SnapRow.work 也是
            // Option<String>。旧代码按 String 取值会在 NULL 快照上 panic 成 500；未绑定 work
            // 的快照无归属可判，按同 crate「归属为空只允许 admin」口径 fail-closed 为 403。
            let work_id: Option<String> = row.get("xwork");
            snap_work_read_access(&pool.0, Some(&client), &session, work_id.as_deref()).await?;
            Ok(Json(ActionResult::success(SnapRow::from_row(&row))))
        }
        None => Ok(Json(ActionResult::error("snap not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn snap_u2_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "pp_c_snap",
        "creator_person",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("snap not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let n = client
                .execute("DELETE FROM \"pp_c_snap\" WHERE id = $1", &[&id])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(
                serde_json::to_value(IdDeletedRow { id, deleted: n > 0 })
                    .expect("IdDeletedRow 必须可序列化"),
            )))
        }
    }
}

#[allow(non_snake_case)]
pub async fn snap_u2_restore(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "pp_c_snap",
        "creator_person",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("snap not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let mut client = shared::db::acquire(&pool).await?;
            let tx = client.transaction().await?;
            let row = tx
                .query_opt(
                    &format!(
                        "SELECT {} , \"xdata\" FROM \"pp_c_snap\" WHERE id = $1 FOR UPDATE",
                        U2_SNAP_COLS
                    ),
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let Some(snap) = row else {
                return Ok(Json(ActionResult::error("snap not found")));
            };
            let job: Option<String> = snap.get("xjob");
            let title: Option<String> = snap.get("xtitle");
            let application: Option<String> = snap.get("xapplication");
            let application_name: Option<String> = snap.get("xapplicationName");
            let process: Option<String> = snap.get("xprocess");
            let process_name: Option<String> = snap.get("xprocessName");
            let creator_person: Option<String> = snap.get("xcreatorPerson");
            let creator_identity: Option<String> = snap.get("xidentity");
            let creator_unit: Option<String> = snap.get("xunit");
            let create_time: Option<String> = snap.get("xcreateTime");

            let new_id = uuid::Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO \"pp_c_work\" (id, xid, xjob, xtitle, xapplication, \"xapplicationName\", \
                 xprocess, \"xprocessName\", \"xcreatorPerson\", \"xcreatorIdentity\", \"xcreatorUnit\", \
                 \"xstartTime\", \"xcreateTime\", \"xupdateTime\") \
                 VALUES ($1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NULL, $11, $11)",
                &[
                    &new_id,
                    &job,
                    &title,
                    &application,
                    &application_name,
                    &process,
                    &process_name,
                    &creator_person,
                    &creator_identity,
                    &creator_unit,
                    &create_time,
                ],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            tx.execute("DELETE FROM \"pp_c_snap\" WHERE id = $1", &[&id])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            tx.commit().await?;

            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(new_id)),
                    ("restoredFrom".to_string(), Value::String(id)),
                ]),
            ))))
        }
    }
}

#[allow(non_snake_case)]
pub async fn snap_u2_list_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    {
        let client = shared::db::acquire(&pool).await?;
        snap_anchor_read_access(&pool, &client, &session, &id).await?;
    }
    let access = snap_access_predicate(&pool, &session).await?;
    let rows = u2_snap_page_access_filtered(
        &pool,
        &id,
        count,
        false,
        access.as_ref().map(|(sql, _)| *sql),
        access.as_ref().map(|(_, actor)| actor.as_str()),
    )
    .await?;
    let data: Vec<Value> = rows.iter().map(u2_snap_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn snap_u2_list_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    {
        let client = shared::db::acquire(&pool).await?;
        snap_anchor_read_access(&pool, &client, &session, &id).await?;
    }
    let access = snap_access_predicate(&pool, &session).await?;
    let mut rows = u2_snap_page_access_filtered(
        &pool,
        &id,
        count,
        true,
        access.as_ref().map(|(sql, _)| *sql),
        access.as_ref().map(|(_, actor)| actor.as_str()),
    )
    .await?;
    rows.reverse();
    let data: Vec<Value> = rows.iter().map(u2_snap_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn snap_u2_list_next_count_manage(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let rows = u2_snap_page_all(&pool, &id, count, false).await?;
    let data: Vec<Value> = rows.iter().map(u2_snap_json_full).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn snap_u2_list_prev_count_manage(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let mut rows = u2_snap_page_all(&pool, &id, count, true).await?;
    rows.reverse();
    let data: Vec<Value> = rows.iter().map(u2_snap_json_full).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn snap_u2_work_type_snap(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool, &client, &session, &work).await?;
    u2_snap_by_type(&pool, "xwork", &work, "snap").await
}

#[allow(non_snake_case)]
pub async fn snap_u2_work_type_abandoned(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool, &client, &session, &work).await?;
    u2_snap_by_type(&pool, "xwork", &work, "abandoned").await
}

#[allow(non_snake_case)]
pub async fn snap_u2_work_type_suspend(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool, &client, &session, &work).await?;
    u2_snap_by_type(&pool, "xwork", &work, "suspend").await
}

#[allow(non_snake_case)]
pub async fn snap_u2_workcompleted_type_snapworkcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work_completed): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool, &client, &session, &work_completed).await?;
    u2_snap_by_type(
        &pool,
        r#""xworkCompleted""#,
        &work_completed,
        "snapWorkCompleted",
    )
    .await
}

#[allow(non_snake_case)]
pub async fn snap_u2_workcompleted_type_abandonedworkcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work_completed): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool, &client, &session, &work_completed).await?;
    u2_snap_by_type(
        &pool,
        r#""xworkCompleted""#,
        &work_completed,
        "abandonedWorkCompleted",
    )
    .await
}

#[allow(non_snake_case)]
pub async fn snap_id_mockdeletetoget(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<SnapRow>>, AppError> {
    snap_u2_get(pool, session, axum::extract::Path(id)).await
}

#[allow(non_snake_case)]
pub async fn snap_list_my_paging_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    let session = u4_require_session(session)?;
    let rows =
        u2_snap_list_offset(&pool, page, size, Some(("xperson", &session.person_unique))).await?;
    Ok(u2_snap_page_json(&rows))
}

#[allow(non_snake_case)]
pub async fn snap_list_my_filter_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    // POST 过滤变体：与分页变体同查询（crate 既有约定：Wi 过滤体不参与 SQL）
    let session = u4_require_session(session)?;
    let rows =
        u2_snap_list_offset(&pool, page, size, Some(("xperson", &session.person_unique))).await?;
    Ok(u2_snap_page_json(&rows))
}

#[allow(non_snake_case)]
pub async fn snap_list_id_next_count_application_applicationFlag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, count, application_flag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    let session = u4_require_session(session)?;
    {
        let client = shared::db::acquire(&pool).await?;
        snap_anchor_read_access(&pool, &client, &session, &id).await?;
    }
    let access = snap_access_predicate(&pool, &session).await?;
    let rows = u2_snap_cursor_filtered_access_filtered(
        &pool,
        &id,
        count,
        false,
        "xapplication",
        &application_flag,
        access.as_ref().map(|(sql, _)| *sql),
        access.as_ref().map(|(_, actor)| actor.as_str()),
    )
    .await?;
    Ok(u2_snap_cursor_response(rows, false))
}

#[allow(non_snake_case)]
pub async fn snap_list_id_prev_count_application_applicationFlag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, count, application_flag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    let session = u4_require_session(session)?;
    {
        let client = shared::db::acquire(&pool).await?;
        snap_anchor_read_access(&pool, &client, &session, &id).await?;
    }
    let access = snap_access_predicate(&pool, &session).await?;
    let rows = u2_snap_cursor_filtered_access_filtered(
        &pool,
        &id,
        count,
        true,
        "xapplication",
        &application_flag,
        access.as_ref().map(|(sql, _)| *sql),
        access.as_ref().map(|(_, actor)| actor.as_str()),
    )
    .await?;
    Ok(u2_snap_cursor_response(rows, true))
}

#[allow(non_snake_case)]
pub async fn snap_list_id_next_count_process_processFlag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, count, process_flag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    let session = u4_require_session(session)?;
    {
        let client = shared::db::acquire(&pool).await?;
        snap_anchor_read_access(&pool, &client, &session, &id).await?;
    }
    let access = snap_access_predicate(&pool, &session).await?;
    let rows = u2_snap_cursor_filtered_access_filtered(
        &pool,
        &id,
        count,
        false,
        "xprocess",
        &process_flag,
        access.as_ref().map(|(sql, _)| *sql),
        access.as_ref().map(|(_, actor)| actor.as_str()),
    )
    .await?;
    Ok(u2_snap_cursor_response(rows, false))
}

#[allow(non_snake_case)]
pub async fn snap_list_id_prev_count_process_processFlag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, count, process_flag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    let session = u4_require_session(session)?;
    {
        let client = shared::db::acquire(&pool).await?;
        snap_anchor_read_access(&pool, &client, &session, &id).await?;
    }
    let access = snap_access_predicate(&pool, &session).await?;
    let rows = u2_snap_cursor_filtered_access_filtered(
        &pool,
        &id,
        count,
        true,
        "xprocess",
        &process_flag,
        access.as_ref().map(|(sql, _)| *sql),
        access.as_ref().map(|(_, actor)| actor.as_str()),
    )
    .await?;
    Ok(u2_snap_cursor_response(rows, true))
}

#[allow(non_snake_case)]
pub async fn snap_u2_manage_filter_paging(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
    Json(wi): Json<U2FilterWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let fs = wi.to_snap_filter_sql(None);
    u2_snap_manage_paging(&pool, page, size, fs).await
}

#[allow(non_snake_case)]
pub async fn snap_u2_manage_app_paging_filter(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((page, size, application_flag)): axum::extract::Path<(i64, i64, String)>,
    Json(wi): Json<U2FilterWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let fs = wi.to_snap_filter_sql(Some(&application_flag));
    u2_snap_manage_paging(&pool, page, size, fs).await
}

#[allow(non_snake_case)]
pub async fn snap_u2_manage_next_filter(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
    Json(wi): Json<U2FilterWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let fs = wi.to_snap_filter_sql(None);
    u2_snap_manage_cursor(&pool, &id, count, false, fs).await
}

#[allow(non_snake_case)]
pub async fn snap_u2_manage_prev_filter(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
    Json(wi): Json<U2FilterWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let fs = wi.to_snap_filter_sql(None);
    let mut result = u2_snap_manage_cursor(&pool, &id, count, true, fs).await?;
    // prev 语义：按 createTime DESC 取回后需反转为时间正序（与既有 prev 族一致）
    if let Some(Value::Object(m)) = result.0.data.as_mut() {
        if let Some(Value::Array(arr)) = m.get_mut("data") {
            arr.reverse();
        }
    }
    Ok(result)
}

#[allow(non_snake_case)]
pub async fn snap_u2_upload(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(wi): Json<U2SnapUploadWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    // check()：job 非空且（work 或 workCompleted 至少其一）——否则内容混淆异常
    let job = wi.job.clone().unwrap_or_default();
    let has_target = wi.work.is_some() || wi.workCompleted.is_some();
    if job.trim().is_empty() || !has_target {
        return Ok(Json(ActionResult::error("snap content is confused")));
    }
    let id = wi
        .id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO \"pp_c_snap\" (id, xid, xtitle, xjob, \"xwork\", \"xworkCompleted\", \
             \"xtype\", \"xperson\", \"xidentity\", \"xapplication\", \"xapplicationName\", \
             \"xprocess\", \"xprocessName\", creator_person, \"xcreateTime\", \"xupdateTime\") \
             VALUES ($1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, NOW(), NOW()) \
             ON CONFLICT (id) DO NOTHING",
            &[
                &id,
                &wi.title,
                &Some(job),
                &wi.work,
                &wi.workCompleted,
                &wi.r#type,
                &wi.person,
                &wi.identity,
                &wi.application,
                &wi.applicationName,
                &wi.process,
                &wi.processName,
                &session.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data = serde_json::to_value(crate::dto::id_row::IdRow { id })
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn snap_u2_download(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    match u2_check_owner(
        &pool,
        "pp_c_snap",
        "creator_person",
        &id,
        &session.person_unique,
    )
    .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("snap not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let row = client
                .query_opt(
                    &format!(
                        "SELECT {}, \"xdata\" FROM \"pp_c_snap\" WHERE id = $1",
                        U2_SNAP_COLS
                    ),
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let Some(row) = row else {
                return Ok(Json(ActionResult::error("snap not found")));
            };
            let mut snap = u2_snap_json_full(&row);
            if let Value::Object(ref mut m) = snap {
                let process_name = m
                    .get("processName")
                    .and_then(Value::as_str)
                    .unwrap_or("snap");
                let title = m.get("title").and_then(Value::as_str).unwrap_or("");
                // WoFile：以 processName-title 命名的快照归档下载
                m.insert(
                    "fileName".to_string(),
                    Value::String(format!("{}-{}.json", process_name, title)),
                );
            }
            Ok(Json(ActionResult::success(snap)))
        }
    }
}
pub(crate) const U2_SNAP_COLS: &str = "\"xid\", \"xtitle\", \"xjob\", \"xwork\", \"xworkCompleted\", \"xtype\", \
\"xperson\", \"xidentity\", \"xunit\", \"xapplication\", \"xapplicationName\", \"xprocess\", \
\"xprocessName\", \"xcreatorPerson\", \"xactivity\", \"xactivityName\", \"xcreateTime\", \"xupdateTime\"";

pub(crate) const U2_SNAP_MANAGE_COLS: &str = "id, \"xid\", \"xtitle\", \"xjob\", \"xwork\", \"xworkCompleted\", \
\"xtype\", \"xperson\", \"xidentity\", \"xunit\", \"xapplication\", \"xapplicationName\", \
\"xprocess\", \"xprocessName\", \"xcreatorPerson\", \"xactivity\", \"xactivityName\", \
\"xcreateTime\", \"xupdateTime\", \"sequence\"";

#[derive(Debug, Default, Deserialize)]
#[allow(non_snake_case)]
pub struct U2SnapUploadWi {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub job: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub r#type: Option<String>,
    #[serde(default)]
    pub work: Option<String>,
    #[serde(default)]
    pub workCompleted: Option<String>,
    #[serde(default)]
    pub application: Option<String>,
    #[serde(default)]
    pub applicationName: Option<String>,
    #[serde(default)]
    pub process: Option<String>,
    #[serde(default)]
    pub processName: Option<String>,
    #[serde(default)]
    pub person: Option<String>,
    #[serde(default)]
    pub identity: Option<String>,
}

#[cfg(test)]
mod t441_snap_gate_tests {
    use axum::extract::{Extension, Path};
    use deadpool_postgres::tokio_postgres::{Config, NoTls};
    use deadpool_postgres::{Manager, Pool};
    use shared::error::AppError;

    fn dead_pool() -> Pool {
        let mgr = Manager::new(Config::new(), NoTls);
        Pool::builder(mgr).max_size(1).build().unwrap()
    }

    /// t441 C1：无会话必须在任何 DB 调用之前 401。
    /// dead_pool 连不上库：若门插在 SQL 之后，实际会是 Internal 而不是 Unauthorized。
    #[tokio::test]
    async fn t441_snap_get_rejects_without_session() {
        let pool = dead_pool();
        let cases: Vec<(&str, Result<(), AppError>)> = vec![
            (
                "snap_u2_get",
                crate::snap::snap_u2_get(Extension(pool.clone()), None, Path("s1".to_string()))
                    .await
                    .map(|_| ()),
            ),
            (
                "snap_id_mockdeletetoget",
                crate::snap::snap_id_mockdeletetoget(
                    Extension(pool.clone()),
                    None,
                    Path("s1".to_string()),
                )
                .await
                .map(|_| ()),
            ),
        ];
        for (name, result) in cases {
            match result {
                Err(AppError::Unauthorized) => {}
                other => panic!("{name} 无会话应为 401，实际 {other:?}"),
            }
        }
    }

    /// t460 M3：NULL/空白 xwork 的快照无归属可判，必须 fail-closed 到 403，
    /// 不能按 String 取值 panic 成 500；dead_pool 下 is_admin 亦须 fail-closed 为 false。
    #[tokio::test]
    async fn t460_null_work_snapshot_is_admin_only_fail_closed() {
        let pool = dead_pool();
        let session = shared::testing::test_session("t460-stranger");
        for work_id in [None, Some(""), Some("   ")] {
            let result = crate::snap::snap_work_read_access(
                &pool,
                None::<&deadpool_postgres::Client>,
                &session,
                work_id,
            )
            .await;
            assert!(
                matches!(result, Err(AppError::Forbidden)),
                "xwork={work_id:?} 的快照非 admin 必须 403，实际 {result:?}"
            );
        }
    }

    /// t460 M5：真库臂（DB_REQUIRED=1 且库不可用时 is_db_available 会 fail loud）。
    /// 覆盖 401/403 非属主/200 属主/200 admin，以及 NULL xwork 快照仅 admin 可读。
    #[tokio::test]
    async fn t460_snap_get_read_gate_db_arms() {
        if !shared::testing::is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        let pool = shared::testing::test_pool();
        let c = pool.get().await.expect("db");
        let (owner, stranger, admin) = ("t460-owner", "t460-stranger", "u-t460-admin");
        for sql in [
            "DELETE FROM \"pp_c_snap\" WHERE id IN ('t460-snap-bound','t460-snap-null')",
            "DELETE FROM x_work WHERE id = 't460-work'",
            "DELETE FROM auth_person_role WHERE person_id IN ('t460-owner','t460-stranger','u-t460-admin')",
            "DELETE FROM auth_person WHERE id IN ('t460-owner','t460-stranger','u-t460-admin')",
            "DELETE FROM auth_role WHERE id = 't460-role-admin'",
        ] {
            c.execute(sql, &[]).await.expect("cleanup");
        }
        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('t460-role-admin','admin',false)",
            &[],
        )
        .await
        .expect("seed admin role");
        for pid in [owner, stranger, admin] {
            shared::testing::upsert_fixture_person(&c, pid, pid, "t460 fixture").await;
        }
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('u-t460-admin','t460-role-admin','t460-unit')",
            &[],
        )
        .await
        .expect("seed admin grant");
        c.execute(
            "INSERT INTO x_work (id, title, process, work_status, creator) VALUES ('t460-work','t460','p','pending','t460-owner')",
            &[],
        )
        .await
        .expect("seed work");
        c.execute(
            "INSERT INTO \"pp_c_snap\" (\"id\", \"xid\", \"xwork\") VALUES ('t460-snap-bound','t460-snap-bound','t460-work')",
            &[],
        )
        .await
        .expect("seed bound snap");
        c.execute(
            "INSERT INTO \"pp_c_snap\" (\"id\", \"xid\", \"xwork\") VALUES ('t460-snap-null','t460-snap-null',NULL)",
            &[],
        )
        .await
        .expect("seed null-work snap");

        let get = |id: &'static str, person: Option<&'static str>| {
            let pool = pool.clone();
            async move {
                let session = person.map(shared::testing::test_session).map(Extension);
                crate::snap::snap_u2_get(Extension(pool), session, Path(id.to_string()))
                    .await
                    .map(|_| ())
            }
        };
        // 绑定 work 的快照：401 / 403 非属主 / 200 属主 / 200 admin。
        assert!(matches!(
            get("t460-snap-bound", None).await,
            Err(AppError::Unauthorized)
        ));
        assert!(matches!(
            get("t460-snap-bound", Some(stranger)).await,
            Err(AppError::Forbidden)
        ));
        assert!(get("t460-snap-bound", Some(owner)).await.is_ok());
        assert!(get("t460-snap-bound", Some(admin)).await.is_ok());
        // NULL xwork 快照：401 / 403 非 admin（含 work 属主）/ 200 admin。
        assert!(matches!(
            get("t460-snap-null", None).await,
            Err(AppError::Unauthorized)
        ));
        assert!(matches!(
            get("t460-snap-null", Some(stranger)).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            get("t460-snap-null", Some(owner)).await,
            Err(AppError::Forbidden)
        ));
        assert!(get("t460-snap-null", Some(admin)).await.is_ok());

        for sql in [
            "DELETE FROM \"pp_c_snap\" WHERE id IN ('t460-snap-bound','t460-snap-null')",
            "DELETE FROM x_work WHERE id = 't460-work'",
            "DELETE FROM auth_person_role WHERE person_id IN ('t460-owner','t460-stranger','u-t460-admin')",
            "DELETE FROM auth_person WHERE id IN ('t460-owner','t460-stranger','u-t460-admin')",
            "DELETE FROM auth_role WHERE id = 't460-role-admin'",
        ] {
            c.execute(sql, &[]).await.expect("cleanup");
        }
    }
}
