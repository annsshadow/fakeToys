# oa4rust IA 100 轮重构 — t5 跨端 UX 操作流与契约规格

> 团队：oa4rust-ia-100rounds（专用序列，与旧 opt1000 系列 R658 台账不同）。
> 基线锚点：基线 HEAD `2555327e09c492abc36d03ed0ad900d0d094be44`；开工台账 `docs/ops/oa4rust-ia-100rounds-baseline.md`；专用分支 `ia-business-rebuild-100r`。
> 输入：t2 现状诊断（`oa4rust/docs/ops/oa4rust-ia-t2-current-state-diagnosis.md`）、t3 目标 IA 蓝图（`oa4rust/docs/ops/oa4rust-ia-t3-target-ia-blueprint.md`）、captain 对齐消息。本规格是 t4/t5 及后续实现轮的**可回归 UX 契约单一来源**：把"好用"变成能失败的断言，拦截 IA 回退。
> 边界：本轮只新增本规格文档，不改 t2/t3、不改业务接口形状、不提交；真实测试服地址从环境变量或 `.local.keys` 注入，本文只写占位符。

---

## 一、契约设计原则

1. **可失败优先**：每条契约都必须能因业务/IA 改动而 RED。只校验"文案相关性"、永不失败的断言禁止入册。
2. **静态锚点 + 目标态双轨**：兼容层锚点（旧 redirect、a11y 语义、focusTrap）当前必须 GREEN，是"保护性回归锁"；IA 目标断言当前预期 RED，标注 `待GREEN`，由 t4/t6 实现轮转绿，**不得靠删除断言"转绿"**。
3. **真实路径**：桌面 PC 用 `oa4rust/frontend/apps/desktop/src/...`，移动用 `oa4rust/mobile/src/...`（t2/t3 中 `frontend/h5/`、`frontend/desktop/src/` 为笔误，以本规格为准），UI 组件用 `oa4rust/frontend/packages/ui/src/...`。
4. **契约形状不变**：所有断言针对路由、导航数据、DOM 语义、状态机与门面调用语义，不触碰既有端点请求/响应 JSON 形状。
5. **四态齐全**：每个表单/列表页至少定义「加载态 / 空态 / 错误态 / 成功态」的可观察锚点，缺一即 finding。

---

## 二、契约总表（ID / 断言 / 锚点文件 / 当前判定）

判定口径：`GREEN` = 当前基线已满足（保护性锁）；`RED·待GREEN` = 当前基线不满足、目标 IA 要求满足（实现轮转绿，转绿前用 `.skip` 标注但**断言保留**）。

### 2.1 导航与 IA 结构

| 契约 ID | 可测断言 | 锚点文件 | 当前判定 |
|---|---|---|---|
| TF-NAV-1 | `adminNav.ts` 默认导出一级分组 label 恰好为「我的工作台 / 审批与任务 / 组织与人员 / 内容中心 / 系统管理」五项，顺序固定 | `oa4rust/frontend/apps/desktop/src/components/admin/adminNav.ts` | RED·待GREEN |
| TF-NAV-2 | 默认视图所有 item.path 与 label 不含 `designer`、`query-`、`cms-`、`portal-` 等实现模块名 | 同上 | RED·待GREEN |
| TF-NAV-3 | 设计器中心 `/app/studio` 作为独立受控入口，六个子页 `process/form/query/portal/content/config` 注册且不并入五项一级导航 | 同上 + `main.ts` | RED·待GREEN |
| TF-NAV-4 | 菜单层级深度 ≤ 2：一级五项 + 二级页面项；drill-down 页（审批详情/人员详情/内容详情）不进菜单 | `adminNav.ts` + `main.ts` | RED·待GREEN |
| TF-ROUTE-1 | `main.ts` 注册目标 IA 路由全集：`/app/workbench/{today,todo,started,messages}`、`/app/approval/{todo,done,started,cc,detail/:id}`、`/app/org/{directory,team,person/:id,accounts}`、`/app/content/{documents,channels,review,files,detail/:id}`、`/app/admin/{operations,settings,logs,notifications,programs}` | `oa4rust/frontend/apps/desktop/src/main.ts` | RED·待GREEN |
| TF-ROUTE-2 | 旧 `adminNav.test.ts` 的六组 58 项 label/meta.title 双向校验，以"旧标签→新标签"映射转写，断言数量与双向覆盖不减少 | `oa4rust/frontend/apps/desktop/src/components/admin/adminNav.test.ts` | GREEN（映射转写后须保持） |
| TF-DASH-1 | 工作台今日页按四角色裁剪：同一路由下 `employee/manager/admin/it` 各自区块集合不同，且普通员工视图不含系统运行卡 | `main.ts` + 今日页组件（实现轮落点） | RED·待GREEN |
| TF-CONTENT-1 | 内容中心以对象级四页（documents/channels/review/files）收敛，默认导航不再平铺 ≥9 个同构 CRUD 项 | `adminNav.ts` | RED·待GREEN |

