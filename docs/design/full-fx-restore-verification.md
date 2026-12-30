# 五端满档特效与嵌入态恢复验收报告（t6）

- 验收任务：t6「五端全链路构建与真实浏览器视觉验收」（依赖 t1–t5）
- 验收日期：2026-12-30
- 验收环境：Windows 工作树 `.agents/worktrees/dsh-1eef7838-4170`，Node.js v24.20.0，Playwright 驱动本机 Chrome（headless）；PC 视口 1440×900，H5 各测 mobile 390×844（DPR 2）与 desktop 1440×900（DPR 1）
- 验收入口：本机预览 `node packages/pc-shell/server.mjs --preview`（`http://127.0.0.1:4173`），测的是按部署环境变量重建后的真实构建产物
- 探针与证据：`tmp/t6-acceptance.mjs`、`tmp/t6-acceptance.log`、`tmp/t6-acceptance.json`、`tmp/verify-full-fx-*.png`

## 1. 最终结论

**PASS**。真实浏览器全链路探针 **60/60 通过**：主壳无底部 Dock、无顶栏暂停按钮；三 PC 子应用嵌入态侧栏与顶栏均可见、可交互；五端（3 PC + 2 H5）均出现可见且逐帧变化的 Canvas 极光粒子、噪点纹理与场景增亮；laiyipao admin / H5 登录请求均发往同源新前缀并得到 JSON 错误响应且被 UI 正常消费；全链路 0 横向溢出、0 JS 异常。

## 2. 验收口径

对应用户四项反馈与队长补充的横切要求：

1. 主壳底部 Dock 彻底移除（无 `#pct-dock`、无其它底部固定条），顶栏不得出现暂停按钮（暂停仍仅保留键盘 `P` / 命令面板入口）。
2. 五端补回 v4 满档特效：Canvas 极光粒子（`#pct-atmos`）、噪点（`::after` + inline SVG `feTurbulence`）、场景增亮（`--pct-aurora-boost` / `--pct-h5-aurora-boost`）；主壳保留 View Transition 场景切换。
3. 三子应用嵌入态（`data-pct-embedded="true"`）侧栏 + 顶栏可见可用，不得再被 `inert` / `display:none` 隐藏。
4. laiyipao 登录 API 必须命中测试服同源代理路径（`/laiyipao-api/api/v1/admin/login`、`/laiyipao-api/api/v1/auth/login`），返回 JSON 而非旧 `/api/v1/...` 的 404 HTML。
5. 横切：五端 0 横向溢出、0 业务 JS 异常。

## 3. 全量构建与门禁（t1–t5 收口期间执行，全部通过）

| 范围 | 命令/结果 |
| --- | --- |
| 共享主题包 | `node scripts/build-css.mjs && node scripts/check-all.mjs` exit=0：白名单 17 CSS / 14 JS-TS、150 个 `--pct-*` 唯一键、对比度 54 项最低 3.43:1、budget 仅记录 |
| 主壳 | `check-shell` 24/24；`node --test` 13/13 |
| 共享包负向探针 | `node tmp/pct-negative-probes.mjs` 10/10 |
| oa4rust desktop | 单测 408 文件 2725 通过；typecheck、`pnpm --filter @oa4rust/desktop build` exit=0 |
| oa4rust mobile | 单测 146 文件 1034 通过；typecheck、`pnpm run build:h5` exit=0（含队长后续 `setNavigationBarColor` 修复后的重建） |
| laiyipao admin | 单测 98 文件 1103 通过 / 2 skipped；lint、type-check、build exit=0 |
| laiyipao miniapp | 单测 345 文件 3005 通过 / 2 skipped；lint、type-check、a11y-gate、build:h5 exit=0 |
| augmentor web | 单测 81 文件 766 通过；lint、format、typecheck、build:check exit=0 |

