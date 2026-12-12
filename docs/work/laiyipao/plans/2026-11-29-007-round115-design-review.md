# R115 独立终审报告：登录表单错误态输入框红框

## 0. 总裁定

- **verdict=pass**。六维全绿，无 blocker / high / medium。
- 8 条 low 为诚实边界，均不阻断发布。
- 同意 R115 分批发布（第五批）。终审全程未改业务、契约、QA 报告，仅写本报告。
- 基线 HEAD `33830cbf206fb420d9fb74ca99826f681531e4d7` 全程未变。
- 终审独立复跑而非盲信实施/QA 自报：契约 GREEN、G1–G7 门禁、9 图 sha、模板/样式边界均亲自重算/复跑。

## 1. 维度① RED→GREEN 真实性（独立复跑）

- 契约 `laiyipao/miniapp/src/styles/r115LoginInputError.contract.test.ts`（152 行）真实 `fs.readFileSync` 读 login/verify/signin.vue + tokens.css，唯一锚点 + 块定位，不依赖行号。`BORDER_BAD` 正则逐字匹配 `border-color: var(--bad);`。
- RED 原始日志 `RED-raw.log`（77 行）：`Test Files 1 failed (1)`、`Tests 4 failed | 8 passed (12)`、`Failed Tests 4`、无 `PARSE_ERROR`、vitest 4.1.12。四条失败全落缺口 G1–G4：
  - G1（contract:73）：`scoped style 内无 .input-error 规则，模板 input-error 是死 class: expected '' not to be '' // Object.is equality`
  - G2（contract:78）：`无 .input-error 规则可供检查: expected '' not to be ''`
  - G3（contract:86）：`.input-error 规则不存在: expected -1 to be greater than -1`
  - G4（contract:92）：`无 .input-error 规则可供检查: expected '' not to be ''`
- 八条不变量 I1–I8 在 RED 期即全绿，证明失败源唯一（login scoped style 缺规则），非死变量、非假红。`2026-11-28-001-red-evidence.md` 记录 I1 首轮因 BIND 常量少一空格假红、已修正逐字匹配并复跑通过——终审核对该修正后版本为真断言。
- 终审独立复跑 GREEN：`npx vitest run src/styles/r115LoginInputError.contract.test.ts --reporter=verbose` → `Tests 12 passed (12)`、`Duration 233ms`、`GREEN_RC=0`。G1–G4 由红转绿、I1–I8 保持绿。
- 非假守卫核实：G1–G4 与 I1–I8 均为真实断言（读源码 + 正则/包含检查），I8 还反向守卫 `.inp` 原 `border: 1rpx solid var(--border)` / `border-radius: 12rpx` / `font-size: 26rpx` 未被删改。契约能随实现回归而失败。

## 2. 维度② diff 精确性

- `git diff -- laiyipao/miniapp/src/pages/login/login.vue`：index `96ce29902..3eeab415b`，单 hunk `@@ -274,6 +274,11 @@`，业务**净 +5 / -0**。
- 唯一新增位于既有 `.inp` 规则（含 `color: var(--text)`）之后、原注释 `/* 登录按钮保持可点击（仅视觉变灰）。*/` 之前：
  - `/* R115 校验失败输入框红框 */`
  - `.input-error {`
  - `  border-color: var(--bad);`
  - `}`
  - 空行
- 与 SPEC §1 唯一改点逐字吻合。模板、语义绑定、`.inp` 既有声明、`--bad` 定义零改。cached diff 空。`.gitignore` 的改动属上游预置（R115 四行，非本任务业务改动）。

## 3. 维度③ QA 充分性

