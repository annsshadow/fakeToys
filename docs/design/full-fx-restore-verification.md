# 五端满档特效与嵌入态恢复验收报告（t6）

- 验收任务：t6「五端全链路构建与真实浏览器视觉验收」（依赖 t1–t5）
- 验收日期：2026-12-30
- 验收环境：Windows 工作树 `.agents/worktrees/dsh-1eef7838-4170`，Node.js v24.20.0，Playwright 驱动本机 Chrome（headless）；PC 视口 1440×900，H5 各测 mobile 390×844（DPR 2）与 desktop 1440×900（DPR 1）
- 验收入口：本机预览 `node packages/pc-shell/server.mjs --preview`（`http://127.0.0.1:4173`），测的是按部署环境变量重建后的真实构建产物
- 探针与证据：本地 `tmp/t6-acceptance.mjs`、`tmp/t6-acceptance.log`、`tmp/t6-acceptance.json`、`tmp/verify-full-fx-*.png`；测试服现场 `tmp/t6-live-acceptance.mjs`、`tmp/t6-live-acceptance.log`、`tmp/t6-live-acceptance.json`、`tmp/verify-full-fx-live-*.png`、`tmp/t6-live-route-probe.mjs`、`tmp/t6-live-route-probe.json`

## 1. 最终结论

**PASS**（本地预览与测试服现场均 **60/60 通过**）。主壳无底部 Dock、无顶栏暂停按钮；三 PC 子应用嵌入态侧栏与顶栏均可见、可交互；五端（3 PC + 2 H5）均出现可见且逐帧变化的 Canvas 极光粒子、噪点纹理与场景增亮；laiyipao admin / H5 登录请求均发往同源新前缀并得到 JSON 错误响应且被 UI 正常消费；全链路 0 横向溢出、0 JS 异常。

> **测试服基路径问题（已修复并复测通过）**：首次现场复测发现主壳挂在 `/pct-shell/` 下而壳内路由仍按根路径 `/apps/<id>` 生成/解析（刷新 404、深链落回工作台，详见 §11.3）。队长已修复并重新部署；修复后现场路由探针（三端点击/刷新/深链）与 60 项验收均通过，详见 §11.5。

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

### 11.1 现场接入方式

队长提交推送并部署完成后，通过本机 SSH 隧道（本地 `127.0.0.1:9443` → 测试服 `127.0.0.1:443`）与临时 HTTPS 代理（`127.0.0.1:8898`，在内存中读取测试服 `server_name` 并设置 Host，不打印真实域名/IP）用同一份 Playwright 探针访问测试服六入口。真实域名、IP 与凭据不写入本报告或仓库。现场 `tmp/t6-live-acceptance.mjs` 与本地探针逻辑一致，仅把主壳入口改为 `/pct-shell/`，三 PC 嵌入态改为从主壳顶栏点击 `data-app` 进入（因 `/apps/<id>` 直连 404，见 §11.3），并记录点击后的实际 URL。登录相关浏览器检查沿用请求桩以验证前端请求路径/请求体/JSON 错误 UI；真实服务端响应由独立的现场 HTTP 预检确认（见 11.2 末条）。

### 11.2 现场复测结果（测试服，60/60 PASS）

命令：`PCT_BASE=http://127.0.0.1:8898 node tmp/t6-live-acceptance.mjs` → `SUMMARY {"total":60,"passed":60,"failed":0,"failedNames":[]}`；六入口 HTTP 均 200，资产/共享包正常加载。

