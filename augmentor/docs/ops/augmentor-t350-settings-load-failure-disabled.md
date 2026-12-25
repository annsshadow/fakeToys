# augmentor t350 台账：Settings 首载失败后的假可编辑与空负载保存

任务 t350（承接 t345 审计 M1）；分支 main；日期 2026-12-23；
attempt bc1c7bda-0faa-4460-9173-019ce4eec9a3。

## §1 改动

1. `augmentor/web/src/pages/Settings.tsx`
   - 新增 `configError` / `configLoading` 两格状态；`loadConfig` 成功清错误、
     失败把 `apiErrorDetail` 原文落进错误面（原 toast 保留）、`finally` 复位 loading。
   - 顶部条件渲染错误 `Alert`（`type="error"`，标题说明表单已停用，
     `description` 是服务端原文，`action` 是带 loading 的「重试加载」按钮）。
   - 默认模型 `Select`、四个 `InputNumber`、两个 `Switch`、「填进上面的表单」按钮、
     「保存配置」按钮统一 `disabled={!config}`。
   - `handleSave` 首行守卫：`config` 为 null 时提示并 return；之后发送的八个字段
     从 `config?.x` 改为 `config.x`（非空已由守卫保证）。
2. `augmentor/web/src/pages/Settings.test.tsx`
   - 新增 describe「Settings 首载失败：停用表单、不提交空负载（t350）」两例：
     ① `getConfig` 失败 ⇒ 错误面可见、4 个 spinbutton / 2 个 switch / 默认模型
     Select / 保存按钮全部停用、点击保存 `updateConfig` 零调用；
     ② 重试成功 ⇒ 错误面消失、spinbutton 恢复真实值 `['3','4','0.7','0.85']`、保存可用。

## §2 依据

- t345 审计 M1（`Settings.tsx:104-126/261-365/658`）：首载失败后 `config` 仍是 null，
  表单照常可编辑；`patch` 对 null 直接丢弃；保存按钮照点，`updateConfig` 收到一串
  undefined，后端回「本次请求未写入任何配置项」的第三档回执。
- t315 台账已确立的 A 模式口径：刷新失败保留旧读数、持久错误面 + 重试、不静默。

## §3 验证

- 反证 RED（最终测试版，把 `Settings.tsx` 临时换回
  `git show HEAD:augmentor/web/src/pages/Settings.tsx`）：
  `npx vitest run src/pages/Settings.test.tsx -t "t350" --reporter=verbose`
  ⇒ `2 failed | 22 skipped`（两例各自约 60s 超时失败）；
  恢复后 `sha256` 与改前一致（`71f1c569…` / 测试 `28a81d34…` 的最终版见提交）。
- 定向 GREEN：`npx vitest run src/pages/Settings.test.tsx` ⇒ 1 file / 24 passed。
- 类型与风格：`npx tsc --noEmit` EXIT 0；`npx eslint . --max-warnings 0` EXIT 0。
- 全量 web（加 Select 断言前）：`npx vitest run` ⇒ 71 files / 688 passed；
  补 Select 断言后的最终全量重跑 ⇒ exit 0（72 workers，期间队友新增 1 个测试文件）。

## §4 结果

- 调试经验：antd `InputNumber` 的受控值在 rerender 后由 rc-input-number 的
  `useLayoutUpdateEffect` 异步写入，同步读取会拿到空串；对值断言必须用 `waitFor`。
- 两个 `Select` 的状态不同：默认模型 Select 随 `config` 停用；推荐卡的数据集下拉
  保持可用（只查文件、不写配置），它旁边的「填进表单」按钮随 `config` 停用。

## §5 遗留风险

- 只覆盖首载失败；保存失败（`updateConfig` reject）仍是 toast + 旧 `saveResult`，
  不在本任务范围（t345 未列为 M/L 项）。
- 模型列表失败（`getModels`）与配置失败相互独立：配置成功而模型失败时仍只有 toast，
  默认模型 Select 显示空值、保存时跳过该字段——现状保留。
