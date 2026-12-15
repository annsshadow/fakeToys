// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! PP_C_SNAP 快照行 DTO（`u2_snap_json` 的强类型版）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 快照（`pp_c_snap`）的对外 JSON。
///
/// 字段名保持 legacy 驼峰；18 个字段全部是 `Option<String>`，与 legacy `u2_s`
/// 一致：NULL 序列化为 JSON null（不是空串）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapRow {
    pub id: Option<String>,
    pub title: Option<String>,
    pub job: Option<String>,
    pub work: Option<String>,
    pub work_completed: Option<String>,
    /// JSON 键是 `type`（Rust 关键字，故字段名用 `r#type`）。
    #[serde(rename = "type")]
    pub r#type: Option<String>,
    pub person: Option<String>,
    pub identity: Option<String>,
    pub unit: Option<String>,
    pub application: Option<String>,
    pub application_name: Option<String>,
    pub process: Option<String>,
    pub process_name: Option<String>,
    pub creator_person: Option<String>,
    pub activity: Option<String>,
    pub activity_name: Option<String>,
    pub create_time: Option<String>,
    pub update_time: Option<String>,
}

impl SnapRow {
    /// 与 `u2_snap_json` 的列一一对应；缺列或 NULL 时为 `None`（对外 null）。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("xid"),
            title: row.get("xtitle"),
            job: row.get("xjob"),
            work: row.get("xwork"),
            work_completed: row.get("xworkCompleted"),
            r#type: row.get("xtype"),
            person: row.get("xperson"),
            identity: row.get("xidentity"),
            unit: row.get("xunit"),
            application: row.get("xapplication"),
            application_name: row.get("xapplicationName"),
            process: row.get("xprocess"),
            process_name: row.get("xprocessName"),
            creator_person: row.get("xcreatorPerson"),
            activity: row.get("xactivity"),
            activity_name: row.get("xactivityName"),
            create_time: row.get("xcreateTime"),
            update_time: row.get("xupdateTime"),
        }
    }
}
