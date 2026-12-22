# Versions 页 rowBusy 多动作共用：可证伪并发用例 + Set 记账（T492）

- 日期：2026-12-19
- 范围：`augmentor/web/src/pages/Versions.tsx`、`Versions.test.tsx`
- 性质：先写可证伪并发用例，实测变红后再改；沿用 t484/t488 的 `busyRef: Set` 模式。
- 来源：t488 note（`2026-12-19-017-multi-action-busy-state-t488.md` §5）把 `rowBusy` 列为「同族未修」。

## 1. 缺陷形状与可达窗口

`rowBusy: string | null` 被四只行内动作共用（详情 / 数据 / 回滚 / 删除，
`Versions.tsx:181-252` 旧实现），每只的 `finally` 都 `setRowBusy(null)`。

行内按钮本身 `loading={rowBusy === id}`，antd 的 loading 按钮会忽略点击
（`node_modules/antd/es/button/button.js:183-190`），所以「同一行两个按钮并发」被 loading 挡住了。
但 **Popconfirm 的「确定」是浮层里的独立按钮**，不受行按钮 loading 约束：

1. 打开删除确认（此时 `rowBusy` 为空）；
2. 点同一行的「详情」→ `rowBusy = v-2`，详情请求在飞；
3. 点删除确认的「确定」→ 删除请求也在飞；
4. 详情先回 → `finally` 把 `rowBusy` 清空 ⇒ 删除按钮的 loading 被摘掉、可再次提交。

## 2. RED → GREEN

用例：`Versions.test.tsx` → `describe('Versions 行内动作并发（忙态）')`。

RED（旧实现，同一断言精确失败一次）：

```
× 同一行两只动作并发：先回的那只不许清掉另一只的 loading，也不许让它重复提交
AssertionError: expected 'ant-btn css-dev-only-do-not-override-…' to contain 'ant-btn-loading'
```

修法（`Versions.tsx`）：

- `busyRef: Set<string>` 作并发权威、`busyActions` 只为渲染；键是 `${versionId}:${action}`
  （`detail` / `data` / `rollback` / `delete`）。
- `runRowAction(versionId, action, task)`：同一格在飞时直接忽略（Popconfirm 的「确定」拦不住重复点击），
  `finally` 只 `delete` 自己那一格。
- 渲染派生：每只按钮 `loading={isRowActionBusy(id, action)}`；其它行有动作时仍禁用（保持旧的串行观感）。

GREEN：`Versions.test.tsx` → 15 passed。

## 3. 注入反证

把 `busyRef.current.delete(key)` 改成 `busyRef.current.clear()`（即旧的「无条件清空」形状）：

```
× 同一行两只动作并发：先回的那只不许清掉另一只的 loading，也不许让它重复提交
AssertionError: expected 'ant-btn css-dev-only-do-not-override-…' to contain 'ant-btn-loading'
```

还原后 `Versions.tsx` SHA256：`FD1EC29C38D60D0F0B06DA3741A2ED89867FF2877E1483B22996DDE8CF0471C0`（前后一致）。

## 4. 同类残留清单（本轮只列，不改）

| 文件 | 忙态 | 共用动作 | 判定 |
|---|---|---|---|
| `Security.tsx:58` | `busy: string` | `run()` 被隐私脱敏 / 就绪审计 / 泄漏检测三只动作共用（`:96` 置位、`:102` 无条件清空；按钮 `:142`、`:155`、`:289` 只各自绑自己的令牌，互不禁用） | **同形残留**：一只在飞时另一只按钮仍可点，先回者会清掉后者的 loading ⇒ 可重复提交 |
| `DataManagement.tsx` | `loading: boolean` | 演示加载与 8 只写动作（`:733,882,932,1015,1115,1207,1284,1349`） | 按钮全部 `loading={loading}` ⇒ antd 互斥；仅当存在浮层确认按钮绕过时才会成缺陷（本轮未发现） |
| `Analysis.tsx:269` | `loading: boolean` | 11 只分析按钮（`:716-1342`） | 同上：按钮互斥，未见非按钮触发者 |
| `Export.tsx:51` | `busy: 'preview' \| 'batch' \| null` | 预览 / 批量导出 | 已有 `if (busy)` 早退 + 序号，非缺陷（t401） |
| `Quality` / `System` | `busyActions` / `opsBusyActions` | 多动作 | 已按 Set 记账（t484/t488） |

`Security` 一条与 t488 note 里「Security 单动作，不是缺陷」的结论冲突：当时只有 `handleFileChange` 在清 `busy`，
现在 `run()` 已把三只动作并进同一个字符串，建议后续单按本单模式补用例再修。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cd augmentor/web && npx vitest run` | EXIT=0：43 files，**535 passed** |
| `npm run typecheck` | EXIT=0 |
| `npm run lint` | EXIT=0 |
| `npm run format:check` | EXIT=0（改动文件已 prettier 过） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（58 份 solutions，失效 0） |

## 6. 边界

- 只改 Versions 页与其测试；其它页面的同类残留只记录不改。
- 未碰 `.local.keys`，未 git add/commit/push。
