# t256 小程序剩余 L 级空态/失败态收口

- 日期：2026-12-23
- 范围：`laiyipao/miniapp/`（未触碰 `oa4rust/`、`augmentor/`、服务端）
- 来源：t226 审计（23 页，1 H / 7 M / 6 组 L）

## 1. 改动

| 项 | 页面 | 改动 |
| --- | --- | --- |
| L5 | `src/subPackages/share/pages/share/share.vue` | 抽出 `resolveCode(code)` 供 `onLoad` 与重试共用；可重试失败（网络/未知错误、登录失败）显示「重新解析」按钮，400/410 确定性失败不误导重试 |
| L6 | `src/subPackages/extra/pages/signin/signin.vue` | 离线收益加载失败不再静默：`offlineLoadError` 上屏；同一 `.offline-claim` 按钮在错误态变为「重试」，`claimOffline` 内部改为重新加载 |
| L3 | `src/pages/battles/battles.vue` | 加载更多失败不再只靠会消失的 toast：`loadMoreError` 让同一 `.load-more` 按钮就地显示「加载更多失败 · 重试 →」，点击即重试；成功/刷新时复位 |
| L4 | `src/pages/index/index.vue` | 首页连接失败指引改为面向玩家（检查网络、稍后再试）；`cd server && go run ./cmd/api` 只在开发构建（`import.meta.env.DEV`）显示 |

对应测试：
- `share.test.ts`：网络失败 → 显示重试 → 第二次成功并跳转；过期码不显示重试。
- `signin.test.ts`：离线收益先失败后成功 → 提示可读、按钮可重试、恢复 600 金币。
- `battles.test.ts`：翻页失败保留重试行、点击重试成功、连续失败仍可重试。
- `index.test.ts`：错误卡包含「检查网络」「稍后再试」。

## 2. 依据

- 选取标准（任务要求）：廉价且高价值。L3/L4/L5/L6 都是「失败被吞掉或文案误导」的真实游玩死路感问题，单页可闭环。
- L1（gems/skins/enemies/mastery）暂不改：空态已有原因与重试按钮，不是死路；统一 `LoadErrorCard` 需要改 4 页并新建 2 个页面测试，回归面大于本轮价值。
- L2（me.vue 辅助区）暂不改：8+ 个辅助 loader 的区块级错误需要产品决策（整页 vs 分区），审计本身也只定为 L。
- 约束遵循：先 RED 后 GREEN；未修改既有通过断言。首次全量测试暴露了我新增交互元素与 R562/R572 源码扫描守卫的冲突，改为复用既有按钮（不新增 `@click`），并修正内部 `<template>` 截断 R5 页面契约解析的问题。

## 3. 验证方式

在 `laiyipao/miniapp` 下：

```powershell
pnpm exec vitest run --config vitest.config.ts src/pages/index/index.test.ts src/pages/battles/battles.test.ts src/subPackages/share/pages/share/share.test.ts src/subPackages/extra/pages/signin/signin.test.ts
pnpm exec vitest run --config vitest.config.ts src/styles/r5H5Pages.contract.test.ts src/pages/R562.battlesKeyboardA11y.contract.test.ts src/pages/R572.signinKeyboardA11y.contract.test.ts src/pages/battles/battles.test.ts src/subPackages/extra/pages/signin/signin.test.ts
pnpm test
pnpm run type-check
pnpm run lint
```

## 4. 实际结果

- 定向四文件：88/88 通过（index 29、battles 16、share 14、signin 29）。
- 契约相关五文件（含 R5/R562/R572）：76/76 通过。
- 全量：321 个测试文件全部通过。
- `vue-tsc --noEmit` 与 `eslint`：无报错。
- 每条新用例在改动前均先确认 RED（失败），再实现至 GREEN。

提交记录（均在 `laiyipao/miniapp`）：

- `6c4bf50eb` 分享落地页可重试失败给「重新解析」入口
- `affc00d30` 离线收益加载失败不再静默，给原因与重试
- `29213e814` 加载更多失败留列表尾部持久行并可重试
- `13c33bbe4` 首页连接失败指引面向玩家，开发者命令仅开发构建
- `5b07efe1e` 失败态复用既有按钮，保持 R562/R572/R5 契约绿

## 5. 遗留风险

- 本次验收为 H5 单测与契约测试，未在真实浏览器重新走查（本轮未领取浏览器令牌；CSS/交互形态沿用既有组件，风险低但非零）。
- L1/L2 仍按上表原因未改，留待后续轮次。
- 离线收益错误态复用领取按钮：按钮语义随状态变化，已用动态 `aria-label` 说明；读屏用户需依赖该标签。