### 2.2 跨端任务流闭环

| 契约 ID | 可测断言 | 锚点文件 | 当前判定 |
|---|---|---|---|
| TF-FLOW-1 | 审批详情 `/app/approval/detail/:id` 同页含四区块：任务概要 / 表单附件 / 流转时间线 / 动作区（同意·驳回·转办·评论按权限显示），不回退到列表页拼装 | `main.ts` + 详情组件 | RED·待GREEN |
| TF-FLOW-2 | 列表→详情→动作闭环：待办列表项跳转携带 `:id`，动作成功后返回来源列表并出现成功反馈（toast/状态消息） | 路由 + 详情组件 | RED·待GREEN |
| TF-FLOW-3 | 工作台待办卡片 → `/app/approval/todo` 跳转存在；通知摘要 → `/app/workbench/messages` 跳转存在 | `main.ts` + 今日页 | RED·待GREEN |
| MOB-TAB-1 | `mobile/src/pages.json` 的 `tabBar.list` text 恰好为「工作台 / 审批 / 通讯录 / 内容 / 我的」五项，顺序固定 | `oa4rust/mobile/src/pages.json` | RED·待GREEN（现为 工作台/消息/审批/考勤/我的） |
| MOB-FLOW-1 | 移动审批闭环：审批 tab 内列表 + 顶部"发起"入口 + 详情动作页三者可达，详情页含大按钮动作区 | `mobile/src/pages.json` + `pages/process/*` | RED·待GREEN（审批拆为 process/list + process/start） |
| MOB-FLOW-2 | PC 发起、移动审批共用 `ApprovalTaskService` 语义：详情 `:id` 参数与 `view` 参数在两端同名同义 | 两端路由 + 门面契约 | RED·待GREEN |
| MOB-SCOPE-1 | 移动不暴露设计器：`pages.json` 无 `studio/designer` 页；"我的"页管理员仅只读系统概览入口 | `mobile/src/pages.json` | RED·待GREEN |

### 2.3 兼容层保护性锚点（当前必须 GREEN）

| 契约 ID | 可测断言 | 锚点文件 | 当前判定 |
|---|---|---|---|
| URL-ALIAS-1 | `main.ts` 中 `{ path: 'X', redirect: '/app/admin/X' }` 旧别名 ≥ 58 条，逐条 path 与 redirect 末段一致 | `oa4rust/frontend/apps/desktop/src/main.ts` | GREEN（实测 58 条） |
| URL-FALLBACK-1 | `main.ts` 保留 `{ path: '/:pathMatch(.*)*', redirect: '/login' }` 通配兜底 | 同上 | GREEN |
| URL-HOME-1 | AppShell 空路径 `'' → /app/dashboard` 入口重定向保留（旧书签不 404） | 同上 | GREEN |
| CONTRACT-1 | 旧业务路径 redirect 目标符合 t3 §5.2 映射：`/dashboard→/app/workbench/today`、`/process/work→/app/approval/todo` 等 | 同上 | RED·待GREEN（新增映射） |

