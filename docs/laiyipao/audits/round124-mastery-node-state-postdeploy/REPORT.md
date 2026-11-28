# R124 专精树节点三态文字标签 —— 部署后复查报告

## 0. 结论

verdict = PASS。生产构建（build:h5）经静态服务部署后，三视口 414×896 / 820×1180 / 1440×900 真浏览器坐实 mastery 专精树节点三态文字标签（已点亮 / 未解锁 / 可选）在 DOM innerText 与 AX snapshot 中真实可见；点击首个可选节点后三态计数由 2/6/4 翻转为 3/2/7，标签随状态表达式实时派生。3 组合 ALL_OK=True COUNT=3，零横溢、非登录页。Go 守卫 NoInfra PASS / NoRealSecrets SKIP（非 PASS）如实标注。

## 1. 部署对象与构建

- 基线 HEAD = c52d5f3e7730a0663f0172632ee7df5010d74922（五批链起点，见 git log；本报告不自引 hash）。
- 生产构建：`pnpm run build:h5`（workdir=laiyipao/miniapp）RC0，产物 laiyipao/miniapp/dist/build/h5。
- bundle：assets/index-BkIGBR5M.js，sha256 = a4a5767d43f906bac22c667ce6c2a4b36482696e9eb51e92d5a607435a57e16b。
- 静态服务：python -m http.server 5201 --bind 127.0.0.1（非 dev server），BASE = http://127.0.0.1:5201/#/pages/mastery/mastery。
- 注入：复用 QA 的 r124-init.js，网络层 patch XHR.open/send + fetch、localStorage 合成 lyp_config_cache_v1（version=r124-qa-v1，mastery_families/flame 12 节点）；占位令牌 r124-qa-placeholder-token exp2099 仅内存零真值。生产构建可直接注入（非 setupState 闭包），无需 dev server。

## 2. 三视口逐项实测

判据：三态字面计数均 >0 且 stateEls=12 且 nodeCount=12 且零横溢 cw=sw 且 isLogin=false/ready/injected 且点击成功且点击后已点亮数增加、未解锁数减少且 AX ≥3 条三态文字。

| 视口 | BEFORE 三态(已点亮/未解锁/可选) | stateEls | cw/sw 横溢 | isLogin | 点击节点 | AFTER 三态 | AX 三态 StaticText | 判定 |
|---|---|---|---|---|---|---|---|---|
| 414×896 | 2 / 6 / 4 | 12/12 | 414/414 无 | false | QA反应扩幅(可选) | 3 / 2 / 7 | 17 条 | OK |
| 820×1180 | 2 / 6 / 4 | 12/12 | 820/820 无 | false | QA反应扩幅(可选) | 3 / 2 / 7 | 17 条 | OK |
| 1440×900 | 2 / 6 / 4 | 12/12 | 1440/1440 无 | false | QA反应扩幅(可选) | 3 / 2 / 7 | 17 条 | OK |

三视口 ALL_OK=True COUNT=3。决定性证据：点击 layer2「QA反应扩幅」（点击前文字「可选」），mock allocate 追加 node_id 后该节点文字变「已点亮」且带 ✓，layer3 四节点随之由「未解锁」变「可选」（上层已点亮满足 isLocked 的反向解锁），计数 2/6/4 → 3/2/7，坐实三态文字随状态表达式实时派生、非静态写死。

## 3. 截图与 sha256（落盘实物实测）

目录 docs/laiyipao/audits/round124-mastery-node-state-postdeploy/screenshots/，均为滚动到专精树后截取；供队长 ops_stat revision 机器比对。

| 截图 | 尺寸 | bytes | sha256 |
|---|---|---|---|
| mastery-414.png | 414×896 | 64466 | 8655bef786c50cb0505d89290bc2fcd68af2491636cdd256c1a813be362f468a |
| mastery-820.png | 820×1180 | - | d014a75e5d8b2af80f730c2a2e73828ef93b6f059ddc9c33ac860a967ab18e28 |
| mastery-1440.png | 1440×900 | 68219 | 7b7319ed3c0754f113863663d82d4b79479d90d03d6244a2e78f497db4fd2ebc |

