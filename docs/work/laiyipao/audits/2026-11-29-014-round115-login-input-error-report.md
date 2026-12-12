# R115 真浏览器 QA 报告：登录表单错误态输入框红框

## 1. 任务与结论

R115 修复 login.vue 错误态 `input-error` 死 class（模板 :40/:54 绑定 `:class="{ input-error: !!errMsg }"`，但 scoped style 无规则消费）。实施在 `.inp` 之后补一条 `.input-error { border-color: var(--bad); }`（+5/-0），token `--bad` 已在 tokens.css:40 定义。

**结论 PASS**：三视口 390×844 / 768×1024 / 1280×800 真 Chromium 坐实，login 空提交触发 errMsg 后两个输入框外壳 `border-color` 由默认 `rgb(42,53,71)` 变为 `rgb(255,123,114)`（= --bad），BEFORE 无红、AFTER 有红的前后对照成立，改前 recon 的「死 class」缺口已补。verify/signin 正面范式不回退，R107 语义不变量与零横溢保持，门禁全绿。

## 2. 判据与方法

- **权威判据（fail-loud 核心）**：`probe.js` 的 `probe BEFORE`（无错误态，`withClass=[]`）vs `probe AFTER`（触发错误态，`withClass` 外壳带 `inp input-error` 且 `btc=rgb(255,123,114)`）。若加 class 后 computed 全不变（changed=false 且无红）则判缺陷未修复并 fail loud。
- **触发路径**：login 清空两输入框并点「登录」→ errMsg=请填写用户名与口令；verify 清空 battle_id 点「取复现信息」→ errMsg=请输入有效的 battle_id；signin 填 INVALID-CODE 点「兑换」→ mock /redeem 返回 HTTP500 + error.message=兑换码无效 → client.ts:481 reject ApiError → signin.vue:481 redeemMsg=兑换码无效。
- **注入**：open --init-script 单脚本注入合成 mock（r115b-init.js，含 /redeem 失败分支），open 后重设 viewport；<text> 在 H5 渲染为 <uni-text>、<input> 为 <uni-input>+内部 .uni-input-input，探针读原生 DOM 与 CSSOM。

## 3. 三视口逐页实测（acceptance A / B）

每格为 AFTER 外壳 border-color；BEFORE 三页均无 `input-error` class、无红。`cw=sw`、零横溢三视口全通过。

| 视口 | login 用户名 | login 口令 | verify battle_id | signin 兑换码 | errMsg / status | 横溢 |
|---|---|---|---|---|---|---|
| 390×844 | inp input-error=rgb(255,123,114) | inp flex-1 input-error=rgb(255,123,114) | inp input-error=rgb(255,123,114) | code-input input-error=rgb(255,123,114) | login=请填写用户名与口令 / verify=请输入有效的 battle_id / signin=兑换码无效 | cw=sw=390 否 |
| 768×1024 | inp input-error=rgb(255,123,114) | inp flex-1 input-error=rgb(255,123,114) | inp input-error=rgb(255,123,114) | code-input input-error=rgb(255,123,114) | 同上 | cw=sw=768 否 |
| 1280×800 | inp input-error=rgb(255,123,114) | inp flex-1 input-error=rgb(255,123,114) | inp input-error=rgb(255,123,114) | code-input input-error=rgb(255,123,114) | 同上 | cw=sw=1280 否 |

R107 语义同步坐实：AFTER 原生 input `aria-invalid` 由 `false`→`true`，`aria-describedby` 恒指 login-err / verify-battle-err / signin-redeem-err；alert 节点 id 与 `role=alert`（login/verify）/`role=status`（signin）编译保留；AX 出现 textbox/spinbutton 与错误文本。BEFORE 三页 `aria-invalid=false`、无 alert。

## 4. 改前基线对照

- 改前 recon（`2026-11-29-010-round115-a-visual-recon.md` t348）：login 三视口 CSSOM `inputErrorRules=[]`，手动加 class 后 border/placeholder 全不变（changed=false），为死 class；verify 加 class 后 placeholder 由 rgb(150,160,173) 变 rgb(255,123,114)=--bad。
- 本轮：login 三视口 `rules=[{.input-error[data-v-cdfe2409], border-color: var(--bad);}]`，AFTER 外壳 btc/bc=rgb(255,123,114)，缺口补齐。verify/signin 规则与范式保留（`[.input-error[data-v], .code-input.input-error[data-v]]`）。
- 改前 6 图 sha 存于 `docs/laiyipao/audits/round115-a-visual/screenshots/`（err-login-390=662ee5ef… / err-login-768=666a023f… / err-login-1280=f45e9ad7… / err-verify-390=db8e5ee6… / err-verify-768=1c95431f… / err-verify-1280=9783e1ed…）。本轮 verify-768/1280 图 sha 与 R107 `de0e9b2d…` / `a5f2a22c…` 一致（纯属性改动零视觉变化，符合预期）。

## 5. 截图 sha256sum 与亲读（acceptance E）

9 张截图逐张 `sha256sum` 实测（落盘实物，UNIQUE 9/9）：

