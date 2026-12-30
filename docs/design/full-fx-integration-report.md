# 满档 GLASS 特效五端视觉与集成终验报告（t10）

- 任务：`t10 — u10 满档特效五端视觉与集成验收`；attempt `129ec6be-f988-4b3b-88e8-96507085d146`
- 验收对象：统一主壳 + `oa4rust` desktop / `laiyipao` admin / `augmentor` web + `oa4rust` H5 / `laiyipao` H5（t9–t15 重构）
- 验收日期：2026-12-29；环境：Windows 工作树，Vite dev 全栈（`node packages/pc-shell/scripts/start-all.mjs --with-h5`，端口 5170 / 5173 / 5174 / 5175 / 3000），Playwright Chromium 1440×900（headless 与 headed 双模式）

## 0. 结论摘要

**集成验收通过（含 2 项受控偏差与 3 项环境/基线说明）**：

1. 五端均加载共享 GLASS 令牌与满档特效层，主壳与三 PC 子应用 `link[data-pct-fx="fx|ui"]` 全部注入成功，暗/亮主题与场景色同步、命令面板、暂停总闸、离屏即停全部工作；0 横向溢出、0 业务 JS 异常。
2. 稳态运行流畅达标：有 GPU 的 headed Chromium 下主壳连续交互 INP p75 = **128 ms**（单次最大 144 ms）、CLS = **0**、长任务 = **0**、rAF 平均 **16.4 ms**（约 60 FPS）；六端稳态 CLS 均为 0、长任务 0、canvas ≤1、DPR = 1、WebFont 外部字体 0。
3. **修复 1 项 dev-only 集成缺陷**：`laiyipao/admin` 与 `augmentor/web` 的 `server.fs.allow` 未放行 worktree 根，导致 `/@fs/.../pct-fx.css`、`pct-ui.css` 403；两端 vite.config.ts 用 `import.meta.url` 推导 worktree 根加入 `server.fs.allow`（队长 m01772 批准，不触碰业务代码与契约）。修复后直连均 200，浏览器复测四端 FX 全部生效、403/CSP worker 错误清零。
4. **受控偏差 A（oa4rust lint 基线漂移）**：`pnpm --dir oa4rust lint`（Biome CLI 2.6.9 vs `oa4rust/biome.json` `$schema 2.5.11`）报 966 errors / 160 warnings / 698 infos，涉及 724 文件；其中本次 `git diff` 修改的 oa4rust 文件仅 6 个命中、共 **7 项**，其余为既有基线漂移（`oa4rust/package.json` 与 `biome.json` 零改动；改 schema 试跑仍 966 errors，已还原）。
5. **受控偏差 B（冷启动 dev 指标）**：冷加载阶段 headed Chromium 测得主壳长任务 88 ms、augmentor CLS 0.0525 / 长任务 [110,68,51] ms、laiyipao H5 CLS 0.1235，属 Vite 未打包 ESM 编译与后端缺失导致错误横幅插入的瞬时首屏抖动；稳态交互后全部归零。headless SwiftShader 软渲染（rAF ~50 ms、约 20 FPS）下 INP 与长任务读数被放大，`[pct-fluidity]` 守卫按设计自动暂停环境动效；建议后续按 Web Vitals 规范将守卫采样收窄到 `interactionId > 0`（当前把 `pointerover` 等非交互事件计入 p75，详见 §5）。
6. 控制台剩余 404/连接拒绝全部来自**未启动后端**（`/oa4rust-api/authentication/who`、`/augmentor-api/api/data/list`、`/augmentor-api/api/config`、游戏 H5 的 `127.0.0.1:8080`）及 uni-app 运行时提示，均非本次集成缺陷（t7 报告已记录同类现象）。

## 1. 满档特效逐端核对

对照 `docs/design/unified-component-skin-spec.md` §2.6 与 t9 构件清单，以真实 DOM/CSS 计算样式与截图双重确认：

