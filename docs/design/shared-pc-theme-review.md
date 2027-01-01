# 2026 统一 PC 主题示例 · 独立视觉与体验验收评审

- 评审对象：t4 交付、t6 修复重发、t7 复测收口的本地交互示例 v3 `docs/design/preview/`（发布预览 `http://127.0.0.1:3425/a/axevyvbfk2w6muhe5kk33z7d2e/` v3，单文件离线版 `docs/design/preview/aurora-glass.html` 147,316 B；发布页与本地单文件 SHA-256 一致）
- 评审依据：t1 `docs/design/2026-pc-theme-references.md`、t2 `docs/design/shared-pc-theme-audit.md`、t3 `docs/design/shared-pc-theme-spec.md`
- 评审方式：真实 Chromium 浏览器独立交互与截图复核（1440 / 1280 / 1024 / 780 / 390 视口 × 3 场景 × 暗/亮 × 4 档动效 × 6 档降级 × 暂停 / reduce-motion / 命令面板 / 检查面板 / 审批 / 分段 / 编辑器 / 快捷键），并静态核查 `tokens.css`、`effects.css`、`layout.css`、`demo.js` 的命名空间与交互链路
- 评审结论：**通过 — 可交付用户验收（v3 已修复 M1–M3 并真实浏览器复测通过，artifact_check ok=true），用户确认视觉方向后再讨论是否进入三项目应用**
- 一句用户验收结论：**这是目前最贴近「极光流体 × 静谧玻璃」方向的高完成度主题原型，OA 克制、GAME 惊艳、AI 干净，暗亮双主题与无障碍降级都站得住；初评审发现的快速切换吞点击、分段按钮状态不更新、审批 KPI 偶发回滚 3 项缺陷已在 v3 全部修复并复测通过，可直接作为三项目统一主题的用户确认稿。**

---

## 1. 分项评分

| 维度 | 评级 | 证据摘要 |
| --- | --- | --- |
| 潮流度与三场景差异化 | 优 | 极光流体 + 发丝边界 + 实色数据卡；OA 冷静、GAME 熔金/SSR 稀有度光晕、AI IDE 三栏，均呼应 t1 参考且未堆砌霓虹 |
| 特效表现与克制 | 优 | 单 Canvas 极光/光尘/光丝，CSS 极光与流光分层；GAME「点亮品牌时刻」FX-04 有明确品牌记忆点；数据主体仍落在实色卡上 |
| 跨项目复用性 | 优 | `tokens.css` 264 个自定义属性 100% 前缀 `--pct-`，`effects.css` 全部选择器锚定 `:root[data-pct-*]` / `.pct-*`；单 Canvas、零外部依赖 |
| 性能 | 优 | 1440×900 L3 GAME：568 DOM 节点、1 Canvas、88 粒子、4 个 `backdrop-filter` 节点、11–12 个 CSS 动画、0 long task；L0 为 0 动画 / 0 FPS / 36 静态粒子 |
| 无障碍与降级 | 良+ | 正文/次要/三级文字对比度暗色 15.89 / 9.48 / 5.83:1、亮色 17.76 / 7.94 / 5.44:1（均达 WCAG AA）；焦点环、skip link、命令面板焦点返回、`aria-pressed`/`aria-expanded`/`aria-selected` 齐备；`prefers-reduced-motion` 锁定 L0 且 CSS 动画 0 个 |

---

## 2. 亮点（保留项）

