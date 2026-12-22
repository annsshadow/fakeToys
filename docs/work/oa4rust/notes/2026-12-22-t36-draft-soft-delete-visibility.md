# t36 — oa4rust 草稿软删语义与可见性核验

基线 HEAD e5cb49f7f（本任务提交），范围仅 oa4rust/backend。

## 背景与去重
- 来源 t32：laiyipao 无草稿实体，「草稿删除后端不删行」疑点归 oa4rust（x_draft / pp_c_draft 软删域）。
- 先读 t1 盘点 note、t36 既有 notes 与 git log 去重；t115（DELETE 真删行）、t82（软删行从列表消失）、t136（越权删除）为既有钉住，不重复。

## 两个草稿域：软删 vs 硬删（已确认）
- `pp_c_draft`（桌面草稿箱，crate processplatform_assemble_surface / draft.rs）：删除走**硬删** `DELETE FROM PP_C_DRAFT WHERE xid = $1`（draft.rs:263），t115 钉住「DELETE 后行数=0」。有 `deleted_at` 列（迁移 037 全表通用），list/count 过滤 `deleted_at IS NULL`（draft.rs:20/:73）。**生产代码无任何路径写 pp_c_draft.deleted_at**（仅测试手工设置）。
- `x_draft`（流程草稿，crate processplatform_service_processing）：真软删，`touch_delete_draft` / `work_draft_delete` 用 `UPDATE x_draft SET deleted_at = NOW() ...`（lib.rs:2383, u2.rs:1959）；唯一读路径 work_id_draft 过滤 `deleted_at IS NULL`（lib.rs:1381）。无 list/count/export。

## 逐项核验结果
- **列表/计数**：pp_c_draft 已过滤 deleted_at（基线用例钉住），软删行不出现。✓
- **详情/可见性**：发现并修复缺口 —— draft.rs 的 detail/next/prev/process/mockputtopost/start/delete 共 9 处 SQL 原为 `WHERE xid = $1`，不带 `deleted_at IS NULL`。修复后软删草稿凭 URL 直接读（标题/表单数据）、被启动、被写时间戳的路径全部封堵，与 list/count 语义一致。✓（本任务 RED→GREEN）
- **导出**：全仓无草稿导出端点（N/A）。
- **唯一约束**：pp_c_draft 仅 `id` 主键唯一 + `xid` 非唯一索引；无「软删行占用唯一键」问题。✓
- **关联引用**：无其他表外键引用 pp_c_draft；读方全在 draft.rs，现已全部过滤 deleted_at。✓
- **重复删除幂等**：draft_delete_core 先回读再删一次，行不存在/并发删掉回 `draft not found` 信封（t115 钉住）。✓ 未改动。
- **越权删除**：u4_require_ppc_person 归属门（无会话 401 / 他人 403，t136 钉住）。✓ 未改动。

## 重要事实：可达性（诚实标注）
pp_c_draft 是硬删语义、生产无软删写路径 —— 因此「详情族漏过滤 deleted_at」当前**不是可被真实用户触发的线上 bug**，而是与迁移 037「全表 deleted_at 墓碑契约」及 list/count 既有语义不一致的**防御性一致性缺口**。修复为最小外科改动（每条 SQL 加 `AND deleted_at IS NULL`），正常行（deleted_at NULL）行为不变；既有 t82 测试亦手工构造软删行验证 list/count，本修复把同一约定延伸到详情族。是否值得保留由复核判定，但「过滤不一致」本身是可验证事实。

## RED → GREEN 与验证
- RED 测试 `draft_soft_deleted_row_invisible_across_detail_family_real_db`（tests_u2.rs，mod u2c_tests）：在独立库 oa4rust_t36 造一活一软删两行，断言列表/计数隐藏软删行（基线）、详情族对软删行返回 not found/空 data、活行仍可读可启动、软删行未被写脏、清理残留 0。
- 修复前 RED：`GET .../draft/{dead}` 回 `type=success` 且带标题/表单数据（软删行可读）—— 命中缺口。
- 修复后 GREEN：1 passed；`cargo test -p processplatform_assemble_surface --lib` 796 passed / 0 failed / 12 ignored（含 draft_delete_routes_really_delete_real_db、t190 等草稿相关用例）。
- `cargo fmt --check` 通过（首次有 test 格式 diff，cargo fmt 后干净；注意 cargo fmt 会顺带格式化他人 u2.rs 的空白，未 stage 该文件）。
- 提交：`e5cb49f7f` fix(oa4rust-backend): 草稿详情族端点统一过滤软删行… (t36)，仅 2 文件（draft.rs + tests_u2.rs）。

## 遗留风险
- x_draft 无 list/count/export 端点，其软删可见性仅由单一读路径 work_id_draft 保证；若将来新增列表须同步过滤 deleted_at。
- 本修复未改变 pp_c_draft 硬删语义（符合 t115），也未新增软删写路径；若产品要求「草稿回收站」需另立需求。