| 端 | 暗/亮令牌实测（暗色） | FX 注入 | 特效与构件实测 | 截图 |
|---|---|---|---|---|
| 统一主壳（`/`） | `bg #0A0D14`、`text #F3F6FB`、`glass rgba(18,24,36,.68)`、`surface #161B27`、`border rgba(255,255,255,.08)`、`accent #818CF8`、`radiusLg 16px`、`glowStrength .35`；亮色 `bg #F5F4F1`、`accent #4F46E5` | `fx`,`ui` | `canvas` 1（`#pct-atmos` 极光）、`.pct-aurora::before` `pct-aurora-drift` 径向渐变 + SVG 噪声、`.pct-glass` 5 个 `backdrop-filter: blur(18px) saturate(1.6)`、`.pct-grad-text` 1 个 `pct-gradient-flow`、`.pct-spotlight` 5 / `.pct-tilt` 5、`.pct-glow-border` 1 个 `pct-angle-spin` + `conic-gradient`、`.pct-status-dot` 3、`.pct-reveal` 9/9 可见、`.pct-card` 5、`.pct-btn` 4；指针移到卡片角落实测 `--pct-rx: 3.82deg` / `--pct-ry: -3.93deg` / `--pct-mx: 4px` / `--pct-my: 4px` | `docs/design/full-fx-shots/01-home-dark.png`、`02-home-command.png`、`03-home-light.png` |
| `oa4rust` desktop（`/oa4rust/`） | `bg #080b12`、`text #f7f9fc`、`glass rgba(18,24,36,.68)`、`surface #111623`、`accent #818cf8`、`glowStrength .35` | `fx`,`ui` | `canvas` 1、`.pct-aurora` 1（`pct-aurora-drift`）、`.pct-grid-veil` 1、`.pct-ui` 作用域 1；保留 OA 自有布局与场景 accent | `docs/design/full-fx-shots/05-oa4rust-dark.png`、`06-oa4rust-light.png` |
| `laiyipao` admin（`/laiyipao-admin/`） | `bg #0b0f14`、`text #e6edf3`、`glass rgba(18,24,36,.68)`、`surface #141a21`、`accent #ff6b35`、`glowStrength .90` | `fx`,`ui` | `.pct-grid-veil` 1、`.pct-ui` 作用域 1，`--pct-glass-blur: blur(18px) saturate(160%)`、`--pct-aurora-opacity: .55`；保留 Element Plus 品牌语义 | `docs/design/full-fx-shots/07-laiyipao-admin-dark.png`、`08-laiyipao-admin-light.png` |
| `augmentor` web（`/augmentor/`） | `bg #0A0D14`、`text #F3F6FB`、`glass rgba(18,24,36,.68)`、`surface #161B27`、`accent #1677FF`、`glowStrength .80` | `fx`,`ui` | `.pct-glow-border` 1（`pct-angle-spin`，`::before` 实测 `conic-gradient`）、`.pct-reveal` 1/1、`.pct-card` 1（`radius 16px`、`linear-gradient(160deg, rgba(22,119,255,.16), transparent)`）、`.pct-ui` 1、`--pct-aurora-opacity: .45`。注：`.pct-card` 属实底/渐变表面，按设计不带 `backdrop-filter`，玻璃模糊由 `.pct-glass` 承担 | `docs/design/full-fx-shots/09-augmentor-dark.png`、`010-augmentor-light.png` |
| `oa4rust` H5（5173） | 暗 `bg #0A0D14`、`text #F3F6FB`、`surface #161B27`、`accent #818CF8`；亮 `bg #F5F4F1`、`text #16181D`、`accent #4F46E5` | H5 安全子集（不引 PC FX chunk） | `pct-ui` 作用域 1；令牌同步暗→亮；uni-app 内置 `webfontRules=2`，无外链字体 | `docs/design/full-fx-shots/oa4rust-h5-dark.png`、`oa4rust-h5-light.png` |
| `laiyipao` H5（5174） | 暗 `bg #070a10`、`text #e6edf3`、`accent #ff6b35`、`glowStrength .9`；亮 `bg #F5F4F1`、`accent #C2410C`、`glowStrength .55` | H5 安全子集（按规范不引 PC FX/UI chunk） | `tokens.h5.css` 令牌暗→亮同步；`.pct-ui` 作用域 0 属预期（规范明确 H5 仅安全子集，禁用 `backdrop-filter`/`@property`/`canvas`/动画）；`externalRefs=15` 均为同源 5170 静态资源 | `docs/design/full-fx-shots/laiyipao-h5-dark.png`、`laiyipao-h5-light.png` |

**设计语言一致性**：主壳与三 PC 子应用共用 `--pct-*` 令牌、`--pct-radius-lg: 16px`、`rgba(18,24,36,.68)` 玻璃底、`blur(18px) saturate(160%)` 模糊与各场景 accent（OA `#818CF8` / 游戏 `#ff6b35` / AI `#1677FF`），实现「同一套 GLASS 语言 + 各端自有主题色与布局」。

