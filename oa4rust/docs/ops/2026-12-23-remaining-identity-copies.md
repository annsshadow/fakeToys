# 剩余 6 处跨列身份 OR 副本收敛（t244）

- 元数据补录（t267）：任务 t244 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（:3） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（原台账未给 PASS/FAIL）

- 日期：2026-12-23
- 范围：`oa4rust/backend`
- 来源：t178 遗留 + t244 任务卡（依赖 t153）

## 问题

t178 清扫后仍有 6 处身份谓词副本各自拼接
`p.unique_id = $N OR p.id = $N`。`id` 与 `unique_id` 是独立唯一键，跨列 OR 在
碰撞时会把调用者解析成他人；这是 t115/t131/t175 反复出现的同一缺陷类。

## 改动

1. 6 处副本统一走 `shared_db::identity`（unique 优先、跨列碰撞 fail-closed）：
   - `crates/organization_core_entity/src/lib.rs`（`creator_owner_predicate`）
   - `crates/organization_assemble_control/src/u2_helpers.rs`
   - `crates/organization_assemble_authentication/src/lib.rs`
   - `crates/message_assemble_communicate/src/lib.rs`（2 处）
   - `crates/jpush/src/lib.rs`（`device_read_owner_predicate`）
   - `crates/personal_extend/src/avatar.rs`（目标行 + 调用者解析）
   实际收敛在 t188 的 `3705c9009` 完成（全仓清扫），本任务负责逐站点锁定与验证。
2. `tests/r656c_identity_resolution_contract.rs` 新增
   `six_legacy_sites_use_shared_identity`：逐站点断言仍引用
   `shared::identity::caller_id_is/resolve_expr`，防止回退。

## 依据

- `crates/shared_db/src/identity.rs`：`resolve_expr` 先按 `unique_id`、再按 `id`，
  两列命中不同行即拒绝；真库用例覆盖碰撞。
- 不改 `Session` 存 `unique_id` 的架构（t132 已立项）。

## 验证

- RED（变异反证）：把 `jpush` 谓词临时改回跨列 OR，r656c 实测
  `identity_resolution_has_no_cross_column_or` 与
  `six_legacy_sites_use_shared_identity` 同时失败，报
  `crates/jpush/src/lib.rs:30: WHERE (p.unique_id = {actor_ph} OR p.id = {actor_ph})`；
  恢复后 3/3 通过。
- GREEN：r656c 3/3；`organization_core_entity` 23、`organization_assemble_control` 40、
  `organization_assemble_authentication` 1、`message_assemble_communicate` 19、
  `jpush` 97、`jpush_assemble_control` 7、`jpush_core_entity` 25（含 r616a/r626a 源守卫）、
  `personal_extend` 224 全部通过。
- `cargo fmt` 通过。

## 提交

- `003af030c` test(oa4rust): 锁定 6 处遗留站点走统一身份解析（t244）
- 台账：`oa4rust/docs/ops/2026-12-23-remaining-identity-copies.md`

## 结果（t267 补录）

原台账无独立结果节，按「验证」节归纳（未新增读数）：GREEN r656c 3/3；`organization_core_entity` 23、`organization_assemble_control` 40、`personal_extend` 224 全部通过。

## 遗留风险

- 同族谓词里仍有直接单列比较（如 `jpush` 的 `user_id = {actor_ph}`）未做解析；
  正常会话若持 `unique_id` 会误拒而非误放，属 t185 矩阵的既定后续。
- `Session` 仍保存 `unique_id`（t132 单独立项）。
