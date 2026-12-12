# R113 规范：场均时长单位跨端口径一致（test-first RED）

## §0 基线
HEAD=f4aef2dc2c2355bb956b432370bc1927dbcd72cf（未提交）；.gitignore 699-702 已预置 R113 四条 data 规则。
本轮唯一写域：本目录 SPEC.md / 2026-11-28-001-red-evidence.md / RED-raw.log + laiyipao/miniapp/src/styles/r113AvgDurationUnit.contract.test.ts。
禁改业务 vue / .gitignore / 令牌 / 既有契约 / 行为测试（行为测试由实施轮改）。

## §1 命题与缺陷
miniapp battles.vue:133 裸显 `场均时长 {{ r20Duration }}ms`，:986 `r20Duration = computed(() => r20Num(r20Efficiency.value?.avg_duration_ms).toFixed(1))`——
服务端 avg_duration_ms=61234.5（毫秒）直接以 61234.5ms 呈现，数字超长且单位与本项目其余时长展示不一致。
同一字段 admin DashboardView.vue:508 口径 `effNum(efficiency.avg_duration_ms / 1000) }}s` 显示 61.2s。
miniapp 内部权威范式：me.vue:464 `Math.round(battleDetail.duration_ms / 1000) }}s`、reactions.vue:222 `(r.status_duration_ms / 1000).toFixed(1) }}s`。
结论：miniapp R20 效率卡是唯一把 avg_duration_ms 当裸毫秒展示的一处，跨端口径漂移。

## §2 唯一修复目标（实施轮执行，规范轮不改业务）
1. battles.vue r20Duration computed 改为 `r20Num(r20Efficiency.value?.avg_duration_ms / 1000).toFixed(1)`（毫秒除 1000 转秒，保留一位小数，与 admin 61.2s 一致）。
2. battles.vue:133 模板文案 `{{ r20Duration }}ms` → `{{ r20Duration }}s`。
3. 行为测试 battles_r20_efficiency.test.ts:97 断言 `场均时长 61234.5ms` → `场均时长 61.2s`（由实施轮改，规范轮仅静态检查其尚未同步=真实缺口）。
精度选型：61234.5/1000=61.2345，toFixed(1)=61.2，与 admin effNum 口径逐字一致。

## §3 不变量（不得被本修复破坏）
- 其余三数值字段精度不动：r20Accuracy/r20Heat/r20Leak 均 `toFixed(1)`；模板 命中率 65.0% / 平均峰值热量 42.3 / 场均漏怪 1.5。
- G132 本地命中率卡不动：battles.vue:113/122 注释与 :576 `Math.round(hits / shots * 100)` 整数百分比逻辑保留。
- AI 诊断文案不动：battles.vue:989-1000 r20Ai 结论模板逐字保留。
- admin 口径参照不动：DashboardView.vue:508 `/ 1000` + `s` 保留。
- 令牌三锚点 tokens.css:14-16 `--lyp-token-version: lyp-tokens-v1` / `--lyp-r3-version: lyp-tokens-v3-r3` / `--lyp-r6-version: lyp-tokens-r6`。
- 业务源码零 `--r113-` 令牌扩散。

## §4 验证命令
`cd laiyipao/miniapp && npx vitest run src/styles/r113AvgDurationUnit.contract.test.ts --reporter=verbose`
RED 预期：exit=1，3 个缺口 it 失败（computed 未除 1000 / 模板仍 ms / 行为测试断言仍 61234.5ms），6 个不变量 it 通过，无 PARSE_ERROR。
GREEN 由实施轮改业务 vue + 行为测试后同命令复跑，预期 9/9 通过。

## §5 诚实边界
- 规范轮契约只读源码字符串，不运行业务组件行为测试（行为测试由实施轮修改与验证）。
- RED 中「行为测试断言同步」it 以静态源码检查 test.ts 是否含 `61.2s` 判定，因规范轮该断言确实仍为旧 ms，属真实缺口失败。
- 本轮不引入令牌；不触达 admin 源码；不改 G132 与 AI 诊断口径。
