# AttendanceApp.stats：源码断言收敛（t734）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/AttendanceApp.stats.contract.test.ts`

## 1. 逐条判断

| 原断言 | 判断 | 处置 |
|---|---|---|
| ① 统计卡不再硬编码 45/42/3/2（4 条源码正则） | **冗余**：② 的接线正则（`computed(() => deriveAttendanceStats(records.value…)`）与 ③④ 的执行型断言已经覆盖；硬编码会让它们红 | 删除，注明覆盖者 = ②③④ + 外部注入证明 |
| ② `derive` 是函数（行为部分） | 已行为 | 保留 |
| ② `stats = computed(() => deriveAttendanceStats(records.value…))` 源码正则 | 接线只能源码判定（真挂载 AttendanceApp 需整套 harness） | 保留，改为**格式无关**正则（`\s*` 容忍空白） |
| ③ 空明细四项归零 | 本来就是行为（执行真实函数） | 保留 |
| ④ 非空明细同口径 | 同上 | 保留 |
| ⑤ 端点字符串 + `data-testid="attendance-stats"` | 配置面/需挂载才能查 DOM | 保留，改为格式无关（引号 char class） |

## 2. 注入证明（改坏行为 → 精确红 → SHA256 还原）

在 `deriveAttendanceStats` 开头塞入硬编码 `return [{应出勤:45},{实际出勤:42},{迟到:3},{请假:2}]`（随后还原，哈希一致）：

```
× 存在可执行的 deriveAttendanceStats 纯函数，且 stats computed 由 records 派生（源码接线，格式无关）
× 空明细时四项统计全部归零
× 非空明细统计与明细同口径（人员×日期去重 / 正常 / 迟到 / 请假）
Tests  3 failed | 1 passed (4)
AssertionError: expected null to be type of 'function'
AssertionError: expected undefined to deeply equal [ +0, +0, +0, +0 ]
AssertionError: expected undefined to be 3 // Object.is equality
```

## 3. 格式无关证明

- ②⑤ 的正则已改为空白/引号容忍；
- ③④ 直接执行真实函数，与格式无关。
（本次没有单独造出「旧 needle 红」的变体：旧 ① 已整体删除，②⑤ 的旧精确串在新正则下被同时覆盖。）

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（4 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
