# R493 账号管理部门列：源码断言与元测试删除（t790）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 088 P1 的 `apps/desktop/src/views/R493.accountUnitLabel.contract.test.ts`（slice/var，5 条，P1）。
- 断言行号：① :81-83、② :85-92、③ :94-102、④ :104-114；helper `unitLabelBody`/`unitLabelViolations` :53-66，`src` 常量 :27。
- git status：无同文件冲突。

## 1. 逐条判断

| it | 判断 | 处置 |
|---|---|---|
| ① 源码断言（不再直出 unitId、unitLabel 有映射与 id 回退） | **可由 ③④ 覆盖** | **删除**，覆盖者 = ③④ |
| ② 内存变异元测试（改内存源码再断言 helper 报错） | 元测试 | **删除**，覆盖者 = **外部注入证明**（下） |
| ③ 运行时：已知 unitId → 单位名、未知 → id | 真挂载行为 | 保留 |
| ④ 运行时：单位名列表失败 → 回退 id、不崩、留痕 | 真挂载行为 | 保留 |

连带删除：`unitLabelBody`、`unitLabelViolations`、`src` 常量与 `node:fs` import（④ 之后无引用）。

## 2. 外部注入证明（替代 ②）

把 `AccountManagementView.vue` 的 `unitNames.value.get(id) ?? id` 改成 `?? '—'`：

```
AssertionError: 未知单位未回退 id: expected '...' to contain 'd-9'
Tests  4 failed (4)      INJECTED=1
视图 SHA256 还原一致，复跑 2 passed
```

⇒ ③ 精确抓到了 ①/② 原本守护的同一行为，所以删掉它们不损失可证伪性。

## 3. 格式无关证明

**未达成**：删除后剩余断言全是挂载行为（用 DOM 文本），对源码格式天然不敏感；而「旧 needle 红」需要旧断言，已删。没有在同一轮做对照，不冒充完成。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R493） | 0（2 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