- `docs/laiyipao/audits/round115-login-input-error/REPORT.md`（83 行）全文亲读，结论 PASS，fail-loud 判据为 `probe BEFORE`（withClass=[]）vs `probe AFTER`（外壳带 inp input-error 且 `btc=rgb(255,123,114)`）。
- **9 图 sha 终审独立重算**（`sha256sum` 实测）与报告 §5 表逐条比对：**MATCH 9/9，UNIQUE 9/9**。
  - r115-login-390=`c3ecf48af73dc53996d04d085ea9725d8c51876b200524aca4b6f3303497c5f6`、768=`6b76143caeed61313342d671b2b02eaeb9a7aceff7f04f00e5ab70466d930d69`、1280=`1d88dbe13ec431f9b902dea9bb6456f0292308f9b686f3848758ed2ff47ce7a5`
  - r115-verify-390=`ae17b9df4d8af8dee91c2dd83e5679fce876ebe632d48be8826f064a95782e39`、768=`de0e9b2d46e245c452e8c312acb5287a107877cfd331fd5376b9db161d05f7a8`、1280=`a5f2a22c4265551782217a25d37f35fc1df495bf598bf0043d30b811448129b0`
  - r115-signin-390=`8775d8aa01d429429e6fd7807f1f2b9defd9335aa3041220ae68afe6f01723bf`、768=`bc0cae71e680a4fd62e7076e6323f96ef95c382f5dc51f4f4a3655ad4b2b69de`、1280=`1658408c5770c90ad3548eb41be2b7579e66a8dc75e6b385cae40486382e3da2`
- **终审亲读 2 张非登录页**（刻意异于 QA 选图 log in 三张、并覆盖不同页面）：`r115-verify-768.png`（768×1024）战绩验真页——顶部「战绩验真」说明卡、AI 复核提示卡、三段步骤条、底部「输入 battle_id」输入框橙红边框清晰可见，非空态真实页；`r115-signin-1280.png`（1280×800）签到页——每日签到、七日进度、离线收益完整渲染，兑换失败态由 DOM 探针坐实，非登录页。`cw=sw` 零横溢。
- 改前基线对照成立：recon `2026-11-29-010-round115-a-visual-recon.md` login CSSOM `inputErrorRules=[]` 死 class；本轮 `rules=[{.input-error[data-v-cdfe2409], border-color: var(--bad);}]`。verify-768/1280 图 sha 与 R107 `de0e9b2d…` / `a5f2a22c…` 一致（纯属性零视觉变化，符合预期）。

## 4. 维度④ 关键边界（一手源码 + QA 真浏览器核实）

- **H5 scoped 落外壳成立**：QA 真 Chromium 三视口坐实，空提交触发 errMsg 后 `<uni-input>` 外壳 `border-color` 由 `rgb(42,53,71)` 变 `rgb(255,123,114)`（= --bad）。终审读源码确认 `.input-error { border-color: var(--bad); }` 位于 scoped style 且模板两处 `:class` 绑定 `input-error`，uni-app H5 下 scoped 属性选择器落到 uni-input 外壳，非 placeholder 代偿误判。
- **toggle 假象处理合理**：QA 声明 login/verify 的 `causal.js` 手动 `classList.add` 因 scoped 样式 computed 不重算导致 `toggle.changed=false`，属方法学假象、不作判据；权威判据是 BEFORE/AFTER 前后对照。signin 因 `.code-input.input-error` 更具体，`toggle.changed=true`（with=`rgb(255,123,114)` / without=`rgba(42,53,71,0.55)` / readd=`rgb(255,123,114)`）。终审认可该判据选取。
- **verify/signin 范式不回退**：契约 I3/I4 正向守卫两页 `.input-error` / `.code-input.input-error` 的 `border-color:var(--bad)`；本轮 diff 未触这两页。
- **R107 语义保留**：终审读 login.vue 模板 34–59 行，两处 input 均保留 `v-aria-native`、`aria-label`、`:aria-invalid=!!errMsg`、`:aria-describedby=login-err`；口令输入用 `:password=!showPassword`（uni-app 布尔掩码，非明文缺陷）；契约 I2 守卫这些绑定，I1 守卫两处 input-error 绑定。QA 报告坐实 AFTER `aria-invalid` false→true。
- **token 锚点不漂移**：tokens.css:14–16 三版本锚点、:40 `--bad: #ff7b72` 原定义保留，契约 I5/I6 守卫。

## 5. 维度⑤ 独立门禁复跑（终审自建脚本 G1–G7 全 RC0）

