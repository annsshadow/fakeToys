# R122 筛选/切换 chip 四件套范围遗漏 —— 真浏览器 QA 报告

## 0. 结论

verdict = PASS。三视口 390×844 / 768×1024 / 1280×800 真 Chromium 坐实 5 页 6 组筛选/切换 chip 的键盘四件套（role=button + tabindex=0 + @keydown.enter 同名 handler + :aria-pressed 选中态布尔）全部落地；真 Tab 键序列命中未选中 chip、真 Enter 键翻转选中态且 aria-pressed 同步、AX 快照含 button 语义、零页面级横溢、非登录页。15 组合 BAD=0。门禁 G1–G6 全 RC0。

## 1. 范围与改点

- 规范：docs/laiyipao/specs/round122-filter-chip-remnant/SPEC.md；契约：laiyipao/miniapp/src/styles/r122FilterChipRemnant.contract.test.ts（12 it：6 缺口 + 6 不变量）。
- 6 组改点（源码只读核实全部落地）：announcements.vue:78-84 公告时间筛选（annFilter=f.key / ap=annFilter===f.key）；stage.vue:88-97 章节切换（R100 已补三件套，本轮仅补 :aria-pressed=curChapter===ch.id）；reactions.vue:42-43 贡献视图切换次数/伤害两控件（rdiView=count/damage）；bag.vue:168-174 技能元素筛选（skillFilterEl=f.key）+ :175-179 只看已拥有（skillOwnedOnly）；me.vue:149-155 我的页签（meTab=t.key）。
- 权威：2026-11-22-001-ai-visual-system.md:209-214 / 230 / 926。改前 recon（2026-11-29-028-round122-b-play-recon.md）坐实 5 组 role=null/tabIndex=-1/ariaPressed=null/Enter 不翻转、stage 仅缺 aria-pressed；本轮为缺口修复，未重做 A/B。

## 2. 三视口×五页六组逐项实测

探针读 DOM 属性（双层转义 JSON 解析），kb 记录真 Tab 序列与 Enter 前后 activeElement。表中 aps 为该组所有 chip 的 aria-pressed 序列；翻转=真 Tab 命中未选中 chip 后按 Enter 的 txt 与 ap 前→后。

| 视口 | 页/组 | chip数 | role/tab/ap 四件套 | aps 序列 | 真Tab命中 | Enter 翻转(txt; ap) | cw/sw/横溢 | isLogin |
|---|---|---|---|---|---|---|---|---|
| 390 | announcements 时间筛选 | 3 | 全 button/0/布尔 | true/false/false | 近7天(TAB3) | 近7天; false→true | 390/390/否 | false |
| 390 | stage 章节切换 | 1 | 全 button/0/布尔 | false | QA第3章(TAB2) | QA第3章; false→true | 390/390/否 | false |
| 390 | reactions 贡献视图 | 2 | 全 button/0/布尔 | true/false | 伤害(TAB8) | 伤害; false→true | 390/390/否 | false |
| 390 | bag 元素筛选+只看已拥有 | 7 | 全 button/0/布尔 | true/false×6 | 焰(TAB7) | 焰; false→true | 390/390/否 | false |
| 390 | me 我的页签 | 2 | 全 button/0/布尔 | true/false | 记录(TAB5) | 记录; false→true | 390/390/否 | false |
| 768 | announcements 时间筛选 | 3 | 全 button/0/布尔 | true/false/false | 近7天(TAB3) | 近7天; false→true | 768/768/否 | false |
| 768 | stage 章节切换 | 1 | 全 button/0/布尔 | false | QA第3章(TAB2) | QA第3章; false→true | 768/768/否 | false |
| 768 | reactions 贡献视图 | 2 | 全 button/0/布尔 | true/false | 伤害(TAB8) | 伤害; false→true | 768/768/否 | false |
| 768 | bag 元素筛选+只看已拥有 | 7 | 全 button/0/布尔 | true/false×6 | 焰(TAB7) | 焰; false→true | 768/768/否 | false |
| 768 | me 我的页签 | 2 | 全 button/0/布尔 | true/false | 记录(TAB5) | 记录; false→true | 768/768/否 | false |
| 1280 | announcements 时间筛选 | 3 | 全 button/0/布尔 | true/false/false | 近7天(TAB3) | 近7天; false→true | 1280/1280/否 | false |
| 1280 | stage 章节切换 | 1 | 全 button/0/布尔 | false | QA第3章(TAB2) | QA第3章; false→true | 1280/1280/否 | false |
| 1280 | reactions 贡献视图 | 2 | 全 button/0/布尔 | true/false | 伤害(TAB8) | 伤害; false→true | 1280/1280/否 | false |
| 1280 | bag 元素筛选+只看已拥有 | 7 | 全 button/0/布尔 | true/false×6 | 焰(TAB7) | 焰; false→true | 1280/1280/否 | false |
| 1280 | me 我的页签 | 2 | 全 button/0/布尔 | true/false | 记录(TAB5) | 记录; false→true | 1280/1280/否 | false |

