# R124 专精树节点三态文字标签 —— 真浏览器 QA 报告

## 0. 结论

verdict = PASS。三视口 390×844 / 768×1024 / 1280×800 真 Chromium 坐实 mastery 专精树节点三态文字标签（「已点亮 / 未解锁 / 可选」）在 DOM innerText 与 AX snapshot 中真实可见，R15 ✓ 角标与 R43 + 角标保留，点击合法节点后标签动态翻转（非静态写死），零页面级横溢、非登录页。3 组合 BAD=0。门禁 G1–G7 全绿（G3 含既有 skip，如实标注）。

## 1. 范围与改点

- 规范：docs/laiyipao/specs/round124-mastery-node-state/SPEC.md；契约：laiyipao/miniapp/src/styles/r124MasteryNodeState.contract.test.ts（12 it：6 缺口 + 6 不变量）。
- 改点：laiyipao/miniapp/src/pages/mastery/mastery.vue:165 节点块新增 <text class="node-state">{{ selected.includes(n.id) ? 已点亮 : isLocked(n) ? 未解锁 : 可选 }}</text>（三态三元表达式，非静态写死）。源码只读核实：R15 node-check ✓（:162）、R43 node-plus +（:164）原样保留；isLocked / toggle 逻辑未动。
- 权威：docs/laiyipao/design/2026-11-22-001-ai-visual-system.md:218 must 级「每态必须带文字标签，不得只换颜色」。改前 R124-B 侦察坐实节点仅 ✓/+/节点名/+数值、无三态文字，本轮为缺口修复，未重做 A/B。第四态 ai-recommended 节点级属 SPEC O1 观察项（权威/产品未给节点级口径），不在本轮范围。

## 2. 三视口逐项实测

fixture：init-script 合成 cfg（mastery_families/flame 12 节点，3 层各 4 个），/mastery 返回 nodes=[11,12] → layer1 两个「已点亮」+ 两个「未解锁」、layer2 四个「可选」、layer3 四个「未解锁」，天然覆盖三态。state 探针读每个 .node 的 .node-state.innerText 并计数；CLICK 点首个 .node.selectable 后 1s 再读。

| 视口 | BEFORE 三态计数(已点亮/未解锁/可选) | state 文字节点数 | 点击 | AFTER 三态计数 | 翻转判据 | cw/sw 横溢 | isLogin | AX 三态 StaticText |
|---|---|---|---|---|---|---|---|---|
| 390×844 | 2 / 6 / 4 | 12/12 | QA反应扩幅(可选) | 3 / 2 / 7 | 已点亮 2→3、可选 4→7、未解锁 6→2 | 390/390 无 | false | 9 条 |
| 768×1024 | 2 / 6 / 4 | 12/12 | QA反应扩幅(可选) | 3 / 2 / 7 | 已点亮 2→3、可选 4→7、未解锁 6→2 | 768/768 无 | false | 9 条 |
| 1280×800 | 2 / 6 / 4 | 12/12 | QA反应扩幅(可选) | 3 / 2 / 7 | 已点亮 2→3、可选 4→7、未解锁 6→2 | 1280/1280 无 | false | 9 条 |

批量判定：TOTAL 3，BAD 0（判据：三态字面计数均 >0 且 stateEls=12 且零横溢 且 isLogin=false 且点击后已点亮数增加 且 AX ≥3 条三态文字）。walk-status.txt 三行全 DONE，末尾 WALK_ALL_DONE。

## 3. 决定性证据

- DOM 可见（innerText，非源码静态）：三视口 BEFORE 均读到 12 个节点各自的「已点亮 / 未解锁 / 可选」文字节点，逐节点 cls 与角标一致——on 节点「已点亮」且 hasCheck=✓、selectable 节点「可选」且 hasPlus=+、locked 节点「未解锁」且无角标。
- 动态翻转（非静态写死）：点击 layer2 的「QA反应扩幅」（点击前文字「可选」），mock allocate 追加 node_id 后，该节点文字变「已点亮」且 hasCheck=✓，layer3 四节点随之由「未解锁」变「可选」（因上层已点亮满足 isLocked），计数由 2/6/4 变 3/2/7。三视口一致，坐实三态文字随状态表达式实时派生。
- AX 可读（snapshot，未用 -i 过滤）：三视口各 9 条 StaticText 三态文字（如 `- StaticText 未解锁`、`- StaticText 可选`、`- StaticText 已点亮`），与页面 KPI 区的「已点亮 2/12」等静态文本区分，读屏可感知节点态。
- R15/R43 角标：on 节点保留 ✓（>✓</view>），selectable 节点保留 +（>+），视觉截图与 DOM hasCheck/hasPlus 双证。

