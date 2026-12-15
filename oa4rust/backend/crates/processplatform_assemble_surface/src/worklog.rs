// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::worklog::WorklogListRow;

#[allow(non_snake_case)]
pub async fn worklog_list_add_split_work_workId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(workId): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t136：无会话在任何 db 调用之前 401（离线可证）；非归属 403（不做存在性泄露）。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool.0, &client, &session, &workId).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xtitle, xperson, xidentity, xactivity, \"xactivityName\", \"xactivityType\", \"xcreateTime\", \"xupdateTime\", \"xcontent\", \"xaction\" FROM (SELECT r.id AS xid, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xjob, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xwork, '' AS \"xworkCompleted\", COALESCE(NULLIF(TRIM(r.title), ''), NULLIF(TRIM(w.title), ''), '') AS xtitle, COALESCE(NULLIF(TRIM(r.person), ''), NULLIF(TRIM(t.person), ''), NULLIF(TRIM(r.creator), ''), '') AS xperson, '' AS xidentity, COALESCE(NULLIF(TRIM(r.activity), ''), NULLIF(TRIM(t.activity), ''), '') AS xactivity, CASE TRIM(COALESCE(NULLIF(TRIM(t.activity_token), ''), '')) WHEN 'begin' THEN '起始环节' WHEN 'start' THEN '起始环节' WHEN 'end' THEN '结束环节' ELSE COALESCE(NULLIF(TRIM(t.activity_name), ''), NULLIF(TRIM(t.activity_token), ''), NULLIF(TRIM(t.activity), ''), '') END AS \"xactivityName\", COALESCE(NULLIF(TRIM(r.record_type), ''), '') AS \"xactivityType\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\", COALESCE(NULLIF(TRIM(r.content), ''), '') AS \"xcontent\", CASE TRIM(COALESCE(NULLIF(TRIM(r.record_type), ''), '')) WHEN 'complete' THEN '审批通过' WHEN 'reject' THEN '驳回' WHEN 'terminate' THEN '终止' WHEN 'urge' THEN '催办' WHEN 'touch_delay' THEN '催办延时' WHEN 'rollback' THEN '回滚' WHEN 'transfer' THEN '流转' WHEN 'long_detained' THEN '长期滞留' ELSE COALESCE(NULLIF(TRIM(r.record_type), ''), '') END AS \"xaction\" FROM x_record r LEFT JOIN x_work w ON w.id = COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AND w.deleted_at IS NULL LEFT JOIN x_task t ON t.id = r.task_id AND t.deleted_at IS NULL WHERE r.deleted_at IS NULL AND LOWER(TRIM(r.record_type)) IN ('complete', 'reject', 'terminate', 'urge', 'touch_delay', 'long_detained', 'rollback', 'transfer')) AS rec WHERE rec.xwork = $1 ORDER BY \"xcreateTime\" DESC",
            &[&workId],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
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
            ]))
        })
        .collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(
            Value::Array(data),
            count,
            0,
        )))
    }
}