- 终审自建 `.t353-gates.sh` 后台 job `bash-7700c1797cae47c2` 已 completed，输出尾 `T353_GATES_DONE`，逐项：
  - G1 r115LoginInputError 契约 **RC0**（12/12）
  - G2 r107FormErrorA11y 契约 **RC0**（13/13）
  - G3 login.test.ts **RC0**（7/7，含既有 `[Vue warn] Failed to resolve directive: aria-native` 告警，非本轮引入）
  - G4 全量 vitest **RC0**（245 passed | 1 skipped files / 2284 passed | 2 skipped tests）
  - G5 `vue-tsc --noEmit` **RC0**
  - G6 `npm run build:h5`（uni build）**RC0**
  - G7 `git diff --check` **RC0**（warning LF→CRLF 非错）
- Go TestNoInfra：本轮仅 miniapp 前端 CSS，不涉及 Go 服务端，不适用（QA 与终审一致标注）。

## 6. 维度⑥ 不变量卫生

- tokens.css 实测：`:14 --lyp-token-version: lyp-tokens-v1`、`:15 --lyp-r3-version: lyp-tokens-v3-r3`、`:16 --lyp-r6-version: lyp-tokens-r6`、`:40 --bad: #ff7b72` 全部在。
- 三业务页零 `--r115-`：终审 `ops_grep` 对 login.vue / verify.vue / signin.vue 各自 matched=0（唯一命中在契约自身断言段，属预期）。
- `.gitignore` 704–707 行含 R115 四行（round115-a-visual / round115-b-play / round115-login-input-error / round115-login-input-error-postdeploy 的 data/），`git check-ignore -v` 命中。
- HEAD `33830cbf…` 未变；非 ?? 项仅 `M .gitignore` + `M laiyipao/miniapp/src/pages/login/login.vue`（预期实施）。auth 五路径终审复测全 ABSENT：`.env`、`laiyipao/admin/.env.local.keys`、`laiyipao/deploy/.local.keys`、`laiyipao/server/.local.keys`、`laiyipao/miniapp/.env.local`。

## 7. 问题分级（全部 low，不阻断）

- L1 后端 8080 未起，三页错误态全经 init-script 合成 mock 触发；占位令牌 `r115-qa-placeholder-token` 仅 localStorage 内存注入，零真值入库。
- L2 `causal.js` toggle 假象（详见 §4），login/verify 不作判据，已由 BEFORE/AFTER 前后对照替代。
- L3 `aria-describedby` 静态绑定恒指错误节点 id，无错误态仍存在属源码设计与 R107 同口径，`removeAttribute` 分支在本项目四 input 不触发。
- L4 signin 错误文本 `id=signin-redeem-err` 为 `role=status`、`color=rgb(194,204,214)`（非红字）——R115 只补输入框红框，红字不在本轮范围。
- L5 改前基线引用 recon（t348/t349），未重做 A/B 注入旧 CSS；verify/signin 本轮未改，仅静态与真浏览器回归确认不回退。
- L6 signin 错误态靠 mock `/redeem` 返回 HTTP500 + error.message 走 client.ts reject 路径触发，非真实运营后端响应。
- L7 终审亲读 signin-1280 图首屏「NaN%」周进度为合成 mock 缺字段产物，非本轮 CSS 改动引入，属 QA 合成数据边界。
- L8 全量 vitest 含 2 skipped tests、`login.test.ts` 含既有 aria-native resolve 告警，均为仓库既有状态，非本轮引入。

## 8. 放行裁定

- 六维全绿、无 blocker/high/medium。RED→GREEN 真实且缺口唯一，diff 精确吻合 SPEC，QA 证据独立重算 MATCH/UNIQUE 且亲读合格，关键边界一手核实成立，门禁全 RC0，不变量无漂移。
- **同意 R115 分批发布（第五批）**。8 条 low 作为后续可选清理项留档，不构成放行障碍。

## 9. Hygiene

- 终审只写本报告；临时门禁脚本 `.t353-gates.sh` / `.t353-gates.out` 于收尾删除。
- 报告内无密钥、token 真值、真实域名/IP、个人路径；仅含 sha256、仓库相对路径、行号与占位令牌名。
- 实测命令：`git rev-parse HEAD`、`git status --porcelain`、`git diff -- login.vue`、`git check-ignore -v`、`sha256sum r115-*.png`、`npx vitest run …`（契约 GREEN + G1–G4）、自建 `.t353-gates.sh`（G1–G7）、`ops_grep` 三页零 --r115-、auth 五路径存在性探测、两张截图 `read_image`。
