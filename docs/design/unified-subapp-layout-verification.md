# 五端子应用内部统一布局与集成验收报告（t8 最终结论）

- 验收任务：t8「复测 B1–B3 并收口内部布局统一验收」（前置 t6 失败 + t7 修复）
- 验收日期：2026-12-30
- 验收环境：Windows 工作树 `.agents/worktrees/dsh-1eef7838-4170`，Node.js v24.20.0，Playwright Chromium（1440×900，headless，dark/light）
- 设计契约：`docs/design/unified-subapp-layout-contract.md` §2.2、§6.1–6.3
- 统一入口：`http://127.0.0.1:5170`

## 1. 最终结论

**PASS**。t6 的 3 项阻塞（B1 共享适配器越界、B2 OA 登录卡 372px、B3 OA 控件 48px）经 t7 修复后，在真实浏览器 1440×900 dark/light 下全部复测通过；全量硬守卫与五端构建/测试 30/30 exit=0；30 张 dark/light 真实截图与几何量测已按修复后代码重新采集。队长可重部署测试服并交用户确认。

## 2. B1–B3 定向复测

| 阻塞 | 修复后状态 | 实测证据 |
| --- | --- | --- |
| B1 共享适配器越界 | **PASS** | `node packages/shared-pc-theme/scripts/check-all.mjs` exit=0：`check-whitelist` 15 CSS/12 JS 通过、`check-tokens` 150 唯一键与暗亮各 65 键通过、`check-contrast` 54 项最低 3.43:1 通过、`check-budget` 通过（OA 适配器 gzip 1510→323 B） |
| B2 OA 登录卡宽 420±2px | **PASS** | `tmp/t8-recheck.json`、`tmp/t6-final.json`：dark/light `.pct-login-card` 均 420×496、padding 32、radius 16、实底（dark `rgb(17,22,35)` / light `rgb(255,255,255)`）；`.login-wrapper` padding 0、max-width `min(420px,100%)` |
| B3 OA 控件高 40±2px | **PASS** | dark/light `.form-input` 均 40px（两条 354×40，min-height 40px）、`.login-btn` 40×354（min-height 40px）；`:root` 与 `.pct-ui` 的 `--pct-control-lg` 均 40px，与 lyp-admin、aug 一致 |

复测截图：`tmp/t8-shots/oa-login-dark.png`、`tmp/t8-shots/oa-login-light.png`；最终 30 张截图：`tmp/t6-final-shots/`，量测数据 `tmp/t6-final.json`，采集脚本 `tmp/t8-recheck.mjs`、`tmp/t6-final.mjs`。

## 3. 五端几何与视觉（修复后全量采集）

- 共享令牌五端一致：`--pct-topbar-h` 60、`--pct-sidebar-w` 240、`--pct-sidebar-collapsed-w` 64、`--pct-content-max` 1600、`--pct-space-4/6/10` 16/24/40、`--pct-control-sm/md/lg` 28/32/40、`--pct-row-compact/default/relaxed` 36/40/48、`--pct-radius-lg` 16。
- 嵌入态：三 PC 经 `#pct-topnav a[href="/apps/${id}"]` 导航，重复外壳隐藏并 inert，业务内容完整；aug 嵌入 `.pct-aug-content` padding `[16,20,20,20]`。
- 独立态：lyp-admin `.main` 与 aug `.pct-aug-content` padding `[24,24,40,24]`；OA 登录卡 420px/32px/16px 实底；lyp-admin `.pct-login__card` 420px/32px/16px 实底。
- H5：OA H5 `.pct-login-card` 448px、padding `[24,16,24,16]`、radius 16、实底、输入 44px、主按钮 ≥44px；lyp H5 `.card.pct-h5-login__card` 448px、padding `[24,16,24,16]`、外层 `.inp` 44px（注：内部 `uni-input-input` 文本行 16px，非控件高度）。
- 错误态：OA/lyp/aug 及 H5 `.pct-error-state` 宽 520px；lyp-admin 于 2026-12-30 按用户要求解除冲突：未知路径改为真实 404 页（`NotFoundView.vue`，500+ 字节点/按钮可达），不再静默重定向；`tests/router.test.ts` 同步更新。

## 4. 全量门禁（`pwsh -NoProfile -File tmp/t10-gates.ps1`）

`tmp/t10-logs/summary.txt`：`TOTAL=30 FAILED=0`，exit=0。

