# StartedWorkView：aria-label 去掉机器实例键（t753）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 出处：t751（R617）复核发现；captain 拍板「读屏应听到可读标题而不是机器键」。
- 范围：`oa4rust/frontend/apps/desktop/src/views/StartedWorkView.vue` + `R617.startedWorkTitleReadable.contract.test.ts`。

## 1. 取证

- 可见主标题走 `readableStartedTitle(title, processName)`（按空白切词 → `isRawProcessKey` 过滤 → `displayTodoTitle`）。
- 四个按钮的 `aria-label` 却直接 `displayTodoTitle(String(w.title ?? w.name ?? ''), String(w.processName ?? ''))`：
  - `催办`、`抄送`（本单点名），
  - 另有 `撤回`、`终止` 两处同型拼接。
- `work-1795178849834-ygxm7y` 来自后端 `x_work`/任务标题字段里的实例键，`displayTodoTitle` 不做实例键过滤，所以原样进了 aria-label。

## 2. 修复

四个 `:aria-label="'<动作> ' + displayTodoTitle(...)"` 统一改为 `readableStartedTitle(...)`（与可见标题同一清洗函数）。只改该视图。

## 3. 测试（先红后绿）

在 R617 的行为用例里先加：

```ts
expect(urge.getAttribute('aria-label'), 'aria-label 不得含机器实例键').not.toMatch(/work-\d+-/)
expect(cc.getAttribute('aria-label'), 'aria-label 不得含机器实例键').not.toMatch(/work-\d+-/)
```

RED（修前）：

```
AssertionError: aria-label 不得含机器实例键: expected '催办 S3 运行闭环 work-1795178849834-ygxm7y' not to match /work-\d+-/
Tests  1 failed | 6 passed (7)
```

GREEN（修后）：`7 passed`。

## 4. 注入反证

把 `催办` 一处改回 `displayTodoTitle(...)`：

```
AssertionError: aria-label 不得含机器实例键: expected '催办 S3 运行闭环 work-1795178849834-ygxm7y' not to match /work-\d+-/
Tests  1 failed | 6 passed (7)      INJECTED=1
还原后 SHA256 一致（sha256_equal=True），复跑 7 passed
```

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R617） | 0（7 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
