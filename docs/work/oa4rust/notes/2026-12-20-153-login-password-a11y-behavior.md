# 2026-12-20 LoginScreen.passwordA11y 断言收口（note 152 S 行）

- 任务：t841（attempt 2），note 152 重建清单 3 个最值得做 S 行之一
- 指定行文件：`packages/ui/src/components/LoginScreen.passwordA11y.contract.test.ts`（53 行 / 2 断言 / 0 变异，目标 LoginScreen.vue）
- 纪律：只改该族测试 + 本 note；未编辑 note 152/088/134；未碰 `.local.keys`；未 git 操作。

## 背景与判定

R209 登录页密码可见性按钮（eye-btn）无障碍契约：缺陷是 eye-btn 只有 emoji（👁/🙈），无 aria-label（无名按钮）、无 aria-pressed（无法得知密码显隐状态）。原测试 2 it 全是源码文本断言：`readFileSync(LoginScreen.vue)` → 正则提取 eye-btn 开标签 → `aria-label` 存在/非空/含中日英字符 + `:aria-pressed="showPassword"` 正则。

判定：**两条都改真渲染 DOM 行为断言**。aria-label / aria-pressed 都会渲染到 DOM，是可观察属性；真渲染断言比源码正则更贴近用户实际所见，且能验证按钮确实作用于密码框（源码断言做不到）。复用同目录 `LoginScreen.labelA11y.contract.test.ts` 的成熟范式：Vite `createServer` + `ssrLoadModule`（配置 `@oa4rust/sdk` alias）+ `createSSRApp` + `renderToString` + pinia，生成 host DOM 后断言属性——该范式避开 SDK/useSession/vue-router 依赖注入，且已验证在 vitest 下跑通（labelA11y 1 passed）。

## 改写后断言（2 独立 it，真渲染行为）

- ① `button.eye-btn` 的 `aria-label` 存在、非空（trim）、含 `[\u4e00-\u9fffA-Za-z]` 可读文字（非纯 emoji）。
- ② `button.eye-btn` 的 `aria-pressed` 初始为 `"false"`（SSR 下 `showPassword=false` 渲染出真值，证明是绑定而非静态文本），且同容器有 `input[type="password"]`（按钮作用于密码框）。

删除 `readFileSync`/`eyeButton()` 源码提取/`path`/`fileURLToPath`；不保留任何源码文本断言。

## 外部注入反证（改真实源文件 → 真渲染判红 → SHA256 还原）

源文件 `LoginScreen.vue` SHA256 基准 `EF06CE3F39B71CC33587CE788EEAB693EB0AC0E8FD87C25B5D21D8EF02369DBC`。

| 注入 | 变异 | 精确红 | SHA |
|---|---|---|---|
| no_label | `aria-label="显示或隐藏密码"` → `data-x="demo"` | ① | 还原一致 |
| no_pressed | `:aria-pressed="showPassword"` → `:data-x="showPassword"` | ② | 还原一致 |
| emoji_label | aria-label 值 → `👁`（纯 emoji） | ① | 还原一致 |

各 `EXIT=1`、精确红对应 it；`finally` 还原后 SHA 均等于基准。emoji_label 红① 证明"非纯 emoji"断言有效。

## 格式无关证明（只改空白/引号）

源码属性做等价格式变异（`class="eye-btn"` → `class='eye-btn' `、aria-label/aria-pressed 双引号改单引号），渲染语义不变：
- 3 个旧精确 needle 命中数 **0**（旧源码断言会红）
- 新 DOM 行为断言：`Tests 2 passed (2)`，`FORMAT_PROOF_EXIT=0`（全绿）
- 还原 SHA256 一致。

行为断言对格式变化天然不敏感——这是收口的核心价值：格式抖动不再误报，语义变化（删属性/改 emoji）仍精确判红。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/components/LoginScreen.passwordA11y.contract.test.ts`（2 it） | 2 passed，exit 0 |
| 3 组外部注入 + 格式无关 | 各 exit 1 / 格式证明 exit 0，SHA 还原一致 |
| `npm run typecheck`（packages/ui） | exit 0 |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

工作树核对：`git status --short` 仅目标测试文件 M + 新 note ??；`LoginScreen.vue` 源文件无残留（各注入 + 格式变异均已还原，SHA 一致）。

## 结论

指定行（note 152 S 行）的 2 条源码断言全部改为真渲染 DOM 行为断言：aria-label 可读文字 + aria-pressed 状态绑定 + 作用于密码框。3 组注入精确红 + SHA 还原、格式无关证明通过。本测试可作为 LoginScreen 家族（lifecycle/errorAnnouncement/performance）真渲染收口模板。
