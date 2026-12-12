# R124-B 玩法/数据/交互反馈自由侦察报告

## 一、任务与基线

- 来源：队长直派（无 task id / attempt_id），四条件自由侦察。
- 可探方向：核心战斗闭环 / 玩法深度 / 反馈及时性可撤性 / 边界极端值 / 跨端数据口径一致性 / 分享与复盘诚实性 / 进度与成就语义。本轮聚焦「进度与成就语义」发现候选。
- 四条件：① 真 Chromium 三视口坐实真实缺陷（非合成伪影）② 唯一正向权威（无反向权威覆盖）③ 改点唯一、数行 surgical、不变量清晰 ④ 可复现（截图 + data 留证）。全中即立轮，缺一即不立（SKIP 非 PASS），Fail loud，勿制造轮次。
- 基线 HEAD=`c52d5f3e7730a0663f0172632ee7df5010d74922`（R122 已发布），全程未变；tracked 非 ?? 项为空（干净），`git diff --check` RC0。
- 写域：仅本报告 + 审计证据（UNTRACKED）；未改业务 / 令牌 / 契约。

## 二、候选：mastery 专精树节点缺四态文字标签

- 现象：专精树节点（8 系 × 3 层 × 4 节点）的 locked / available / selected 三态仅靠 ✓ / + 符号与 opacity 区分，无任何「未解锁 / 可选 / 已点亮 / AI 推荐」文字标签；节点上亦无 ai-recommended 态。
- 这是新角度：历史 R105_B / R119_B / R85 只称 mastery 符合 §1B.2.6 的进度条数字文本与触控口径（:220-222），从未核 :218 的「每态必须带文字标签」。

## 三、权威原文（唯一正向权威）

`docs/laiyipao/design/2026-11-22-001-ai-visual-system.md` §1B.2.6 ProgressTree（216-222 行）逐字：
- :218 「状态机：`locked / available / selected / ai-recommended`，每态必须带文字标签「未解锁 / 可选 / 已点亮 / AI 推荐」，不得只换颜色。」
- :219 「连接线 `--border`，节点底 `--panel-2`，selected 边框 `--accent`，ai-recommended 边框 `--ai-accent` + 汉字「AI」+ 一行依据文案。」
- :220 「专精遵循 8 系 × 3 层 × 4 节点（每层 4 选 2，GAME_DESIGN §I-3）；H5 按系做纵向手风琴（一次展开一层），admin 4 列网格。」
- :221 「进度条轨道用 `--progress-track` + 1px `--border`，旁边必须有数字文本「已点亮 n/12」；颜色不是唯一信息载体。」
- :222 「节点触控区 H5 ≥88rpx；点击后所给反馈（点亮/不可点原因）用文字而非仅动效。」
- 该权威为 must 级（「必须」「不得只换颜色」），呼应 WCAG 1.4.1「颜色不得为唯一信息载体」。

## 四、现状源码核查

- `laiyipao/miniapp/src/pages/mastery/mastery.vue` 节点模板（149-167 行）：开标签 `class="node"` + `:class="{on:selected.includes(n.id), locked:isLocked(n), selectable:!selected.includes(n.id)&&!isLocked(n)}"` + `@click="toggle(n)"`；:162 `v-if selected` → `<view class="node-check">✓</view>`；:164 `v-else-if !isLocked` → `<text class="node-plus">+</text>`；:165 `node-name`；:166 `node-value`。
- CSS：:541-552 `.node`；:554-557 `.node.on`；:560-567 `.node.selectable`；:569-583 `.node-plus` 脉冲；:585-594 `.node-check`；:596-598 `.node.locked{opacity:0.35}`。locked 态纯 opacity（颜色/透明度为唯一载体），selected/available 靠 ✓/+ 符号，无文字标签。
- AI 推荐为**系级卡片**（:28-36 r3-ai badge AI + conclusion + basis + CTA）；computed `r3AiMastery`（405-417 行）按系推荐，非节点级。
- `isLocked`（240-244 行）：layer>1 且上层点亮=0 → locked；本层≥2 → locked。`toggle`（319-345 行）点击反馈为文字 toast（:322 已点亮需重置 / :325-326 锁定原因 / :330 点数不足），满足 :222。
- 进度条数字文本「已点亮 n/12」与触控反馈均已满足 :221/:222；缺口集中在 :218/:219 的节点级四态文字标签。

