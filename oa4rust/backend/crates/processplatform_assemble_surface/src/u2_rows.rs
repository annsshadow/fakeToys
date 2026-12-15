// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

// R48 T-03：PP_C_READ 待阅列表 17 列共享映射，按名安全取值，保留原三字段兼容；无 status/source 真列禁伪造。
#[rustfmt::skip]
pub(crate) fn u2_read_list_row(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default())),
        ("job".to_string(), Value::String(row.get::<_, Option<String>>("xjob").unwrap_or_default())),
        ("work".to_string(), Value::String(row.get::<_, Option<String>>("xwork").unwrap_or_default())),
        ("workCompleted".to_string(), Value::String(row.get::<_, Option<String>>("xworkCompleted").unwrap_or_default())),
        ("read".to_string(), Value::String(row.get::<_, Option<String>>("xread").unwrap_or_default())),
        ("title".to_string(), Value::String(row.get::<_, Option<String>>("xtitle").unwrap_or_default())),
        ("application".to_string(), Value::String(row.get::<_, Option<String>>("xapplication").unwrap_or_default())),
        ("applicationName".to_string(), Value::String(row.get::<_, Option<String>>("xapplicationName").unwrap_or_default())),
        ("applicationAlias".to_string(), Value::String(row.get::<_, Option<String>>("xapplicationAlias").unwrap_or_default())),
        ("process".to_string(), Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default())),
        ("processName".to_string(), Value::String(row.get::<_, Option<String>>("xprocessName").unwrap_or_default())),
        ("serial".to_string(), Value::String(row.get::<_, Option<String>>("xserial").unwrap_or_default())),
        ("person".to_string(), Value::String(row.get::<_, Option<String>>("xperson").unwrap_or_default())),
        ("identity".to_string(), Value::String(row.get::<_, Option<String>>("xidentity").unwrap_or_default())),
        ("unit".to_string(), Value::String(row.get::<_, Option<String>>("xunit").unwrap_or_default())),
        ("createTime".to_string(), Value::String(row.get::<_, Option<String>>("xcreateTime").unwrap_or_default())),
        ("updateTime".to_string(), Value::String(row.get::<_, Option<String>>("xupdateTime").unwrap_or_default())),
    ]))
}

// R63 T-03：read_id 单条 GET 与 PP_C_READ 列表同源 17 列，共享按名映射，保留原三字段兼容；无 status/source 真列禁伪造。
#[rustfmt::skip]
pub(crate) fn u2_read_id_row(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default())),
        ("job".to_string(), Value::String(row.get::<_, Option<String>>("xjob").unwrap_or_default())),
        ("work".to_string(), Value::String(row.get::<_, Option<String>>("xwork").unwrap_or_default())),
        ("workCompleted".to_string(), Value::String(row.get::<_, Option<String>>("xworkCompleted").unwrap_or_default())),
        ("read".to_string(), Value::String(row.get::<_, Option<String>>("xread").unwrap_or_default())),
        ("title".to_string(), Value::String(row.get::<_, Option<String>>("xtitle").unwrap_or_default())),
        ("application".to_string(), Value::String(row.get::<_, Option<String>>("xapplication").unwrap_or_default())),
        ("applicationName".to_string(), Value::String(row.get::<_, Option<String>>("xapplicationName").unwrap_or_default())),
        ("applicationAlias".to_string(), Value::String(row.get::<_, Option<String>>("xapplicationAlias").unwrap_or_default())),
        ("process".to_string(), Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default())),
        ("processName".to_string(), Value::String(row.get::<_, Option<String>>("xprocessName").unwrap_or_default())),
        ("serial".to_string(), Value::String(row.get::<_, Option<String>>("xserial").unwrap_or_default())),
        ("person".to_string(), Value::String(row.get::<_, Option<String>>("xperson").unwrap_or_default())),
        ("identity".to_string(), Value::String(row.get::<_, Option<String>>("xidentity").unwrap_or_default())),
        ("unit".to_string(), Value::String(row.get::<_, Option<String>>("xunit").unwrap_or_default())),
        ("createTime".to_string(), Value::String(row.get::<_, Option<String>>("xcreateTime").unwrap_or_default())),
        ("updateTime".to_string(), Value::String(row.get::<_, Option<String>>("xupdateTime").unwrap_or_default())),
    ]))
}

