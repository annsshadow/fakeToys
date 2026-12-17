// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_general_assemble_worktime 的「日期 + 标志位」行 DTO。
//! 对应 lib.rs 中 worktime_indefinedholiday_date / worktime_indefinedworkday_date /
//! worktime_isholiday_date / worktime_isworkday_date / worktime_isworktime_date
//! 共 5 处同族手写映射（有行分支与无行回退分支各一份）。
//!
//! 真实收益（投影收窄）：5 处 SELECT 原本投影
//! `id, date, is_holiday|is_workday|is_worktime, [minutes], creator, create_time`，
//! 而响应只消费 `date` 与对应布尔列；`id` / `creator` / `create_time` / `minutes`
//! 从未被读取（WHERE 只有 `date = $1`，无 ORDER BY）。收窄后每处只剩
//! `date` + 该布尔列。同一脚本版本实测该 crate unused_columns 33 → 17（−16）。
//!
//! NULL 语义逐字段：
//! - `date`：`Option<String>` + `unwrap_or_default()`，NULL → `""`。
//! - 三个布尔列：均可空 BOOLEAN，`Option<bool>` + `unwrap_or(false)`，NULL → `false`
//!   （t210 的 NULL panic 修复口径）；非 NULL 时键必存在（false 也要输出）。
//! - `indefined`：不是数据库列，由调用点决定——有行时恒 `false`；无行时按星期
//!   推算（holiday/workday 看 `weekday.is_none()`，worktime 恒 `true`）。
//!
//! 三个 `is_*` 字段互斥：构造器只填当前 flag 对应的那个，其余保持 `None` 并被
//! `skip_serializing_if` 省略，故每次响应恰好 3 键。

use deadpool_postgres::tokio_postgres::Row;

/// 该行要输出哪一个布尔键（legacy JSON 键名不同，列名也不同）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WorktimeFlag {
    Holiday,
    Workday,
    Worktime,
}

/// 工作日志日期判定的响应行：`{date, isHoliday|isWorkday|isWorktime, indefined}`。
#[derive(Debug, Default, serde::Serialize)]
pub(crate) struct WorktimeFlagRow {
    date: String,
    #[serde(rename = "isHoliday", skip_serializing_if = "Option::is_none")]
    is_holiday: Option<bool>,
    #[serde(rename = "isWorkday", skip_serializing_if = "Option::is_none")]
    is_workday: Option<bool>,
    #[serde(rename = "isWorktime", skip_serializing_if = "Option::is_none")]
    is_worktime: Option<bool>,
    indefined: bool,
}

impl WorktimeFlagRow {
    /// 从一行（date + 该 flag 对应的布尔列）构造。布尔列可空，NULL → `false`。
    pub(crate) fn from_row(row: &Row, flag: WorktimeFlag) -> Self {
        let mut out = Self {
            date: row.get::<_, Option<String>>("date").unwrap_or_default(),
            indefined: false,
            ..Self::default()
        };
        // 逐个字面量列名匹配：列名保持字面量，契约测试才能从源码里抽出来。
        match flag {
            WorktimeFlag::Holiday => {
                out.is_holiday = Some(row.get::<_, Option<bool>>("is_holiday").unwrap_or(false))
            }
            WorktimeFlag::Workday => {
                out.is_workday = Some(row.get::<_, Option<bool>>("is_workday").unwrap_or(false))
            }
            WorktimeFlag::Worktime => {
                out.is_worktime = Some(row.get::<_, Option<bool>>("is_worktime").unwrap_or(false))
            }
        }
        out
    }

