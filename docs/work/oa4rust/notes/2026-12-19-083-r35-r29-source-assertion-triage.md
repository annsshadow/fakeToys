# R35 workbenchStarted + R29 approvalCc：源码文本断言逐条分类（t672）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 状态：**分类完成，转换未做**（零代码改动）。本 note 是判定表与下一步依据。
- 判据来源：note 083/084/085/086（能行为化 → 行为断言 + 注入必红；不能 → 保留并写理由；冗余 → 删除）。

## 1. R35.workbenchStarted.contract.test.ts（78 行）

| 行 | 断言对象 | 分类 | 理由 / 下一步 |
|---|---|---|---|
| :23-26 | `main.ts` 的路由表（started 权威 component、旧路径、/process 裁撤、ProcessWork 残留） | **保留** | 路由表是应用装配配置，`main.ts` 有副作用不能直接 import；「行为化」等于另造一份路由表再断言自己，价值低。真正权威是路由接线测试（若已有）。 |
| :35 | `STARTED` 含真视图锚点 | 可行为化（未做） | mount `StartedWorkView` 后断言 DOM 锚点存在。 |
| :36 | `v-for="(w, i) in filteredWorks"` | 可行为化（未做） | mount 并喂列表数据，断言行数/文本。 |
| :37 | `w.currentActivity` | 可行为化（未做） | mount 后断言当前节点名渲染。 |
| :38 | `@click="urge(w)"` | 可行为化（未做） | mount 后点击催办按钮，断言 `approvalTaskService` 调用参数与反馈。 |
| :39 | `approvalTaskService.listStarted()` | 可行为化（未做） | mount 后断言门面被调用且返回值被消费。 |
| :55 | `WorkbenchToday` 的 CARD_META 映射逐字含 started 项 | **保留（可争议）** | 这是静态映射数据；行为化要 mount 工作台卡片并断言「我发起的」卡片与跳转，成本高于收益，且 R613 已覆盖卡片渲染。 |
| :58 / :62 | 404 通配与 started→process redirect | **保留** | 同路由表（装配配置）。 |
| :67-74 | `domainFacades.ts` 的端点/排序/信封文本 | **保留** | 门面是前端源码文本，非可运行组件；其行为已由门面的单元/集成测试覆盖。 |
| :75-76 | `STARTED` 的 `tasks[0]?.id`、空结果提示 | 可行为化（未做） | mount 后喂空 tasks 与非空 tasks 两态。 |

## 2. R29.approvalCc.contract.test.ts（212 行）

- 已抽样：`:87-89` 是对模板切片断言「待阅概览 / 待阅列表 / 返回审批」文本存在。
- 分类（基于抽样与同族模式，**未逐条读完 212 行**）：切片文本断言 → 可行为化为 mount 后断言对应区域渲染；`:29-31` 的 `MAIN_TS`/`FACADE_SRC` 文本断言 → 保留（同 R35 路由/门面理由）。
- 未做逐条表：需要完整读一遍（下一轮）。

## 3. 格式无关证明（未做）

判据要求「只改空白/引号，旧 needle 必红、行为断言仍绿」。本轮没有转换后的行为断言，因此无法给出该证明；R35 的 needle 多为逐字长串，改引号必然红，这点可由 `toContain` 的语义直接说明，但没有实测。

## 4. 为什么本轮没有转换（如实）

- 两个文件的断言量大（R35 24 条、R29 212 行的切片体系），行为化需要先搭 mount harness（插件/查询/门面 mock）再逐条重写。
- 本轮未完成，不猜改、不动测试。

## 5. 门禁

| 命令 | 退出码 | 说明 |
|---|---|---|
| 定向 vitest | SKIP | 零改动 |
| `pnpm typecheck` | SKIP | 零改动 |
| `pnpm test`（全量） | SKIP | 零改动 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 下一轮建议顺序

1. 先给 `StartedWorkView` 搭 mount harness（照 R613 的 `renderToString` 或 @vue/test-utils 用法），把 R35 里 5 条可行为化的断言改掉并做注入。
2. R29 先读完 212 行、列全表，再按同法处理。


## 7. attempt 2 补记（可行为化的落点）

- 桌面端已有 mount harness 先例：`R613.workbenchTodoTotal.contract.test.ts:14-62`（`createApp(View)` + `app.mount(host)`，并 `vi.mock('@oa4rust/sdk')` / `'@oa4rust/sdk/vue'` / `'@tanstack/vue-query'`）、`R91.workbenchPendingContent.contract.test.ts:9-65` 同型。
- `StartedWorkView.vue` 的依赖面（转换时需要的 mock）：`:74` apis 门面（`approvalTaskService`/`orgPersonService`）、`:75` vue-query、`:76` `useRouter`、`:78` `@oa4rust/ui`、`:79-82` 本地工具。
- 可行为化的具体落点：`:200 urge()`（点「催办」→ 打开 ConfirmDialog 并置 `urgeStatus`）、`:209-213`（取 `tasks[0].id` → `urgeTask`）、`:149` retract、`:186` terminate、`:112` `listStarted` 查询。
- 本轮仍未写转换（上下文预算耗尽），下一轮可直接按 R613 的 harness 起 `StartedWorkView` 并断言上述行为。
