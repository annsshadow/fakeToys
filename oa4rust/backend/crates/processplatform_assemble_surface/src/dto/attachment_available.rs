// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `attachment_u2_id_available` 的响应 DTO。
//!
//! 单独成文件而不是塞进 `dto/attachment.rs`：`dto::contract::dto_contract_attachment`
//! 会把该文件里所有 `row.get` 列与 `U2_ATT_COLS` 对齐，第二个 `from_row` 会污染那条断言。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 附件是否可下载：`{id, available}`。
///
/// 键集与 legacy 手写 map 一致（`id` 来自路径参数，`available` 由 storage/length
/// 计算）。`available` 内联两个 `row.get`，让字段清单工具能背书到真实列
/// （否则 xstorage/xlength 会被误算 unused）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentAvailableRow {
    pub id: String,
    pub available: bool,
}

impl AttachmentAvailableRow {
    /// `PATH id` + `SELECT "xstorage", "xlength" FROM "pp_c_attachment" WHERE id = $1`。
    pub(crate) fn from_row(row: &Row, path_id: &str) -> Self {
        Self {
            id: path_id.to_string(),
            available: row
                .get::<_, Option<String>>("xstorage")
                .map(|s| !s.is_empty())
                .unwrap_or(false)
                && row.get::<_, Option<i64>>("xlength").unwrap_or(0) >= 0,
        }
    }
}

#[cfg(test)]
mod available_row_contract_tests {
    use crate::dto::contract::serialized_keys;

    use super::AttachmentAvailableRow;

    #[test]
    fn dto_contract_attachment_available_shape() {
        assert_eq!(
            serialized_keys(&AttachmentAvailableRow::default()),
            vec!["available", "id"],
            "键集必须与 legacy 完全一致（id, available）"
        );
        let v = serde_json::to_value(AttachmentAvailableRow::default()).expect("DTO 必须可序列化");
        assert_eq!(v, serde_json::json!({"id": "", "available": false}));
    }
}