**构建环境注意（非代码缺陷）**：`augmentor/web/vite.config.ts:20` 的 `base` 默认 `/`，`tmp/t10-gates.ps1` 里裸跑 `pnpm --dir augmentor/web build:check` 会把 `dist/index.html` 重置成 `/assets/...`，在统一入口 `/augmentor/` 下必然全 404 白屏。`tmp/deploy-test.ps1:56-61` 在 `VITE_BASE=/augmentor/` 下构建并 `build:check`，实际部署不受影响；本地视觉验收前须用同一环境变量重建。`augmentor/web/src/services/api.ts:176` 由 `VITE_BASE` 自动推导 `/augmentor-api/api`。

## 4. 复现步骤

```powershell
# deploy-test.ps1 同款环境变量重建（验收前执行，确保 dist 与部署产物一致）
$env:VITE_API_BASE = '/laiyipao-api/api/v1'
pnpm --dir laiyipao/admin build:only
pnpm --dir laiyipao/miniapp build:h5
Remove-Item Env:VITE_API_BASE
$env:VITE_BASE = '/augmentor/'
pnpm --dir augmentor/web build
Remove-Item Env:VITE_BASE
pnpm --dir oa4rust/mobile build:h5

# 预览 + 全链路探针
node packages/pc-shell/server.mjs --preview        # 127.0.0.1:4173
node tmp/t6-acceptance.mjs                         # EXIT=0，60/60
```

说明：预览服务器只服务五个子应用 `dist`，**不代理后端**；因此探针用 Playwright `page.route` 给 PC 三端的登录态/布局接口打了最小桩（OA `who` + 路由页接口；laiyipao-admin `/api/v1/admin/me`、dashboard 等 + `localStorage.lyp_admin_token`；augmentor 数据/配置接口 + `localStorage.token`）。业务数据区出现「加载文件列表失败」「后端不可达」「无法连接服务器」等提示属于本地无后端的预期 UI 提示，不是 JS 异常；侧栏、顶栏与特效均独立于这些接口完成验证。真实后端联调与写操作不在本次范围。

## 5. 主壳验收（`tmp/verify-full-fx-shell.png`）

| 检查项 | 实测 |
| --- | --- |
| 底部 Dock | `dockCount=0`、`bottomBars=[]`；截图底部无任何固定 Dock |
| 顶栏暂停按钮 | 暂停按钮候选 `[]`（顶栏仅主题切换 `#pct-theme-toggle` 等原有控件）；暂停保留 `P` 快捷键与命令面板入口 |
| 顶栏 | `1440×60`，`display:flex`、visible |
| 主题切换 | 点击 `#pct-theme-toggle`：`dark → light → dark` 正常回切 |
| Canvas 极光粒子 | `#pct-atmos` 1 个，`1440×900` 可见；像素采样 1160 点非零 918、meanAlpha 11.644、签名 `1321103662`；间隔重采样 `motionChanged=true` |
| 噪点 | `.pct-aurora::after` opacity `0.045`、`mix-blend-mode:overlay`、背景为含 `feTurbulence` 的 SVG data URI |
| 场景增亮 | dark + scene `oa` → `--pct-aurora-boost=2.2`，`::before` 有效 opacity 0.484 |
| 溢出 / JS 异常 | `root=0`、`body=0`；JS errors `[]`、console errors `[]` |

## 6. 三 PC 子应用嵌入态（侧栏 + 顶栏 + 特效）

