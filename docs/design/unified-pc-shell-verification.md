# 统一 PC 主壳（pct-shell）全链路集成验收报告

- 验收任务：t7「五端统一入口全链路构建与集成验收」
- 验收日期：2026-12-29
- 验收环境：Windows 工作树 `.agents/worktrees/dsh-1eef7838-4170`，Node.js v24.20.0，Playwright Chromium（1440×900，headless）
- 统一入口：`http://127.0.0.1:5170`（`node packages/pc-shell/scripts/start-all.mjs --with-h5`）

## 1. 验收范围与结论

| 项目 | 范围 | 结论 |
| --- | --- | --- |
| 统一主壳 | `packages/pc-shell`：单入口、五端路由、暗亮/场景切换、命令面板、同源 iframe 挂载与 postMessage 同步、嵌入被拒退化顶层同源导航、dev/preview 代理 | 通过（19/19 静态门禁，10/10 单元测试） |
| OA 工作台 | `oa4rust/frontend`（`/oa4rust/`）iframe 挂载 | 通过 |
| 游戏后台 | `laiyipao/admin`（`/laiyipao-admin/`）iframe 挂载 | 通过 |
| AI 编辑台 | `augmentor/web`（`/augmentor/`）iframe 挂载 | 通过 |
| OA H5 | `oa4rust/mobile` H5（`/oa4rust-h5/`）顶层同源导航 | 通过 |
| 游戏 H5 | `laiyipao/miniapp` H5（`/laiyipao-h5/`）顶层同源导航 | 通过 |
| 共享主题包 | `packages/shared-pc-theme` 白名单/令牌/对比度/体积记录 | 通过 |

五端均呈现统一 GLASS 视觉（暗色基色 `#0A0D14`、主文本 `#F3F6FB`、玻璃 `rgba(18,24,36,.68)`），主壳仅 1 个 Canvas 背景且无横向溢出；三 PC 子应用 iframe 与主壳暗亮主题双向同步；命令面板可搜索 7 个命令项。

## 2. 构建与门禁命令结果

| 命令 | 结果 |
| --- | --- |
| `pnpm --dir oa4rust/frontend run build` | 通过（Vite 桌面端产物） |
| `pnpm --dir oa4rust/mobile run build:h5` | 通过（uni-app H5 产物 `dist/build/h5`） |
| `pnpm --dir laiyipao/admin run build` | 通过（`vue-tsc` + Vite） |
| `pnpm --dir laiyipao/miniapp run build:h5` | 通过（uni-app H5 产物） |
| `pnpm --dir augmentor/web run build:check` | 通过（入口 49.6 kB ≤ 50 kB；11 页 chunk ≤ 100 kB；首屏 modulepreload 4 项无 echarts；antd vendor 1149.58 kB ≤ 1200 kB） |
| `node packages/pc-shell/scripts/check-shell.mjs` | 通过，19/19 |
| `node --test packages/pc-shell/tests/*.test.mjs` | 通过，10/10（0 skipped） |
| `node packages/shared-pc-theme/scripts/check-all.mjs` | 通过（54 项对比度最低 3.43:1；PC 公共核心 7338 B、H5 公共核心 3545 B） |
| `pnpm --dir oa4rust/mobile exec vitest run src/adapters/pctShellH5.test.ts` | 通过，5/5 |
| `pnpm --dir augmentor/web exec vitest run src/theme/pctTheme.contract.test.ts` | 通过，5/5 |

## 3. 真实浏览器验收（Playwright）

脚本：`tmp/verify-all.mjs`，结果：`tmp/verify-all.json`，截图：`tmp/verify-home.png`、`tmp/verify-oa4rust.png`、`tmp/verify-laiyipao-admin.png`、`tmp/verify-augmentor.png`、`tmp/verify-oa4rust-h5.png`、`tmp/verify-laiyipao-h5.png`。

### 3.1 主壳首页与命令面板

- 首页：`data-pct-theme=dark`、`--pct-bg-base=#0A0D14`、`--pct-text-primary=#F3F6FB`、`--pct-glass-bg=rgba(18,24,36,.68)`；`canvas#pct-atmos=1`、`.pct-aurora` 存在；顶部导航 6 项、五端入口卡片 5 张；`overflow=0`；0 控制台错误。
- 命令面板：点击 `#pct-cmd-trigger` 后输入「OA」，`#pct-command` 打开且命中 7 项。

### 3.2 三 PC 子应用挂载与主题同步