3 图 sha 全唯一（UNIQUE 3/3），与 QA 三图（mastery-{390,768,1280}.png）交集 0。

## 4. 亲读（≥2 张非登录页）

- mastery-414.png（414×896）：烈焰专精树，第1层两节点「已点亮」（带 ✓）、两节点「未解锁」，第2层四节点「可选」（带 +），第3层四节点「未解锁」；三态文字肉眼清晰，与 DOM 探针一致，非登录页。
- mastery-1440.png（1440×900）：同树三态布局，已点亮 ✓ / 可选 + / 未解锁文字标签肉眼可辨，层标题「已选 2/2 / 0/2 / 0/2」与页面 KPI「2/12」一致，非登录页。

## 5. 门禁

| 项 | 命令 | 结果 | RC |
|---|---|---|---|
| Go NoInfra | go test -v ./internal/domain/... -run TestNoInfraIdentifiersInRepo（workdir=laiyipao/server） | PASS 14.27s | 0 |
| Go NoRealSecrets | 同上 -run TestNoRealSecretsInRepo | SKIP（非 PASS，secrets_leak_test.go:182 读不到 .local.keys 守卫未执行） | 0 |
| 契约独立复跑 | npx vitest run src/styles/r124MasteryNodeState.contract.test.ts | 12 passed (12)，Duration 253ms | 0 |
| QA 门禁 G1-G7 | 见 QA REPORT §4 | 全 RC0（G3 含既有 skip） | 0 |

Go 测试整批 `go test ./internal/domain/... -run "TestNoInfraIdentifiersInRepo|TestNoRealSecretsInRepo"` RC0；NoRealSecrets 为 SKIP 非 PASS，如实标注，不冒充通过。

## 6. 诚实边界

- 后端 8080 未起：全部数据经 init-script 网络层合成（XHR.open/send 双 patch + fetch），占位令牌 r124-qa-placeholder-token exp2099 仅内存注入，零真值入库，未连真实后端。
- 三态文字经 DOM innerText 与 AX snapshot 双证；动态翻转依赖 mock allocate 按 node_id 更新 nodes 返回，真后端写入路径未在浏览器覆盖（由契约与单测守逻辑）。
- 第四态 ai-recommended 节点级标签属 SPEC O1 观察项，权威未给节点级推荐口径，本轮未实现也未验，非缺口。
- AX 三态文字统计含 KPI 区与提示语中的同词（如「已点亮 2/12」），节点级三态 StaticText 独立存在于 snapshot，判定按 ≥3 条宽松计数，不冒充逐节点精确数的证据。
- G3 全量 250 files|1 skip / 2361 tests|2 skip 为既有 skip，如实标注非全 PASS（vitest RC=0）。
- 截图为滚动到专精树后截取（首屏 KPI 区无节点标签）。
- 解析脚本首版因 probe 输出双重 JSON 且以引号包裹，JSON 触发条件未命中致首轮 ALL_OK=False；修正触发条件后重跑 ALL_OK=True COUNT=3。此为解析 bug 非实现缺陷，如实披露。
- 令牌三锚点 tokens.css:14-16 在（lyp-tokens-v1 / lyp-tokens-v3-r3 / lyp-tokens-r6）；业务与令牌零 --r124-；.gitignore 725 行 LF→CRLF warning 为历史预置非本轮写入。

## 7. hygiene

- auth 七路径全 ABSENT（.env / .env.local / .env.local.keys / miniapp、admin、deploy、server 各自的本地凭据路径）；git ls-files tracked 本轮 data 与临时脚本 = 0。
- 残留后台 job 收尾全 kill；本轮 .r124-* 临时脚本收尾 REMAIN=0。
- 最终 HEAD = REMOTE（见 git log），AB=0/0 clean；五批链 B1-B5 见 git log。