| 端 | 嵌入态侧栏/顶栏实测 | 交互实测 | 特效实测（dark） | 溢出/JS |
| --- | --- | --- | --- | --- |
| oa4rust | `data-pct-embedded=true`；侧栏 `.sidebar` `240×737`、25 个菜单项可见；顶栏 `.topbar` `(240,0) 1166×60`，折叠按钮 / 搜索框 / ⌘K / 通知 / 用户菜单均可见 | 点「我的待办」→ `/oa4rust/workbench/todo` 且 active=我的待办；折叠按钮使侧栏 `240→64`；嵌入态命令面板按 `AppShell.vue:400-402` 设计禁用（`paletteDisabledByDesign=true`） | `#pct-atmos` 1 个、`1406×737`、opacity 1；采样 1189 非零 829、meanAlpha 9.844、签名 `1236904461`、motionChanged=true；噪点 `.045` + SVG overlay，`::before` 0.484；boost `2.2`（scene=oa） | overflow 0；JS/console errors `[]` |
| laiyipao-admin | `data-pct-embedded=true`；侧栏 `.el-aside.sidebar` `240×737`、12 个导航项可见；顶栏 `.el-header.topbar` `1166×60`，命令面板触发器与登出按钮可见 | 点「用户管理」→ `#/admin/users` 且 active=用户管理；点顶栏 `.command-trigger` 打开 `.cmd-overlay` 且 `[role=dialog]` 可见 | `#pct-atmos` `1406×737`、opacity `0.659091`（=1.45/2.2）；采样 1189 非零 831、meanAlpha 8.479、签名 `1062197514`、motionChanged=true；噪点 `.045` + SVG overlay，`::before` 0.7975；boost `1.45`（scene=game） | overflow 0；JS/console errors `[]` |
| augmentor | `data-pct-embedded=true`；Sider `240×1860`、11 个菜单项可见；顶栏 `.ant-layout-header.pct-aug-header` `1166×60`，品牌「企业级 AI 训练数据平台」可见（该端顶栏实测无按钮，`topbar-controls-visible []`） | 点「数据增强」→ `/augmentor/augment` 且选中项=数据增强，顶栏品牌保持可见 | `#pct-atmos` `1406×737`、opacity `0.795455`（=1.75/2.2）；采样 1189 非零 828、meanAlpha 8.356、签名 `1137307360`、motionChanged=true；噪点 `.045` + SVG overlay，`::before` 0.7875；boost `1.75`（scene=ai） | overflow 0；JS/console errors `[]` |

三端 CSS 同源：`opacity:calc(var(--pct-aurora-boost)/2.2)` 与 `::before opacity:calc(var(--pct-aurora-opacity)*var(--pct-aurora-boost,1))` 均绑定 `:root[data-pct-theme]`（`packages/shared-pc-theme/fx/pct-fx.css`），因此三端 boost 与透明度数值互相自洽。

## 7. 两端 H5（mobile 390×844 DPR2 + desktop 1440×900 DPR1）

| 端 / 视口 | Canvas 实测 | 噪点 / 增亮 | 溢出 / JS |
| --- | --- | --- | --- |
| oa4rust-h5 mobile | `#pct-atmos` 1 个可见，显示 390×844、画布 780×1688（DPR 截断 ≤2）；opacity `0.555556`；采样 1218 非零 676、meanAlpha 1.723、签名 `532275360`、motionChanged=true | 本次 headless 默认亮色：`--pct-h5-aurora-boost=0.75`、opacity 0.555556；`.pct-h5-aurora::after` opacity `0.04`、含 `feTurbulence` SVG | innerWidth 390、overflow 0 / 0；pageErrors、rejections、consoleErrors 均 `[]` |
| oa4rust-h5 desktop | `1440×900`、opacity `0.555556`；采样 1160 非零 839、meanAlpha 2.256、签名 `509868524`、motionChanged=true | 同上（light、h5 boost 0.75、噪点 .04 + SVG） | innerWidth 1440、overflow 0 / 0；JS 0 |
| laiyipao-h5 mobile | `#pct-atmos` 1 个可见，390×844、画布 780×1688；opacity 1；采样 1218 非零 753、meanAlpha 7.402、签名 `1058527051`、motionChanged=true | dark：`--pct-h5-aurora-boost=1.35`、opacity 1；`.pct-h5-aurora::after` opacity `0.04`、含 `feTurbulence` SVG | innerWidth 390、overflow 0 / 0；JS 0 |
| laiyipao-h5 desktop | `1440×900`、opacity 1；采样 1160 非零 915、meanAlpha 9.741、签名 `1113359866`、motionChanged=true | 同上（dark、boost 1.35、噪点 .04 + SVG） | innerWidth 1440、overflow 0 / 0；JS 0 |

