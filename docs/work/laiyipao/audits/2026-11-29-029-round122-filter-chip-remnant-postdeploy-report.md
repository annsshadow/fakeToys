# R122 筛选/切换 chip 四件套 —— 部署后真浏览器复查报告（B5）

## 0. 结论

verdict = PASS。生产构建（build:h5）经静态服务 5201 部署后，三视口 414×896 / 820×1180 / 1440×900 × 五页（announcements / stage / reactions / bag / me）共 15 组合，真 Chromium（agent-browser 0.41.1）坐实筛选/切换 chip 键盘四件套：role=button + tabindex=0 + aria-pressed 随选中态布尔 + 真 Enter 键翻转；AX 快照含 button 语义；零页面级横溢；非登录页。解析 ALL_OK=True、COUNT=15，15/15 组合逐项 PASS。15 张部署后截图 UNIQUE 15/15，与 QA 阶段 15 图零交集。

## 1. 范围与构建

- 前置五批（详见 git log，本报告不自引提交哈希）：B1 feat 五页 vue；B2 test 契约 12 it；B3 docs 规范+RED证据+聚焦侦察+终审；B4 audit QA 报告+15 截图+gitignore 规则；B5 本报告+15 张部署后截图。
- 起点 HEAD=8c7b4a3083fdd1bc02604cc36009c4ed2bd752ad（R121 已发布态）。
- 产物：laiyipao/miniapp/dist/build/h5（workdir 必须 laiyipao/miniapp，pnpm run build:h5，RC=0，DONE Build complete）。
- bundle：assets/index-DdsONUrI.js，sha256=8415182951074925945fc4e4f2d53ddf44c32def8c864d3e7d021e8f771e0e28。
- 静态服务：python -m http.server 5201 --bind 127.0.0.1 --directory laiyipao/miniapp/dist/build/h5（HTTP 200）。
- 注入：复用 QA 的 r122-init.js（网络层 XHR.open/send 双 patch + fetch patch + localStorage 合成 lyp_config_cache_v1，cfg version r122-qa-v1，含 levels/enemies/skills/equipment/gems/skins/mastery/reactions/chapters/wallet/me/announcements/rating_weights/score_rules；占位令牌 r122-qa-placeholder-token，exp 2099，零真值；window.__R122_READY__=true）。生产构建 setupState 闭包化无法外部注入的字段均通过此网络层合成绕过，无需 dev server（同 R106/R118/R120/R121 范式）。

## 2. 三视口×五页逐项实测

解析 .r122-parse.py 按 @@VIEWPORT 状态机读 .r122-pd-out.txt（双层 JSON 反序列化 deep json.loads 最多 3 次），对每组校验：目标 chip 组 count≥1、每个 chip role=button/tabindex=0/aria-pressed∈{true,false}、cw=sw 且 hOverflow=false、isLogin=false、ready=true、AX snapshot 含 button 数≥1、真 Tab 命中未选中 chip（mark=HITMARK_YES 且 aria-pressed=false）、真 Enter 后焦点仍在该 chip 且 aria-pressed 翻转为 true、至少有一个 chip aria-pressed=true、截图存在。COUNT=15，ALL_OK=True。

| 视口 | 页面/组 | role/tab/ap 四件套 | 真Tab命中 | 真Enter翻转 | AX button | cw/sw 横溢 | isLogin | 判定 |
|---|---|---|---|---|---|---|---|---|
| 414 | announcements 时间筛选 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 414/414 否 | false | PASS |
| 414 | stage 章节切换 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 414/414 否 | false | PASS |
| 414 | reactions 贡献视图 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 414/414 否 | false | PASS |
| 414 | bag 元素筛选+只看已拥有 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 414/414 否 | false | PASS |
| 414 | me 我的页签 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 414/414 否 | false | PASS |
| 820 | announcements 时间筛选 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 820/820 否 | false | PASS |
| 820 | stage 章节切换 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 820/820 否 | false | PASS |
| 820 | reactions 贡献视图 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 820/820 否 | false | PASS |
| 820 | bag 元素筛选+只看已拥有 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 820/820 否 | false | PASS |
| 820 | me 我的页签 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 820/820 否 | false | PASS |
| 1440 | announcements 时间筛选 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 1440/1440 否 | false | PASS |
| 1440 | stage 章节切换 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 1440/1440 否 | false | PASS |
| 1440 | reactions 贡献视图 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 1440/1440 否 | false | PASS |
| 1440 | bag 元素筛选+只看已拥有 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 1440/1440 否 | false | PASS |
| 1440 | me 我的页签 | 全 button/0/布尔 | 命中未选中 chip | false→true | ≥1 | 1440/1440 否 | false | PASS |

## 3. 部署后截图与 sha256

15 张 pd 图落 audits/round122-filter-chip-remnant-postdeploy/screenshots/，逐张 sha256 如下（与落盘实物比对）：

