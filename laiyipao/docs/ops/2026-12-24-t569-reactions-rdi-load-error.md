# t569 修复 reactions 页 RDI 网络失败假空态

## 1. 背景与问题证据
- t560 审计候选 C1：`laiyipao/miniapp/src/pages/reactions/reactions.vue` `loadRdiImpact` 的 `catch` 不区分错误类型，统一设 `rdiAvailable=false` 后静默吞掉异常。
- 后果：网络断开、超时或 5xx 时，UI 走与「服务端正常返回但近 30 天无数据」完全相同的分支，显示「近 30 天无逐次反应伤害记录」「已排除 0 条无逐次记录的旧战报」和基于空数据的 AI 结论，把加载失败伪装成业务空态。
- 既有契约 `reactions_r19_impact.test.ts` 曾把「API reject → 逐字空态文案」锁为预期，需要同步修订语义。

## 2. 根因与方案
- 根因：catch 未区分 404（端点未铺开/后端尚未上线该接口，属于可接受的「暂无逐次数据」语义）与 0/5xx/网络异常（真实加载失败，必须告知用户并可重试）。
- 最小方案（沿用 t447/t470 `LoadErrorCard` 范式）：
  1. 新增 `rdiLoadError` ref；`loadRdiImpact` 每次进入先清空 `rdiLoadError`，保证重试成功后错误卡消失。
  2. catch 中若结构化读取 `(e as { status?: number })?.status === 404` 则保持诚实空态；否则清空 `rdiImpact`、`rdiAvailable=false` 并写入 `rdiLoadError`（取错误 message 或兜底文案）。
  3. 模板 RDI 卡内：`LoadErrorCard` 用 `v-if="rdiLoadError"`，原空态改 `v-else-if`，列表 `v-else`；底部「已排除 N 条…」与「AI · 我的反应伤害洞察」各加 `v-if="!rdiLoadError"`，避免失败时残留「已排除 0 条」和假 AI 结论。
  4. 注意不使用 `<template v-else>` 包裹：`r6PersonalizedRec.contract.test.ts` 用 `src.slice(0, src.indexOf('</template>'))` 截模板，提前出现 `</template>` 会截断后续静态契约断言（实测踩坑后改为兄弟节点 `v-if`）。

## 3. 改动清单（仅 laiyipao/）
- `miniapp/src/pages/reactions/reactions.vue`：新增 `rdiLoadError` 状态、404 与其它错误分流、`LoadErrorCard` 错误卡及重试、失败时隐藏底部排除计数与 AI 洞察。
- `miniapp/src/pages/reactions/reactions_r19_impact.test.ts`：`mountPage` 支持传入 Error 走 reject；原「API 失败走逐字空态」契约改为「items=[] 与 404 走逐字空态，且不显示 `.load-error-card`」；新增网络/5xx（status 0 与 500）显示 `.load-error-card[role=alert]`、不显示空态文案/「已排除」/AI 洞察，点击 `.load-error-retry` 重试成功后恢复的用例。
- `miniapp/src/pages/reactions/reactions.test.ts`、`advice_action.test.ts`、`src/test/codex_search_ux.test.ts`：这三份用全量工厂 `vi.mock('@/api/client', () => ({...}))` 替换模块，此前漏声明页面 `onMounted` 本就调用的 `fetchMyReactionDamageImpact`，旧代码 catch 吞掉异常掩盖了这一点；补齐 `fetchMyReactionDamageImpact: vi.fn()` 避免 vitest 未声明导出异常干扰 `.load-error-retry` 选择器。

## 4. 验证结果
- RED（改组件前）：`reactions_r19_impact.test.ts` 1 failed | 4 passed (5)，失败点为新用例期望 `.load-error-card` 而实际不存在。
- GREEN（改组件并补齐 mock 后）：定向 `reactions` 目录 + `r6PersonalizedRec` + `codex_search_ux` 共 5 文件 / 37 用例全通过。
- 静态门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）全部通过。
- 全量测试：`pnpm test` 332 文件通过 | 1 跳过（333）、2922 用例通过 | 2 跳过（2924）。

## 5. 遗留风险与边界
- 后端尚未上线 `/me/reaction-damage-impact` 返回 404 时仍显示「近 30 天无逐次反应伤害记录」，这是与 t560 一致的既有约定；若后续希望 404 文案更精确（如「功能未开放」），可单独微调，不在本任务扩大范围。
- t560 候选 2（signin 离线奖励 onShow 弱观察）按任务要求仅记录不修改。
- 未做真机浏览器走查，验证基于 jsdom 挂载 + 全量契约测试。