H5 截图均为未登录初始态：`tmp/verify-full-fx-oa4rust-h5.png`（OA 亮色登录页，极光/噪点叠层测量通过）、`tmp/verify-full-fx-laiyipao-h5.png`（headless 默认暗色首页，未打后端桩时显示连接失败提示，极光粒子可见）。H5 两端业务/登录路径另在 §8 验证。

补充：`packages/shared-pc-theme/fx/pct-h5-fx.css` 中 `:root[data-pct-theme]` 默认 `--pct-h5-aurora-boost:1.35`、light `.75`，`.pct-h5-aurora::after` 噪点 opacity `.04` 并带 `feTurbulence`；`.pct-atmos` opacity 同为 `calc(var(--pct-h5-aurora-boost)/1.35)`。主壳的流畅度守卫（`packages/pc-shell/shell.js` 长任务 >50ms 时 `setPctFxPaused(true)`）只暂停主壳自身 Canvas 的逐帧动画并以静态极光帧保持视觉，不影响子应用各自的 Canvas；探针实测五端 `motionChanged=true`。

## 8. laiyipao 登录 API 与错误消费

本地重建后（`VITE_API_BASE=/laiyipao-api/api/v1`）浏览器实测：

| 端 | 触发路径 | 请求 | 响应处理 |
| --- | --- | --- | --- |
| laiyipao admin | 登录页 `.pct-login__submit` 提交 | `POST /laiyipao-api/api/v1/admin/login`（JSON，字段为 username 与口令） | 桩返回 HTTP 401 `application/json` `{error:{code:'invalid_credentials',message:'probe: 用户名或口令不正确'}}` → UI 展示该 message，`uiHasBadJson=false`，未走旧 `/api/v1` |
| laiyipao H5 | 启动游客态 `POST /laiyipao-api/api/v1/auth/guest` 桩返回 403 `login_required` → `reLaunch` 至 `#/pages/login/login` | 登录页填写 `input[aria-label="用户名"]` / `input[aria-label="口令"]` 后提交 `POST /laiyipao-api/api/v1/auth/login`（JSON） | 新前缀、新路径命中；无旧路径请求 |

测试服（部署新产物前）HTTPS 实测：

| 路径 | 状态 | Content-Type | 首字符 |
| --- | --- | --- | --- |
| `POST /laiyipao-api/api/v1/admin/login` | 401 | `application/json; charset=utf-8` | `{` |
| `POST /laiyipao-api/api/v1/auth/login` | 401 | `application/json; charset=utf-8` | `{` |
| `POST /api/v1/admin/login`（旧） | 404 | `text/html` | `<` |

结论：测试服同源代理新前缀已就绪且返回 JSON（401 为未携带真实口令的预期响应）；旧 `/api/v1/...` 404 是 nginx 兼容层只反代到 `/api/v1/` 的既有事实，本次通过前端构建期 `VITE_API_BASE=/laiyipao-api/api/v1` 彻底使两端走新前缀。本地未注入该环境变量时 dist 仍会请求旧 `/api/v1`（`laiyipao/admin/src/api/client.ts:8` 的 `|| '/api/v1'` 兜底），因此最终部署必须走 `tmp/deploy-test.ps1` 的带环境变量构建（或确认已注入）。

## 9. 首轮 9 项失败复盘与处置

首轮 `tmp/t6-restore-verify.mjs` 为 27/36，通过日志与 DOM/网络取证逐项定位，均非本次业务回归：