    /// 无行时的回退：按日期推算星期，语义逐分支复刻 legacy。
    pub(crate) fn fallback(date: String, flag: WorktimeFlag) -> Self {
        let weekday = crate::worktime_fallback_weekday(&date);
        let is_weekend = weekday.map(|w| w >= 5).unwrap_or(false);
        let mut out = Self {
            date,
            indefined: weekday.is_none(),
            ..Self::default()
        };
        match flag {
            // 节假日：周末即节假日；无法判定星期时标 indefined。
            WorktimeFlag::Holiday => out.is_holiday = Some(is_weekend),
            // 工作日：周末的反面。
            WorktimeFlag::Workday => out.is_workday = Some(!is_weekend),
            // 是否上班时间与日期星期无关，无行时一律 indefined=true、值 false。
            WorktimeFlag::Worktime => {
                out.is_worktime = Some(false);
                out.indefined = true;
            }
        }
        out
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, row_get_columns, select_aliases,
        serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("worktime_flag_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    /// (handler, flag, 该 flag 的 SELECT 别名, 该 flag 的 JSON 键)。
    const FUNCS: [(&str, WorktimeFlag, &str, &str); 5] = [
        (
            "worktime_indefinedholiday_date",
            WorktimeFlag::Holiday,
            "is_holiday",
            "isHoliday",
        ),
        (
            "worktime_indefinedworkday_date",
            WorktimeFlag::Workday,
            "is_workday",
            "isWorkday",
        ),
        (
            "worktime_isholiday_date",
            WorktimeFlag::Holiday,
            "is_holiday",
            "isHoliday",
        ),
        (
            "worktime_isworkday_date",
            WorktimeFlag::Workday,
            "is_workday",
            "isWorkday",
        ),
        (
            "worktime_isworktime_date",
            WorktimeFlag::Worktime,
            "is_worktime",
            "isWorktime",
        ),
    ];

    fn sample(flag: WorktimeFlag) -> WorktimeFlagRow {
        let mut row = WorktimeFlagRow::default();
        match flag {
            WorktimeFlag::Holiday => row.is_holiday = Some(false),
            WorktimeFlag::Workday => row.is_workday = Some(false),
            WorktimeFlag::Worktime => row.is_worktime = Some(false),
        }
        row
    }

    /// 契约一：serde 键（除推导出的 indefined 外）== SELECT 别名集合。
    #[test]
    fn dto_contract_worktime_flag_fields_match_select() {
        for (name, flag, _, key) in FUNCS {
            let keys = serialized_keys(&sample(flag));
            assert_eq!(
                keys,
                ["date", "indefined", key],
                "{name}: DTO 序列化键必须与 legacy JSON 键一致"
            );
            let field_keys: Vec<String> = keys.into_iter().filter(|k| k != "indefined").collect();
            let aliases = select_aliases(function_body(LIB_SRC, name), "SELECT ", " FROM ");
            assert_fields_match_aliases(
                &field_keys,
                &aliases,
                &["id", "creator", "create_time", "minutes"],
            );
        }
    }

    /// 契约二（可证伪收益）：SELECT 投影必须恰好是 DTO 消费的列。
    ///
    /// 迁移前每处还带着 id/creator/create_time（isworktime 另有 minutes），本断言必红。
    #[test]
    fn dto_contract_worktime_flag_projection_narrowed() {
        for (name, _, col, _) in FUNCS {
            let aliases = select_aliases(function_body(LIB_SRC, name), "SELECT ", " FROM ");
            let mut actual = aliases.clone();
            actual.sort();
            let mut expected = vec!["date".to_string(), col.to_string()];
            expected.sort();
            assert_eq!(
                actual, expected,
                "{name}: SELECT 投影必须恰好是 DTO 消费的列（多余列算收窄收益丢失）：{aliases:?}"
            );
        }
    }

    /// 契约三：from_row 读的列 == DTO 字段。
    ///
    /// 4 个列名是「date + 三个 flag 变体的布尔列」的并集：单个变体只读 date 与
    /// 它自己的那一列，match 保证不会去读别的 flag 的列。
    #[test]
    fn dto_contract_worktime_flag_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 WorktimeFlagRow::from_row")..];
        assert_eq!(
            row_get_columns(from),
            ["date", "is_holiday", "is_workday", "is_worktime"]
        );
    }

    /// 契约四：逐字段 NULL 语义（文本 NULL→""，布尔 NULL→false，未选中的 flag 键缺席）。
    #[test]
    fn dto_contract_worktime_flag_null_semantics() {
        // 默认行：没有任何布尔列 → 两个 flag 键都缺席（不得输出 null）。
        let default = serde_json::to_value(WorktimeFlagRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &default,
            &serde_json::json!({"date": "", "indefined": false})
        );
        for (_, flag, _, key) in FUNCS {
            let v = serde_json::to_value(sample(flag)).expect("DTO 必须可序列化");
            assert_eq!(
                &v,
                &serde_json::json!({"date": "", "indefined": false, key: false}),
                "各字段 NULL 语义不符手写代码"
            );
            let obj = v.as_object().expect("对象");
            assert_eq!(obj.len(), 3, "每次响应必须恰好 3 键");
            for other in ["isHoliday", "isWorkday", "isWorktime"] {
                if other != key {
                    assert!(!obj.contains_key(other), "互斥的 {other} 不得出现");
                }
            }
        }
        // 回归保护：布尔列必须保持 Option<bool> + unwrap_or(false)。
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 WorktimeFlagRow::from_row")..];
        for col in ["is_holiday", "is_workday", "is_worktime"] {
            let needle = format!("Option<bool>>(\"{col}\").unwrap_or(false)");
            assert!(
                from.contains(&needle),
                "{col} 必须保持 Option<bool> + unwrap_or(false)（NULL → false）"
            );
        }
    }

    /// 契约五：每个目标 handler 恰好 1 次 from_row + 1 次 fallback，且无手写 camelCase 映射。
    #[test]
    fn dto_contract_worktime_flag_handlers_use_dto() {
        for (name, _, _, _) in FUNCS {
            let body = function_body(LIB_SRC, name);
            assert_eq!(
                body.matches("WorktimeFlagRow::from_row(").count(),
                1,
                "{name}: 有行分支必须恰好调用 1 次 WorktimeFlagRow::from_row"
            );
            assert_eq!(
                body.matches("WorktimeFlagRow::fallback(").count(),
                1,
                "{name}: 无行分支必须恰好调用 1 次 WorktimeFlagRow::fallback"
            );
            for key in [
                "\"isHoliday\".to_string()",
                "\"isWorkday\".to_string()",
                "\"isWorktime\".to_string()",
            ] {
                assert!(
                    !body.contains(key),
                    "{name}: 仍残留手写 camelCase 行映射（{key}）"
                );
            }
        }
    }
}