## 4. 门禁（原始输出见 data/gates-out.txt）

| 项 | 命令 | 结果 | RC |
|---|---|---|---|
| G1 R124 契约 | npx vitest run src/styles/r124MasteryNodeState.contract.test.ts | 12 passed (12)，1 file | 0 |
| G2 8 回归契约 | npx vitest run r15+r97+r100+r101+r104+r120+r121+r122 | 91 passed (91)，8 files | 0 |
| G3 全量 | npx vitest run | 250 passed\|1 skipped (251) files；2361 passed\|2 skipped (2363) tests | 0 |
| G4 类型 | npx vue-tsc --noEmit -p tsconfig.json | 无错误 | 0 |
| G5 构建 | pnpm run build:h5 | Build complete | 0 |
| G6 差异 | git diff --check | 无错误输出 | 0 |
| G7 真浏览器 | 三视口走查 + 点击翻转 + AX | 3 组合 BAD=0 | 0（证见 §2/§3） |

GATES_DONE。G3 的 1 skipped file / 2 skipped tests 为既有 skip，非本轮引入，如实标注非全 PASS（但 vitest RC=0）。

## 5. 截图与 sha256sum（落盘实物实测，队长 ops_stat revision 机器比对）

目录 docs/laiyipao/audits/round124-mastery-node-state/screenshots/，命名 mastery-{390,768,1280}.png；均为滚动到专精树后的截图，使三态文字标签肉眼可见。

| 截图 | 尺寸 | sha256 | bytes |
|---|---|---|---|
| mastery-390 | 390×844 | 232ca5f3b7cd94e700cd8c9af0cc6d23dc15d0d600d02a34dce5066bb50e5092 | 53963 |
| mastery-768 | 768×1024 | f597ac197274f10dce3d7abcb326cfe7531ae34654e1f7b97438d8657b40721d | 104407 |
| mastery-1280 | 1280×800 | e6febec24447439604faf35c3db2a1ee182de24427e2f21ba584ec95524f2916 | 59351 |

3 图 sha 全唯一（UNIQUE 3/3）。

## 6. 亲读（≥2 张非登录页）

- mastery-390（390×844）：烈焰专精树，第1层两节点「已点亮」（带 ✓）、两节点「未解锁」，第2层四节点「可选」（带 +），第3层四节点「未解锁」；三态文字清晰，与 DOM 探针一致，非登录页。
- mastery-768（768×1024）：同树三态布局，已点亮 ✓ / 可选 + / 未解锁文字标签肉眼可辨，层标题「已选 2/2 / 0/2 / 0/2」，非登录页；与若点击后的「已选」变化逻辑相符。

## 7. 诚实边界

- 后端 8080 未起：全部数据经 init-script 网络层合成（XHR.open/send + fetch 拦截），占位令牌 r124-qa-placeholder-token 仅 localStorage 内存注入，零真值入库，未连真实后端。
- 三态文字经 DOM innerText 与 AX snapshot 双证；动态翻转依赖 mock 的 allocate 按 node_id 更新 nodes 返回，真后端写入路径未在浏览器覆盖（由契约与单测守逻辑）。
- 第四态 ai-recommended 节点级标签属 SPEC O1 观察项，权威未给节点级推荐口径，本轮未实现也未验，非缺口。
- 改前缺口引用 SPEC.md §0/§1 与 R124-B 侦察，未重做 A/B。
- G3 1 skipped file / 2 skipped tests 为既有 skip，如实标注。
- 截图为滚动到专精树区域后截取，以展示节点三态文字（首屏 KPI 区无节点标签）。
- 令牌三锚点 tokens.css:14-16 在（lyp-tokens-v1 / lyp-tokens-v3-r3 / lyp-tokens-r6）；业务与令牌零 --r124-（NO_MATCH），本轮不引入新业务令牌。

## 8. hygiene

- HEAD = c52d5f3e7730a0663f0172632ee7df5010d74922，全程未变。
- tracked 非 ?? 仅 .gitignore + laiyipao/miniapp/src/pages/mastery/mastery.vue（全为预期实施），本 QA 唯一增量写域为 REPORT.md（UNTRACKED 审计目录）；data/ 与 screenshots/ 为未跟踪证据。
- auth 五路径全 ABSENT：.env / laiyipao/admin/.env.local.keys / laiyipao/deploy/.local.keys / laiyipao/server/.local.keys / laiyipao/miniapp/.env.local。
- 自启 H5 dev server job bash-803c73c284844309 及走查/滚动/门禁 job 于收尾 kill，复验 P5174=000。