### 2.4 表单 / 四态 / 键盘 / 触控 / 命令面板

| 契约 ID | 可测断言 | 锚点文件 | 当前判定 |
|---|---|---|---|
| FORM-1 | 提交按钮在必填未满足时 disabled 或点击后阻止提交并定位首个错误字段 | 表单页组件（实现轮） | RED·待GREEN |
| FORM-2 | 提交进行中按钮进入 loading 且防重复提交（第二次点击不产生新请求） | 表单页组件 | RED·待GREEN |
| FORM-3 | 表单提供暂存/草稿入口（审批发起 M4、内容编辑），失败后字段值不丢失 | 表单页组件 | RED·待GREEN |
| STATE-EMPTY-1 | 空列表渲染 `.empty-guide` 容器，含中文引导文案 + 新建/刷新入口，命中区 ≥44×44px | 列表页 + `oa4rust/docs/ops/oa4rust-h5-empty-state-guide-r300.md` 规范 | RED·待GREEN |
| STATE-LOAD-1 | 骨架条仅在真实 `loading=true` 时渲染，禁止无条件常驻骨架 | 列表页组件 | RED·待GREEN |
| STATE-ERR-1 | 加载失败根节点带 `role="alert"` + `aria-live="assertive"`，中文错误文案 + 重试按钮 | `oa4rust/frontend/apps/desktop/src/views/ListLoadError.vue` | GREEN |
| STATE-ERR-2 | 异步请求有超时兜底（如 10s withTimeout），超时进入错误态且 loading 复位 | 数据加载处 | RED·待GREEN |
| KB-1 | 命令面板容器 `role="dialog"` + `aria-modal="true"`，打开时焦点进入、Tab 循环、Esc 关闭并归还焦点 | `oa4rust/frontend/packages/ui/src/components/AppShell.vue` + `focusTrap.ts` | GREEN |
| KB-2 | 弹窗有可访问名（`aria-labelledby` 指向可见标题或 `aria-label`），WCAG 4.1.2 | `oa4rust/frontend/apps/desktop/src/utils/modalFocus.a11yName.contract.test.ts` | GREEN |
| KB-3 | 所有可点击卡片/列表项支持 Enter/Space 激活，tabindex 语义正确 | 各视图（参照 `R494/R496/R527/R533.*KeyboardA11y.contract.test.ts`） | GREEN（既有）+ 新增页 RED·待GREEN |
| TOUCH-1 | 移动动作按钮（审批同意/驳回/发起）命中区 ≥44×44px，置底拇指可达区 | `mobile/src/pages/process/*` | RED·待GREEN |

> 说明：`GREEN` 契约是"回退锁"——任何实现轮若删除 `role="alert"`、砍掉 58 别名、破坏 focusTrap，测试立即 RED。`RED·待GREEN` 契约在转绿前以 `.skip` 挂在测试文件中，断言文本保留。

---

## 三、可执行契约测试规格（Vitest 骨架）

落地测试文件命名沿用现有约定 `<主题>.uxFlow.contract.test.ts`，统一放 `oa4rust/frontend/apps/desktop/src/` 或对应端目录，根目录执行 `pnpm test`（`vitest run`）。骨架模仿 `ListLoadError.a11y.contract.test.ts` 与 `adminNav.test.ts` 的源码读取风格。

### 3.1 PC 导航与路由（对应 TF-NAV-* / TF-ROUTE-*）