#[allow(non_snake_case)]
pub async fn worklog_list_job_job(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t136：无会话在任何 db 调用之前 401（离线可证）；非归属 403（不做存在性泄露）。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    // xjob 语义为 work id（119 迁移注释）；历史上按真 job id 落库的行先经 x_job 反查 work。
    let work_id = u4_resolve_work_for_job(&client, &job).await?;
    u4_work_read_access(&pool.0, &client, &session, &work_id).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xtitle, xperson, xidentity, xactivity, \"xactivityName\", \"xactivityType\", \"xcreateTime\", \"xupdateTime\", \"xcontent\", \"xaction\" FROM (SELECT r.id AS xid, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xjob, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xwork, '' AS \"xworkCompleted\", COALESCE(NULLIF(TRIM(r.title), ''), NULLIF(TRIM(w.title), ''), '') AS xtitle, COALESCE(NULLIF(TRIM(r.person), ''), NULLIF(TRIM(t.person), ''), NULLIF(TRIM(r.creator), ''), '') AS xperson, '' AS xidentity, COALESCE(NULLIF(TRIM(r.activity), ''), NULLIF(TRIM(t.activity), ''), '') AS xactivity, CASE TRIM(COALESCE(NULLIF(TRIM(t.activity_token), ''), '')) WHEN 'begin' THEN '起始环节' WHEN 'start' THEN '起始环节' WHEN 'end' THEN '结束环节' ELSE COALESCE(NULLIF(TRIM(t.activity_name), ''), NULLIF(TRIM(t.activity_token), ''), NULLIF(TRIM(t.activity), ''), '') END AS \"xactivityName\", COALESCE(NULLIF(TRIM(r.record_type), ''), '') AS \"xactivityType\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\", COALESCE(NULLIF(TRIM(r.content), ''), '') AS \"xcontent\", CASE TRIM(COALESCE(NULLIF(TRIM(r.record_type), ''), '')) WHEN 'complete' THEN '审批通过' WHEN 'reject' THEN '驳回' WHEN 'terminate' THEN '终止' WHEN 'urge' THEN '催办' WHEN 'touch_delay' THEN '催办延时' WHEN 'rollback' THEN '回滚' WHEN 'transfer' THEN '流转' WHEN 'long_detained' THEN '长期滞留' ELSE COALESCE(NULLIF(TRIM(r.record_type), ''), '') END AS \"xaction\" FROM x_record r LEFT JOIN x_work w ON w.id = COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AND w.deleted_at IS NULL LEFT JOIN x_task t ON t.id = r.task_id AND t.deleted_at IS NULL WHERE r.deleted_at IS NULL AND LOWER(TRIM(r.record_type)) IN ('complete', 'reject', 'terminate', 'urge', 'touch_delay', 'long_detained', 'rollback', 'transfer')) AS rec WHERE rec.xjob = $1 ORDER BY \"xcreateTime\" DESC",
            &[&job],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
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
            ]))
        })
        .collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(
            Value::Array(data),
            count,
            0,
        )))
    }
}

#[allow(non_snake_case)]
pub async fn worklog_list_rollback_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t136：无会话在任何 db 调用之前 401（离线可证）；非归属 403（不做存在性泄露）。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool.0, &client, &session, &workOrWorkCompleted).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xtitle, xperson, xidentity, xactivity, \"xactivityName\", \"xactivityType\", \"xcreateTime\", \"xupdateTime\", \"xcontent\", \"xaction\" FROM (SELECT r.id AS xid, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xjob, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xwork, '' AS \"xworkCompleted\", COALESCE(NULLIF(TRIM(r.title), ''), NULLIF(TRIM(w.title), ''), '') AS xtitle, COALESCE(NULLIF(TRIM(r.person), ''), NULLIF(TRIM(t.person), ''), NULLIF(TRIM(r.creator), ''), '') AS xperson, '' AS xidentity, COALESCE(NULLIF(TRIM(r.activity), ''), NULLIF(TRIM(t.activity), ''), '') AS xactivity, CASE TRIM(COALESCE(NULLIF(TRIM(t.activity_token), ''), '')) WHEN 'begin' THEN '起始环节' WHEN 'start' THEN '起始环节' WHEN 'end' THEN '结束环节' ELSE COALESCE(NULLIF(TRIM(t.activity_name), ''), NULLIF(TRIM(t.activity_token), ''), NULLIF(TRIM(t.activity), ''), '') END AS \"xactivityName\", COALESCE(NULLIF(TRIM(r.record_type), ''), '') AS \"xactivityType\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\", COALESCE(NULLIF(TRIM(r.content), ''), '') AS \"xcontent\", CASE TRIM(COALESCE(NULLIF(TRIM(r.record_type), ''), '')) WHEN 'complete' THEN '审批通过' WHEN 'reject' THEN '驳回' WHEN 'terminate' THEN '终止' WHEN 'urge' THEN '催办' WHEN 'touch_delay' THEN '催办延时' WHEN 'rollback' THEN '回滚' WHEN 'transfer' THEN '流转' WHEN 'long_detained' THEN '长期滞留' ELSE COALESCE(NULLIF(TRIM(r.record_type), ''), '') END AS \"xaction\" FROM x_record r LEFT JOIN x_work w ON w.id = COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AND w.deleted_at IS NULL LEFT JOIN x_task t ON t.id = r.task_id AND t.deleted_at IS NULL WHERE r.deleted_at IS NULL AND LOWER(TRIM(r.record_type)) IN ('complete', 'reject', 'terminate', 'urge', 'touch_delay', 'long_detained', 'rollback', 'transfer')) AS rec WHERE rec.xwork = $1 ORDER BY \"xcreateTime\" DESC",
            &[&workOrWorkCompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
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
            ]))
        })
        .collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(
            Value::Array(data),
            count,
            0,
        )))
    }
}