## 五、反向权威核查（均无覆盖）

- `r100ClickableView.contract.test.ts`:99-107 明确排除 mastery `.node` 补键盘三件套（「含 isLocked 视觉态本轮排除」）——属键盘维度，非文字标签维度，不构成反向覆盖。
- `mastery_kind_label_contract.test.ts`（src/test，111 行）= 服务端 kind 中文属性名，与四态无关。
- `r3SecondaryPages.contract.test.ts`:69-75 仅锁进度条数字文本 + 智能空态，未锁四态标签。
- 全仓 grep「四态 / 未解锁 / 已点亮 / ai-recommended / 1B.2.6」于 `docs/laiyipao/**/*.md` 无 mastery 节点四态标签裁定；round10 REPORT.md:76/87 的「四态截图」是推荐卡状态，非 mastery 节点。
- 结论：② 权威唯一成立，无反向权威覆盖。

## 六、四条件逐条裁定

### ① 真 Chromium 三视口坐实真实缺陷 — 成立
- mastery × 390/768/1280 三组合，`injected=1` / `title=专精` / `isLogin=false` / `cw=sw` 零横溢 / `bodyLen=650` / `nodeCount=12`。
- 三视口节点 cls 分布完全一致：`on locked`×2（✓ 勾选，selected 且 locked 因 settle 后本层满）/ `locked`×6（无 ✓ 无 +，纯 opacity）/ `selectable`×4（+ 脉冲）。节点文字仅「✓ 或 + / 节点名 / +10」，无「未解锁/可选/已点亮/AI 推荐」任一标签。`hasStateWords=true` 系页面其它区域（进度条/说明）文案，非节点标签。
- `aiCardText` 坐实 AI 推荐在系级卡片：「AI / AI 建议 · 先补哪一系 / 规则引擎 / 烈焰仅 2/12 点，剩余 6 点：优先补它 / 依据：8 系全量投入 2/12 + 当前系可点亮 4 个 / 切到该系树 →」。
- 缺陷真实、非合成伪影。

### ② 唯一正向权威 — 成立
- §1B.2.6:218-219 must 级逐字锁定四态文字标签；无反向权威（见第五节）。

### ③ 改点唯一、数行 surgical、不变量清晰 — 不成立（关键）
- 权威 :218 把 `ai-recommended` 列为**节点级状态机四态之一**，要求节点级「AI 推荐」文字标签 + 汉字 AI + 一行依据文案（:219）。
- 但现状 AI 推荐完全在**系级**（`r3AiMastery` 按系），节点上根本不存在 ai-recommended 状态；权威与 GAME_DESIGN §I-3 均**未定义「哪个/哪些节点被 AI 推荐」的节点级口径**。
- 仅补三态（未解锁/可选/已点亮）属数行 surgical、改点唯一（mastery.vue:162-166），但**无法完整满足 must 级四态要求**，第四态仍缺；补第四态需先定义节点级推荐口径，并新增推荐映射逻辑与依据文案渲染，非数行 surgical，不变量不清晰。
- 权威把四态作为整体状态机表述（四态标签一一对应），拆三态为部分修复；系级卡片是否等价承载节点级 ai-recommended 需产品/权威澄清，侦察轮无权自行裁定口径。
- 按「缺一即不立、Fail loud、勿制造轮次」——③ 不成立，不立轮。

### ④ 可复现 — 成立
- 3 张截图 + 3 份 init/probe/driver 脚本 + 3 份 res json 留证（见第七、八节），sha256 自洽、UNIQUE 3/3。

## 七、真 Chromium 三视口坐实与证据