```ts
// @vitest-environment node
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { adminNavGroups } from './components/admin/adminNav'

const mainTs = readFileSync(resolve(import.meta.dirname, './main.ts'), 'utf8')
const DOMAINS = ['我的工作台', '审批与任务', '组织与人员', '内容中心', '系统管理']
const TARGET_ROUTES = [
  '/app/workbench/today', '/app/approval/todo', '/app/approval/detail/:id',
  '/app/org/directory', '/app/content/documents', '/app/admin/operations', '/app/studio/query',
]

describe('TF 跨端 UX 契约 · PC 导航与路由', () => {
  it.skip('TF-NAV-1 一级导航恰好五领域且顺序固定（待 t4 转绿）', () => {
    expect(adminNavGroups.map(g => g.label)).toEqual(DOMAINS)
  })
  it.skip('TF-NAV-2 默认视图无 designer/技术模块命名（待 t4 转绿）', () => {
    const text = JSON.stringify(adminNavGroups)
    expect(text).not.toMatch(/designer|query-|cms-|portal-/)
  })
  it.skip('TF-ROUTE-1 目标 IA 路由全集已注册（待 t4 转绿）', () => {
    for (const p of TARGET_ROUTES) expect(mainTs, p).toContain(p)
  })
  it('URL-ALIAS-1 旧 58 条 redirect 别名保留（保护性锁）', () => {
    const aliases = [...mainTs.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length).toBeGreaterThanOrEqual(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
  })
  it('URL-FALLBACK-1 通配兜底 /login 保留（保护性锁）', () => {
    expect(mainTs).toContain("/:pathMatch(.*)*")
    expect(mainTs).toContain("redirect: '/login'")
  })
})
```

### 3.2 移动 tabBar 与审批闭环（对应 MOB-*）

```ts
// @vitest-environment node
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
const pages = JSON.parse(readFileSync(resolve(import.meta.dirname, '../../mobile/src/pages.json'), 'utf8'))
const tabTexts = pages.tabBar.list.map((t: { text: string }) => t.text)

describe('TF 跨端 UX 契约 · 移动 IA', () => {
  it.skip('MOB-TAB-1 五 tab 对齐五领域（待实现轮转绿）', () => {
    expect(tabTexts).toEqual(['工作台', '审批', '通讯录', '内容', '我的'])
  })
  it.skip('MOB-FLOW-1 审批列表+发起+详情闭环（待实现轮转绿）', () => {
    const paths = pages.pages.map((p: { path: string }) => p.path)
    expect(paths.some((p: string) => /process\/detail/.test(p))).toBe(true)
  })
  it('MOB-SCOPE-1 移动不暴露设计器（保护性锁）', () => {
    const paths = JSON.stringify(pages.pages)
    expect(paths).not.toMatch(/studio|designer/)
  })
})
```

### 3.3 表单 / 四态 / 键盘 / 触控

- **表单**：以 jsdom 挂载表单组件，断言必填未满足时 `submit` 被阻止、提交中按钮 `disabled` 且重复调用不新增请求（spy `ApprovalTaskFacade.startProcess` 调用次数 = 1）。
- **四态**：读取组件源码 + jsdom 渲染，断言四态锚点 class / `role` / 文案存在；骨架条件绑定 `v-if="loading"`。
- **键盘**：复用 `AppShell.vue` + `focusTrap.ts` 的 dialog/aria-modal 锚点；新增页参照 `R494.cardKeyboardA11y.contract.test.ts` 模式断言 tabindex/keydown。
- **触控**：读取 `mobile/src/pages/process/*.vue` 样式，断言动作按钮声明了 `min-height >= 44px`（或等价 `min-44` 令牌）。

### 3.4 走查矩阵（真浏览器，截至发布纪律）

| 角色 | 任务流 | PC 断言 | 移动断言 |
|---|---|---|---|
| 普通员工 | 看今日→处理一条审批 | 4 步内、零技术页、详情同上下文动作 | 审批 tab 列表→详情→大按钮同意 |
| 主管 | 批量审批 + 团队出勤 | 批量选择→详情动作；我的团队看出勤异常 | 批量入口可达（只读异常摘要） |
| 管理员 | 内容维护 + 受控设计 | 内容中心对象级页；设计器中心二次确认 | 我的页只读系统概览，无设计器 |
| IT | 日志与部署 | 运行概览→日志/程序，一域闭环 | 我的页只读告警摘要 |