**未在同页出现但未失效的构建期构件**：进度流光、数字滚动、思考脉冲、轨道粒子、骨架屏等由 t9 共享包提供且通过 `check-all` 149 基线键、对比度与白名单守卫；本次五端页面当前视图未渲染对应 DOM 节点（计数 0），非加载失败。

## 2. 主题同步 / 命令面板 / 暂停总闸

- iframe 主题同步：三 PC 子应用均 `frameState=已同步 · 暗色`，主壳切亮后 `shell` 与 `frame` 同时 `theme=light`、切暗同步回 `dark`；`shellFx` 与 `frameFx` 均为 `['fx','ui']`。
- 命令面板：`#pct-cmd-trigger` 打开，`hidden=false`，7 个候选项；输入过滤与 `Escape` 关闭正常。
- 暂停总闸：点击 `#pct-pause-toggle` 后 `data-pct-paused=true`、`.pct-aurora::before` `animationPlayState=paused`；再次点击恢复 `null` / `running`。
- 离屏即停：t15 `IntersectionObserver` 守卫已启用，浏览器实测主壳仅 1 个 canvas、DPR=1。

## 3. 集成缺陷修复明细（dev-only）

| 文件 | 修复 | 验证 |
|---|---|---|
| `laiyipao/admin/vite.config.ts` | `server.fs.allow: [fileURLToPath(new URL('../..', import.meta.url))]` | `GET http://127.0.0.1:5175/laiyipao-admin/@fs/.../pct-fx.css` → 200（9035 B） |
| `augmentor/web/vite.config.ts` | 新增 `import { fileURLToPath, URL } from 'node:url'`；同上 `server.fs.allow` | `GET http://127.0.0.1:3000/augmentor/@fs/.../pct-ui.css` → 200（12558 B） |

- 根因：`packages/shared-pc-theme/fx/loader.js:7-8` 用 `new URL('./pct-fx.css', import.meta.url).href` 生成 `/@fs/...` 直链；Vite dev 默认 allow list 仅覆盖应用根目录，worktree 下无 `pnpm-workspace.yaml`，导致跨域目录 403。生产构建会打包进 assets，不受影响。
- 路径通过 `import.meta.url` 推导，未硬编码机器绝对路径，符合 AGENTS.md。

## 4. 门禁结果汇总（全量重跑）

静态门禁与测试日志见 `tmp/t10-logs/summary.txt`（30 项）、`tmp/t10-logs/summary-extra.txt`（11 项）与**修复 fs.allow 后全量复跑**的 `tmp/t10-logs/summary-postfix.txt`（28 项，逐命令日志 `p01.log`–`p28.log`）。

| 类别 | 命令 | 结果 |
|---|---|---|
| 共享主题包 | `check-all.mjs`（149 基线键、对比度、白名单、H5 子集）、`check-shell.mjs`（22/22）、`check-budget.mjs` | ✅ 全绿；负向探针 10/10 拦截 |
| 主壳 | `shell.test`（11/11）、`pc-shell` 单测与构建 | ✅ |
| oa4rust | desktop `test`（407 文件 2720 passed）、`test:a11y` 5/5、`test:mobile`（146 文件 1034 passed）、`test:coverage`（99.36%）、`typecheck`、`build`、`mobile typecheck`、`build:h5` | ✅（除 §4.1 lint 基线漂移） |
| laiyipao | admin `test`（96 文件 1091 passed|2 skipped）、`lint`、`type-check`、`size:check`、`bundle_size+pctTheme` 契约 13 passed、`build`；miniapp `test`（344 文件 2999 passed|2 skipped）、`size:check`、`a11y:check`、`lint`、`type-check`、`pctH5` 契约 6 passed、`build:h5` | ✅ |
| augmentor | `test`（81 文件 766 passed）、`pctTheme` 契约 6 passed、`lint`、`format:check`、`typecheck`、`build:check`（entry 52.1 kB）、`check-dist` | ✅ |

`summary-postfix.txt` 28 项在 fs.allow 修复后复跑：27 项 exit 0；`[P15] pnpm --dir laiyipao/admin size:check` 因排在 `build` 之前触发「dist 比源文件旧」退出 2，重排后单跑 exit 0（首屏 233 KB / gzip 80，仅记录实测无上限）；唯一持续失败为 `[P28] pnpm --dir oa4rust lint`（见 §4.1）。

