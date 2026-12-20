# AttendanceApp.appealRefresh 契约逐条判断（t735）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 文件：`oa4rust/frontend/apps/desktop/src/views/AttendanceApp.appealRefresh.contract.test.ts`（43 行）
- 结果：**零代码改动**；4 条用例保留并写理由；补了外部注入证明。

## 1. 逐条判断

该文件用一个循环对 4 个写函数（`auditAppealV2` / `checkAppeal` / `updateAppealStatus` / `archiveAppeal`）各断言 4 件事：

| 断言 | 断言对象 | 判断 | 处置 |
|---|---|---|---|
| `api.post(` 存在 | `AttendanceApp.vue` 函数体源码 | 不可行为化（本轮） | 保留 |
| 成功后调用 `loadAppeals()` | 同上 | 同上 | 保留 |
| 刷新在 `api.post` 之后 | 同上 | 同上 | 保留 |
| 刷新在 `} catch` 之前（成功分支） | 同上 | 同上 | 保留 |

理由：行为化需要整页挂载 `AttendanceApp.vue`（约 2400 行、依赖极多），本会话里最重的视图之一；这些断言是它的函数体文本。

内置 mutate 反证元测试：**没有**，因此没有可删的元测试（无需注明覆盖者）。

## 2. 注入证明（外部）

从 `AttendanceApp.vue` 的 `auditAppealV2` 里删掉 `await loadAppeals()`：

```
AssertionError: 成功后必须调用 loadAppeals() 消费服务器权威态: expected -1 to be greater than -1
Tests  1 failed | 3 passed (4)
AttendanceApp.vue 还原后 SHA256 一致（restore_equal=True），复跑全绿
```

## 3. 格式无关证明

**未产出**：本族没有可留下的行为断言（全是源码文本），「旧 needle 红、行为断言绿」缺后者。另外这三类 needle（`api.post(`、`loadAppeals()`、`} catch`）本身对空白/引号不敏感，格式变化未必能打红它们——如实记录，不冒充。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（本契约） | 0（4 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
