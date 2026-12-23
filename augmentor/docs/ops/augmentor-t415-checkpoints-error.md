# t415 台账：断点列表首载失败与「暂无断点」不可区分

## 1. 改动

- `augmentor/web/src/pages/Augmentation.tsx`：
  - 新增 `checkpointsError` state；`loadCheckpoints` 开始即清错，失败时不再只弹
    `message.error` 转瞬 toast，而是写入 `apiErrorDetail` 结果（裸 detail 原样保留）。
  - 「断点列表」卡片正文改为错误优先：`checkpointsError` 非空时渲染
    `ResultError`（标题「加载断点列表失败」、detail、「重试」= `loadCheckpoints` 原函数），
    空态「暂无断点」只在无错误时出现；成功取数后错误面随 state 置空消失。
- `augmentor/web/src/pages/Augmentation.test.tsx`：断点列表 describe 新增一支用例
  「首载失败显示错误面而不是「暂无断点」，重试成功后显示标签」。

## 2. 依据

- t411 只读盘点候选 2：`augmentor/web/src/pages/Augmentation.tsx:82-92` + `:343-360`
  ——首载失败时卡片显示「暂无断点」，与「后端确实没有断点」不可区分，且只有 toast。
- 同页/同仓既有口径：`augmentor/web/src/components/ResultError.tsx` 的统一错误面
  （t241/t369/t413/t414 同款）+ `System.tsx` 里 `ResultError` 的既有用法。
- `apiErrorDetail`（`augmentor/web/src/services/api.ts:267`）只从
  `response.data.detail` 取业务信息，取不到时回退 fallback。

## 3. 验证

- RED（旧实现 + 新用例）：临时用 `git show HEAD:...Augmentation.tsx` 覆盖源文件后跑
  `npx vitest run src/pages/Augmentation.test.tsx -t "首载失败"`
  → 1 failed（找不到「加载断点列表失败」错误面）；随后逐字节还原（`cmp` 确认 RESTORED_OK）。
- GREEN：`npx vitest run src/pages/Augmentation.test.tsx` → 24 passed
  （23 支既有 + 1 支新增；既有用例覆盖挂载取数、刷新、空态、删除二次确认等，均不受影响）。
- `npx tsc --noEmit` EXIT 0；`npx eslint src/pages/Augmentation.tsx src/pages/Augmentation.test.tsx --max-warnings 0` EXIT 0。
- 用例写法说明：用调用计数 `mockImplementation` 而不是 `mockRejectedValueOnce`，
  因为 vitest 配置 `retry:1`，重跑同一支用例时 `*Once` 已被消耗会假绿；
  失败值用 axios 形状 `{ response: { data: { detail } } }`，因为 `apiErrorDetail`
  不读普通 `Error.message`（这正是首版用例先红后假绿的原因，已修正）。

## 4. 结果

- 提交 A：`4a8e9dd22`（代码 + 用例，2 文件 +34/−2）；提交 B：本台账。
- 仅 augmentor/ 内改动；共享工作树中的其它项目改动未触碰、未暂存。

## 5. 遗留风险

- 错误面显示的是当次失败的 detail；后端恢复后若不点「重试」，错误面会一直留着
  （有意：失败必须可见，且要能对应到哪次请求）。
- 与 `configError` 一致的既有做法：重试没有独立 loading 态，重复点击只会重复 GET，无写副作用。
- 同一页面里「增强报告」等其它取数支仍有类似的三态缺口（t411 候选 3/4/7），本任务只修断点列表这一支。
