# augmentor/web 交互级 a11y 下一批：表单 label 关联（t569）

- 时间：2026-12-20（Asia/Shanghai）
- 范围：`augmentor/web`，仅用仓库现有工具链（vitest + RTL + antd 6 + prettier + eslint + tsc）
- 边界：先只读盘点，只修真问题配可证伪测试；不碰 git/真值/.local.keys；不改 handler/state 业务。
- 延续 t547（裸控件可访问名）、t553（交互级 antd 原生覆盖）的纪律。

## 一、审计清单（只读，file:line + 判定 + 严重度）

审计维度：对话框关闭按钮 / 表单 label 关联 / 图标按钮 / 键盘焦点顺序 / Tab 顺序。

### 确定性缺陷（已修复，严重度：中）

| 文件:行 | 控件 | 判定 | 修复 |
|---|---|---|---|
| `src/pages/Versions.tsx:481` | 创建版本 Modal「版本标签」Input | 独立 `<label>` 无 htmlFor/id/包裹/aria-labelledby，控件仅靠 placeholder「例如: v1.0」取可访问名 → 可见标签「版本标签」与可访问名完全无关，WCAG 2.5.3 Label in Name 违规，语音控制用户说「版本标签」定位不到 | `label htmlFor="version-label"` + `Input id="version-label"` |
| `src/pages/Versions.tsx:489` | 创建版本 Modal「版本描述」TextArea | 同型：可见「版本描述」vs 可访问名「描述这个版本的内容」 | `label htmlFor="version-desc"` + `Input.TextArea id="version-desc"` |

判定基准区分：t547 判的是「有无可访问名」（placeholder 算有，故判合格），本轮判的是不同维度——可见 `<label>` 元素与控件是否真关联（WCAG 1.3.1 Info and Relationships / 2.5.3 Label in Name）。t547 note 第 26 行把「带 placeholder 的 Select」判合格，对象是无独立 `<label>` 的裸 Select；此处有独立 `<label>` 却不关联，是 t547 未覆盖的新维度。

### 非缺陷（排除，不盲改）

- **Augmentation.tsx:361「任务 ID」Input**：独立 label 未关联，但 R578 守卫5/7 明确钉死该 Input「零改、无 aria-label、placeholder 自动补名」，且 placeholder「增强任务的任务 ID」语义已含可见标签文本「任务 ID」，不构成 Label in Name 违规。不动。
- **带 aria-label 的独立 label 控件**（Augmentation 输入/输出/4 Switch、DataManagement 原生 select、Versions 3 个 select、DataList、System 27 处）：已有 R578/R580/R582/T113/T107/C19-S 守卫钉死，且已有可访问名，合格。
- **图标按钮**：全项目 `<Button icon=...>` 均为「图标+文字」组合或有 aria-label（T107 守卫 DataManagement 行内编辑/删除），无纯图标按钮。
- **对话框关闭按钮**：antd Modal/Drawer 原生带关闭图标与 Esc 关闭，源码层无自定义覆盖。
- **键盘焦点顺序 / Tab 顺序 / 焦点环 / 对比度**：全项目无 `tabIndex|onKeyDown|onKeyPress|onKeyUp|autoFocus|focus()` 自定义处理，依赖 antd 原生；焦点环走 antd token、对比度走 CSS 变量，静态源码无法量化，需浏览器实测（本轮工具链不含 axe/像素比对，未做）。

### 工具链说明

一次性审计脚本 `.workbuddy/t569-a11y-scan.py`（临时文件）扫描自闭合 icon Button / 独立 label 关联 / aria-label 计数。其「自闭合 icon 按钮」与「独立 label 关联」两类输出因正则在 `icon={<X />}` 的 `/>` 与 `onChange={(e) =>` 的 `=>` 处截断而误报，未作为证据；结论以逐处人工读源码 + RTL 组件实测为准。aria-label 计数（DataList=2/Analysis=5/Augmentation=6/DataManagement=41/Export=1/Quality=8/Security=1/Settings=2/System=27/Versions=3）与各守卫一致，佐证无遗漏裸控件。

## 二、可证伪测试（RED → GREEN）

新增 `src/pages/T569.labelAssociation.contract.test.tsx`（3 用例，RTL 组件测试，mock 服务层 + matchMedia/ResizeObserver shim）：

- **RED**（旧代码，label 无关联）：`pnpm exec vitest run src/pages/T569.labelAssociation.contract.test.tsx` → `Test Files 1 failed (1) / Tests 3 failed (3)`，三处均报 `TestingLibraryElementError: Unable to find a label with the text of: 版本标签 / 版本描述`。
- **GREEN**（加 htmlFor/id 后）：同命令 → `Test Files 1 passed (1) / Tests 3 passed (3)`。
- 用 `getByLabelText(/版本标签/)` 正则匹配（label 文本带冒号「版本标签：」）。核心1 断言命中 input，核心2 断言命中 textarea，核心3 断言关联后输入框受控 state 写入正常（加 htmlFor/id 未破坏 onChange/value）。

## 三、注入反证（可证伪性证明）

临时去掉「版本标签」的 `htmlFor="version-label"` 与 `id="version-label"` 后重跑定向测试：`Tests 2 failed | 1 passed (3)`——核心1（版本标签命中）与核心3（输入框写入）精确变红，核心2（未改的版本描述）仍绿。证明断言非永真、可证伪。随后字节级还原：

- `src/pages/Versions.tsx` SHA256 注入前后一致 = `D811A62C256EFA6A86D6D8F3E67E6EF258F48B322036E97335F7049019490674`（RESTORED_OK）。

## 四、改动文件

- `augmentor/web/src/pages/Versions.tsx`（+2 组 label htmlFor/id 关联，纯 a11y 属性，零 handler/state 改动）
- `augmentor/web/src/pages/T569.labelAssociation.contract.test.tsx`（新增，3 用例）

## 五、门禁

| 命令 | 结果 |
|---|---|
| `pnpm run typecheck` | EXIT=0（tsc --noEmit） |
| `pnpm run lint` | EXIT=0（eslint . --max-warnings 0） |
| `pnpm run format:check` | EXIT=0（All matched files use Prettier code style） |
| `pnpm exec vitest run src/pages/T569.labelAssociation.contract.test.tsx`（定向） | EXIT=0（3 passed） |
| `pnpm test`（全量） | EXIT=0（51 files / 566 tests passed） |
| `pnpm run build:check` | EXIT=0（11 页 chunk 齐全、体检通过、index js 43.5kB ≤ 50） |

未 git add/commit/push。
