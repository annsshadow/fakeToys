# Aurora Glass 2026 · 统一 PC 主题交互示例

「极光流体 × 静谧玻璃」本地高保真原型，覆盖 oa4rust / laiyipao / augmentor 三类代表性 PC 场景；仅用于主题评审，不改动三个项目源码。

## 文件清单

- `index.html`：三场景语义结构、可访问控件与无障碍标注
- `tokens.css`：暗/亮 × 场景令牌、`--pct-*` 命名空间与主题组合
- `effects.css`：极光/流光/玻璃/粒子氛围与暂停总闸
- `layout.css`：布局、组件与响应式断点
- `demo.js`：命令面板、审批流、编辑器文件切换、事件流、检查面板与快捷键
- `aurora-glass.html`：上述四文件内联后的单文件离线版（零外部依赖，推荐直接发布/双击打开；由 `tmp/pct-build-standalone.mjs` 从其余四文件生成，避免手工同步漂移）

## 打开方式

直接双击 `aurora-glass.html`，或本地静态服务打开 `index.html`（相对引用同目录 4 个文件）。无需构建、无需联网、无 CDN / 外部字体。

## 主要交互

- 顶栏切换 `oa4rust 工作台` / `laiyipao 数据看板` / `augmentor 编辑台`
- `Ctrl/⌘ + K` 或顶栏搜索开启命令面板：分组、筛选、上下键与 Esc
- 底部常驻控制条：场景、暗/亮主题、暂停；材质固定为极光玻璃、特效固定满档，不再提供平面材质与降级档位
- GAME 场景：`点亮品牌时刻` 增强、24H/7D/30D 分段、指针 3D 倾斜 + Spotlight、实时事件流
- OA 场景：审批通过/驳回实时更新 KPI 与流程状态、发起审批草稿 toast
- AI 场景：文件标签/树真实切换代码与状态栏、参数滑块、采纳建议、上下文分段
- 右上角 `◎` 检查面板：实时展示运行状态、令牌与 6 个场景×明暗预设组合
- 快捷键：`1/2/3` 场景、`p` 暂停、`?` 命令面板、`Esc` 关闭

## 无障碍

UI 不暴露降级选项；仅保留系统级 `prefers-reduced-motion: reduce` 自动兜底与手动暂停（冻结极光/流光与 Canvas）；支持 `aria-pressed` / `aria-expanded` / `aria-selected` / `aria-current`、焦点环、skip link 与命令面板焦点管理。

## 浏览器自检

已在真实浏览器覆盖 1920/1440/1366/1180/1024/780/390 多视口截图目视与横向溢出检查（全部 0 溢出），命令面板、审批、编辑器标签与文件树、滑块、分段、指针倾斜、事件流、主题/暂停/检查面板/快捷键、单文件离线版与发布版实测通过；控制台错误 0。

**v4 调整（按用户反馈）**：移除 L0–L3 档位、氛围/平面材质切换与降级模拟，固定极光玻璃满档氛围，Dock 仅保留 SCENE / MODE / 暂停。

**v3 交互缺陷复测（针对独立评审 M1–M3）**：

- M1：L3 下快速连点 Dock「亮 → AI → 暗」→ `mode=dark, scene=ai`；顶栏触发 FX-20 圆形扩散期间立刻连点 Dock 主题按钮同样无吞点。实现方式为 Dock 连续控制跳过 View Transition，顶栏/快捷键/命令面板保留 FX-20，并在 `pointerdown`/`keydown` 捕获阶段对在途过渡调用 `skipTransition()`。
- M2：GAME 场景 7D / 30D / 24H 分段点击后 `aria-pressed` 依次为 `[false,true,false]` / `[false,false,true]` / `[true,false,false]`，并同步弹出对应 toast。
- M3：切入 OA 后 380ms（720ms 数字滚动窗口内）点击首条「通过」，KPI 即时为 `11件` 且 1s 后仍为 `11件`，无回滚；`runCounters()` 每帧重读 `dataset.count`，审批时取消在途 RAF。

发布预览：<http://127.0.0.1:3425/a/axevyvbfk2w6muhe5kk33z7d2e/>
