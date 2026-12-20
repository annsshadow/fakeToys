# t872 — R31.contentChannels 源码文本断言转行为断言

- 日期：2026-12-21
- 任务：t872（attempt 2 / 548dd7d8；attempt 1 被重分配）
- 目标文件：`oa4rust/frontend/apps/desktop/src/views/R31.contentChannels.contract.test.ts`（note 152 L 行，148 行 / 40 断言 / 0 变异）
- 范围：只改该族测试文件 + 本 note；不碰产品源码、不碰 `.local.keys`、不 git add/commit/push。

## 判据来源

note 152（`docs/work/oa4rust/notes/2026-12-20-152-note088-rebuild-verifiable-remaining.md`）：真渲染行为断言保留；源码接线能由 DOM/调用覆盖则删并注明覆盖者；模板接线用容忍空白正则；不可断言者保留写理由；内存变异元测试删除并注明外部注入覆盖。L 行定义 = 断言 > 40 或行数 > 250 或装配配置/架构/工具源码类（不可 import、jsdom 难断言，保留写理由）。同款收口模板：`R51.taskDetail.contract.test.ts`（note 162）。

## 逐条判断（原 7 it 全源码文本断言 → 新 7 it）

| 原 it | 原断言形态 | 判定 | 新 it / 覆盖者 |
|---|---|---|---|
| 1 三区块+testid | 源码 `indexOf` 区块顺序 + testid | 能行为化 → 改真挂载 DOM | 新 it1：`sections[aria-label]` 顺序 `['栏目概览','栏目列表','返回内容中心']` + testid |
| 2 main.ts 路由接线 | 精确 `indexOf` | 不可行为化（main.ts 副作用不可 import、路由未 export）→ 保留容忍空白正则 + 写理由 | 新 it2：正则 + 覆盖者说明 |
| 3 门面 listColumns GET | 源码接线 | 门面真调用可覆盖 → 改行为断言；装配 `Object.assign` 计数不可行为化 → 保留源码计数写理由 | 新 it3：真调 `contentCenterService.listColumns()` 断言 `calls=[{get,/cms/core/entity/column/list}]` + 源码计数守卫 |
| 4 字段按名 | 源码字段名/破折号/fixture 自证 | 能行为化 → 改真挂载 DOM；fixture 自证 (`Object.keys`) 删 | 新 it4：真渲染字段值 + 缺值破折号 + 数据源说明 + 负向守卫（split/parts/伪造 id/假成功） |
| 5 四态链 | 源码状态机字符串 | 能行为化 → 改真挂载 | 新 it5：error `role=alert`+服务端原因+重试真 `invalidateQueries(['r31','content','channels'])` / empty `role=status`「暂无」/ table 态 |
| 6 无死筛选 | 源码负向 grep | 能行为化 → 改真挂载 | 新 it6：DOM 无 `select`/`input[checkbox]`/筛选按钮文案 |
| 7 router-link 指向+路由守卫 | 精确 `indexOf` | 指向能行为化 → 改真挂载；路由表守卫不可行为化 → 保留正则 | 新 it7：`a[href=/content/documents]` 真指向 + main.ts 路由正则 + 门面导出源码守卫 |

无内存变异元测试（本文件原本就没有），已注明由外部注入反证覆盖。

## 格式无关证明

node 内联对比：把 main.ts 中 `path: '/content/channels'` 改成 `path : "/content/channels"`（冒号加空格 + 双引号）后：
- 旧 needle（`indexOf` 精确多行串）命中 = **false**
- 新容忍空白/引号正则命中 = **true**（原始 also true）

证明断言不再被纯格式变动击穿。

## 注入反证（外部注入，产品源码零改动）

| 注入 | 改动 | 期望 | 实测 | 还原 |
|---|---|---|---|---|
| ① 行为断言 | `ContentChannelsView.vue` 三区块 `aria-label="栏目列表"` → `"栏目列表X"` | 仅 it1 红 | `1 failed \| 6 passed`，`expected ['栏目概览','栏目列表X','返回内容中心'] to deeply equal [...]` | VIEW SHA `0E244997…16F9BD20` MATCH，git diff 空 |
| ② 源码守卫 | `main.ts` channels 路由 `component: () => import(...)` → `redirect: '/login'` | 仅 it2 红 | `1 failed \| 6 passed`，`channels 路由未改 component` | MAIN SHA `1FB64C83…318486A91` MATCH，git diff 空 |

两条注入均精确红（只红目标 it，其余 6 个绿），还原后产品源码 SHA256 逐字一致。

## 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `vitest run R31.contentChannels.contract.test.ts` | `7 passed (7)` EXIT=0 |
| `pnpm typecheck`（oa4rust 全 workspace） | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（58 solutions / 失效 0 / tracked 7585 / .tmp 0 / 规模 5 项） |

## 结论

R31 从 7 个源码文本断言（40 断言）收口为 7 个以真挂载行为断言为主、源码负向守卫为辅（容忍空白正则 + 写理由）的契约。行为断言经外部注入精确证伪，源码守卫经格式无关证明与注入②证伪。产品源码零改动。