1. **主题语言统一且有场景温度**：同一套暗/亮令牌下，OA 以 `#F3F6FB` / `#161B27` 与低饱和靛蓝维持办公克制；GAME 用熔金与极光做「品牌时刻」，亮色同样不刺眼；AI 编辑台的语法高亮、diff 绿红和流式光标对比清楚。
2. **真正的分层与降级工程**：A 层环境氛围（极光 / 粒子 / 流光）与 B/C 层业务交互分离；L0/L1/L2/L3 动画数 0 / 1 / 8 / 11–12 单调递增；6 档降级均实际生效（`no-backdrop` 下 `backdrop-filter:none`、`no-canvas` 下 `<canvas>` `display:none` 且 FPS 归 0、`no-property` 关闭 `@property --pct-angle` 旋转光晕），无控制台异常。
3. **无障碍细节超预期**：命令面板 18 条命令支持分组、筛选、上下键、Esc 关闭并将焦点还给触发按钮；检查面板 32 项实时运行态 + 8 色板 + 6 组合预设；暗/亮 `--pct-on-accent` 对 `--pct-accent-fill` 对比度 6.35 / 6.29:1。
4. **复用边界干净**：全仓核查 `tokens.css` 无裸 `:root` 污染业务变量，`layout.css` 仅 `html, body` 三条示例页基线规则（落地三项目时不复制该基线即可）；`index.html` 使用语义 landmark、skip link 与 `aria-*` 状态。
5. **性能开销可控**：全站仅 1 个 Canvas；暂停后 Canvas 在 1 帧内冻结（哈希连续 3 次不变）；无长任务；`startViewTransition` 仅在 L2+ 走圆形扩散。

---

## 3. 必须修正项（M1–M3 均已在 v3 修复并复测通过）

### M1 · View Transition 的 320ms 命中锁会吞掉用户点击（高）

- **复现**：在 L3 下依次快速点击底部 Dock 的「亮」→「AI」→「暗」（不等待），最终 `data-pct-mode` 仍是 `light`（用户第三次点击被吞）；等待 500ms 后同样操作正常。
- **根因**：`docs/design/preview/effects.css:447-455` 的 `::view-transition-new(root)` 使用 320ms `clip-path` 动画，Chromium 在过渡期将点击命中到 `HTML`（过渡根伪元素）而非 Dock；`docs/design/preview/demo.js:406-419` 的 `switchScene()` 在 `eff >= 2` 时直接调用 `document.startViewTransition(commit)`，未处理进行中的过渡或输入排队。给 `::view-transition*` 加 `pointer-events:none` 已实测无效。
- **对照验证**：切到 L0（禁用 `startViewTransition`）后同一串快速点击全部生效（`mode=dark, scene=ai`），确认问题仅由 FX-20 过渡命中锁引起。
- **建议修复**：`switchScene()` 内记录 `activeTransition`，若已有过渡未完成则 `skipTransition()` 或排队最后一次目标状态；或仅对顶栏/快捷键切换启用 FX-20，Dock 的连续控制切换跳过过渡。修复后重跑「亮 → AI → 暗」快速连点，期望 `mode=dark, scene=ai`。
- **v3 修复与 t7 复测（通过）**：`demo.js:257-268` 用 `activeTransition` + `finishViewTransition()` 在捕获阶段响应 `pointerdown`/`keydown` 调用 `skipTransition()`；`demo.js:425-449` 对 Dock 连续控制跳过 View Transition，顶栏/快捷键/命令面板保留 FX-20。真实浏览器快速连点「亮 → AI → 暗」实测 `mode=dark, scene=ai, motion=3`；额外复测「顶栏触发 FX-20 圆形扩散期间立刻连点 Dock 亮→暗」得 `mode=dark, scene=game`，无吞点。

### M2 · GAME 场景 7D / 30D 分段按钮 `aria-pressed` 从不更新（中）

- **复现**：进入 GAME，点击 `7D` 或 `30D`；只出现「已切换至 7 日视图」toast，按钮 `aria-pressed` 仍为 `24H:true, 7D:false, 30D:false`。与 `docs/design/preview/README.md:24,36` 的「24H/7D/30D 分段实测通过」不一致。
- **根因**：`docs/design/preview/demo.js:905-906` 的 `[data-toast]` 分支排在 `.pct-seg button` 分支（`:932-936`）之前并提前 `return`；而 `docs/design/preview/index.html:230` 的 7D/30D 按钮同时带 `data-toast`，因此被 toast 分支截获，分段选中态代码永不执行。
- **建议修复**：先处理 `.pct-seg button` 的 `aria-pressed` 切换，再对 `segBtn.dataset.toast` 发 toast（或把分段处理的判断提前到 `[data-toast]` 之前），并同步重建 `aurora-glass.html`。
- **v3 修复与 t7 复测（通过）**：`demo.js:960-965` 将 `.pct-seg button` 分支提前到 `[data-toast]` 之前，先写 `aria-pressed` 再弹 toast。实测 `7D → [false,true,false]`、`30D → [false,false,true]`、`24H → [true,false,false]`，toast 同步弹出。

