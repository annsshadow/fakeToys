# Security 页 busy 单字符串被三动作共用：可证伪并发用例 + Set 记账（T495）

- 日期：2026-12-19
- 范围：`augmentor/web/src/pages/Security.tsx`、`Security.test.tsx`
- 性质：先写可证伪并发用例，实测变红后再改；沿用 t484/t488/t492 的 `busyRef: Set` 模式。
- 来源：t492 note（`2026-12-19-018-versions-row-busy-t492.md` §4）列出的同形残留。

## 1. 缺陷形状与可达窗口

`busy: string` 被 `run()` 统一置位/清空（`Security.tsx:96,102` 旧实现），三只动作共用：
隐私脱敏（`sanitize`）、就绪审计（`audit`）、检测泄漏（`leakage`）。
三只按钮只绑自己的令牌（`:142,155,289`），**互不禁用**：

1. 点「隐私脱敏」→ 请求在飞，`busy='sanitize'`；
2. 「就绪审计」按钮不转圈也不禁用 → 点它，`busy='audit'`；
3. 脱敏先回 → `finally` 无条件 `setBusy('')` ⇒ 审计按钮的 loading 被摘掉、可再次提交。

不需要 Popconfirm：两个普通按钮就能交叉。

## 2. RED → GREEN

用例：`Security.test.tsx` → `describe('Security 并发防重（busy 状态）')`。

RED（旧实现，精确失败在目标断言上）：

```
× 两只动作并发时，先回的那只不许清掉另一只的 loading，也不许让它重复提交
AssertionError: expected 'ant-btn css-dev-only-do-not-override-…' to contain 'ant-btn-loading'
```

修法（`Security.tsx`）：

- `busyRef: Set<string>` 作并发权威、`busyActions` 只为渲染；令牌即动作键。
- `run()`：同一令牌在飞时直接忽略；`finally` 只 `delete` 自己那一格。
- 渲染派生：`loading={busyActions.has('sanitize' | 'audit' | 'leakage')}`。

GREEN：`Security.test.tsx` + `Security.staleResult.test.tsx` → 6 passed。

## 3. 注入反证

把 `busyRef.current.delete(token)` 改成 `busyRef.current.clear()`（即旧的「无条件清空」形状）：

```
× 两只动作并发时，先回的那只不许清掉另一只的 loading，也不许让它重复提交
AssertionError: expected 'ant-btn css-dev-only-do-not-override-…' to contain 'ant-btn-loading'
```

还原后 `Security.tsx` SHA256：`2CCF3780CE5B2E963560D6778F23C6CCE3AE7EE5877B78862A68B61840AE1412`（前后一致）。

## 4. augmentor/web 同类残留一次列清

| 位置 | 忙态 | 共用动作 | 判定 |
|---|---|---|---|
| `Security.tsx` | `busy` | 脱敏 / 审计 / 泄漏 | **本单已修**（Set） |
| `Versions.tsx` | `rowBusy` | 详情 / 数据 / 回滚 / 删除 | 已修（t492） |
| `components/VersionTimeline.tsx:28` | `rollingBack: string \| null` | 每个版本行的回滚（Popconfirm 确认绕过行按钮 loading） | **同形残留**：A 行在飞时 B 行按钮可点，A 先回清掉 B 的 loading ⇒ B 可重复提交 |
| `DataManagement.tsx:239` | `exportingFormat: string` | 4 个格式导出按钮（各自只绑自己的格式，互不禁用） | **同形残留**：一只在飞时另一只可点，先回者清空 ⇒ 可重复提交 |
| `DataManagement.tsx:169` | `loading: boolean` | 演示加载 + 8 只写动作 | 所有触发者都是 `loading={loading}` 的按钮 ⇒ antd 互斥；未见非按钮触发者，暂不可证伪 |
| `Analysis.tsx:269` | `loading: boolean` | 11 只分析按钮 | 同上：按钮互斥，未见非按钮触发者 |
| `Export.tsx:51` | `busy: 'preview' \| 'batch' \| null` | 预览 / 批量导出 | 已有 `if (busy)` 早退 + 序号守卫，非缺陷（t401） |
| `Quality` / `System` | `busyActions` / `opsBusyActions` | 多动作 | 已按 Set 记账（t484/t488） |
| `Settings` / `Multimodal` / `Augmentation` | 各自布尔 | 每只动作独占 | 非缺陷 |

与 t488 note 旧结论「Security 单动作，不是缺陷」冲突：当时的依据已过时（`run()` 已把三只动作并进同一个字符串），以本单代码与用例为准。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cd augmentor/web && npx vitest run` | EXIT=0：43 files，**536 passed** |
| `npm run typecheck` | EXIT=0 |
| `npm run lint` | EXIT=0 |
| `npm run format:check` | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（58 份 solutions，失效 0） |

## 6. 边界

- 只改 Security 页与其测试；其它页面/组件的同类残留只记录不改。
- 未碰 `.local.keys`，未 git add/commit/push。
