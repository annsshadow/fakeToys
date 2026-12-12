# R121 RED 证据

## 契约
laiyipao/miniapp/src/styles/r121ResultCountLive.contract.test.ts（106 行，12 it = 7 缺口 + 5 不变量）。

## 命令
cd laiyipao/miniapp && npx vitest run src/styles/r121ResultCountLive.contract.test.ts --reporter=verbose

## 首次 RED（原始见 RED-raw.log）
9 failed | 3 passed，PIPE_RC=1。其中 7 项为真实缺口（七页 result-count 开标签缺 aria-live="polite"），全部失败信息一致指向 'aria-live="polite"' 缺失；另 2 项为契约自身缺陷：
1. admin 不变量用精确锚点 'class="result-count"' 取标签，BattlesView.vue:497 实为 class="result-count tabular-nums"，匹配不到 → 误报。
2. common.css 不变量用 rx()（无 g flag）做 String.match，只返回首个匹配，误把两块 .result-count 样式（345/1071 行）判为 1 块。

队长核实源码坐实两处均为契约缺陷（非业务缺陷），在规范轮写域内修复：admin 锚点放宽为 'result-count'；块数统计改用带 g flag 的正则。修复后重跑。

## 修复后 RED（权威证据）
7 failed | 5 passed，PIPE_RC=1。7 个失败全部是七页真实缺口，通过的 5 个不变量包括 admin 九视图、common.css 样式锚点、R61/R101/R104 既有断言、零 --r121- 令牌、文本节点保留。

结论：RED 干净成立——失败全部对应本轮要修的真实缺口，无死变量、无误报。队长独立复核通过。
