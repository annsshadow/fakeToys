# Analysis 页 loading 被 11 个 handler 共用：先写可证伪并发用例再修（T501）

- 日期：2026-12-19
- 范围：`augmentor/web/src/pages/Analysis.tsx`、`Analysis.test.tsx`
- 性质：先写可证伪并发用例，实测变红后再改；沿用 t484/t488/t492/t495/t497 的
  `busyRef: Set` 模式。
- 来源：t497 扫描结论（`2026-12-19-020-busy-state-residue-t497.md`）。

## 1. 缺陷形状与可达窗口

`loading` 是单个 boolean（旧 `:269`），被 11 个 handler 共用：清洗、基准、图表、画像、
评估、检索、语义、字段统计、特征、对比、影响。

按钮之间靠 antd 的 loading 互斥（loading 按钮忽略点击），但 **Input 的
`onPressEnter` 直调 handler，绕过按钮**（`Analysis.tsx:857` 检索词、`:924` 查询文本）：

1. 点「运行字段统计」→ 请求在飞，`loading=true`；
2. 在检索词输入框按回车 → 检索请求也在飞（`handleSearch` 没有 busy 入口守卫）；
3. 字段统计先回 → 旧 `finally` 无条件 `setLoading(false)` ⇒ 检索按钮的 loading 被摘掉；
4. 再按一次回车 → 第二次检索请求。

第 1 步与第 2 步都是普通交互，不需要任何特殊时序。

## 2. RED → GREEN

用例：`Analysis.test.tsx` → `describe('Analysis 并发防重（loading 状态）')`。

RED（旧实现，精确失败在「重复提交」上）：

```
× 两只动作交叉：先回的那只不许清掉另一只的 loading，也不许让它重复提交
AssertionError: expected "vi.fn()" to be called 1 times, but got 2 times
```

一个排查记录：rc-input 用 `keyLockRef` 给 Enter 上锁、在 `keyup` 才解锁
（`@rc-component/input/es/Input.js:112`），所以测试里每次回车都要配一个 keyup，
否则第二次 keydown 会被它吞掉、看起来像「没有并发窗口」。

修法（`Analysis.tsx`）：

- `busyRef: Set<string>` 作并发权威（同 tick 的第二次触发也挡得住），
  `busyActions` 只为渲染派生；动作键 11 个。
- `beginAction(key)`：同键在飞直接返回 false；`endAction(key)`：只 `delete` 自己那一格。
- 每个 handler 在必填闸之后 `if (!beginAction(key)) return`，`finally` 里 `endAction(key)`。
- 每只按钮 `loading={isBusy(key)}`；文件下拉仍是独立的 `filesLoading`。

GREEN：`Analysis.test.tsx` 40 passed（39 既有 + 1 新）。

## 3. 注入反证

把 `endAction` 里的 `busyRef.current.delete(action)` 改成 `busyRef.current.clear()`
（即旧的「无条件清空」形状）：

```
× 两只动作交叉：先回的那只不许清掉另一只的 loading，也不许让它重复提交
AssertionError: expected "vi.fn()" to be called 1 times, but got 2 times
```

还原后 `Analysis.tsx` SHA256：`C05B1F26E76ED0DDBE52D6EB4EAAEB50B04DD126FA1CD0D7FFFA2E4BD5BC0473`（前后一致）。

## 4. 按钮的禁用 / loading 是否与渲染派生绑定

全页 11 只动作按钮现在都是 `loading={isBusy('<自己的动作键>')}`（`Analysis.tsx` 逐个核对，
无遗漏），文件下拉是 `loading={filesLoading}`。除两只 Input 的 `onPressEnter` 外没有其它
绕过按钮的入口（InputNumber 只改参数、不调 handler）。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cd augmentor/web && npx vitest run` | EXIT=0：**45 files，539 passed** |
| `npm run typecheck` | EXIT=0 |
| `npm run lint` | EXIT=0 |
| `npm run format:check` | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（58 份 solutions，失效 0） |

## 6. 边界

- 只改 Analysis 页与其测试；其它页面/组件的同类残留见 t497 清单，不在此单扩大。
- 未碰 `.local.keys`，未 git add/commit/push。
