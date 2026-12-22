# 2026-12-20 R489 Personal 密码错误态 A11y 契约行为化（t723）

## 来源与范围

- 来源：note 088:77 / note 110 §3 的 P0 族 `apps/desktop/src/views/R489.personalErrorA11y.contract.test.ts`（12 条，对象 Personal.vue）。
- 原契约是纯源码文本断言（node 环境 readFileSync + `data-oa-field-error` 正则 + 一串 `toContain`）。
- t723：同文件改写为 jsdom 真挂载行为断言，不新增测试文件。产品代码零改动。

## 断言映射（原 12 条源码断言 → 5 个行为 it）

| 原源码断言 | 新行为断言 / 处理 |
|---|---|
| 核心：pwdError 错误 div 带 `data-oa-field-error` 纳入全局增强器 | 真挂载 Personal.vue + 安装**真实** `installFormErrorA11y` → 空密码提交触发 `pwdError='请填写完整密码'` → 断言错误 div 补 `role=alert`+稳定 id、三密码框补 `aria-invalid=true`+`aria-describedby` 含错误 id。去掉标记增强器不介入→红 |
| 错误 div 的 v-if/class/插值文本保留 | 行为覆盖：错误 div 渲染 + `.error-msg` DOM 语义 + 错误文本 `请填写完整密码` 回显 |
| savePassword 校验文案「请填写完整密码」「两次密码不一致」 | 行为覆盖：空密码提交回显「请填写完整密码」；填旧/新密码但 confirm 不匹配回显「两次密码不一致」 |
| 三密码框 autocomplete（current/new×2）、v-model、data-testid | DOM 属性值断言：三框 `autocomplete` 真值 + 填值后 input.value 保持 + `[data-testid=personal-password]` 存在 |
| 保存按钮 class/disabled、error-msg 样式 | 保存按钮：deferred mutation 在途时 `button[type=submit]` 文本变「保存中...」且 disabled=true、放通后 disabled=false（行为化）。`.error-msg` scoped CSS 规则文本 → **保留 1 条文本断言**（jsdom 不解析 scoped CSS 内容、样式值非 DOM 语义，不可行为化），note 内注明理由 |

可证伪性：本文件无内置 mutate 反证元测试，覆盖者=外部注入证明（见下）。

Harness 沿用 `R506.personalProfileEdit.contract.test.ts` 的成熟 Personal.vue mock（api / toast / localPrompt / useSession / useQuery / useMutation / useQueryClient），额外不 mock `formErrorA11y`（用真实增强器）。`useMutation.mutate` 实现为执行 mutationFn + onSuccess/onError/onSettled 回调，支撑成功路径清空 pwdError 的复位断言。

## 注入证明（外部，SHA 还原一致）

`Personal.vue` SHA256 前后均 `2640782E2398D7765F7547F16FEB5C862EB81D3F31AA02AF7311B8ED8AE3E886`。

| 注入 | 期望 | 实测 |
|---|---|---|
| 去掉密码错误 div 的 `data-oa-field-error`（只改 pwdError 那行，不动 profileError） | 依赖标记的用例精确红 | 3 个用例红（核心 + 复位 + 三密码框语义，均经 `errorDiv()` 选择器取标记 div）、2 个不依赖标记绿（保存按钮 disabled + CSS 文本），EXIT=1 |
| `pwdError.value = '请填写完整密码'` → `'请补全密码'` | 只红核心用例文案断言 | 仅核心用例红（expect 文案含「请填写完整密码」失败），其余 4 个绿，EXIT=1 |

## 格式无关证明

只改格式不改语义：`class="error-msg"` → 单引号 `class='error-msg'`（Vue 模板等价，DOM class 不变）。

- 旧 needle `class="error-msg"`：改前 True → 改后 False（旧源码文本断言会红）；
- 新行为断言：5 passed / 5，EXIT=0（绿）；
- SHA 还原一致。

## 门禁

| 命令 | 结果 |
|---|---|
| `vitest run .../R489.personalErrorA11y.contract.test.ts`（改后） | 5 passed (5)，EXIT=0 |
| `pnpm typecheck`（7 workspace） | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | 失效 0，EXIT=0 |

未跑全量（按任务要求）。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/views/R489.personalErrorA11y.contract.test.ts`（同文件改写为行为断言）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该族一行，标 t723）
- 本 note。

产品代码零改动；未 git add/commit/push，未碰 `.local.keys`。
