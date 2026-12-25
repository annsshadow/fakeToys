# 2026-12-23 t286 读路径收口：附件读族 / 评审归属 / 人员与脚本参数 / 无 creator 行 / 旧分享行

- 元数据：任务 t286（承接 t275 遗留 ②–⑥ 与 t253 附件读族）｜ attempt 7813442c-e4ff-4e7e-9bbb-0626dcdbf5dc ｜ 执行主体 oa-owner-2 ｜ 日期 2026-12-23 ｜ 父提交 e5538b062 ｜ 判定 PASS（定向测试全绿；两处既有问题见「验证」与「遗留风险」）

## 依据

- t275 原文 ①–⑥ 与 t227 台账 `oa4rust/docs/ops/2026-12-23-nonadmin-write-paths.md` 的「遗留风险」：F1 非 admin 属主路径未实现（只加 admin 门）、附件读族仍缺会话/归属、`/person/mobile` 可用 403 推断存在性、`/script` 路由参数顺序与取参不一致、无 creator 的历史行、旧 `FILE_SHARE` 行仍可下载。
- t253 / 四轮审计：附件读族（下载/文本/元数据）此前不取会话、不校 work 归属。
- 约束：仅改 `oa4rust/`；避开 t276（`shared_testkit`/CI/README）与 t278（秘密守卫）在改的文件；不碰浏览器与浏览器令牌。

## 改动

1. **① 附件读族 P2 元数据门 + 真库跨用户用例**（提交 ee45b14ff，`processplatform_assemble_surface`）
   - `src/attachment.rs` 六个元数据 handler（`attachment_u2_id_available`、`attachment_u2_get_by_work`、`attachment_id_mockdeletetoget`、`attachment_u2b_online_info`、`attachment_u2b_get_by_work_mockdeletetoget`、`attachment_u2b_get_by_wc_mockdeletetoget`）加 `Option<Extension<Session>>`：`u4_require_session` 先于任何 SQL，再 `u4_require_attachment_reader(&pool.0, &session, &id)`。
   - `src/tests_u2.rs`：新增 `u2b_metadata_read_routes_require_session`（6 条路径无会话 401）与 `attachment_read_family_cross_user_gates_real_db`（17 条路径：属主元数据 200、属主下载非 401/403、陌生人 403、匿名 401；fixture 为 x_work / x_workcompleted / pp_c_attachment，末段按前缀清理）。
   - 同文件三条旧断言按新契约改为无会话 401：`u2_attachment_by_work_verbs_chained_on_same_path`、`u2_attachment_text_and_available_reachable`、`u2r_phase_c_attachment_routes_reachable`。

2. **② 建评审归属门**（提交 393a9b922，`processplatform_service_processing`）
   - `src/u2.rs`：`review_create_work` / `review_create_workcompleted` 由纯 admin 门改为「admin 或 work 发起人（`x_work.creator`）或 work 下任务负责人（参与者，`x_task.person`）」；workcompleted 复用 `u4_require_actors(U4ActorKey::WorkCompleted)`（workcompleted/work 发起人或 admin）。无会话 401；行不存在或归属列全空 → 仅 admin；无库时与 `is_admin`/`require_owner` 同口径 fail-closed 403，绝不放行。
   - `src/security_gate_tests.rs`：新增 DB 臂 `review_create_allows_work_owner_and_participant_real_db`（发起人/参与者/admin 放行，陌生人 403）；既有 `review_chain_writes_reject_without_admin` 保持全绿（无库 403 口径不变）。

3. **③ `/person/mobile` 统一 404**（提交 752272567，`organization_assemble_express`）
   - `src/endpoints.rs` `person_mobile_flag`：不存在与「非本人非 admin」都返回 `AppError::NotFound`（原为 200 空 map / 403），消除用状态码差异枚举人员。
   - `src/tests_u2.rs`：t238 用例改为陌生人 404，并新增「不存在的标识也必须 404」。

4. **④ `/script/{uniqueName}/app/{flag}/imported` 取参顺序**（提交 5ee967d27，`cms_assemble_control`）
   - `src/lib.rs` `script_uniqueName_app_flag_imported`：`Path((app_flag, unique_name))` → `Path((unique_name, app_flag))`，与路由声明一致；SQL 语义不变。
   - `src/tests_u2.rs`：t238 用例改用规范 URL `/script/<uniqueName>/app/<appId>/imported`，删除原先「沿用交换顺序」的绕过注释。

