// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! PP_C_ATTACHMENT 附件行 DTO（`u2_att_json` 的强类型版）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 附件（`pp_c_attachment`）的对外 JSON。
///
/// 字段名保持 legacy 驼峰；可空列用 `Option<T>`，与 legacy `u2_s` /
/// `row.get::<_, Option<_>>` 完全一致：NULL 序列化为 JSON null（不是空串）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentRow {
    pub id: Option<String>,
    pub job: Option<String>,
    pub name: Option<String>,
    pub extension: Option<String>,
    pub length: Option<i64>,
    pub site: Option<String>,
    /// JSON 键是 `type`（Rust 关键字，故字段名用 `r#type`）。
    #[serde(rename = "type")]
    pub r#type: Option<String>,
    pub work: Option<String>,
    pub work_completed: Option<String>,
    pub completed: Option<bool>,
    pub person: Option<String>,
    pub application: Option<String>,
    pub process: Option<String>,
    pub last_update_person: Option<String>,
    pub create_time: Option<String>,
    pub update_time: Option<String>,
}

impl AttachmentRow {
    /// 与 `U2_ATT_COLS` 的列一一对应；缺列或 NULL 时为 `None`（对外 null），
    /// 与 legacy `u2_att_json` 逐字段等价。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("xid"),
            job: row.get("xjob"),
            name: row.get("xname"),
            extension: row.get("xextension"),
            length: row.get("xlength"),
            site: row.get("xsite"),
            r#type: row.get("xtype"),
            work: row.get("xwork"),
            work_completed: row.get("xworkCompleted"),
            completed: row.get("xcompleted"),
            person: row.get("xperson"),
            application: row.get("xapplication"),
            process: row.get("xprocess"),
            last_update_person: row.get("xlastUpdatePerson"),
            create_time: row.get("xcreateTime"),
            update_time: row.get("xupdateTime"),
        }
    }
}