#[rustfmt::skip]
pub(crate) fn u2_task_list_row(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    // R47 T-02：字段来自 B-3/B-4 真实 SELECT 的 23 列；无 status/source 真列，禁止伪造。
    // 原 id/createTime/updateTime 三字段保留，确保旧消费方零回归。
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default())),
        ("job".to_string(), Value::String(row.get::<_, Option<String>>("xjob").unwrap_or_default())),
        ("title".to_string(), Value::String(row.get::<_, Option<String>>("xtitle").unwrap_or_default())),
        ("startTime".to_string(), Value::String(row.get::<_, Option<String>>("xstartTime").unwrap_or_default())),
        ("work".to_string(), Value::String(row.get::<_, Option<String>>("xwork").unwrap_or_default())),
        ("application".to_string(), Value::String(row.get::<_, Option<String>>("xapplication").unwrap_or_default())),
        ("applicationName".to_string(), Value::String(row.get::<_, Option<String>>("xapplicationName").unwrap_or_default())),
        ("applicationAlias".to_string(), Value::String(row.get::<_, Option<String>>("xapplicationAlias").unwrap_or_default())),
        ("process".to_string(), Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default())),
        ("processName".to_string(), Value::String(row.get::<_, Option<String>>("xprocessName").unwrap_or_default())),
        ("activity".to_string(), Value::String(row.get::<_, Option<String>>("xactivity").unwrap_or_default())),
        ("activityName".to_string(), Value::String(row.get::<_, Option<String>>("xactivityName").unwrap_or_default())),
        ("activityType".to_string(), Value::String(row.get::<_, Option<String>>("xactivityType").unwrap_or_default())),
        ("activityToken".to_string(), Value::String(row.get::<_, Option<String>>("xactivityToken").unwrap_or_default())),
        ("person".to_string(), Value::String(row.get::<_, Option<String>>("xperson").unwrap_or_default())),
        ("identity".to_string(), Value::String(row.get::<_, Option<String>>("xidentity").unwrap_or_default())),
        ("unit".to_string(), Value::String(row.get::<_, Option<String>>("xunit").unwrap_or_default())),
        ("creatorPerson".to_string(), Value::String(row.get::<_, Option<String>>("xcreatorPerson").unwrap_or_default())),
        ("creatorIdentity".to_string(), Value::String(row.get::<_, Option<String>>("xcreatorIdentity").unwrap_or_default())),
        ("creatorUnit".to_string(), Value::String(row.get::<_, Option<String>>("xcreatorUnit").unwrap_or_default())),
        ("expireTime".to_string(), Value::String(row.get::<_, Option<String>>("xexpireTime").unwrap_or_default())),
        ("createTime".to_string(), Value::String(row.get::<_, Option<String>>("xcreateTime").unwrap_or_default())),
        ("updateTime".to_string(), Value::String(row.get::<_, Option<String>>("xupdateTime").unwrap_or_default())),
    ]))
}