5. **⑤ 无 creator 历史行策略**（提交 248ddcb50，`cms_assemble_control`）
   - 只读统计（迁移后真库）：`x_cms_file` 共 1 行、缺 creator 0 行；`x_cms_script` 共 1 行、缺 creator 0 行。
   - 策略：维持「仅 admin」fail-closed，不引入 app 级回退（无历史行证据，回退会放宽读权限）。
   - `src/tests_u2.rs` 新增 `t286_script_without_creator_is_admin_only_real_db`：`creator IS NULL` 的脚本行对普通会话与匿名 403、对 admin 200，钉住策略。

6. **⑥ 旧 `FILE_SHARE` 行下载校验**（提交 69d02b872，`file_assemble_control`）
   - `src/lib.rs` `share_download_share_shareId_file_fileId`：分享校验改为 `FILE_SHARE s JOIN FILE_FILE f`，要求 `s.person IS NOT NULL AND s.person = f.person` 且文件未软删；旧行（person 与 file_id 不匹配）返回 404。
   - `src/tests_u2.rs`：t227 用例扩展——把分享行 person 改为他人后下载必须 404，恢复属主后继续原有过期用例。

## 验证

真库：PostgreSQL 16 本机容器，`oa4rust` 库迁移 131 个版本 / 387 张表；测试命令为容器内 `cargo test --release --locked --target-dir <target>`（带 `DATABASE_URL`、`DB_REQUIRED=1`）。

- ① RED：临时还原 `attachment.rs` 到 HEAD 后跑真库跨用户用例，陌生人访问 available 返回 200（期望 403）；GREEN：该用例 1 passed。`processplatform_assemble_surface` 全套 799 passed / 1 failed / 12 ignored；唯一失败为既有 `dto::idtime::dto_contract_tests::dto_contract_id_time_row_other_modules_match_select`（`dto/contract.rs:243`，本任务未改 SQL，与本改动无关）。
- ② RED：新用例在旧实现下 `Err(Forbidden)`（发起人被拒）；GREEN：`review` 过滤 7 passed / 2 ignored（无库 403 用例在列），`--ignored` 跑 DB 臂 1 passed。`processplatform_service_processing` 全套两次运行均 316 passed / 1 failed / 68 ignored：分别失败于 `t140_3_reject_reactivates_latest_completed` 与 `t140_5_data_create_maps_unique_conflict`，二者单独运行均通过 → 既有并发共享库 flake，与本改动无关。
- ③ RED：陌生人原返回 403（期望 404）；GREEN：`organization_assemble_express` 全套 161 passed / 0 failed / 0 ignored。
- ④ RED：规范 URL 原返回 `type=error`「script not found」；GREEN：t238 用例 1 passed，`script` 过滤 15 passed。`cms_assemble_control` 全套 442 passed / 0 failed / 4 ignored。
- ⑤ 统计见「改动」；新用例 1 passed（真库）。
- ⑥ RED：person 不匹配的分享行原返回 200；GREEN：`file_assemble_control` 全套 136 passed / 0 failed / 29 ignored。
- Clippy：五个被改 crate `--all-targets --no-deps -- -D warnings` 通过。`shared` 测试目标的既有 clippy 告警（非本任务文件）未处理。

## 结果

六个子项全部收口并分提交：ee45b14ff（①）、393a9b922（②）、752272567（③）、5ee967d27（④）、248ddcb50（⑤）、69d02b872（⑥）。所有定向测试在真库上通过，RED 均有反证记录；无静默跳过（无库时的跳过路径都在测试内显式 eprintln）。

## 遗留风险

- `u2_share_save_to_folder`（`file_assemble_control/src/lib.rs`）同样只校验 (shareId, fileId) 对，旧的不匹配分享行仍可把内容复制进自己的文件夹；本次按任务字面只修下载端点，建议后续同口径修复并加用例。
- 并发测试 `t140_concurrency_tests` 在共享库并行运行时偶发失败（单独运行通过），属既有测试稳定性问题。
- `shared` crate 测试目标的既有 clippy 告警不在本任务范围（t276 领域）。
- `/person/mobile` 的 404 契约变化可能影响未在仓库内登记的旧客户端；仓库内前端无调用方。