| 截图 | sha256 |
|---|---|
| r115-login-390.png | c3ecf48af73dc53996d04d085ea9725d8c51876b200524aca4b6f3303497c5f6 |
| r115-login-768.png | 6b76143caeed61313342d671b2b02eaeb9a7aceff7f04f00e5ab70466d930d69 |
| r115-login-1280.png | 1d88dbe13ec431f9b902dea9bb6456f0292308f9b686f3848758ed2ff47ce7a5 |
| r115-verify-390.png | ae17b9df4d8af8dee91c2dd83e5679fce876ebe632d48be8826f064a95782e39 |
| r115-verify-768.png | de0e9b2d46e245c452e8c312acb5287a107877cfd331fd5376b9db161d05f7a8 |
| r115-verify-1280.png | a5f2a22c4265551782217a25d37f35fc1df495bf598bf0043d30b811448129b0 |
| r115-signin-390.png | 8775d8aa01d429429e6fd7807f1f2b9defd9335aa3041220ae68afe6f01723bf |
| r115-signin-768.png | bc0cae71e680a4fd62e7076e6323f96ef95c382f5dc51f4f4a3655ad4b2b69de |
| r115-signin-1280.png | 1658408c5770c90ad3548eb41be2b7579e66a8dc75e6b385cae40486382e3da2 |

**亲读 2 张非登录页**（均为错误态触发后）：
- `r115-verify-768.png`（768×1024）：战绩验真页，顶部「战绩验真」说明卡与 AI 复核提示卡完整渲染，底部「输入 battle_id」输入框可见橙红色边框（与探针 btc=rgb(255,123,114) 一致），非登录页、非空页。
- `r115-signin-1280.png`（1280×800）：签到页，每日签到卡、七日进度、离线收益完整渲染，兑换失败态由 DOM 探针坐实（输入框红框 + 「兑换码无效」status）；图中兑换区位于首屏上方，非登录页。

## 6. 门禁与静态回归（acceptance D）

门禁 job bash-ba7460d91f4f4f31 exit0，`gates-out.txt` 末尾 GATES_DONE：

- G1 r115LoginInputError.contract.test.ts **12/12** RC0
- G2 r107FormErrorA11y.contract.test.ts **13/13** RC0
- G3 login.test.ts **7/7** RC0（含 `[Vue warn] Failed to resolve directive: aria-native` 为测试既有告警，非本轮引入）
- G4 全量 vitest **245 passed | 1 skipped files / 2284 passed | 2 skipped tests** RC0
- G5 vue-tsc（type-check）RC0
- G6 build:h5（uni build）RC0
- G7 git diff --check RC0（warning LF→CRLF 非错）
- Go TestNoInfra：本轮仅 miniapp 前端 CSS 规则改动，不涉及 Go 服务端，不适用。

静态回归（ops_bash 实测）：tokens.css:14 `--lyp-token-version: lyp-tokens-v1`、:15 `--lyp-r3-version: lyp-tokens-v3-r3`、:16 `--lyp-r6-version: lyp-tokens-r6` 三锚点在；:40 `--bad: #ff7b72` 在；业务三页零 `--r115-`（唯一命中在契约自身断言段）。

## 7. 诚实边界

1. 后端 8080 未起，三页错误态全经 init-script 合成 mock 触发，占位令牌 `r115-qa-placeholder-token` 仅 localStorage 内存注入，零真值入库。
2. `causal.js` 强制 reflow 探针中 login/verify 的 `toggle.changed=false`：手动 `classList.add` 在 scoped 样式下 computed 不重算是方法学假象，**不作判据**；权威判据是 BEFORE（withClass=[]）vs AFTER（withClass=btc=rgb(255,123,114)）的前后对照。signin 因 `.code-input.input-error` 选择器更具体，`toggle.changed=true`（with=rgb(255,123,114) / without=rgba(42,53,71,0.55) / readd=rgb(255,123,114)）。
3. `aria-describedby` 为静态绑定恒指错误节点 id，无错误态仍存在属源码设计与 R107 契约同口径，`removeAttribute` 分支在本项目四 input 因静态绑定不触发；`aria-invalid` 由 `!!errMsg` 产生 false/true 字符串，无陈旧 true。
4. signin 错误文本 `id=signin-redeem-err` 为 `role=status`、`color=rgb(194,204,214)`（非红字）——R115 只补输入框红框，红字不在本轮范围；本轮坐实的是兑换码输入框边框红反馈。
5. 改前基线引用 recon（t348/t349），未重做 A/B 注入旧 CSS；verify/signin 正面范式本轮未改，仅静态与真浏览器回归确认不回退。
6. signin 错误态靠 mock `/redeem` 返回 HTTP500 + error.message 走 client.ts reject 路径触发，非真实运营后端响应。

## 8. Hygiene

- HEAD `33830cbf206fb420d9fb74ca99826f681531e4d7` 全程未变。
- git status 非 ?? 项仅 `M .gitignore`、`M laiyipao/miniapp/src/pages/login/login.vue`（全为预期实施）；本报告与 data/、screenshots/ 均为 UNTRACKED 产出。
- auth 五路径全 ABSENT：`.env`、`laiyipao/admin/.env.local.keys`、`laiyipao/deploy/.local.keys`、`laiyipao/server/.local.keys`、`laiyipao/miniapp/.env.local`。
- 自启 H5 dev server（job bash-a976839ad56e4c62）与走查 job 于收尾阶段 kill 并复验 P5174=000、P8080=000。
- QA 库本轮未连接；输出仅此 REPORT.md 入库，脚本/截图/日志 UNTRACKED。
