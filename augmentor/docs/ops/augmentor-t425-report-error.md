# t425 台账：增强报告读取失败无持久错误面

## 1. 改动

- `augmentor/web/src/pages/Augmentation.tsx`：
  - 新增 `reportError` state；`loadReport` 开始即清错，失败时不再只弹
    `message.error` 转瞬 toast，而是写入 `apiErrorDetail` 结果（404 的「报告不存在」
    判决同走这一个漏斗，原样保留）。
  - 「增强报告」卡片正文改为错误优先链：`reportError` 非空时渲染
    `ResultError`（标题「读取增强报告失败」、detail、「重试」= `loadReport` 原函数，
    任务 ID 输入框仍在上方、重试沿用当前输入），空态「暂无报告」只在无错误时出现。
- `augmentor/web/src/pages/Augmentation.test.tsx`：增强报告 describe 新增一支用例
  「报告失败显示持久错误面而不是「暂无报告」，重试成功后渲出回执」。

## 2. 依据

- t411 只读盘点候选 3：`augmentor/web/src/pages/Augmentation.tsx:104-120` 与
  `:387-421`——报告失败只有 toast，卡片显示「暂无报告」，与「还没查过」不可区分。
- 同仓既有口径：`augmentor/web/src/components/ResultError.tsx` 统一错误面
  （t241/t369/t413/t414/t415 同款）；`apiErrorDetail`（`augmentor/web/src/services/api.ts:267`）
  是唯一 detail 漏斗。
- `loadReport` 的既有注释已写明：404 是正常结局（报告只在处理任务的 worker 内存里），
  判决要透给用户并清掉上一次那份——持久错误面正是把这条已有规则做实，
  而不是新造规则。

## 3. 验证

- RED（旧实现 + 新用例）：临时用 `git show HEAD:...Augmentation.tsx` 覆盖源文件后跑
  `npx vitest run src/pages/Augmentation.test.tsx -t "报告失败显示"`
  → 1 failed（找不到「读取增强报告失败」错误面）；随后逐字节还原（`cmp` 确认 RESTORED_OK）。
- GREEN：`npx vitest run src/pages/Augmentation.test.tsx` → 25 passed
  （24 支既有 + 1 支新增；含 404 判决透出、上一份清掉等既有用例，均不受影响）。
- `npx tsc --noEmit` EXIT 0；`npx eslint src/pages/Augmentation.tsx src/pages/Augmentation.test.tsx --max-warnings 0` EXIT 0。
- 用例写法说明：调用计数 `mockImplementation` 而非 `*Once`（vitest `retry:1` 下
  `*Once` 被消耗会假绿，t415 已踩过）；失败值用 axios 形状
  `{ response: { data: { detail } } }`，因为 `apiErrorDetail` 不读普通 `Error.message`。

## 4. 结果

- 提交 A：`fc5a097fc`（代码 + 用例，2 文件 +55/−2）；提交 B：本台账。
- 仅 augmentor/ 内改动；共享工作树中的其它项目改动未触碰、未暂存。

## 5. 遗留风险

- 错误面按当次失败保留；后端恢复后不点「重试」它不会自行消失（有意，可对应到具体请求）。
- 重试没有独立 loading 态，重复点击只重复 GET，无写副作用。
- 同一页面「进度轮询过期标记」（t411 候选 4）与「启动后断点不刷新」（候选 7）仍未处理，本任务只修报告这一支。