| 端 | 现场实测要点 |
| --- | --- |
| 主壳 `/pct-shell/` | `dockCount=0`、`bottomBars=[]`、`pauseBtns=[]`；顶栏 1440×60 可见；`#pct-atmos` 1440×900 可见，像素采样 1160 / 非零 919 / `meanAlpha=11.623` / `sig=1315959504`，`motionChanged=true`；`::after` opacity `.045` + inline SVG `feTurbulence` 噪点、`::before` `.484`；dark/scene=oa/boost `2.2`/opacity 1；root/body 横向溢出 0；JS 错误 0；主题 dark→light→dark 切换可用。 |
| oa4rust 嵌入态（frame `/oa4rust/workbench/today`） | `embedded=true`；侧栏 `.sidebar` 240×737、`navCount=25`；顶栏 `.topbar` 1166×60、5 个控件可见；canvas 1406×737 opacity 1，采样 1189 / 非零 826 / `meanAlpha=9.982` / `motionChanged=true`；噪点 `.045`；boost `2.2`/scene=oa；溢出 0；点「我的待办」→ `/oa4rust/workbench/todo` 且高亮「我的待办」，侧栏折叠 240→64；命令面板按设计禁用（`paletteDisabledByDesign=true`）；JS/console 0。 |
| laiyipao-admin 嵌入态（frame `/laiyipao-admin/#/admin/dashboard`） | `embedded=true`；侧栏 `.el-aside.sidebar` 240×737、`navCount=12`；顶栏 `.el-header.topbar` 1166×60、2 个控件可见；canvas opacity `.659091`，采样 1189 / 非零 828 / `meanAlpha=8.384` / `motionChanged=true`；噪点 `.045`；boost `1.45`/scene=game；溢出 0；导航 `#/admin/users` 高亮「用户管理」、命令面板可见；JS/console 0。 |
| augmentor 嵌入态（frame `/augmentor/`） | `embedded=true`；Sider 240×1860、`navCount=11`；顶栏 1166×60 可见（品牌「企业级 AI 训练数据平台」，无按钮）；canvas opacity `.795455`，采样 1189 / 非零 823 / `meanAlpha=8.29` / `motionChanged=true`；噪点 `.045`；boost `1.75`/scene=ai；溢出 0；点「数据增强」→ `/augmentor/augment` 高亮「数据增强」；JS/console 0。 |
| oa4rust-h5（mobile 390×844 / desktop 1440×900） | 两端 canvas 可见且逐帧变化（mobile 780×1688，采样 1218 / 非零 670 / `meanAlpha=1.768`；desktop 采样 1160 / 非零 840 / `meanAlpha=2.239`；均 `motionChanged=true`）；噪点 `.04` + SVG；light 场景 h5boost `.75`、opacity `.555556`；溢出 0；JS 错误/rejection 0。 |
| laiyipao-h5（mobile 390×844 / desktop 1440×900） | 两端 canvas 可见且逐帧变化（mobile 780×1688，采样 1218 / 非零 758 / `meanAlpha=7.431`；desktop 采样 1160 / 非零 915 / `meanAlpha=9.769`；均 `motionChanged=true`）；噪点 `.04` + SVG；dark 场景 h5boost `1.35`、opacity 1；溢出 0；JS 错误/rejection 0。 |

- **登录请求**：浏览器内 admin 登录提交 `POST /laiyipao-api/api/v1/admin/login`（body 含 `username` 与口令字段），桩返回 401 JSON 时 UI 显示「probe: 用户名或口令不正确」且无 bad JSON 提示；H5 登录提交 `POST /laiyipao-api/api/v1/auth/login`（同上）。
- **测试服真实响应预检**：`POST /laiyipao-api/api/v1/admin/login`（空 JSON）→ `401 application/json`、首字符 `{`；`POST /laiyipao-api/api/v1/auth/login` → `400 application/json`、首字符 `{`；旧兼容路径 `POST /api/v1/admin/login` → `401 application/json`、首字符 `{`，不再返回 404 HTML。

### 11.3 现场补充发现：主壳 `/pct-shell/` 基路径下深链与刷新失效（已修复）

> **状态更新（2026-12-30）**：队长已在 `packages/pc-shell` 增加 base 感知（`normalizeBase`、`SHELL_BASE`）并重新部署；修复后复测全部通过，见 §11.5。以下为修复前现象、根因与修复方向留档，修复前证据归档于 `tmp/t6-live-route-probe.before-fix.json`。

**现象（已在测试服真实浏览器复现，`tmp/t6-live-route-probe.mjs` / `.json`）**：

