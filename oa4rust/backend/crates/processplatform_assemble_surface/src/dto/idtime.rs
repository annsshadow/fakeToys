// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 三键行 DTO：`{id, createTime, updateTime}` 是 surface 里最常见的行形状，
//! 此前散落在各模块手写的 Map 里，字段名与列名靠人肉对齐。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 只带主键与时间戳的行。
///
/// 字段名保持 legacy 驼峰；可空字符串列用 `String`，NULL 输出 `""`
/// （与 legacy `unwrap_or_default` 一致）。旧手写映射里若某列用非 `Option`
/// 的 `row.get`，NULL 会在运行时 panic；统一到本 DTO 后一律是空串。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdTimeRow {
    pub id: String,
    pub create_time: String,
    pub update_time: String,
}

impl IdTimeRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("xid").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("xcreateTime")
                .unwrap_or_default(),
            update_time: row
                .get::<_, Option<String>>("xupdateTime")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, assert_legacy_null_semantics, function_body,
        narrow_select_alias_sets, row_get_columns, select_aliases, serialized_keys,
    };

    use super::IdTimeRow;

    const DTO_SRC: &str = include_str!("idtime.rs");
    const WORKLOG_SRC: &str = include_str!("../worklog.rs");

    /// worklog 三键族：3 个 handler 同形状（外层 4 列、内层 14 列），却只序列化
    /// IdTimeRow 的三键。元素为 (handler, 旧外层 WHERE 的过滤列)。
    const WORKLOG_IDTIME: [(&str, &str); 3] = [
        ("worklog_list_add_split_work_workId", "xwork"),
        ("worklog_list_job_job", "xjob"),
        (
            "worklog_list_rollback_workorworkcompleted_workOrWorkCompleted",
            "xwork",
        ),
    ];

    /// 外层派生表之前的投影（即响应真正用到的列）。
    fn worklog_outer(name: &str) -> Vec<String> {
        select_aliases(
            function_body(WORKLOG_SRC, name),
            "SELECT ",
            " FROM (SELECT ",
        )
    }

    /// 内层子查询的投影（即数据库真正算出来的列）。
    fn worklog_inner(name: &str) -> Vec<String> {
        select_aliases(
            function_body(WORKLOG_SRC, name),
            " FROM (SELECT ",
            " FROM x_record r",
        )
    }

    // 第一个使用者：文件列表。它原来选 6 列却只序列化 3 键，多出的三列从未
    // 出现在响应里；投影收敛后必须与 DTO 严格一一对应。
    #[test]
    fn dto_contract_id_time_row_fields_match_select() {
        let src = include_str!("../file.rs");
        let aliases = select_aliases(
            function_body(src, "file_list_application_applicationFlag"),
            "SELECT ",
            " FROM PP_E_FILE WHERE xapplication = $1",
        );
        assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &aliases, &[]);
    }

    #[test]
    fn dto_contract_id_time_row_null_maps_to_empty_string() {
        assert_legacy_null_semantics::<IdTimeRow>("IdTimeRow");
    }

    // 单行端点（内容 / 下载）与列表共用同一行形状：投影也必须一致。
    #[test]
    fn dto_contract_id_time_row_single_row_endpoints_match_select() {
        let src = include_str!("../file.rs");
        for handler in [
            "file_flag_application_applicationFlag_content",
            "file_flag_application_applicationFlag_download",
        ] {
            let aliases = select_aliases(
                function_body(src, handler),
                "SELECT ",
                " FROM PP_E_FILE WHERE xid = $1",
            );
            assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &aliases, &[]);
        }
    }

    #[test]
    fn dto_contract_id_time_row_other_modules_match_select() {
        let control = include_str!("../control.rs");
        let aliases = select_aliases(
            function_body(control, "control_workorworkcompleted_workOrWorkCompleted"),
            "SELECT ",
            " FROM PP_C_KEYLOCK WHERE xwork = $1",
        );
        assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &aliases, &[]);

        let keylock = include_str!("../keylock.rs");
        for handler in ["keylock_lock", "keylock_lock_mockputtopost"] {
            // 归属门自身也含 `SELECT ... FROM PP_C_KEYLOCK WHERE xid = $1`，与投影的终点
            // 锚点相同；从函数体内最后一个 SELECT 起截取，锚到的才是真正的投影。
            let body = function_body(keylock, handler);
            let projection = &body[body.rfind("SELECT ").expect("keylock 投影 SELECT")..];
            let aliases =
                select_aliases(projection, "SELECT ", " FROM PP_C_KEYLOCK WHERE xid = $1");
            assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &aliases, &[]);
        }

        let datarecord = include_str!("../datarecord.rs");
        let get = select_aliases(
            function_body(datarecord, "datarecord_get_job_job_path_path"),
            "SELECT ",
            " FROM PP_C_DATA_RECORD WHERE xid = $1",
        );
        assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &get, &[]);
        let list = select_aliases(
            function_body(datarecord, "datarecord_list_job_job"),
            "SELECT ",
            " FROM PP_C_DATA_RECORD WHERE xjob = $1",
        );
        assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &list, &[]);
    }

    // work.rs 的这些列表端点此前 SELECT 23 列却只序列化 {id, createTime, updateTime}
    // 三键；投影收窄后必须与 IdTimeRow 一一对应。逐函数核对，任何一处别名漂移、
    // 漏收窄或误删在途列都会让本测试变红。
    #[test]
    fn dto_contract_id_time_row_work_projections_match_select() {
        let src = include_str!("../work.rs");
        let keys = serialized_keys(&IdTimeRow::default());
        for handler in [
            "work_application_applicationFlag_process_processFlag",
            "work_filter_attribute_application_applicationFlag",
            "work_filter_attribute_application_applicationFlag_manage",
            "work_list_count_application_applicationFlag_process_manage_core",
            "work_list_filter_page_size_size_manage_core",
            "work_list_paging_page_size_size_application_applicationFlag_filter_manage_core",
            "work_list_id_next_count_application_applicationFlag",
            "work_list_id_next_count_application_applicationFlag_filter",
            "work_list_id_next_count_application_applicationFlag_filter_manage",
            "work_list_id_next_count_application_applicationFlag_manage",
            "work_list_id_next_count_creator_current",
            "work_list_id_next_count_creator_current_filter",
            "work_list_id_next_count_process_processFlag",
            "work_list_id_prev_count_application_applicationFlag",
            "work_list_id_prev_count_application_applicationFlag_filter",
            "work_list_id_prev_count_application_applicationFlag_filter_manage",
            "work_list_id_prev_count_application_applicationFlag_manage",
            "work_list_id_prev_count_creator_current",
            "work_list_id_prev_count_creator_current_filter",
            "work_list_id_prev_count_process_processFlag",
            "work_process_processFlag",
            "work_process_processFlag_force",
            "work_v2_list",
            "work_v2_list_paging_page_size_size_core",
            "work_v2_list_id_activity_goback",
            "work_v2_list_id_next_count",
            "work_v2_list_id_prev_count",
            "work_v2_workorworkcompleted_workOrWorkCompleted",
            "work_v2_id_add_split",
            "work_v2_id_reroute",
            // t413：work_v2_id_retract/rollback/terminate/terminate_manage 已改为
            // 委托 processing 的真实实现 / 明确 501，不再投影 IdTimeRow。
            "work_v2_id_trigger_processing",
            "work_v3_retract",
            "work_v3_retract_stage_job_job",
            "work_v3_workorworkcompleted_workOrWorkCompleted_permission",
            "work_workorworkcompleted_workOrWorkCompleted",
            "work_id",
            "work_id_assignment_manage",
            "work_id_close_check",
            "work_id_manage",
            "work_id_processing",
            "work_id_projection",
            "work_id_refer",
            "work_id_relative_manage",
            "work_id_single_manage",
        ] {
            let body = function_body(src, handler);
            // #784 为锚点分页新增了 SELECT "xcreateTime" FROM PP_C_WORK ...；
            // 从函数体最后一个 "SELECT xid" 起截取，锚到的才是 IdTimeRow 投影。
            let tail = &body[body
                .rfind("SELECT xid")
                .expect("函数体内无 IdTimeRow 投影 SELECT")..];
            let aliases = select_aliases(tail, "SELECT ", " FROM PP_C_WORK");
            assert_fields_match_aliases(&keys, &aliases, &[]);
        }
    }

    // t926：form_v2_lookup desktop 版此前 SELECT 7 列却只用 IdTimeRow 三键，
    // xname/xapplication/xapplicationName/xcreatorPerson 从不进响应；同文件其余 8 处
    // PP_E_FORM 查询早已是三列窄投影。收窄后必须与 mobile 版同形，四列不得回退。
    #[test]
    fn dto_contract_form_v2_lookup_desktop_select_is_narrow() {
        let src = include_str!("../form.rs");
        let body = function_body(
            src,
            "form_v2_lookup_workorworkcompleted_workOrWorkCompleted",
        );
        // 函数体内有多条 SELECT（新栈契约的 x_work/x_process_definition/x_cms_form），
        // 取最后一条即 PP_E_FORM 的回退投影，避免锚点落到前面的 SELECT。
        let tail = &body[body.rfind("SELECT ").expect("函数体内无 SELECT")..];
        let aliases = select_aliases(tail, "SELECT ", " FROM PP_E_FORM WHERE xid = $1");
        assert_eq!(
            aliases,
            ["xid", "xcreateTime", "xupdateTime"],
            "desktop 版 lookup 投影必须与 mobile 版一致；name/application/applicationName/creatorPerson 从未被读，不得回退成宽投影"
        );
    }

    // t11：把三键宽投影收窄推广到 work.rs 以外的族。每份源码里被扫到的窄投影都
    // 逐条断言 serde 键与 SELECT 归一化别名一一对应；数量断言锁住投影数，防止
    // 漏收窄或回退成宽投影。扫描只认常规字符串字面量里的
    // `SELECT xid, "xcreateTime", "xupdateTime" FROM`，raw string（如
    // handover.rs:19）不在范围内，数量断言按扫到的计。control/keylock 用跨行
    // 别名写法、worklog 是混合返回，不在本表内，各有独立处理。
    #[test]
    fn dto_contract_narrow_projections_across_families_match_select() {
        let keys = serialized_keys(&IdTimeRow::default());
        let files: [(&str, usize); 27] = [
            (include_str!("../application.rs"), 9),
            (include_str!("../applicationdict.rs"), 27),
            // t6：correlation 归属门 UPDATE 后读回 new IdTimeRow 新增 1 处窄三键投影（4 → 5）。
            (include_str!("../correlation.rs"), 5),
            // t508：data.rs 的 9 个 mockdeletetoget 收敛为 1 个共享 core，窄投影 66 → 58。
            (include_str!("../data.rs"), 58),
            (include_str!("../datarecord.rs"), 2),
            (include_str!("../documentversion.rs"), 6),
            (include_str!("../draft.rs"), 6),
            (include_str!("../file.rs"), 3),
            (include_str!("../form.rs"), 10),
            (include_str!("../handover.rs"), 3),
            (include_str!("../job.rs"), 4),
            (include_str!("../mode.rs"), 4),
            (include_str!("../process.rs"), 11),
            (include_str!("../read.rs"), 35),
            (include_str!("../readcompleted.rs"), 27),
            (include_str!("../readrecord.rs"), 2),
            (include_str!("../record.rs"), 4),
            (include_str!("../review.rs"), 15),
            (include_str!("../route.rs"), 4),
            (include_str!("../script.rs"), 2),
            // #445：遗留 GET 别名的只读 SELECT 委托到 POST 取号实现，窄三键投影 6 → 5。
            (include_str!("../serialnumber.rs"), 5),
            (include_str!("../service.rs"), 2),
            (include_str!("../sign.rs"), 7),
            (include_str!("../task.rs"), 45),
            (include_str!("../taskcompleted.rs"), 31),
            (include_str!("../work.rs"), 53),
            (include_str!("../workcompleted.rs"), 22),
        ];
        for (src, expected) in files {
            let sets = narrow_select_alias_sets(src);
            assert_eq!(
                sets.len(),
                expected,
                "窄三键投影数量不符：期望 {expected}，实际 {}",
                sets.len()
            );
            for aliases in &sets {
                assert_fields_match_aliases(&keys, aliases, &[]);
            }
        }
    }

    // NULL → "" 语义对所有窄投影共用同一个 DTO，现有
    // dto_contract_id_time_row_null_maps_to_empty_string 已覆盖，无需按族重复。

    // ---- worklog 三键族（t201）：3 处同形状 SELECT ----
    //
    // 旧实现外层投影 4 列、内层 14 列，却只序列化 IdTimeRow 三键：内层 10 列
    //（含 CASE 与两个 LEFT JOIN 的取数）算完即弃。契约测试逐条钉住「外层 = DTO
    // 字段」「内层 = 只留被消费的列」「过滤下推、无死 JOIN」。

    /// 契约一：外层 serde 键 == SELECT 别名（每处）。
    #[test]
    fn dto_contract_worklog_idtime_outer_projection_matches_fields() {
        let keys = serialized_keys(&IdTimeRow::default());
        for (name, _) in WORKLOG_IDTIME {
            assert_fields_match_aliases(&keys, &worklog_outer(name), &[]);
        }
    }

    /// 契约二：内层投影只保留被消费的列（id/createTime/updateTime）。
    ///
    /// 过滤已下推到内层 WHERE，因此过滤列本身不再需要出现在投影里。
    #[test]
    fn dto_contract_worklog_idtime_inner_projection_has_no_discarded_columns() {
        for (name, filter) in WORKLOG_IDTIME {
            let mut inner = worklog_inner(name);
            inner.sort();
            assert_eq!(
                inner,
                ["xcreateTime", "xid", "xupdateTime"],
                "{name}: 内层投影还有算完即弃的列（过滤列 {filter} 应下推到 WHERE）"
            );
        }
    }

    /// 契约三：过滤下推到内层 WHERE，且不再保留只为被删列取数的 LEFT JOIN。
    #[test]
    fn dto_contract_worklog_idtime_filter_pushed_down_without_dead_joins() {
        for (name, filter) in WORKLOG_IDTIME {
            let body = function_body(WORKLOG_SRC, name);
            assert!(
                !body.contains(&format!("WHERE rec.{filter} = $1")),
                "{name}: 过滤仍挂在外层派生表上，内层必须为它多算一列"
            );
            assert!(
                !body.contains("LEFT JOIN x_work w") && !body.contains("LEFT JOIN x_task t"),
                "{name}: 收窄后仍保留只为被删列取数的 LEFT JOIN"
            );
            assert!(
                body.contains(
                    "COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) = $1"
                ),
                "{name}: 过滤表达式必须原样下推到内层 WHERE"
            );
        }
    }

    /// 契约四：from_row 读的列 == DTO 字段（逐字段）。
    #[test]
    fn dto_contract_id_time_row_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 IdTimeRow::from_row")..];
        assert_eq!(
            row_get_columns(from),
            ["xcreateTime", "xid", "xupdateTime"],
            "from_row 读的列必须与 DTO 字段一一对应"
        );
    }

    /// 契约五：NULL 语义逐字段（三字段均为 NULL → ""）。
    #[test]
    fn dto_contract_id_time_row_null_semantics_per_field() {
        assert_legacy_null_semantics::<IdTimeRow>("IdTimeRow");
        assert_eq!(
            serde_json::to_value(IdTimeRow::default()).expect("DTO 必须可序列化"),
            serde_json::json!({"id": "", "createTime": "", "updateTime": ""}),
            "各字段 NULL 语义不符 legacy"
        );
    }
}
