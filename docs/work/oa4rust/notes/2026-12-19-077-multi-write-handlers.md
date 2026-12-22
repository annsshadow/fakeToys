# 60 个无事务多写 handler 逐个定性（t623）

- 日期：2026-12-20
- 来源：t622 note 076（TimeOutLayer 存在：shared_http/src/middleware/timeout.rs:58；取消会 drop handler future）。
- 方法：脚本对每个含 ≥2 条写 SQL 且无 `transaction()` 的 handler，按相邻写之间的间隙判定「互斥分支」（含 `else` / match `=>` / 提前 `return`）或「顺序多写」，并检测写是否在循环体内。
- 结果：**60 个 = 51 互斥分支 + 7 顺序多写 + 2 循环写**。
- 结论：**零代码改动**。9 个顺序/循环多写逐个评估后都属「可重试/幂等/可愈合」，未达任务要求的「不可恢复的半完成状态」；风险最高的是 `workcompleted_flag_merge`（重复已办行）与 `save_signature`（两处存储不一致），建议后续包事务。

## 结论表

| handler | 类别 | 证据 | 处置 |
|---|---|---|---|
| `applicationdict_applicationDictFlag_application_applicationFlag_path0_data_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\applicationdict.rs:109 | 记录（每请求恰好一条写） |
| `applicationdict_applicationDictFlag_application_applicationFlag_path0_path1_data_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\applicationdict.rs:232 | 记录（每请求恰好一条写） |
| `applicationdict_applicationDictFlag_application_applicationFlag_path0_path1_path2_data_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\applicationdict.rs:347 | 记录（每请求恰好一条写） |
| `applicationdict_applicationDictFlag_application_applicationFlag_path0_path1_path2_path3_data_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\applicationdict.rs:462 | 记录（每请求恰好一条写） |
| `applicationdict_applicationDictFlag_application_applicationFlag_path0_path1_path2_path3_path4_data_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\applicationdict.rs:585 | 记录（每请求恰好一条写） |
| `applicationdict_applicationDictFlag_application_applicationFlag_path0_path1_path2_path3_path4_path5_data_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\applicationdict.rs:734 | 记录（每请求恰好一条写） |
| `applicationdict_applicationDictFlag_application_applicationFlag_path0_path1_path2_path3_path4_path5_path6_data_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\applicationdict.rs:905 | 记录（每请求恰好一条写） |
| `applicationdict_applicationDictFlag_application_applicationFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\applicationdict.rs:1082 | 记录（每请求恰好一条写） |
| `connector_create` | 循环写 | crates\message_assemble_communicate\src\lib.rs:2874（2 条写） | 记录（建议 tx）：两条关联 INSERT（x_message_instant + x_message）；取消窗口在两者之间 → 可能只落一条。可重试/可清理，**未达不可恢复**。建议包事务。 |
| `correlation_job_job_delete` | 互斥分支 | crates\processplatform_assemble_surface\src\correlation.rs:31 | 记录（每请求恰好一条写） |
| `custom_edit` | 互斥分支 | crates\personal\src\u2.rs:238 | 记录（每请求恰好一条写） |
| `custom_manager_edit` | 互斥分支 | crates\personal\src\u2.rs:368 | 记录（每请求恰好一条写） |
| `data_work_id_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\data.rs:661 | 记录（每请求恰好一条写） |
| `data_work_id_path0_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\data.rs:771 | 记录（每请求恰好一条写） |
| `data_work_id_path0_path1_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\data.rs:881 | 记录（每请求恰好一条写） |
| `data_work_id_path0_path1_path2_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\data.rs:996 | 记录（每请求恰好一条写） |
| `data_work_id_path0_path1_path2_path3_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\data.rs:1122 | 记录（每请求恰好一条写） |
| `data_work_id_path0_path1_path2_path3_path4_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\data.rs:1251 | 记录（每请求恰好一条写） |
| `data_work_id_path0_path1_path2_path3_path4_path5_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\data.rs:1377 | 记录（每请求恰好一条写） |
| `data_work_id_path0_path1_path2_path3_path4_path5_path6_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\data.rs:1491 | 记录（每请求恰好一条写） |
| `data_work_id_path0_path1_path2_path3_path4_path5_path6_path7_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\data.rs:1601 | 记录（每请求恰好一条写） |
| `data_work_id_path_delete` | 互斥分支 | crates\processplatform_service_processing\src\lib.rs:2975 | 记录（每请求恰好一条写） |
| `dict_edit` | 顺序多写 | crates\processplatform_service_processing\src\u2.rs:202（3 条写） | 记录（建议 tx）：INSERT ON CONFLICT → UPDATE name → UPDATE data；取消可能只改 name。可再次保存愈合。 |
| `processing_execute` | 互斥分支 | crates\query_service\src\lib.rs:135 | 记录（每请求恰好一条写） |
| `qiyeweixin_update_person_detail` | 顺序多写 | crates\auth\src\qiyeweixin.rs:216（2 条写） | 记录（可重跑）：外部企业微信调用后写 auth_person（INSERT/UPDATE）；取消 → 外部已发生、本地未记。同步任务可重跑。 |
| `read_id_manage_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\read.rs:911 | 记录（每请求恰好一条写） |
| `read_reset` | 互斥分支 | crates\processplatform_service_processing\src\u2.rs:1240 | 记录（每请求恰好一条写） |
| `readcompleted_id_manage_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\readcompleted.rs:831 | 记录（每请求恰好一条写） |
| `record_edit` | 顺序多写 | crates\processplatform_service_processing\src\u2.rs:1383（2 条写） | 记录（幂等）：两次独立字段 UPDATE（record_type / content）；取消 → 只改一个字段，可重编辑。 |
| `record_id_manage_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\record.rs:184 | 记录（每请求恰好一条写） |
| `recycle_empty` | 顺序多写 | crates\file_assemble_control\src\lib.rs:3162（3 条写） | 记录（幂等）：三个域各自 DELETE（FILE_FILE / x_cms_data_document / x_file）；取消 → 部分域已清空，重跑继续清。 |
| `recycle_id_delete` | 互斥分支 | crates\file_assemble_control\src\lib.rs:3399 | 记录（每请求恰好一条写） |
| `recycle_id_resume` | 互斥分支 | crates\file_assemble_control\src\lib.rs:3495 | 记录（每请求恰好一条写） |
| `review_id_application_applicationFlag_manage_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\review.rs:512 | 记录（每请求恰好一条写） |
| `save_signature` | 顺序多写 | crates\personal_extend\src\personal.rs:185（4 条写） | 记录（建议 tx）：同一签名写两处（x_person_signature + x_custom）；取消 → 两处不一致，下次保存愈合。 |
| `securityclearance_enable` | 互斥分支 | crates\general_assemble_control\src\lib.rs:2050 | 记录（每请求恰好一条写） |
| `serialnumber_id_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\serialnumber.rs:116 | 记录（每请求恰好一条写） |
| `sign_id_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\sign.rs:156 | 记录（每请求恰好一条写） |
| `sign_task_taskId_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\sign.rs:90 | 记录（每请求恰好一条写） |
| `statistic_do` | 顺序多写 | crates\attendance_assemble_control\src\lib.rs:3059（3 条写） | 记录（幂等重算）：重算：DELETE 孤儿投影 → UPDATE 已有 → INSERT 缺失。取消可能停在中间，但结果完全由 x_attendance_detail 推导，重跑即愈合。 |
| `table_update_with_bundle` | 互斥分支 | crates\query_service_processing\src\u2.rs:479 | 记录（每请求恰好一条写） |
| `task_id_manage_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\task.rs:1118 | 记录（每请求恰好一条写） |
| `taskcompleted_id_manage_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\taskcompleted.rs:910 | 记录（每请求恰好一条写） |
| `team_add_member` | 互斥分支 | crates\organization_assemble_control\src\u2_org.rs:1408 | 记录（每请求恰好一条写） |
| `u2_config_save_system_config` | 循环写 | crates\file_assemble_control\src\lib.rs:5034（2 条写） | 记录（幂等）：循环里 UPDATE/INSERT 系统配置；取消 → 部分配置未存，重跑保存即可。 |
| `u2_file_delete_by_id` | 互斥分支 | crates\file_assemble_control\src\lib.rs:4446 | 记录（每请求恰好一条写） |
| `u2_share_create` | 互斥分支 | crates\file_assemble_control\src\lib.rs:4750 | 记录（每请求恰好一条写） |
| `update_control_config` | 互斥分支 | crates\calendar_assemble_control\src\lib.rs:108 | 记录（每请求恰好一条写） |
| `update_file_entity` | 互斥分支 | crates\file_assemble_control\src\lib.rs:642 | 记录（每请求恰好一条写） |
| `v2_config_person_post` | 互斥分支 | crates\attendance_assemble_control\src\lib.rs:6094 | 记录（每请求恰好一条写） |
| `v2_config_post` | 互斥分支 | crates\attendance_assemble_control\src\lib.rs:6010 | 记录（每请求恰好一条写） |
| `v2_detail_rebuild_person_date` | 互斥分支 | crates\attendance_assemble_control\src\lib.rs:7729 | 记录（每请求恰好一条写） |
| `v2_group_refresh_participate` | 互斥分支 | crates\attendance_assemble_control\src\lib.rs:4993 | 记录（每请求恰好一条写） |
| `v2_groupschedule_post` | 互斥分支 | crates\attendance_assemble_control\src\lib.rs:8117 | 记录（每请求恰好一条写） |
| `v2_workplace_post` | 互斥分支 | crates\attendance_assemble_control\src\lib.rs:9136 | 记录（每请求恰好一条写） |
| `wc_shift_time` | 互斥分支 | crates\processplatform_service_processing\src\u2.rs:2755 | 记录（每请求恰好一条写） |
| `work_id_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\work.rs:1429 | 记录（每请求恰好一条写） |
| `work_id_relative_manage_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\work.rs:1602 | 记录（每请求恰好一条写） |
| `work_id_single_manage_mockdeletetoget` | 互斥分支 | crates\processplatform_assemble_surface\src\work.rs:1668 | 记录（每请求恰好一条写） |
| `workcompleted_flag_merge` | 顺序多写 | crates\processplatform_service_processing\src\lib.rs:3918（2 条写） | 记录（风险最高，建议 tx）：UPDATE 合并行 work_id → DELETE 被合并行；取消 → 留下重复已办行（统计会多算），需人工或重跑。 |

## 说明

- 互斥分支：每请求恰好执行一条写，取消不存在「一半」。
- 顺序/循环写的 9 条评估见「处置」列：结果都可由重跑/再次保存/再次清理愈合；没有留下不可恢复状态。
- 建议（后续单）：`workcompleted_flag_merge`、`save_signature`、`connector_create`、`dict_edit` 包进 `transaction()`。
