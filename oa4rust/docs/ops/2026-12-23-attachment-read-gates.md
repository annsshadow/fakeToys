# 2026-12-23 附件读族会话/归属门（t275 ② 部分）

## 1. 背景与问题

t253/t260 指出 `processplatform_assemble_surface/src/attachment.rs` 的读族只按 id 取附件行：
下载（含 stream 变体）、文本、work/workCompleted 元数据均不取会话、不校归属。
任一登录用户（乃至匿名）只要知道附件 id 即可读取他人附件字节/文本，属横向越权读。
文件：`oa4rust/backend/crates/processplatform_assemble_surface/src/attachment.rs`。

## 2. 复现

- 旧代码 `attachment_u2b_download_id`（原 :294-300）只做 `u2_att_load_blob_row(&pool, "id = $1", ...)`，
  没有 Session 参数；`attachment_u2_text_by_work`（原 :190-208）同型。
- 旧测试 `tests_u2.rs::u2b_download_routes_reachable` 的注释即反证：
  「O2：死池下 503（取连失败）与 500（缺会话扩展）均证明路由可达」——
  无会话请求能到达 blob 读取路径，正是漏洞。

## 3. 修复

- 新增 `u4_require_attachment_reader(pool, session, flag)`：按附件行的 `xwork`/`xworkCompleted`
  解析所属 work（workCompleted 经 `x_workcompleted.work_id`），复用本 crate 既有的
  `u4_work_read_access`（admin ∪ `x_work.creator` ∪ `x_task.person`）；行不存在或无归属时把
  flag 当 work 判定（transfer 族），仍无归属仅 admin。无会话由调用方先用 `u4_require_session`
  取 401（先于任何 SQL）。
- 加门端点（10 个 handler，含 stream 委托）：
  `attachment_u2b_download_id/_stream`、`_by_work/_stream`、`_by_workcompleted/_stream`、
  `_download_work_att`、`_download_transfer`、`attachment_u2_text_by_work`、
  `attachment_u2_get_by_workcompleted`、`attachment_id_workorworkcompleted_workOrWorkCompleted`。
- 测试：`u2b_download_routes_reachable` 改为无会话必须 401；manage 两族保持 admin 档断言。

## 4. 验证

- `docker exec ... cargo test -p processplatform_assemble_surface --lib u2b_download_routes_reachable`
  → `1 passed; 0 failed`（809 filtered out），exit 0。
- `cargo test -p processplatform_assemble_surface u2b_download_routes_reachable`（全 target 编译）
  → 各 test target 编译通过、0 failed。
- `cargo fmt -p processplatform_assemble_surface -- --check` → exit 0。
- `cargo clippy -p processplatform_assemble_surface --all-targets -- -D warnings` → Finished，无告警。
- 有库说明：本轮定向用例不依赖数据库（死池 + 无会话臂）；跨用户归属的 DB 用例未新增（见遗留）。

## 5. 遗留风险

- 未新增真实库跨用户 RED 用例：归属判定复用 `u4_work_read_access`（t136/t491 已有 DB 用例），
  但本族自身仍缺少 owner 200 / 非 owner 403 的库级断言。
- 同族 P2 未覆盖：`{id}/available`、`mockdeletetoget`、`online/info`、`u2_att_get_with_check` 之外
  的元数据读端点仍无会话门。
- t275 其余项未完成：① F1 非 admin 属主路径、③ /person/mobile 403 存在性推断、
  ④ /script 参数顺序、⑤ 无 creator 历史行兼容、⑥ 旧 FILE_SHARE 行下载归属校验。
- 调查报告依据：t253（team.json）与 t260 手读清单。
