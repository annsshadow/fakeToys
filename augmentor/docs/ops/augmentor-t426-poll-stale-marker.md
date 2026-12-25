# t426 台账：轮询失败后进度面板无「读数已过期」标记

## 1. 改动

- `augmentor/web/src/pages/Augmentation.tsx`：
  - 新增 `pollError`（string|null）与 `progressAt`（最后一次成功读数的时间戳）state。
  - `checkProgress`：每拍成功（回执带 `task_id`）即 `setPollError(null)` 并刷新
    `progressAt`；失败时把 `apiErrorDetail` 结果写进 `pollError`。T589 的去重 toast
    保持不变（同一段故障只提示一次），持久标记与它是互补的两层。
  - 「增强进度」卡片顶部渲染 `ResultError`（标题「进度轮询失败」、detail、
    `onRetry={checkProgress}`、`staleAt={progressAt}` ⇒ 自带「显示的是上次读数」Tag）。
    有错误时不再显示「暂无进行中的任务」空态文案（失败不等于没有任务）。
- `augmentor/web/src/pages/Augmentation.test.tsx`：轮询收敛 describe 新增一支用例
  「轮询失败时进度面板标记读数已过期，重试恢复后标记消失（t426）」。

## 2. 依据

- t411 只读盘点候选 4：`augmentor/web/src/pages/Augmentation.tsx:169-179` 与
  `:300-326`——失败后进度面板停在旧读数，只有转瞬 toast，没有任何「这是旧数」标记。
- 同仓既有机制：`augmentor/web/src/components/ResultError.tsx` 的
  `staleAt` 参数就是为「保留旧读数但标明过期」设计的（t241 Dashboard/System 同款）。
- 既有注释本身已写明风险（T589：「进度面板停在上一次读数，用户以为任务还在跑」），
  本任务是把它从「只提示一次」升到「持续可见 + 可恢复」。

## 3. 验证

- RED（旧实现 + 新用例）：临时用 `git show HEAD:...Augmentation.tsx` 覆盖源文件后跑
  `npx vitest run src/pages/Augmentation.test.tsx -t "轮询失败时进度面板"`
  → 1 failed；随后逐字节还原（`cmp` 确认 RESTORED_OK）。
- GREEN：`npx vitest run src/pages/Augmentation.test.tsx` → 26 passed
  （25 支既有 + 1 支新增）。
- `npx tsc --noEmit` EXIT 0；`npx eslint src/pages/Augmentation.tsx src/pages/Augmentation.test.tsx --max-warnings 0` EXIT 0。
- 用例写法说明：调用计数 `mockImplementation` 而非 `*Once`（vitest `retry:1` 下会假绿）；
  断言落在卡片内读数而非 `document.body.textContent`（antd 的 message 挂在 body 上跨用例存活，
  会被上一条残留 toast 污染）；`advanceTimersByTimeAsync` 后的首次断言包 `waitFor`
  （只 fake setInterval 时，状态更新在返回后才落定，全文件连跑时能复现，单跑常绿）。
  失败后轮询表按既有逻辑收起（running=false），恢复通过错误面的「重试」一拍完成。

## 4. 结果

- 提交 A：`1a95fec6c`（代码 + 用例，2 文件 +63/−2）；提交 B：本台账。
- 仅 augmentor/ 内改动；共享工作树中的其它项目改动未触碰、未暂存。

## 5. 遗留风险

- 标记只在失败期间保留；若用户不点「重试」且任务未在跑，它不会自动消失
  （有意：必须对应到那次失败；下一次「开始增强」或重试成功会清掉）。
- 404（任务未建断点）与真正的网络故障共用同一个标记（与既有 toast 的口径一致），
  运行中的 404 会在下一拍成功时自动消失。
- 同页「启动成功后断点列表不刷新」（t411 候选 7）仍未处理。
