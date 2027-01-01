# 统一 GLASS 主壳（packages/pc-shell）

单一 PC 入口主壳：同一 origin 下挂载 `oa4rust` / `laiyipao` / `augmentor` 三个独立 Vite 应用，统一五端 GLASS 主题、顶栏导航、场景切换、暗亮切换与全局命令面板；三项目源码零修改，仅保留既有 `base` 与业务契约。

## 一键启动

需要 Node >= 20 与 pnpm（子应用依赖需已安装）。

```bash
# 开发：三个 Vite 子应用 + 主壳同源代理一起启动
pnpm --dir packages/pc-shell start:all

# 含两个 H5 子应用的完整五端开发
pnpm --dir packages/pc-shell start:all -- --with-h5

# 仅启动主壳同源代理（自动代理子应用 dev server；未启动时回退已构建 dist，否则返回同源 502 兜底页）
pnpm --dir packages/pc-shell dev

# 预览模式：仅服务已构建 dist，不连 Vite dev server
pnpm --dir packages/pc-shell start:all -- --preview
```

打开 <http://127.0.0.1:5170>（预览模式默认 <http://127.0.0.1:4173>）。可用 `PCT_SHELL_PORT` 覆盖主壳端口，`OA4RUST_DEV_URL` / `LAIYIPAO_ADMIN_DEV_URL` / `AUGMENTOR_DEV_URL` / `OA4RUST_H5_DEV_URL` / `LAIYIPAO_H5_DEV_URL` 覆盖后端地址（默认均为本机回环端口）。

`augmentor` 的 `vite.config.ts` 读取 `VITE_BASE`，一键启动脚本仅以环境变量注入 `VITE_BASE=/augmentor/`，不改其源码。

## 路由与深链

| 主壳路由 | 挂载方式 | 同源目标 |
| --- | --- | --- |
| `/` | 主壳工作台 | 五端入口卡与命令面板 |
| `/apps/oa4rust` | iframe | `/oa4rust/` |
| `/apps/laiyipao-admin` | iframe | `/laiyipao-admin/` |
| `/apps/augmentor` | iframe | `/augmentor/` |
| `/apps/oa4rust-h5` | 顶层导航 | `/oa4rust-h5/` |
| `/apps/laiyipao-h5` | 顶层导航 | `/laiyipao-h5/` |

深链使用 `?path=<内部路由>`：iframe 在 `pct:theme-sync` 握手中携带一次 `initialPath`；顶层导航通过查询参数传递，由子应用薄适配器消费一次并清理。子应用运行中可通过 `pct:navigate` 继续跳转。

### 嵌入策略与兜底

- 部署层下发 `Content-Security-Policy: frame-ancestors 'self'` 并撤下 `X-Frame-Options: DENY`；主壳代理也会剔除上游的 `x-frame-options` / `content-security-policy` 后统一注入 `frame-ancestors 'self'`，不改动三项目仓库内的 CSP meta 与测试。
- 若某子应用仍拒绝被 iframe 嵌入（浏览器返回不透明错误页或 `onload` 时不可访问同源文档），主壳自动 `location.replace` 退化为顶层同源导航到对应 `base`（保留 `?path` 深链），主题仍由同源 `localStorage["pct-theme"]` 与 `theme-init.js` 同步；单端故障不扩散到主壳与其他子应用。

## 主题与 postMessage 契约

- 主题权威为 `localStorage["pct-theme"] = { theme, scene, paused }`（仅三字段），由 `packages/shared-pc-theme/index.mjs` 应用到 `data-pct-theme` / `data-pct-scene` / `data-pct-paused` 与 `meta[name="theme-color"]`。
- 所有同源消息为 `{ protocol:'pct-shell', version:1, type, id, payload }`。主壳校验 `event.origin === location.origin`、`event.source === iframe.contentWindow`、协议/版本、合法 type 与消息 id 去重。
- 主壳发送 `pct:theme-sync` / `pct:navigate`；子应用薄适配器回复 `pct:ready` / `pct:theme-state` / `pct:command`。`pct:theme-sync.payload.scene` 恒为 `inherit`，子应用 `data-pct-scene` 固定为自身归属场景。
- 主题切换通过一次 `pct:theme-sync` 消息下推；主壳与子应用按钮的 `aria-pressed` 同步。主壳不触碰 iframe 内 DOM。
- 未接入薄适配器的子应用仍可正常显示，加载完成后提示「主题同步桥接待薄适配器接入」，不阻塞业务。

## 命令面板与快捷键

`Ctrl/⌘ + K` 或顶栏搜索框打开；支持分组模糊过滤（五端入口、深链、主题/暂停、子应用上报指令），`↑/↓` 选择、`Enter` 执行、`Esc` 关闭并恢复焦点。非输入区下 `1/2/3` 切换三个 PC 场景，`P` 暂停/继续环境动效，`?` 打开命令面板。场景随导航目标自动切换，经 `document.startViewTransition` + `::view-transition-new(root)` 圆形扩散呈现，并联动 `data-pct-scene` 与 `--pct-aurora-boost`；`prefers-reduced-motion` 下自动跳过转场。主壳不再显示底部 Dock 或暂停按钮，暂停仅通过 `P` 键、命令面板「暂停环境动效」与 loader 的 `data-pct-paused` / `setPctFxPaused()` 运行时开关控制。

## 视觉与性能红线

- 仅消费 `packages/shared-pc-theme` 的 `--pct-*` 令牌与四层样式；主壳 `shell.css` 零 `!important`、零硬编码色值、类名统一 `.pct-` 前缀。
- 全构件皮肤对齐：顶栏/导航/命令面板/按钮/卡片/浮层/Toast 复用共享 `.pct-*` 构件类（`.pct-topbar`、`.pct-command`、`.pct-dialog`、`.pct-card`、`.pct-pill`、`.pct-btn`、`.pct-spinner`、`.pct-toast` 等）；满档特效由 `shared-pc-theme/fx/loader.js` 的 `loadPctFx()` 在空闲时按需注入 `pct-fx.css` + `pct-ui.css`，复用唯一 `#pct-atmos.pct-atmos` Canvas 启用极光粒子、聚光/3D tilt、入场揭示与品牌流光，并遵循 `prefers-reduced-motion` 与 `data-pct-paused`。
- 不向用户暴露任何档位、材质或降级选项；暗亮/场景/暂停由系统偏好与浏览器能力自动兜底。
- 单 Canvas 环境粒子层，DPR <= 2；暂停、标签页隐藏、`prefers-reduced-motion` 下完全停帧。
- 无内联脚本、无外部字体/CDN；主壳响应头含 `script-src 'self'` 与 `frame-ancestors 'self'`，子应用响应头含 `frame-ancestors 'self'`。

## 验收命令

```bash
node --test packages/pc-shell/tests/*.test.mjs
node packages/pc-shell/scripts/check-shell.mjs
```