真浏览器走查地址从环境变量/`.local.keys` 注入，本文不写真值；截图产物按台账纪律存 `docs/ops/` 对应轮次文档。

---

## 四、RED → GREEN 门控与 IA 回退拦截

1. **转绿纪律**：`RED·待GREEN` 契约只能由实现轮新增/修改业务代码转绿；禁止通过删除断言、放宽正则、改 `it.skip` 为注释来"伪绿"。独立评审若发现此类操作 = blocker finding。
2. **回退拦截示例**：若后续轮次把 `query-designer` 重新塞回默认导航 → TF-NAV-2 RED；若审批详情被拆回列表拼装 → TF-FLOW-1 RED；若移动 tabBar 退回「消息/考勤」→ MOB-TAB-1 RED；若删除 `role="alert"` → STATE-ERR-1 RED；若 58 别名丢失 → URL-ALIAS-1 RED。
3. **每轮验收**：每轮实现后必须 `pnpm test` 全绿（`待GREEN` 项允许 skip 但断言在册），并附真浏览器走查证据；连续零 finding 才计入"零 finding 轮次"。
4. **四角色门禁**：任一角色在走查矩阵中出现跨领域拼装或技术页暴露，对应 TF-FLOW/MOB-FLOW 契约判 finding。

---

## 五、当前基线契约自检证据（2026-12-02）

对基线 HEAD `2555327e...` 用 OPS API 读取真实源码执行 10 项断言自检，结果 **5 GREEN / 5 RED**：

| 自检 ID | 结果 | 说明 |
|---|---|---|
| TF-NAV（五领域导航名） | RED | 当前仍为六组 58 项旧菜单 |
| TF-ROUTE（目标 IA 路由） | RED | `main.ts` 无 `/app/workbench` 等新路由 |
| TF-STUDIO-HIDE（designer 退出导航） | RED | `adminNav.ts` 含 designer 命名 |
| URL-ALIAS（58 旧别名） | GREEN | 实测 58 条逐字匹配 |
| URL-FALLBACK（/login 兜底） | GREEN | 通配兜底存在 |
| MOB-TAB（新 tab） | RED | 现为 工作台/消息/审批/考勤/我的 |
| MOB-APPROVAL（审批详情闭环） | RED | 现为 process/list + process/start 两页 |
| CP-A11Y（aria-modal） | GREEN | `AppShell.vue` 锚点存在 |
| CP-FOCUS（focusTrap） | GREEN | `focusTrap.ts` 存在（60 行） |
| ERR-A11Y（role=alert） | GREEN | `ListLoadError.vue` 锚点存在 |

结论：断言集**可失败且判定准确**——5 项保护性锁确认现状完好，5 项 IA 目标断言正确识别"当前仍为旧 IA"，具备拦截回退能力。自检命令等价形式见 §六。

---

## 六、验证命令

```bash
cd oa4rust
pnpm test                 # vitest run：全量契约测试（含本文骨架落地后）
pnpm test:contracts       # vitest run tests/contracts：契约子集
pnpm --filter @oa4rust/mobile test   # 移动端测试
git status --porcelain    # 确认仅新增本规格文档，无越界改动
```

> 本轮为规格交付，未落地实际 `.test.ts` 文件（in-scope 仅本规格文档）；§五自检为"规格断言可失败性"的静态验证，非 `pnpm test` 通过声明。实际测试文件由后续实现轮按 §三骨架落地并在该轮 `pnpm test` 验证。

## 七、变更文件

- 新增：`oa4rust/docs/ops/oa4rust-ia-t5-ux-flow-contracts.md`（本文件，CAS expectedRevision=`absent`）。
