// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::id_deleted_row::IdDeletedRow;
use crate::dto::snap::SnapRow;
use crate::guards::{u4_require_session, u4_work_read_access};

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
            let work_id: String = row.get("work");
            u4_work_read_access(&pool.0, &client, &session, &work_id).await?;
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
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let rows = u2_snap_page(&pool, &id, count, false).await?;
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
    axum::extract::Path((id, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let mut rows = u2_snap_page(&pool, &id, count, true).await?;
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
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_snap_by_type(&pool, "xwork", &work, "snap").await
}

#[allow(non_snake_case)]
pub async fn snap_u2_work_type_abandoned(
    pool: Extension<Pool>,
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_snap_by_type(&pool, "xwork", &work, "abandoned").await
}

#[allow(non_snake_case)]
pub async fn snap_u2_work_type_suspend(
    pool: Extension<Pool>,
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_snap_by_type(&pool, "xwork", &work, "suspend").await
}

#[allow(non_snake_case)]
pub async fn snap_u2_workcompleted_type_snapworkcompleted(
    pool: Extension<Pool>,
    axum::extract::Path(work_completed): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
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
    axum::extract::Path(work_completed): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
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
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    let rows = u2_snap_list_offset(&pool, page, size, None).await?;
    Ok(u2_snap_page_json(&rows))
}

#[allow(non_snake_case)]
pub async fn snap_list_my_filter_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    // POST 过滤变体：与分页变体同查询（crate 既有约定：Wi 过滤体不参与 SQL）
    let rows = u2_snap_list_offset(&pool, page, size, None).await?;
    Ok(u2_snap_page_json(&rows))
}

#[allow(non_snake_case)]
pub async fn snap_list_id_next_count_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, count, application_flag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    let rows = u2_snap_cursor_filtered(&pool, &id, count, false, "xapplication", &application_flag)
        .await?;
    Ok(u2_snap_cursor_response(rows, false))
}

#[allow(non_snake_case)]
pub async fn snap_list_id_prev_count_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, count, application_flag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    let rows =
        u2_snap_cursor_filtered(&pool, &id, count, true, "xapplication", &application_flag).await?;
    Ok(u2_snap_cursor_response(rows, true))
}

#[allow(non_snake_case)]
pub async fn snap_list_id_next_count_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, count, process_flag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    let rows = u2_snap_cursor_filtered(&pool, &id, count, false, "xprocess", &process_flag).await?;
    Ok(u2_snap_cursor_response(rows, false))
}

#[allow(non_snake_case)]
pub async fn snap_list_id_prev_count_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, count, process_flag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<SnapRow>>>, AppError> {
    let rows = u2_snap_cursor_filtered(&pool, &id, count, true, "xprocess", &process_flag).await?;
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
}
