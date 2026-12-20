# R593 考勤组编辑：本轮判断（t834）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 指定行 #41：`apps/desktop/src/views/R593.attendanceGroupEdit.contract.test.ts`（AttendanceApp.vue，307 行，L）。
- 断言行号：基线 :257、① :260、③ :263、④ :266、⑤ :269、⑥ :272、⑦ :275、⑧ :278、⑨ :281、反证① :287、② :291、③ :295、④ :303。
- 结论：**零改动**。本轮未能对反证块做外部注入隔离，按「只有证明冗余才删」保留全部断言。

## 1. 逐条判断

| it | 判断 | 处置 |
|---|---|---|
| 基线 / ①③④⑤⑥⑦ | 对 AttendanceApp.vue 的源码切片守卫 | 保留 |
| ⑧⑨ 运行时真执行 submitGroupEdit | 真行为 | 保留 |
| 反证①-④（内存变异后守卫必须红） | 元测试，本应由外部注入替代 | **本轮未删**：外部注入没做成功（见 §2） |

## 2. 证伪尝试（如实记录）

- 想在 AttendanceApp.vue 里定位「保存考勤组」的 `api.put(...)` 并把方法改成 POST，但脚本在 `/v2/group` 锚点上失败（该字符串不在该文件里；保存路径可能在别的模块或被拼接）。
- 格式实验（只改空白）：把 `api.put(` 改成 `api.put (` → 反证①「保存从 PUT 改成 POST 判红」变红、其余 12 passed。这说明该 needle 对格式敏感，但不能证明反证块冗余。
- 两次改动后 AttendanceApp.vue 都按原始字节还原，SHA256 一致（inject_restore=True / format_restore=True）。

## 3. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R593） | 0（13 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