// R46 T-01：taskcompleted 列表 SELECT 真实列按名映射，保留原三字段兼容。
// 字段名来自真实 SELECT，不使用位置拆分；taskStatus/jobId 来自 119 迁移新增列，
// 历史行无值时返回空串，禁止伪造。
#[rustfmt::skip]
pub(crate) fn u2_taskcompleted_list_row(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ( "id".to_string() , Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()) ) ,
        ( "job".to_string() , Value::String(row.get::<_, Option<String>>("xjob").unwrap_or_default()) ) ,
        ( "title".to_string() , Value::String(row.get::<_, Option<String>>("xtitle").unwrap_or_default()) ) ,
        ( "startTime".to_string() , Value::String(row.get::<_, Option<String>>("xstartTime").unwrap_or_default()) ) ,
        ( "completedTime".to_string() , Value::String(row.get::<_, Option<String>>("xcompletedTime").unwrap_or_default()) ) ,
        ( "creatorPerson".to_string() , Value::String(row.get::<_, Option<String>>("xcreatorPerson").unwrap_or_default()) ) ,
        ( "creatorIdentity".to_string() , Value::String(row.get::<_, Option<String>>("xcreatorIdentity").unwrap_or_default()) ) ,
        ( "creatorUnit".to_string() , Value::String(row.get::<_, Option<String>>("xcreatorUnit").unwrap_or_default()) ) ,
        ( "application".to_string() , Value::String(row.get::<_, Option<String>>("xapplication").unwrap_or_default()) ) ,
        ( "applicationName".to_string() , Value::String(row.get::<_, Option<String>>("xapplicationName").unwrap_or_default()) ) ,
        ( "applicationAlias".to_string() , Value::String(row.get::<_, Option<String>>("xapplicationAlias").unwrap_or_default()) ) ,
        ( "process".to_string() , Value::String(row.get::<_, Option<String>>("xprocess").unwrap_or_default()) ) ,
        ( "processName".to_string() , Value::String(row.get::<_, Option<String>>("xprocessName").unwrap_or_default()) ) ,
        ( "serial".to_string() , Value::String(row.get::<_, Option<String>>("xserial").unwrap_or_default()) ) ,
        ( "person".to_string() , Value::String(row.get::<_, Option<String>>("xperson").unwrap_or_default()) ) ,
        ( "activityUnique".to_string() , Value::String(row.get::<_, Option<String>>("xactivityUnique").unwrap_or_default()) ) ,
        ( "createTime".to_string() , Value::String(row.get::<_, Option<String>>("xcreateTime").unwrap_or_default()) ) ,
        ( "updateTime".to_string() , Value::String(row.get::<_, Option<String>>("xupdateTime").unwrap_or_default()) ) ,
        ( "taskStatus".to_string() , Value::String(row.get::<_, Option<String>>("task_status").unwrap_or_default()) ) ,
        ( "jobId".to_string() , Value::String(row.get::<_, Option<String>>("job_id").unwrap_or_default()) ) ,
    ]))
}

#[rustfmt::skip]
pub(crate) fn u2_worklog_list_row(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default())),
        ("job".to_string(), Value::String(row.get::<_, Option<String>>("xjob").unwrap_or_default())),
        ("work".to_string(), Value::String(row.get::<_, Option<String>>("xwork").unwrap_or_default())),
        ("workCompleted".to_string(), Value::String(row.get::<_, Option<String>>("xworkCompleted").unwrap_or_default())),
        ("title".to_string(), Value::String(row.get::<_, Option<String>>("xtitle").unwrap_or_default())),
        ("person".to_string(), Value::String(row.get::<_, Option<String>>("xperson").unwrap_or_default())),
        ("identity".to_string(), Value::String(row.get::<_, Option<String>>("xidentity").unwrap_or_default())),
        ("activity".to_string(), Value::String(row.get::<_, Option<String>>("xactivity").unwrap_or_default())),
        ("activityName".to_string(), Value::String(row.get::<_, Option<String>>("xactivityName").unwrap_or_default())),
        ("activityType".to_string(), Value::String(row.get::<_, Option<String>>("xactivityType").unwrap_or_default())),
        ("createTime".to_string(), Value::String(row.get::<_, Option<String>>("xcreateTime").unwrap_or_default())),
        ("updateTime".to_string(), Value::String(row.get::<_, Option<String>>("xupdateTime").unwrap_or_default())),
        // t149：审批意见原文（x_record.content）与动作中文语义（按 record_type 映射，SQL 侧已映射）。
        ("content".to_string(), Value::String(row.get::<_, Option<String>>("xcontent").unwrap_or_default())),
        ("action".to_string(), Value::String(row.get::<_, Option<String>>("xaction").unwrap_or_default())),
    ]))
}

pub(crate) async fn u2_att_load_blob_row(
    pool: &Pool,
    where_clause: &str,
    p1: &str,
    p2: Option<&str>,
) -> Result<Option<U2AttBlobRow>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let sql =
        format!("SELECT \"xname\", \"xstorage\" FROM \"pp_c_attachment\" WHERE {where_clause}");
    let row = match p2 {
        Some(p2v) => client.query_opt(&sql, &[&p1, &p2v]).await,
        None => client.query_opt(&sql, &[&p1]).await,
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row.map(|r| U2AttBlobRow {
        name: r.get("xname"),
        key: r.get("xstorage"),
    }))
}
