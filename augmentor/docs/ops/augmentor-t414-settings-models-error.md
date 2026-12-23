# t414 台账：Settings 模型列表加载失败无持久错误面与重试

## 1. 改动

- `augmentor/web/src/pages/Settings.tsx`：
  - 新增 `modelsError` state；`loadModels` 成功时清错，失败时不再只弹 `message` toast，
    而是写入 `modelsError`（`apiErrorDetail` 结果，裸 detail 原样保留）。
  - 「默认模型」Select 下方新增 `ResultError`（复用 `augmentor/web/src/components/ResultError.tsx`）：
    标题「加载模型列表失败」、后端 detail 与「重试」按钮；重试直接重放 `loadModels`，
    没有第二套取数路径。错误面只在失败时渲染，成功后随 `modelsError` 置空消失。
- `augmentor/web/src/pages/Settings.test.tsx`：新增 describe
  「Settings 模型列表失败面（t414）」一支用例：`getModels` 首次 reject ⇒ 错误面与 detail
  可见；重试 resolve ⇒ 错误面消失，且打开「默认模型」下拉能看到 `ernie` 选项。

## 2. 依据

- t411 只读盘点候选 5：`augmentor/web/src/pages/Settings.tsx:134-142` + `:299-306`
  模型列表失败无持久错误面、无重试，Select 空着与「后端没有模型」不可区分。
- 同页既有口径：`configError` 的 Alert + 「重试加载」、以及 `augmentor/web/src/components/ResultError.tsx`
  的统一错误面（t241/t369 同款），本任务把同一口径补到模型列表这一支。
- `:217` 的既有注释已经写明「模型列表加载失败时 defaultModel 是空串：照发会把默认模型
  清空并落盘」——失败可见性是这条既有防护的配套，而不是新业务规则。

## 3. 验证

- RED（旧代码 + 新用例）：`npx vitest run src/pages/Settings.test.tsx -t "t414"`
  → 1 failed：`findByText('加载模型列表失败')` 超时（旧实现只有 toast，没有错误面）。
- GREEN（修复后）：`npx vitest run src/pages/Settings.test.tsx` → 25 passed
  （24 支既有 + 1 支新增；既有用例覆盖读配置、保存负载、鉴权、校验等全部不受影响）。
- `npx tsc --noEmit` EXIT 0；`npx eslint src/pages/Settings.tsx src/pages/Settings.test.tsx --max-warnings 0` EXIT 0。
- 用例细节：antd v6 的两字按钮渲染为「重 试」，用 `/^重\s*试$/` 锚定整名，
  避免撞上配置错误条的「重试加载」；默认模型下拉没有可及名，改为在「模型配置」卡片内取 combobox。

## 4. 结果

- 提交 A：`ce12708ea`（代码 + 用例，2 文件 +49/−2）；提交 B：本台账。
- 仅 augmentor/ 内改动；共享工作树中的其它项目改动未触碰、未暂存。

## 5. 遗留风险

- 错误面展示的是当次失败的 detail；后端恢复后若不点「重试」，错误面会一直留着
  （有意：不能悄悄消失，用户要看到它对应的是哪次失败）。
- 与 `configError` 一样，重试按钮没有独立 loading 态；`loadModels` 很快，
  重复点击只会重复 GET，不会产生写副作用。
- antd v6 会丢弃三个以上 message 实例，本改动不再依赖 toast 传达这一支的失败。
