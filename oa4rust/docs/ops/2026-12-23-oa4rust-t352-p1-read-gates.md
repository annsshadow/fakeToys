# oa4rust t352 P1 读族越权修复：附件/草稿 Session 门、share 文件夹归属、匿名下载口径

- 任务：t352（attempt 1 `23d97a6f-23e5-4e09-aab1-8759125f00a0`；attempt 2 `ab6f7958-2fd4-4130-a240-65c01b2cf784`）
- 执行主体：oa-owner-2
- 日期：2026-12-23
- 父提交：`6ac6ca7f4`（t309 台账后）；批次 1 提交 `a3a7876f2`
- 代码提交：批次 1 `a3a7876f2`、批次 2（本台账与修复同批）、文档收口（本台账同批）
- 判定：完成（待 captain 复核）

## 依据

- 承接 t344/t309，范围仅 `oa4rust/`，逐项先 RED 后 GREEN，真库定向测试，分组提交，五段式台账。
- 台账 `docs/ops/2026-12-23-oa4rust-idor-register.md` 中 P1 待办 IDOR-05/06/07/08/09 与 `u2_share_save_to_folder` 归属缺口；过期行 IDOR-17（t301 已修）、P2-03（现仅 SELECT，不再 GET 写）。
- 匿名下载口径核查：`rbac.rs:289` `/file` 为 Authenticated，两个匿名下载路由均不在 `AUTH_EXEMPT_PATHS`；公开分享 token 通道是 t227 的 `FILE_SHARE` `(shareId,fileId,valid_time)`（`GET /file/share/download/share/{shareId}/file/{fileId}`），直连 file/folder id 下载无 token 通道，不得仅凭 id 放行。

## 批次 1：附件与草稿内容读归属门（`a3a7876f2`）

- **依据**：IDOR-07/08/09；`processplatform_service_processing/src/lib.rs:3629-3669` 与 `:1382-1395` 无 Session，匿名按 work/workcompleted id 读取附件内容与草稿内容 200。
- **改动**：`backend/crates/processplatform_service_processing/src/lib.rs` 中 `work_id_draft`、`attachment_id_work_workId`、`attachment_id_workcompleted_workCompletedId` 补 `u4_require_session` 与 work 归属门；新增 `u4_require_workcompleted_read`（经 `x_workcompleted.work_id` 落到 `x_work.creator`/admin）；新增 `backend/crates/processplatform_service_processing/tests/t352_content_read_gate_contract.rs`。
- **验证**：容器内 `CARGO_TARGET_DIR=/work/backend/target cargo test --test t352_content_read_gate_contract`，1 passed / 0 failed；9 臂（匿名 401 / B 403 / A 200 / admin 200）全过；RED 阶段先证实匿名 200 泄露。
- **结果**：服务端三处内容型越权闭环。
- **遗留风险**：批次 2 的 `file_assemble_control` 直连下载、share 目标文件夹归属与文档收口当时未做。

## 批次 2：匿名下载口径 + share 目标文件夹归属（本批）

- **依据**：IDOR-05/06 与 `file_assemble_control/src/lib.rs` 的 `u2_share_save_to_folder`（t352 第 3、4 项）；RED 测试中匿名 GET `/anonymous/file/{id}/download` 实际 200 且泄露文件内容。
- **改动**：
  - `backend/crates/file_assemble_control/src/lib.rs`：`anonymous_file_id_download` 增加 `Option<Extension<Session>>` + `require_session` + `FILE_FILE.person` 属主/管理员门（先查属主再读内容），`anonymous_file_id_download_stream` 透传 session；`folder2_id_download` 增加 Session + `FILE_FOLDER.person` 属主/管理员门（压缩包条目检查口径）；`u2_share_save_to_folder` 在有效 `(share_id,file_id,valid_time)` 校验之后增加目标 `FILE_FOLDER.person` 属主/管理员门。分享 token 通道本身保持公开接收语义，不要求接收人是 share 属主（同 t227 口径）。
  - `backend/crates/file_assemble_control/src/tests_u2.rs`：两个既有 zip 下载单测注入 `test_session()` 并令夹具 `person` 与会话一致。
  - `backend/crates/file_assemble_control/tests/t352_file_download_gate_contract.rs`：新增真库跨用户契约（匿名 401 / B 403 / A 200 / admin 200；share 转存到他人目录 403、到自己目录 200）。
- **验证**：
  - RED：匿名 GET `/anonymous/file/{id}/download` 返回 200 并含 `t352-file-secret`，断言失败（确认越权）。
  - GREEN：`cargo test --test t352_file_download_gate_contract` 1 passed / 0 failed（4 个直连下载路径各 3 态 + share 转存 2 臂全过）。
  - 回归：`cargo test -p file_assemble_control --lib` 136 passed / 0 failed / 29 ignored；`cargo test -p file_assemble_control --tests` 全部目标通过（另含 1 + 3 + 1 个集成测试）。
- **结果**：IDOR-05/06 与 share 转存目标目录注入缺口闭环；匿名直连 id 下载不再绕过属主门。
- **遗留风险**：`IDOR-10/11`（`cms_assemble_control` 两个内容读 POST）不在本任务范围；`FILE_FILE`/`FILE_FOLDER` 历史无属主行由 `require_owner` 拒绝（fail-closed），如需管理员兜底可走 admin 旁路。

## 批次 3：台账口径与过期行收口（本批）

- **依据**：t352 第 5 项（过期行 IDOR-17 已修、P2-03 已只读）与匿名下载口径留档要求。
- **改动**：`docs/ops/2026-12-23-oa4rust-idor-register.md` 更新 IDOR-05/06/07/08/09/17、P2-03、P1 汇总计数（已修 12 / 撤回 3 / 待办 2），新增第 9 节记录匿名下载与 share token 口径；新增本台账。
- **验证**：逐行复读 `read.rs:865-885`（t301 门在）、`work.rs:225-252`（仅 SELECT）；台账计数与第 1、5 节一致。
- **结果**：过期状态与产品口径在文档闭环。
- **遗留风险**：P2 元数据/CSRF 其余条目、P3 假写别名非 GET 405 治理均不在本任务范围，按队列另办。

## 元数据 6 项

| 项 | 值 |
|---|---|
| 任务与尝试 | t352 / attempt 1 `23d97a6f-23e5-4e09-aab1-8759125f00a0`、attempt 2 `ab6f7958-2fd4-4130-a240-65c01b2cf784` |
| 范围 | 仅 `oa4rust/`（未触碰浏览器令牌与其他子项目） |
| 红绿证据 | RED：匿名 200 泄露 / B 可注入；GREEN：匿名 401、B 403、A 200、admin 200 |
| 定向测试计数 | 批次1 1 passed 0 failed；批次2 1 passed 0 failed；lib 136 passed 0 failed 29 ignored；集成 1 + 3 + 1 全过 |
| 提交分组 | 批次1 `a3a7876f2`；批次2 与批次3 分组提交 |
| 未解决项 | IDOR-10/11（cms 内容读）；P2/P3 其余维度另队列 |