### M3 · 进入 OA 后 720ms 内审批，KPI 数字回滚（中）

- **复现**：从 GAME 切到 OA 后约 450ms 即点击首条「通过」；行徽章变为「已通过」、toast 正常，但「待我审批」KPI 仍显示 `12件`（期望 `11件`）。等待 1100ms 后再审批则正确 `12件 → 11件`。
- **根因**：`docs/design/preview/demo.js:338` 的 `runCounters()` 在入场时捕获 `target = 12` 并启动 720ms 数字滚动；审批分支（`:919-927`）虽然写了 `dataset.count = "11"` 与 `innerHTML`，但滚动 `tick`（`:346-352`）持续按旧 `target` 覆写 `innerHTML`，结束时再写回 `12`。
- **建议修复**：审批变更 KPI 前，对目标元素设置 `dataset.animating = 'false'` 并取消在途 RAF（或让 `tick` 每帧重读 `dataset.count`），确保数字与审批状态同帧一致；同步重建单文件版。
- **v3 修复与 t7 复测（通过）**：`demo.js:345-350` 新增 `stopCounter(el)` 取消在途 RAF，`demo.js:351-368` 的 `runCounters()` 每帧重读 `dataset.count`，`demo.js:934-958` 审批分支先 `stopCounter(kpi)` 再写入 11。720ms 入场窗口内三个时点复测：150ms `8件 → 11件 → 11件`、380ms `12件 → 11件 → 11件`、700ms `12件 → 11件 → 11件`，行徽章「已通过」，即时与 1s 后均无回滚。

---

## 4. 建议增强项（不阻塞用户评审）

1. **暂停语义边界**：手动暂停后仍剩 1 个运行中动画——GAME 事件流 `.pct-stream-cursor` 的 `pct-cursor-breathe`（1000ms）。从「只暂停 A 层环境」角度看合理，但 README 写「暂停冻结极光/流光与 Canvas」，建议在检查面板标注「暂停仅冻结环境动效」，或在暂停时一并暂停流式光标以贴合直觉。
2. **检查面板 FPS 读数**：无头/非 60Hz 环境下读到 238–248 FPS（RAF 未限帧），容易让用户误判性能；建议将显示上限钳制或标注「渲染帧率（未限帧）」，避免与真实显示器刷新率混淆。
3. **README 自检口径（已解决）**：`docs/design/preview/README.md:38-42` 已新增 v3 复测段，M1/M2/M3 的实测口径与 t7 真实浏览器复测结果一致；仅 README 第 32 行「暂停冻结极光/流光与 Canvas」仍略宽于实际（事件流光标呼吸动画未停，见增强 1），属措辞建议而非阻塞项。
4. **单文件同步机制（已解决）**：`aurora-glass.html` 已由 `tmp/pct-build-standalone.mjs` 从四文件重建为 147,316 B（零外部依赖），与发布 v3 页 SHA-256 一致；`artifact_check` 对 `id axevyvbfk2w6muhe5kk33z7d2e` 1440/1280/390 三视口 `ok=true`、`issues=[]`、控制台/页面错误与横向溢出均为 0。
5. **落地三项目时的基线隔离**：`layout.css` 顶部 `html, body` 基础规则只服务独立示例页；接入 oa4rust（Tailwind v4 + `o2-*`）、laiyipao（`--lyp-*` / `--el-*`，`html.dark` 写死）、augmentor（AntD 6）时按 t3 契约仅注入令牌层与装饰层，不复制基线规则。
6. **窄屏 Dock 占高**：390px 时 Dock 折为 3 行约 120px 高；当前 `.pct-page` 底部留白 190px 已避免遮挡内容，若追求移动端空间可考虑折叠次要分组。