批量判定：TOTAL 15，BAD 0（判据：四件套全在 且 零横溢 且 isLogin=false 且 真Tab命中 且 翻转 ap false→true 且 txt 前后一致）。walk-status.txt 15 行全 DONE hit=1，末尾 WALK_ALL_DONE。

## 3. 决定性证据与同组同步

- 真键盘（非合成派发）：agent-browser press Tab 逐次推进，active.js 读 document.activeElement。announcements 768：TAB3 命中近7天（role=button/tab=0/ap=false/inChip=true/hit=true），press Enter 后近7天 ap=true 且 class 变为 filter-chip active。
- 同组同步：Enter 后 DOM 探针显示 announcements 三 chip ap 由 true/false/false 变为 false/true/false，唯选中项为真，互斥正确。
- stage/reactions/bag/me 同样坐实 false→true 翻转，实测 txt 分别为 QA第3章 / 伤害 / 焰 / 记录。
- AX 完整快照（agent-browser snapshot，未用 -i 过滤）：announcements 含 button 全部/近7天/近30天；reactions 含 button 次数/伤害及元素筛选 chip；me 含 button 账号与防线/记录。status 语义与结果数文本见 R121，本轮不重复。

## 4. 门禁（原始输出见 data/gates-out.txt）

| 项 | 命令 | 结果 | RC |
|---|---|---|---|
| G1 契约 | npx vitest run src/styles/r122FilterChipRemnant.contract.test.ts | 12 passed (12) | 0 |
| G2 回归 | npx vitest run r100 + r120 + r121 三契约 | 47 passed (47)，3 files | 0 |
| G3 全量 | npx vitest run | 249 passed\|1 skipped (250) files；2349 passed\|2 skipped (2351) tests | 0 |
| G4 类型 | npx vue-tsc --noEmit -p tsconfig.json | 无错误 | 0 |
| G5 构建 | pnpm run build:h5 | Build complete | 0 |
| G6 差异 | git diff --check | 仅 LF→CRLF warning（非错） | 0 |

GATES_DONE。G3 中 [hang] 汇总与 build.attacker/aria-native 告警为测试既有 stderr，非本轮引入。

## 5. 截图与 sha256sum（落盘实物实测，队长机器比对）

目录 docs/laiyipao/audits/round122-filter-chip-remnant/screenshots/。15 图 sha 全唯一（UNIQUE 15/15）。

