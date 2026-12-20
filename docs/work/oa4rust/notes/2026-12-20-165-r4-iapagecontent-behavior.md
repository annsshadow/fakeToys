# 2026-12-20 R4.iaPageContent 契约断言收口（行为化）

> 任务：t855（note 152 的 M 行）——`apps/desktop/src/views/R4.iaPageContent.contract.test.ts` 6 it/20 断言收口，按 note 152 三范式（t841 DOM 属性→SSR 渲染、t844 生命周期→真挂载 spy、t847 交互→createApp 真挂载）把脆弱源码文本断言改可证伪行为断言。范围仅测试文件 + 本 note，不改产品代码、不 git 操作。

## 结论

6 it 收口为 7 it：4 条真挂载行为断言（今日概览渲染、四角色裁剪、门面调用、待我审批三件套+无表单流转）+ 2 条装配配置断言（路由 component、redirect 作废）用容忍空白/引号的正则。全部可证伪：5 组注入反证各自精确红对应 it，SHA 还原一致；格式无关证明旧 needle 命中 0、新断言 7/7 绿。

## 逐条处置

| 原断言 | 处置 | 可证伪手段 |
|---|---|---|
| it1 WorkbenchToday 存在 + 四角色裁剪源码断言 | 真挂载 DOM：h1/data-testid/四角色卡片集合逐角色断言 | 注入改管理员角色卡片集合→红 |
| it2 门面调用 not 直连字面端点 | 真挂载 + mock 门面调用记录，断言三方法被调用、api.get 未命中 `/message/unread/count` | 注入改门面调用为直连→红 |
| it3 ApprovalTodo 三件套源码断言 | 真挂载 DOM：筛选 input/批量 checkbox/搜索按钮 + listTodo 门面调用 | 注入（结构变动）→红 |
| it4 点开进详情 + 不承担表单流转 | 注入一条待办，断言列表内所有链接 href 以 `/approval/detail/` 开头、无 modal、无 approve/reject | 注入改标题链接→红 |
| it5 路由 component 指向新视图 | 保留源码断言，改容忍空白/引号正则 `path\s*:\s*['"]/workbench/today['"][\s\S]{0,200}?component\s*:\s*[^\n]*WorkbenchToday` | 注入改 component→红 |
| it6 旧 URL 作废 + 目标 IA 路径保留 | 保留源码断言，redirect 用 `redirect\s*:\s*['"]...['"]` 正则、matchAll 全集比对、组件路径用 `routeLiteral` helper | 注入改兜底 redirect→红 |

## 证伪证据

基线 SHA：WorkbenchToday.vue=3D82FDE54A2968BCE683C4593F5FA7319DDD1674EDCD5125EF92E38539CC03AE、ApprovalTodo.vue=26B5B94F7C244147BA29695CC146F9101DBF836E5BA5A9407613A1139FF611EC、main.ts=1FB64C83C32B49C17E81DD4F6599D488FE78ABADDD22344F65EDD6B318486A91。

| 注入 | 篡改点 | 结果 |
|---|---|---|
| A | 管理员角色卡片集合 `pendingContent`→`systemHealth` | 1 failed（四角色裁剪 it），exit 1 |
| B | `workbenchService.listMyTodos`→直连 api.get | 1 failed（门面调用 it），exit 1 |
| C | 标题链接 `/approval/detail/`→`/approval/other/` | 1 failed（详情链接 it），exit 1 |
| D | 路由 component WorkbenchToday→OtherView | 1 failed（路由 component it），exit 1 |
| E | 兜底 redirect `/login`→`/home` | 1 failed（redirect 作废 it），exit 1 |

各注入 SHA 还原一致（True）。注：C 首版断言 `find(a => href.startsWith('/approval/detail/'))` 只找任一详情链接，篡改标题链接时第二处"办理"链接仍命中→未红；改为断言列表内**所有**链接均以 detail 开头后精确红——这是断言不够精确而非缺陷，已修正。

格式无关证明：扰动 main.ts 空白/引号后旧 needle 命中 0，新断言 7/7 绿，SHA 还原一致。

## 门禁

- 定向 vitest：`npx vitest run src/views/R4.iaPageContent.contract.test.ts` → 7 passed，exit 0。
- 类型检查：apps/desktop `npx tsc --noEmit` → exit 0。
- docs-integrity：见下。
- 未改产品代码、未碰 .local.keys、未 git 操作。

## 备注

- 本文件无内存变异元测试（note 152 记为 0）：真挂载 mock 门面已提供调用级可证伪性，无需额外 vi.doMock 元测试。
- main.ts 是路由装配入口（import 即启动 app、routes 内联未 export），createApp 挂载范式不适用；该 2 it 保留配置源码断言但正则化，与 t812/t814/t820/t832/t851 同口径。
- note 编号 162 被并发占用（`2026-12-20-162-r511-search-domains-behavior.md`），顺延 163。