| 截图 | sha256 |
|---|---|
| pd122-announcements-414.png | 38e15d0b40bb4d79b3a6b4f57507cac921f9fa342eec53f84ef2180909f5decd |
| pd122-announcements-820.png | b479c867c4a047bc9d58f7ddf598a98f87173469208b5072b4e89f2412053b4d |
| pd122-announcements-1440.png | 558e70336dfca05363d5230a06c24a50613ede81d0c35013e5a64ba2283095c9 |
| pd122-stage-414.png | 81e4f8bb068f1f7bca2fa54a08a5db222bdd82eb151c6b35f407cd1057e43021 |
| pd122-stage-820.png | 291489aa32f91be5ebbeb8bd85f0c9805368631450b586ec6d063da0991e48f0 |
| pd122-stage-1440.png | a463f93e79ac8af251b799b9ee7eab8533749ef363f119f5fe896ba5680cd075 |
| pd122-reactions-414.png | 7812dfbb8e39f18fd48ae7f5f777a7b115cd0026946fe500ae49b7adf3c087a5 |
| pd122-reactions-820.png | 3852b37e4c351ca84c72b82725e39109a464aff58969dc220b9ef30a997ee75d |
| pd122-reactions-1440.png | 624d9ddc9be7937dc40d041fb77c8000e6adf93498a081d69035ff57911dee1d |
| pd122-bag-414.png | 1d20b76c7525ef9e30932f45cf971915c9d50d3cb0ff7246576667ce165cb67d |
| pd122-bag-820.png | fa96a1dac80cdabf1de68ace3ea69f9a88988736bafaec524bd2966f6a06a9c8 |
| pd122-bag-1440.png | aeb3b88c694e3bfea1af5081d417ae4f361a5dc607b087e19115cbe4487778a2 |
| pd122-me-414.png | 0b630f8a62ad25b7509c14ddab4a0a8bdc8ce3e8edb9d6a83b4986c8042ec164 |
| pd122-me-820.png | f15d7cb009f0be5d72481dc34a7e58826c939e9c8ae13393017048d0dcc51eda |
| pd122-me-1440.png | 605d5fc11a71a21f2516298f75f806ef0094e092ec15bf68e5a7a832f3ed7674 |

UNIQUE 15/15；与 QA 阶段 15 图（r122-{announcements,stage,reactions,bag,me}-{390,768,1280}.png）逐张比对零交集。

亲读两张非登录页（sha 与工具读图 attachmentId 一致）：pd122-bag-820.png（背包页技能库，元素筛选 chip 全部/焰/冰/电/毒/动能/只看已拥有，"焰"呈 Enter 翻转后红框选中态，QA焰击 fire 卡真实展示）；pd122-stage-1440.png（关卡页章节切换 chip "QA第3章 0" 红框聚焦态，AI 推进建议卡与关卡信息真实渲染）。两图均为真实渲染非空壳。

## 4. 门禁

- Go（workdir=laiyipao/server）：go test ./internal/domain/... -run "TestNoInfraIdentifiersInRepo|TestNoRealSecretsInRepo" -v，RC=0。TestNoInfraIdentifiersInRepo PASS 8.22s(cached)；TestNoRealSecretsInRepo SKIP 非 PASS（secrets_leak_test.go:182 逐字「读不到 .local.keys —— 真值扫描这条守卫没有执行，不是「通过了」」）。SKIP 如实标注，不冒充 PASS。
- QA 门禁 G1–G6 全 RC0：契约 12/12；回归 47/47；全量 249 files|1 skip / 2349 tests|2 skip；vue-tsc；build:h5；diff-check。
- git diff --cached --check 每批 RC0，仅 LF→CRLF warning。

## 5. 诚实边界

- 后端 8080 未起，全部数据经 init-script 网络层合成；占位令牌 r122-qa-placeholder-token（exp 2099）仅内存注入，零真值入库；无真实域/账号/IP。
- 生产构建直接注入（非 dev server）——setupState 闭包字段经网络层合成覆盖，坐实的是部署后 DOM/属性/AX 行为，不是后端真实业务写入。
- AX button 语义以 snapshot 文本 grep -c button 计数（≥1），非独立 AX 树断言；每视口每页仅验证目标 chip 组，未覆盖全部 6 组（QA 阶段已逐组覆盖）。
- 真 Tab 命中取首个未选中 chip（最多 30 次 Tab），真 Enter 翻转只走一组/视口/页；焦点环未独立探针，未坐实 Tab 在 chip 内的首尾循环。
- 改前 A/B 引用 recon（2026-11-29-028-round122-b-play-recon.md）未在本轮重做，属缺口修复非 A/B 对照。
- stage 三件套为 R100 既有，本轮仅补 :aria-pressed；全量 2 skipped 与 LF→CRLF warning 如实标注。
- 截图在导航与交互后拍（Enter 翻转后态），非导航前空白态。

## 6. hygiene

- HEAD=REMOTE、AB=0/0、status clean、git diff --check RC0。
- .gitignore 722 行（R122 三 data 规则 719–722）。
- 令牌三锚点 tokens.css:14/15/16 在；业务零 --r122-。
- auth 七路径全 ABSENT（git ls-files 跟踪状态核实）；本轮 tracked data=0。
- 残留 job 全 kill；.r122-* 临时脚本 REMAIN=0。