| 截图 | sha256 | bytes |
|---|---|---|
| r122-announcements-390 | 48fa19ded648736de42f29502f6d317541adeb38b918c829e5c6264c805e5d04 | 93272 |
| r122-announcements-768 | b620a5708ec33831e1c197934c492d81b0435ad19af67ca36b57b0a4334f02e3 | 226001 |
| r122-announcements-1280 | deba6b70106c8cc1c898b11553020790f62e2817714fc79386d289364aed7898 | 107010 |
| r122-stage-390 | a1508bcb8b653e0d76a6ce8e0acbc5366f53078484e33e6b146bae438f370305 | 133376 |
| r122-stage-768 | 07f43238d9dabc4b9bd21a9cc945091529f95fa100203c2966e90c8261039d82 | 193248 |
| r122-stage-1280 | 3870c84683403f2217c97c6202b113a6314978ae49627c1c41458fd3fcb2072e | 158802 |
| r122-reactions-390 | 12fc53a05ede134ecf8378f622f1bbdbffa63e6e258267166f5b0836a92ac4f2 | 115199 |
| r122-reactions-768 | 0e71d6b3cc9f6134fcbca6e62824703eb81806670a04ae26fda3adb3b2b070dd | 195539 |
| r122-reactions-1280 | dbef06310a748c0fe8c06a1acf77e9030d39ede1c881084a58aa40a28186a66e | 134541 |
| r122-bag-390 | 0b6c786b6d4126c7dfbc49bbc7fb2cbbbdf0dfd0e4596e93952cc43f484867cf | 101019 |
| r122-bag-768 | e50ce85b2a1d91fd2644464e3db5ce54da87ddbfb7ebbbe121689bb92985c59b | 132118 |
| r122-bag-1280 | b3aae8610cd320f1fd33e9602d10c3078008edcb536db8b71f5c3c8935eb26d0 | 122944 |
| r122-me-390 | 53aa208926cdbe6565d150d3901a0cfd09f93f835bc934d804372e15721ae6bf | 75323 |
| r122-me-768 | 66edbbb122d8256c46139e76b9cef1352a25ec9014867ff4b2e351fec717b07b | 158108 |
| r122-me-1280 | 4e7670d2c2e0d12dc60032d5bd24feeb1b0f5ed3479a4f835a123bc393aee49b | 90678 |

## 6. 亲读（≥2 张非登录页）

- r122-announcements-768（768×1024）：公告页，共 3 条公告归档，时间筛选『近7天』chip 呈橙色选中态/焦点环，AI 公告摘要卡与『去看变更影响 →』按钮；非登录页，视觉与探针一致。
- r122-me-1280（1280×800）：我的页，指挥官档案 QA玩家，『账号与防线 / 记录』两页签，记录页签呈橙色选中态且内容区显示『还没有任何记录』，与 Enter 翻转（记录 ap=true）一致；非登录页。

## 7. 诚实边界

- 后端 8080 未起：全部数据经 init-script 网络层合成（XHR.open/send + fetch 拦截），占位令牌 r122-qa-placeholder-token 仅 localStorage 内存注入，零真值入库，未连真实后端。
- 真键盘覆盖：5 页各取 1 个未选中 chip 做真 Tab+Enter 决定性验证（announcements/stage/reactions/bag/me），其余同组 chip 用 DOM 属性 + 同组互斥同步坐实；未在 15 组合逐一重复 Enter 翻转。
- 焦点环：本轮以 Enter 后 activeElement 的橙色焦点环（截图肉眼可见）佐证，未做独立 computed outline 探针（非本轮 acceptance）。
- AX 快照：announcements/reactions/me 三页完整 snapshot 坐实 button 语义，stage/bag 由 DOM role=button + 真 Tab 命中佐证，未逐页取 AX。
- skipped：G3 全量 1 skipped file / 2 skipped tests，为既有 skip，非本轮引入。
- 改前缺口引用 recon（2026-11-29-028-round122-b-play-recon.md），未重做 A/B；stage 三件套属 R100 既有、本轮仅验新增 aria-pressed。
- UX 观察：me 页签切换后内容区正确跟随；bag 只看已拥有 chip 的 aria-pressed 随布尔取反，选中态用 hit class 表达（与 aria-pressed 同值）。

## 8. hygiene

- HEAD = 8c7b4a3083fdd1bc02604cc36009c4ed2bd752ad，全程未变。
- tracked diff 仅 .gitignore + 5 页 vue（announcements/bag/me/reactions/stage，全为预期实施），本 QA 唯一入库写域为 REPORT.md（UNTRACKED 审计目录）；data/ 与 screenshots/ 为未跟踪证据。
- 令牌三锚点 tokens.css:14-16 在（lyp-tokens-v1 / lyp-tokens-v3-r3 / lyp-tokens-r6）；业务与令牌零 --r122-（NO_MATCH）。
- auth 五路径全 ABSENT：.env / laiyipao/admin/.env.local.keys / laiyipao/deploy/.local.keys / laiyipao/server/.local.keys / laiyipao/miniapp/.env.local。
- 自启 H5 dev server job bash-e5461c7d7ffd4f0d 于收尾 kill，复验 P5174=000。
