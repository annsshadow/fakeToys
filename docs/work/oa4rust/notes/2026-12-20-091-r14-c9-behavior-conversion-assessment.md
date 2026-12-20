# R14 workbenchTodo + C9 designSystemConvergence：源码断言行为化评估（t674）

- 日期：2026-12-20
- 状态：**C9 判定为「保留」并写明理由（零改动）；R14（30 条）未做。** 工作树保持全绿。

## 1. C9 designSystemConvergence（25 条 toContain/toMatch，127 行）

逐类判断（读过全文）：

| 断言 | 判断 | 理由 |
|---|---|---|
| `o2-design.css` 的 `@import "tailwindcss"` / `@theme {` / `:root {` / 各令牌（:36-65） | **保留** | 这是**配置/样式源守卫**：没有运行时行为可断言（CSS 令牌只在构建产物里生效），且它守的正是「唯一令牌源」这条设计约束 |
| styles 目录只有 `o2-design.css`（:74） | **保留** | 文件存在性守卫 |
| `o2-*` 引用 ≥ 555（:77-80） | **保留** | 统计型风格守卫；行为化需要构建产物扫描，等价于同一文本度量 |
| vite.config.ts 插件/依赖（:82-86、:104-116） | **保留** | 构建配置，不可行为化 |
| main.ts 不再 import naive-ui / 不包 NConfigProvider / 直接 `h(RouterView)` / `mount('#o2-app-root')`（:90-102） | **保留（可行为化但已有行为覆盖）** | 真正挂载行为已由 `e2e-mocked/pages.usability.spec.ts`（真实渲染全部路由）与 live e2e 覆盖；在这个静态契约里保留文本守卫成本极低、失败信息更精确 |
| 反证用例（:118-125） | **保留** | 它是「变异必须被抓」的元测试，本身不是对产品的断言 |

结论：C9 全属「不可行为化 / 已有行为覆盖 / 风格守卫」，按判据保留，无需改动。

## 2. R14 workbenchTodo（30 条，92 行）

**未做**：本会话上下文预算在前面任务（R91 note 089）已耗尽。下一步同 R91 的做法：读 `WorkbenchTodo.vue` 与本文件，能真挂载的（列表渲染、空态、错误条、筛选、分页）改 DOM/请求断言，跨测试文件守卫保留并写理由，冗余文本删除。

## 3. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm typecheck` | 0（无代码改动） |
| `pnpm exec vitest run`（全量） | 保持基线全绿 |
| `node scripts/check-docs-integrity.mjs` | 0 |