1. 打开 `GET /pct-shell/` → 200，主壳工作台正常（`navCount=6`，`activeNav=workbench`）。
2. 在主壳点击顶栏 augmentor → SPA 内正常挂载 iframe `/augmentor/`（`activeNav=augmentor`），但地址栏变为 `/apps/augmentor`（丢失 `/pct-shell/` 前缀）。此时执行页面刷新 `page.reload()` → **404**（`text/html`，页面文本 `404 Not Found nginx/1.30.7`，主壳与 iframe 均不存在）。点击 oa4rust、laiyipao-admin 后地址栏同样分别为 `/apps/oa4rust`、`/apps/laiyipao-admin`。
3. 直接访问 `GET /apps/oa4rust` → **404**（nginx，`text/html`）。
4. 直接访问 `GET /pct-shell/apps/oa4rust` 或 `GET /pct-shell/apps/augmentor` → 200 返回主壳 HTML，但 `activeNav=workbench`（仍停留在工作台，深链子应用未打开）。

**根因（部署基路径与壳内路由不匹配）**：

- `packages/pc-shell/core.mjs:19-93` 的 `APP_ROUTES` 把子应用路由写为根路径 `/apps/oa4rust`、`/apps/laiyipao-admin`、`/apps/augmentor` 等；`parseShellRoute`（`packages/pc-shell/core.mjs:110-117`）仅按 `item.route === normalized` 精确匹配，不剥离部署前缀；`buildShellHref`（`packages/pc-shell/core.mjs:119-127`）直接返回 `${app.route}?path=...`；`packages/pc-shell/shell.js:437` 调 `buildShellHref`，`:454-456` 用 `history.pushState` 写入 `/apps/<id>`。
- 部署脚本 `tmp/deploy-test.ps1:96-120` 把主壳放到 nginx `/pct-shell/` 的 alias 下，只把 HTML 中 `href|src="/` 改写为 `/pct-shell/`，并配置 `try_files $uri $uri/ /pct-shell/index.html`；壳内 JS 运行时生成/解析的 `/apps/<id>` 没有被任何 nginx location 承接（`/apps/...` 落到默认站点 404），且 `/pct-shell/apps/<id>` 虽回退到主壳 HTML，但 `parseShellRoute` 识别不了带前缀路径，退回 `APP_ROUTES[0]`（workbench）。

**影响范围**：测试服主壳的 SPA 内切换、三子应用嵌入态、五端特效与登录均正常（11.2 的 60 项全过）；但进入任一子应用后刷新/收藏/分享链接会 404，带 `/pct-shell/apps/<id>` 的深链会静默回到工作台。属于测试服部署可用性缺陷，不影响本地根路径预览（`server.mjs --preview` 挂在 `/`，`/apps/<id>` 由主壳 HTML 回退承接）。

**建议修复方向（QA 未改业务代码，由队长/开发决定并执行）**：让主壳路由 base 可配置或从部署路径推导（例如以 `/pct-shell/` 为 base：`parseShellRoute` 先剥离 base，`buildShellHref`/`buildTopLevelHref` 的壳内路由补上 base，`APP_ROUTES.route` 或匹配逻辑同步支持带前缀），并同步调整单测；或在 nginx 增加 `/apps/` 到主壳的 location 并把 base 设为 `/`（需评估与现有站点根路径冲突）。修复并重新部署后，复跑 `tmp/t6-live-route-probe.mjs`（预期：点击后 URL 保持 `/pct-shell/apps/<id>`、刷新 200 且停留在同一子应用；`/pct-shell/apps/oa4rust` 直链打开对应子应用）以及 `tmp/t6-live-acceptance.mjs`（60/60）。

### 11.4 现场证据