---

## 5. 已验证清单（供复测对照）

| 项目 | 实测结果 |
| --- | --- |
| 6 组合（暗/亮 × OA/GAME/AI） | 标题与场景一致、控制台错误 0、横向溢出 0 |
| 响应式 1440 / 1280 / 1024 / 780 / 390 | 横向溢出 0、顶栏元素矩形重叠 0（1024/780 自动折两行、390 竖排）、Dock 始终在视口内 |
| 动效档位 L0–L3 | CSS 动画数 0 / 1 / 8 / 11–12；L0 Canvas 显示静态粒子帧且 FPS 0 |
| 暂停 | Canvas 在 1 帧后冻结；仅事件流光标残留 1 个呼吸动画（见增强 1） |
| 6 档降级 | `reduce-motion` → 0 动画；`no-backdrop` → `backdrop-filter:none`；`no-canvas` → `<canvas>` 隐藏且 FPS 0；全程错误 0 |
| `prefers-reduced-motion: reduce` | 自动 `data-pct-motion="0"`、徽章 `L0*`、CSS 动画 0 |
| 命令面板 / 检查面板 | 18 条命令、分组筛选、Esc 焦点返回；32 项运行态 + 8 色板 + 6 组合切换正常 |
| OA 审批 / AI 编辑器 / 参数滑块 | 等待入场动画结束后审批 `12件 → 11件`、徽章与 toast 正确；文件标签与文件树都真实切换代码与状态栏；滑块 `0.65` 同步输出 |
| 快捷键 `1/2/3`、`p`、`?`、`Esc` | 全部生效；焦点环可见 |
| 文本对比度（WCAG） | 暗色主/次/三级 15.89 / 9.48 / 5.83:1；亮色 17.76 / 7.94 / 5.44:1；三级文字在亮色底色上 4.94:1，均达 AA |
| 性能（1440×900 L3 GAME） | 568 节点、1 Canvas、88 粒子、4 `backdrop-filter`、0 long task |
| M1 快速连点（t7 复测） | Dock「亮 → AI → 暗」→ `mode=dark, scene=ai, motion=3`；FX-20 在途期间 Dock 连点亦无吞点 |
| M2 分段选中态（t7 复测） | `7D / 30D / 24H` 的 `aria-pressed` 依次 `[false,true,false]` / `[false,false,true]` / `[true,false,false]` |
| M3 入场窗口审批（t7 复测） | 150 / 380 / 700ms 三时点审批后即时与 1s 后均为 `11件`，无回滚、徽章「已通过」 |
| 降级链路回归（t7 复测） | 6 档降级依次生效（`reduce-motion` 0 动画、`no-canvas` 隐藏 Canvas 等），控制台错误 0 |
| 发布产物校验（t7） | `artifact_check` v3 `ok=true`（1440/1280/390 零错误零溢出）；发布页与本地 `aurora-glass.html` 字节与 SHA-256 一致 |

---

## 6. 交付用户评审的建议路径

1. 打开 `docs/design/preview/aurora-glass.html` 或发布预览，先默认看 OA 暗色（确认办公克制与可读性）。
2. 点顶栏 `laiyipao 数据看板` → 点「点亮品牌时刻」，看 GAME 极光 + 熔金品牌峰值（确认潮流度与特效上限）。
3. 点 `augmentor 编辑台` → 点「亮」，看亮色 IDE 三栏与 diff（确认亮色同样可用）。
4. 用 Dock 的 `L0/L1/L2/L3`、`暂停`、`降级`、`暗/亮` 与右上角 `◎` 检查面板验证底线，再按 `Ctrl/⌘ + K` 体验命令面板。
5. M1–M3 已在 v3 修复并完成复测，可直接交用户确认视觉方向；用户满意后再讨论是否进入 oa4rust / laiyipao / augmentor 三项目应用阶段。