1. **oa4rust / laiyipao-admin 侧栏与顶栏 4 项**：旧探针未登录、未桩 API，iframe 落在登录页。带 API 桩与 `lyp_admin_token` 后，两应用嵌入态侧栏/顶栏均可见可用（见 §6 实测）。
2. **augmentor 4 项 + `bodyTextLen=0`**：根因是本地 `dist` 用默认 `base:'/'` 构建，`/assets/*` 在 `/augmentor/` 下 404，React 从未挂载（页面 `body` 空、无 canvas、无主题同步）。按 `tmp/deploy-test.ps1` 的 `VITE_BASE=/augmentor/` 重建后，`index.html` 引用 `/augmentor/assets/*`，`build:check` 的 dist 校验通过，iframe 正常渲染侧栏 11 项 + 顶栏与特效。属于本地构建环境变量缺失，不是 t4 代码缺陷；验收脚本与门禁需沿用部署 env。
3. **oa4rust-h5 未处理 Promise 拒绝（1 项）**：`oa4rust/mobile/src/App.vue` 中 `uni.setNavigationBarColor(...)` 在 H5 返回 rejected Promise `{errMsg:'setNavigationBarColor:fail page not found'}`，同步 `try/catch` 无法捕获，每次载入产生 2 次 `unhandledrejection`（历史提交 `4ad1c127c` 遗留，非本次 diff 引入）。队长已在 t6 期间以 `Promise.resolve(...).catch(() => {})` 修复并重跑 mobile typecheck / build:h5；本报告复跑最新探针，oa4rust-h5 mobile 与 desktop 的 `pageErrors/rejections/consoleErrors` 均为 `[]`，五端 JS 异常清零。
4. **probe 自身误判 2 处**：① OA 嵌入态命令面板按 `oa4rust/frontend/packages/ui/src/components/AppShell.vue:400-402` 明确禁用，旧探针误把「命令面板未弹出」当失败，已改为验证导航 + 折叠按钮可用并记录 `paletteDisabledByDesign=true`；② laiyipao H5 登录页原生输入框没有 `placeholder` 属性而用 `aria-label="用户名"/"口令"`，探针改用 aria-label 定位后命中，提交请求成功。

## 10. 证据清单（均在 `tmp/`，gitignored 不入库）

- 探针源码：`tmp/t6-acceptance.mjs`（最终 60 项）；辅助取证：`tmp/t6-embedded-probe.mjs`、`tmp/t6-dom-dump.mjs`、`tmp/t6-h5-login-dom.mjs`
- 原始输出：`tmp/t6-acceptance.log`（62 行，逐项 PASS 与实测数值）、`tmp/t6-acceptance.json`（完整结构）、`tmp/t6-embedded-probe.json`、`tmp/t6-dom-dump.txt`
- 截图：`tmp/verify-full-fx-shell.png`、`tmp/verify-full-fx-oa4rust.png`、`tmp/verify-full-fx-laiyipao-admin.png`、`tmp/verify-full-fx-augmentor.png`、`tmp/verify-full-fx-oa4rust-h5.png`、`tmp/verify-full-fx-laiyipao-h5.png`
- 全量门禁日志：`tmp/t6-aug-test.log`、`tmp/t6-aug-lint.log`、`tmp/t6-aug-format.log`、`tmp/t6-aug-type.log`、`tmp/t6-aug-build.log`、`tmp/t6-oa-desktop-build.log`、`tmp/t6-oa-h5-build.log`、`tmp/t6-lyp-admin-build.log`、`tmp/t6-lyp-h5-build.log`、`tmp/t6-aug-subpath-build.log`、`tmp/t6-aug-subpath-check.log`

## 11. 测试服部署后复测

截至本报告落盘，测试服仍为部署前旧产物，已完成 §8 的 HTTPS API 预检（新前缀 401 JSON / 旧前缀 404 HTML）。队长提交推送并执行部署后，将在测试服现场复测主壳、三子应用嵌入态、两端 H5 与登录 API，并把结果追加到本报告与 t6 补充证据（`evidence_note`）。