- `tmp/t6-live-acceptance.log`（61 行：60 PASS + SUMMARY）、`tmp/t6-live-acceptance.json`
- 路由修复前归档：`tmp/t6-live-acceptance.before-route-fix.log`、`tmp/t6-live-acceptance.before-route-fix.json`、`tmp/t6-live-route-probe.before-fix.json`
- 截图：`tmp/verify-full-fx-live-shell.png`、`tmp/verify-full-fx-live-oa4rust.png`、`tmp/verify-full-fx-live-laiyipao-admin.png`、`tmp/verify-full-fx-live-augmentor.png`、`tmp/verify-full-fx-live-oa4rust-h5.png`、`tmp/verify-full-fx-live-laiyipao-h5.png`
- 路由探针（修复后 v2，含三端点击+刷新+深链）：`tmp/t6-live-route-probe.mjs`、`tmp/t6-live-route-probe.json`、`tmp/t6-live-route-probe.log`
- 上述 `tmp/` 证据均 gitignored，不入库；本报告只记录 loopback 代理地址与相对路径，不含测试服真实域名/IP/凭据。

### 11.5 子路径路由修复后复测（2026-12-30，PASS）

**部署确认**：重新部署后经现场代理确认 `/pct-shell/` 返回 200，线上 `/pct-shell/core.mjs` 已含 `normalizeBase`，`/pct-shell/shell.js` 已含 `SHELL_BASE`（`new URL('.', import.meta.url).pathname` 推导）；主壳仍由 `/pct-shell/` 入口加载。

**路由探针 v2**（`node tmp/t6-live-route-probe.mjs`，EXIT=0，`summary.allPass=true`；结果见 `tmp/t6-live-route-probe.json`）：

| 场景 | 实测结果 |
| --- | --- |
| 入口 `/pct-shell/` | 200，标题「统一 GLASS 主壳 · 五端工作台」，`activeNav=workbench`，`navCount=6`。 |
| 深链 `/pct-shell/apps/oa4rust` | 200，`activeNav=oa4rust`，iframe `src=/oa4rust/`，顶栏 6 项可见。 |
| 深链 `/pct-shell/apps/laiyipao-admin` | 200，`activeNav=laiyipao-admin`，iframe `src=/laiyipao-admin/`。 |
| 深链 `/pct-shell/apps/augmentor` | 200，`activeNav=augmentor`，iframe `src=/augmentor/`。 |
| 顶栏点击 oa4rust → 刷新 | 点击后 URL `…/pct-shell/apps/oa4rust`（保持前缀），`activeNav=oa4rust`、iframe `/oa4rust/`；刷新返回 **200**，URL 不变，`activeNav=oa4rust`、iframe 仍为 `/oa4rust/`、顶栏仍可见。 |
| 顶栏点击 laiyipao-admin → 刷新 | 点击后 URL `…/pct-shell/apps/laiyipao-admin`，`activeNav=laiyipao-admin`、iframe `/laiyipao-admin/`；刷新 **200**，URL/激活导航/iframe 均保持。 |
| 顶栏点击 augmentor → 刷新 | 点击后 URL `…/pct-shell/apps/augmentor`，`activeNav=augmentor`、iframe `/augmentor/`；刷新 **200**，URL/激活导航/iframe 均保持。 |
| 根路径 `/apps/oa4rust` | 仍为 404（壳已统一挂在 `/pct-shell/` 下，属预期；新地址为 `/pct-shell/apps/<id>`）。 |

**全量现场验收复跑**（`PCT_BASE=http://127.0.0.1:8898 node tmp/t6-live-acceptance.mjs`，EXIT=0）：`SUMMARY {"total":60,"passed":60,"failed":0,"failedNames":[]}`，六张现场截图已重新生成。三 PC 嵌入态记录的 `urlAfterNav` 现分别为 `…/pct-shell/apps/oa4rust`、`…/pct-shell/apps/laiyipao-admin`、`…/pct-shell/apps/augmentor`；主壳无 Dock/无暂停按钮、三子应用侧栏+顶栏可见可用、五端 Canvas 极光/噪点/场景增亮、0 横向溢出、0 JS 异常、laiyipao 登录 API 新前缀 JSON 与旧前缀兼容均保持通过。

**结论**：§11.3 记录的测试服子路径路由缺陷已关闭；修复未引入功能回归。测试服现场：五项功能验收 60/60 PASS，子应用点击后 URL 保持 `/pct-shell/apps/<id>`、刷新 200 且停留在对应应用，`/pct-shell/apps/oa4rust` 等深链正确命中对应子应用，`/pct-shell/` 为工作台。
