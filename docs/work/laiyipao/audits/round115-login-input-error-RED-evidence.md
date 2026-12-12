# R115 RED 证据：登录错误态输入框红框契约

## 运行信息

- 命令：cd laiyipao/miniapp && npx vitest run src/styles/r115LoginInputError.contract.test.ts --reporter=verbose
- 环境：vitest 4.1.12，D:/WORKSPACE/fakeToys/.agents/worktrees/dsh-d0bc4721-3248/laiyipao/miniapp
- 结果：Test Files 1 failed (1)；Tests 4 failed | 8 passed (12)；Duration 约 250ms；VITEST_RC=1。
- 完整原始输出见同目录 RED-raw.log。

## 失败 it 逐条（Received 原文）

### G1 缺口：login scoped style 存在 .input-error 规则（当前为零条）
- 断言：expect(styleRule(login, '.input-error')).not.toBe('')
- Received：`AssertionError: scoped style 内无 .input-error 规则，模板 input-error 是死 class: expected '' not to be '' // Object.is equality`
- 定位：contract 第 73 行；根因——login.vue `<style scoped>` 内零条 .input-error 规则。

### G2 缺口：该规则含 border-color: var(--bad)
- 断言：expect(rule).toMatch(BORDER_BAD)
- Received：`AssertionError: 无 .input-error 规则可供检查: expected '' not to be '' // Object.is equality`
- 定位：contract 第 78 行；无规则可供检查，属同一真实缺口。

### G3 缺口：.input-error 规则位于 .inp 之后的同一 scoped style 内
- 断言：expect(err).toBeGreaterThan(-1)
- Received：`AssertionError: .input-error 规则不存在: expected -1 to be greater than -1`
- 定位：contract 第 86 行；.inp 锚点存在但 .input-error 索引为 -1。

### G4 缺口：错误框颜色走 --bad 令牌而非硬编码色值
- 断言：expect(rule).not.toBe('')（前置）
- Received：`AssertionError: 无 .input-error 规则可供检查: expected '' not to be '' // Object.is equality`
- 定位：contract 第 92 行；无规则时无法验色，属同一真实缺口。

## 通过的不变量（RED 期即全绿，8 条）

- I1 两处模板 input-error 绑定（username/password）保留 ✓
- I2 R107 语义绑定 aria-invalid/aria-describedby/v-aria-native 保留 ✓
- I3 verify.vue .input-error 范式不回退 ✓
- I4 signin.vue .code-input.input-error 范式不回退 ✓
- I5 tokens.css --bad: #ff7b72 原定义不变 ✓
- I6 tokens.css 版本三锚点不漂移 ✓
- I7 三页业务源码零 --r115- 标记 ✓
- I8 login .inp 原声明未被删改 ✓

## 复核要点

- 4 个失败全部指向 login.vue scoped style 缺 .input-error 规则这一真实缺口，无死变量、无假红、无 PARSE_ERROR。
- 修复后（scoped style `.inp` 之后补 `.input-error { border-color: var(--bad); }`）G1–G4 应全绿，I1–I8 保持绿。
- 首轮调试时 I1 曾因 BIND 常量少一个空格假红，已修正为逐字匹配 `:class="{ 'input-error': !!errMsg }"` 并复跑，最终版 I1 通过。
