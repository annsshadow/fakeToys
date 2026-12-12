# R115 规范：登录表单错误态输入框红框（login input-error 死 class）

## §0 来源与命题

- 来源：t348 侦察报告 docs/laiyipao/recon/2026-11-29-010-round115-a-visual-recon.md（attempt 3fe7474f，队长独立核实源码）。
- 命题：login.vue 模板 :40/:54 绑定 `:class="{ 'input-error': !!errMsg }"`，但 login.vue 的 `<style scoped>`（:199-290）与全局 CSS 均无 `.input-error` 规则消费，错误态输入框无任何红色视觉反馈——死 class。
- 正面范式：verify.vue:592-595 `/* R83 校验失败输入框红框 */ .input-error { border-color: var(--bad); }`；signin.vue:675-678 `/* R82 兑换失败输入框红框 */ .code-input.input-error { border-color: var(--bad); }`。
- 真浏览器坐实（t348）：三视口 390/768/1280 login CSSOM `inputErrorRules=[]`，手动加 class 后样式 changed=false；verify 加 class 后 placeholder 由灰 rgb(150,160,173) 变红 rgb(255,123,114)=--bad。四条件全中。

## §1 唯一改点（逐字锁死）

- 文件：laiyipao/miniapp/src/pages/login/login.vue。
- 位置：`<style scoped>` 块内，现有 `.inp` 规则（:265-275，含 `border: 1rpx solid var(--border)`）之后，新增且仅新增一条规则，逐字为：
- `.input-error { border-color: var(--bad); }`
- 允许带一条注释说明本修复（照 verify.vue:592 格式，例如 `/* R115 登录错误态输入框红框，照 verify.vue R83 范式 */`）；不得改动 `.inp` 任何既有声明，不得新增其他选择器/属性/媒体查询。
- 该规则必须位于 login.vue 的 `<style scoped>` 内，不得写到全局 CSS 或模板内联 style。

## §2 明确保留（不在本轮范围）

- 模板 :40/:54 的 `:class="{ 'input-error': !!errMsg }"` 保留不动；:37-38/:51-52 的 R107 语义绑定 `:aria-invalid="!!errMsg"`、`:aria-describedby="'login-err'"` 及 `v-aria-native` 保留。
- :93 的错误文本 `color: var(--bad)` 与 `role="alert"` 保留不动。
- verify.vue:593-595 与 signin.vue:676-678 范式不回退；tokens.css:40 `--bad: #ff7b72` 及 :14-16 令牌三锚点不漂移。
- 业务 vue/令牌/既有契约零改动；任何业务文件零 `--r115-` 标记。

## §3 不变量清单（RED 期即须全绿）

1. login 两个错误态 input（v-model=username/password）的 input 开标签仍绑定 `input-error`/`errMsg` 与 R107 的 aria-invalid/aria-describedby/v-aria-native。
2. verify.vue 保留独立 `.input-error` 规则且含 `border-color: var(--bad)`；signin.vue 保留 `.code-input.input-error` 规则且含 `border-color: var(--bad)`。
3. tokens.css 保留三锚点 `--lyp-token-version: lyp-tokens-v1`、`--lyp-r3-version: lyp-tokens-v3-r3`、`--lyp-r6-version: lyp-tokens-r6` 与 `--bad: #ff7b72`。
4. 三页（login/verify/signin）零 `--r115-` 业务标记。

## §4 契约与 RED

- 契约：laiyipao/miniapp/src/styles/r115LoginInputError.contract.test.ts，真实 `fs.readFileSync` 读 login/verify/signin.vue 与 tokens.css；全部函数参数显式类型标注（避免 vue-tsc TS7006）；正则反斜杠用 `String.fromCharCode(92)` 单次拼接（禁双写反斜杠）；以唯一 class/v-model 锚点 + 块定位，不依赖行号。
- 缺口 4 条：① login scoped style 内存在 `.input-error` 规则；② 该规则含 `border-color: var(--bad)`；③ 规则位于 `.inp` 之后的 `<style scoped>` 内；④ 错误框颜色走 `--bad` 令牌而非硬编码色值或其他令牌。
- 不变量 8 条：两处模板 input-error 绑定保留、两处 R107 语义绑定保留、verify 范式、signin 范式、tokens `--bad`、tokens 三锚点、三页零 --r115-、.inp 既有声明未被删。
- 实跑 RED：12 it = 4 failed（G1–G4，全为缺失规则相关真实缺口）| 8 passed（I1–I8 全绿），无 PARSE_ERROR、无假红（先前 I1 误红因常量少一个空格，已修正后复跑）。
- RED 命令：`cd laiyipao/miniapp && npx vitest run src/styles/r115LoginInputError.contract.test.ts --reporter=verbose`；期望 exit=1，失败项全部为 login `.input-error` 规则缺失类，不变量全通过，无 PARSE_ERROR、无死变量。

## §5 实施与 QA 边界

- 实施轮只补 §1 一条规则；完成后契约须全绿。
- 真浏览器复查：实施后 login 错误态（真实失败登录或 init-script 合成错误态）输入框 border-color 须变为 rgb(255,123,114)；同时 verify/signin 范式不受影响。
- 与 R107 不重复：R107 只查 a11y 语义并明确记录「视觉已 OK」且只看 verify 页，未发现 login 死 class；本轮只补视觉红框，不改任何语义绑定。
- 与 R111 不重复：R111 是令牌真源缺失（--accent-ink），本轮消费的 `--bad` 已在 tokens.css:40 定义，非令牌缺失。

## §6 交付物

- docs/laiyipao/specs/round115-login-input-error/SPEC.md（本文件）
- docs/laiyipao/specs/round115-login-input-error/2026-11-28-001-red-evidence.md
- docs/laiyipao/specs/round115-login-input-error/RED-raw.log
- laiyipao/miniapp/src/styles/r115LoginInputError.contract.test.ts