| 类别 | 结果 |
| --- | --- |
| 共享主题/主壳守卫 | `check-all` 全绿；负向探针 10/10；`check-shell` 22/22；`shell.test.mjs` 13/13 |
| oa4rust | test 2725/2725、test:a11y 5/5、test:mobile 1034/1034、typecheck / mobile typecheck / desktop typecheck、desktop build、两 H5 build 均 exit=0；OA `lint` 仍有既有 Biome 2.5.11 schema 与历史 docs 格式告警（20 处诊断头），`tmp/t8-oa-lint-check.mjs` 核验 25 个改动 OA 文件 **0 命中**，按验收口径不算阻塞 |
| laiyipao admin + H5 | admin test 1098/1100（2 skipped）、lint、type-check、size:check、build；miniapp test 3005/3007（2 skipped）、size:check、a11y:check、lint、type-check、build:h5 全 exit=0 |
| augmentor | test 766/766、lint、format:check、typecheck、build:check 全 exit=0 |

## 5. 环境备注（非阻塞）

- `pnpm --dir augmentor/web build:check` 内部执行 `npm run build`，未带 `VITE_BASE` 时会把本地 `augmentor/web/dist/index.html` 产物路径重置为 `/assets/...`，导致本地统一入口 `/augmentor/` 空白；`tmp/deploy-test.ps1` 已在构建前设置 `$env:VITE_BASE='/augmentor/'` 并在构建后清除，故测试服部署不受影响。本地复测截图前已用 `$env:VITE_BASE='/augmentor/'; pnpm --dir augmentor/web exec vite build` 恢复本地基线。

## 6. 测试服实际部署与现场复测（2026-12-30 补充）

### 6.1 部署级修复（现场浏览器发现）

| 问题 | 根因 | 修复 | 复测 |
| --- | --- | --- | --- |
| 主壳只渲染静态外壳（导航/卡片为 0，iframe=about:blank） | `shell.js` 以 `../shared-pc-theme/*` 导入共享主题包，nginx 无 `/shared-pc-theme/` location → 404 | nginx 增加 `location ^~ /shared-pc-theme/ { alias /usr/local/pct-shell/shared-pc-theme/; }`，发布脚本随主壳复制共享包并自检 `index.mjs`/`fx/loader.js` 200 | 修复后 nav=6、cards=11 |
| 主壳 HTML 被 Chrome 下载而非渲染 | location 内 `types {}` 缺 `text/html`，index.html 返回 `application/octet-stream` | 补齐 text/css/js/mjs/svg/json 等 types，HTML 返回 `text/html` | 页面正常打开 |
| lyp-admin 未知路径被静默重定向 `/admin/dashboard` | 既有硬守卫锁定 redirect | 按用户明确要求改为真实 404 路由与 `NotFoundView.vue`，同步更新 `laiyipao/admin/tests/router.test.ts` | 浏览器打开 `#/definitely/not/exist` 显示「页面不存在 · 来一炮 · 运营后台」+ 返回看板按钮 |
| OA H5 顶部导航条白底黑字，与暗色 GLASS 脱节 | `installMobilePctShell()` 在 `App.vue onLaunch` 注册 `uni.$on` 前 emit 首次主题事件，导航条被重置为白 | `pctShellH5.ts` 的 `emitLegacyTheme` 直接同步 `.uni-page-head` 内联色（与 App.vue NAV_BAR_COLORS 同值）；`index.html` 的 `<link rel="viewport">` 拼写修正为 `<meta name="viewport">` | OA H5 暗色导航条 `rgb(8,11,18)`、390px 下 `innerWidth=390` 无横向溢出 |
| 游戏 H5 独立态「返回主壳」按钮压住右上资源栏 | 按钮 `position: fixed; top:12px; right:12px` 与 topbar 资源 pill 重叠 | `pct-h5-layout.css` 将 `data-pct-embedded="false"` 时按钮移到右下角（bottom/right 16px），嵌入态仍隐藏 | 390px 下资源栏 4 个 pill 完整显示，按钮位于右下角 |

### 6.2 部署与现场验证结论

- `tmp/deploy-test.ps1` 全量部署通过：五个子端 + `/usr/local/pct-shell/` + nginx 片段 `/etc/nginx/conf.d/oa4rust/40-pct-shell.conf`；HTTPS 自检 6 个入口及 4 个关键静态资源全部 200。
- 真实浏览器经本机隧道访问测试服：主壳首页正常；OA 工作台 iframe 同步暗/亮主题（`data-pct-theme` 一致、状态文字「已同步 · 暗色/亮色」）；lyp-admin 登录页统一实底卡 + 品牌橙；augmentor 页面正常；两 H5 在 390px 移动宽度下无横向溢出；五端业务代码 0 JS 异常。
- 全量测试：`oa4rust/mobile` 146 文件 1034 passed；`laiyipao/miniapp` 345 passed|1 skipped、3005 passed|2 skipped；`laiyipao/admin` 1098 passed|2 skipped。
- 非阻塞：外部后端（OA API / 游戏服）未启动，页面出现预期连接失败提示；登录态后的业务页需后端启动后继续核对。
- 保留差异：laiyipao 品牌橙色（logo/主按钮/告警重试）按契约保留品牌语义，与 GLASS 蓝色体系不同；如需完全统一强调色需产品确认。