| 子应用 | 主帧 URL | 挂载状态 | 暗色 `--pct-bg-base` | 切亮后主壳 / iframe | 横向溢出 |
| --- | --- | --- | --- | --- | --- |
| oa4rust | `/oa4rust/login?redirect=/workbench/today` | 已同步 · 暗色 | `#080b12` | `#F5F4F1` / `#f6f7f9` | 0 |
| laiyipao-admin | `/laiyipao-admin/#/admin/login?redirect=/admin/dashboard` | 已同步 · 暗色 | `#0b0f14` | `#F5F4F1` / `#F5F4F1` | 0 |
| augmentor | `/augmentor/` | 已同步 · 暗色 | `#0A0D14` | `#F5F4F1` / `#F5F4F1` | 0 |

三子应用均未触发顶层逃逸，主壳保持在 `/apps/<id>`；通过 `pct-shell v1` postMessage 完成握手与双向主题同步。

### 3.3 两个 uni-app H5 入口

| 入口 | 顶层 URL | 标题 / 首屏内容 | 主题 | 横向溢出 |
| --- | --- | --- | --- | --- |
| OA H5 | `/oa4rust-h5/#/pages/login/login` | 登录 · OA4Rust Mobile | dark（同步主壳） | 0 |
| 游戏 H5 | `/laiyipao-h5/#/` | 来一炮 · 玩家 / 游客账号（含「返回主壳」入口） | dark（同步主壳） | 0 |

## 4. 验收中定位并修复的集成缺陷

1. `packages/pc-shell/shell.js`：`handleIframeLoad` 将 `removeAttribute('src')` 残留的 `about:blank` load 误判为嵌入被拒，导致顶层跳转；现按目标 src 赋值时间和 2500ms 宽限期忽略该伪 load。
2. `packages/pc-shell/server.mjs`：`handleUpgrade` 经 HOP_HEADERS 过滤掉了 `Connection/Upgrade`，WebSocket 被降级为普通 GET；现显式补齐升级头，`/oa4rust/`、`/laiyipao-admin/`、`/augmentor/` 的 HMR WebSocket 均返回 101。
3. `packages/pc-shell/server.mjs`：dev 模式下 `/@vite/client`、`/@vite/env`、`/src/`、`/node_modules/`、`/@fs/`、`/@id/` 落在壳域会 404 导致 OA H5 白屏；现按 `/oa4rust-h5/` 前缀代理到 OA H5 dev server（5174）。
4. `packages/pc-shell/scripts/start-all.mjs`：`@dcloudio/vite-plugin-uni` 固定绑定 5174 且忽略 `--port`，两个 H5 dev 并行会抢占同一端口；现仅启动 OA H5 dev，游戏 H5 由主壳回退到已构建 `dist/build/h5`，五端视图互不干扰。
5. `oa4rust/mobile/src/adapters/pctShellH5.ts`：独立运行时将同源 `localStorage['pct-theme']` 当作纯字符串读取，但主壳实际写入 JSON `{theme,scene,paused}`，导致 OA H5 主题回落 light；且 `App.vue onLaunch` 未读到 `oa_theme` 时会把 `data-theme` 重置为 light 覆盖主壳主题。现兼容 JSON 格式并在无 `oa_theme` 用户存储时保护主壳主题；补充对应单测。
6. `augmentor/web/src/theme/PctThemeProvider.tsx`：`applyAugmentorPctTokens` 把暗色 AntD token 反向写成 `<html>` 内联 `--pct-*`，切亮时 `antdThemeConfig` 读到内联旧值又写回暗色，导致亮色切换失效。现切模式前清理上一轮内联 `--pct-*`，再按新模式重新计算并写入；`dist-check` 入口 49.6 kB 仍满足 ≤50 kB。

## 5. 控制台与已知限制

- 五端页面**主壳与业务代码零 JS 异常、零未捕获 Promise、零壳域 404**。
- 以下 4xx / 连接拒绝均来自本次未启动的**外部业务后端**（不属于统一主壳集成范围，且不影响页面渲染与主题同步）：
  - `GET /oa4rust-api/authentication/who` → 404（OA Rust 后端未启动）
  - `GET /augmentor-api/api/data/list?all_files=true`、`/augmentor-api/api/config` → 404（augmentor 后端未启动）
  - `http://127.0.0.1:8080/api/v1/auth/guest`、`/api/v1/announcements?limit=20` → `ERR_CONNECTION_REFUSED`（游戏 H5 后端未启动，页面显示既有「无法连接服务器」提示与「重试」按钮）
- OA H5 运行期存在 uni-app 自身的 `setNavigationBarColor:fail page not found` 未处理拒绝（H5 平台不实现该 API），属子应用既有行为，未改动其契约。

## 6. 复现方式

```bash
node packages/pc-shell/scripts/start-all.mjs --with-h5
# 浏览器打开 http://127.0.0.1:5170
node tmp/verify-all.mjs   # 生成 tmp/verify-all.json 与六张验收截图
```