- dev server：`npm run dev:h5 -- --host 127.0.0.1 --port 5174`（job `bash-88298893a66b4660`，PORT READY=200；注意脚本名为 `dev:h5` 而非 `dev`）。
- driver job `bash-7863184b3e324b1e` = completed / ALL_DONE / exit 0，已回收。
- init 合成 cfg `r124-qa-v1`：mastery_families=1 系（flame）12 节点 3 层各 4 个；`/mastery` 端点返回 `points:6, nodes:[11,12]`；XHR + fetch patch（含 `json()` / `text()`）；占位令牌 `r124-qa-placeholder-token` 仅内存，零真值。
- 证据目录 `docs/laiyipao/audits/round124-b-play/data/`：`r124-init.js`（63 行 / sha `534890d2e842a2f41a73d6ec5777146a9d06c229f4e3e11fe95c0f9fbc7f70ee`）、`probe.js`（20 行 / sha `307927c75c5c4bdf7ef0f4b55be94131693d87add753a0865ceb048d77b06400`）、`.driver.sh`（23 行）；`res-mastery-{390,768,1280}.json` 三份。

## 八、截图 sha256 与亲读

目录 `docs/laiyipao/audits/round124-b-play/screenshots/`（UNIQUE 3/3，sha256 与 ops_stat revision 及 sha256sum 自洽）：
- `mastery-390.png` = `63948696ee69d17ffbcded32e481412f9210c7868f0f43a90fa392ff4c3a9a31`（109412 B / 390×844）。
- `mastery-768.png` = `8ae999f640b0e9e56fcf6c7416ee1c1834392a05e523792f082ba0b9d55832cf`（768×1024）。
- `mastery-1280.png` = `79f6bfe3638f14b6ee641ec96e5fdaa6c801ce9b17c4e80ce6f6160d8905e480`（129812 B / 1280×800）。
- 亲读 `mastery-390.png` 与 `mastery-1280.png`：均为专精页非登录页；390 全宽 / 1280 居中窄栏；零横溢；可见 AI 推荐确在系级卡片（「AI 建议 · 先补哪一系」+ 依据 + 「切到该系树 →」），节点树区在下方（probe 已抓到 12 节点文字）。

## 九、裁定结论

- **不立轮**，列观察项 **O2：mastery 专精树节点级四态文字标签缺口**。
- 四条件：① 成立 ② 成立 ③ **不成立** ④ 成立 → 缺 ③，按全局授权判 SKIP（非 PASS），Fail loud 说明理由。
- 不立轮根因非「与历史同类自我设限」，而是 ③ 的客观结构性障碍：权威要求节点级 ai-recommended，现状架构为系级推荐，节点级推荐口径缺失；补三态仅部分满足 must 级权威。若后续队长裁定「三态可独立补齐」或「定义节点级推荐口径」再启轮。
- 本轮不产出业务变更，不写契约 / 令牌 / 业务 vue。

## 十、诚实边界

- 后端 8080 未起全合成，mastery 数据为 init 合成夹具（1 系 12 节点），节点分布受 `nodes:[11,12]` 影响；真实服数据态可能不同，但「节点无四态文字标签」与数据无关，结论稳健。
- 三视口均静置截图，未做节点点击后的标签动态翻转（缺陷是静态存在，点击反馈 toast 已满足 :222，无需动态探针）。
- 历史 recon/review 未专门核 :218，为本次新发现；round10「四态截图」经核为推荐卡状态，非 mastery 节点。
- 未改前未重做 A-B（侦察轮不实施，无需）。

## 十一、hygiene

- HEAD=`c52d5f3e7730a0663f0172632ee7df5010d74922` 全程未变；tracked 非 ?? 项为空；`git diff --check` RC0。
- 零 `--r124-` 令牌注入；令牌三锚点 `tokens.css`:14-16 未动；auth 路径（.pem/.key 等）ABSENT；占位令牌 `r124-qa-placeholder-token` 仅内存，零真值。
- 后台 job 全回收：dev server `bash-88298893a66b4660` 已 kill，driver `bash-7863184b3e324b1e` completed；无遗留 running。
- 写域仅本报告 + `docs/laiyipao/audits/round124-b-play/` 证据（UNTRACKED）。

裁定：SKIP（不立轮，列观察项 O2）。上报 captain。