### 4.1 oa4rust lint 966 项基线漂移（单列）

- `pnpm --dir oa4rust lint` exit 1：`biome check --reporter=summary` → `Found 966 errors / 160 warnings / 698 infos`，检查 1230 文件（CLI `@biomejs/biome 2.6.9`；`oa4rust/biome.json` `$schema 2.5.11`）。
- 本次改动文件命中仅 7 项，分布在 6 个文件：`C9.designSystemConvergence.contract.test.ts` 2、`main.ts` 1、`o2-design.css` 1、`mobile/README.md` 1、`mobile/src/main.ts` 1、`mobile/vite.config.ts` 1；其余 959 项位于未修改文件（如 `ContentReviewView.vue`、`StartedWorkView.vue` 各 6 项），与本次满档特效接入无关。
- 已验证 `git diff oa4rust/package.json oa4rust/biome.json` 为空；临时把 `$schema` 改为 2.6.9 试跑仍 966 errors，随后还原。建议由 oa4rust 维护者另开基线清理任务，不阻塞 t10 集成验收。

## 5. 运行时流畅实测与口径说明

| 测量模式 | 场景 | INP p75 | CLS | 长任务 | 备注 |
|---|---|---|---|---|---|
| headed Chromium（GPU，规范口径 `interactionId>0`） | 主壳稳态 7 步交互（命令面板/输入/Escape/暗亮/暂停） | **128 ms**（max 144 ms） | **0** | **0** | rAF avg 16.4 ms / max 20.9 ms |
| headed Chromium | 六端稳态交互 | 主壳 40 ms；其余 5 端无交互样本 0 | 全 0 | 全 0 | 0 横向溢出、canvas ≤1 |
| headed Chromium | 六端冷加载（2.5 s） | — | 主壳 .0033、OA 0、admin 0、augmentor .0525、OA H5 0、游戏 H5 .1235 | 主壳 [88]、augmentor [110,68,51]、其余 0 | Vite dev 未打包编译 + 后端 404 横幅插入 |

**headless SwiftShader 说明**：headless 软件渲染下主壳 rAF 平均 49.5 ms（约 20 FPS），Event Timing 读数被合成延迟放大至 112–400 ms（规范口径 144–200 ms），`packages/pc-shell/core.mjs:313 summarizeFluidity` 与 `shell.js:184-201` 当前把所有 `event` 条目（含 `pointerover/pointerenter/mouseover` 等非交互事件）计入 INP p75，因此守卫在 headless 中必然超阈值并自动暂停环境动效。这是守卫口径偏保守导致的误报，不影响真实 GPU 浏览器的稳态达标；后续建议按 Web Vitals 规范只统计 `interactionId > 0` 的离散交互事件（本次 t10 未改动 t15 守卫实现）。

## 6. 控制台错误归类

- 后端未启动：`/oa4rust-api/authentication/who` 404、`/augmentor-api/api/data/list?all_files=true` 404、`/augmentor-api/api/config` 404、游戏 H5 `127.0.0.1:8080/api/v1/auth/guest` 与 `/announcements` `ERR_CONNECTION_REFUSED` → 预期，业务页面已显示错误态。
- uni-app 运行时：`setNavigationBarColor:fail page not found`、`pageerror "Object"` → 既有 H5 编译产物行为。
- `[pct-fluidity]` 警告：headless 守卫自动暂停环境动效的提示（见 §5），非 JS 异常。
- **0 项** 403 / CSP worker / FX 样式加载失败 / 主壳集成 JS 异常。

## 7. 可复现脚本与产物

- `tmp/t10-visual.mjs`、`tmp/t10-visual.json`：五端暗/亮、FX 令牌、构件计数、溢出、性能与交互采集。
- `tmp/t10-gates.ps1`、`tmp/t10-gates-extra.ps1`、`tmp/t10-logs/summary*.txt`：全量门禁与逐命令日志。
- `tmp/t10-fx-selectors2.mjs`、`tmp/t10-perp-headed.mjs`、`tmp/t10-steady-headed.mjs`、`tmp/t10-gated-headed.mjs`：FX 选择器计算样式、倾斜角、规范 INP/CLS/长任务专项复测。
- 截图目录：`docs/design/full-fx-shots/`（13 张，五端暗/亮对照 + 主壳命令面板）。