#[allow(non_snake_case)]
pub async fn worklog_list_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<WorklogListRow>>>, AppError> {
    // t136：无会话在任何 db 调用之前 401（离线可证）；非归属 403（不做存在性泄露）。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool.0, &client, &session, &workOrWorkCompleted).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xwork, \"xworkCompleted\", xtitle, xperson, xidentity, xactivity, \"xactivityName\", \"xactivityType\", \"xcreateTime\", \"xupdateTime\", \"xcontent\", \"xaction\" FROM (SELECT r.id AS xid, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xjob, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xwork, '' AS \"xworkCompleted\", COALESCE(NULLIF(TRIM(r.title), ''), NULLIF(TRIM(w.title), ''), '') AS xtitle, COALESCE(NULLIF(TRIM(r.person), ''), NULLIF(TRIM(t.person), ''), NULLIF(TRIM(r.creator), ''), '') AS xperson, '' AS xidentity, COALESCE(NULLIF(TRIM(r.activity), ''), NULLIF(TRIM(t.activity), ''), '') AS xactivity, CASE TRIM(COALESCE(NULLIF(TRIM(t.activity_token), ''), '')) WHEN 'begin' THEN '起始环节' WHEN 'start' THEN '起始环节' WHEN 'end' THEN '结束环节' ELSE COALESCE(NULLIF(TRIM(t.activity_name), ''), NULLIF(TRIM(t.activity_token), ''), NULLIF(TRIM(t.activity), ''), '') END AS \"xactivityName\", COALESCE(NULLIF(TRIM(r.record_type), ''), '') AS \"xactivityType\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\", COALESCE(NULLIF(TRIM(r.content), ''), '') AS \"xcontent\", CASE TRIM(COALESCE(NULLIF(TRIM(r.record_type), ''), '')) WHEN 'complete' THEN '审批通过' WHEN 'reject' THEN '驳回' WHEN 'terminate' THEN '终止' WHEN 'urge' THEN '催办' WHEN 'touch_delay' THEN '催办延时' WHEN 'rollback' THEN '回滚' WHEN 'transfer' THEN '流转' WHEN 'long_detained' THEN '长期滞留' ELSE COALESCE(NULLIF(TRIM(r.record_type), ''), '') END AS \"xaction\" FROM x_record r LEFT JOIN x_work w ON w.id = COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AND w.deleted_at IS NULL LEFT JOIN x_task t ON t.id = r.task_id AND t.deleted_at IS NULL WHERE r.deleted_at IS NULL AND LOWER(TRIM(r.record_type)) IN ('complete', 'reject', 'terminate', 'urge', 'touch_delay', 'long_detained', 'rollback', 'transfer')) AS rec WHERE rec.xwork = $1 ORDER BY \"xcreateTime\" DESC",
            &[&workOrWorkCompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<WorklogListRow> = rows.iter().map(WorklogListRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}
