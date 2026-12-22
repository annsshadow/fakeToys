# R577.calendarRenameRemove 源码文本断言 → 行为断言（t830 / note 088 #39）

- 任务：t830（attempt 2 / `f06cc37d-61e4-40a9-9722-4887d4a8857b`，attempt 1 被重分配），note 088 分诊表 #39。
- 目标文件：`apps/desktop/src/views/R577.calendarRenameRemove.contract.test.ts`（原 295 行 / 10 it）。
- 目标源码：`apps/desktop/src/views/CalendarApp.vue`（本任务**零改动**，SHA256 全程一致：`1D6DDCE5D8E6D47E404750DAEAFA98F440120098ECEE2563763545AF0599D699`）。
- 范围：只改该族测试 + 本 note；未编辑 note 088/134；未碰 `.local.keys`；未做 git 操作。
- 先数防漏判：分诊表 #39 标注「0 条断言」是误判——断言被 helper（`GUARDS`/`failuresOf`/`evalWith`/`replaceOnce`）包裹，自动扫描未识别，实为「源码文本断言 + new Function 切片执行 + 内存变异元测试」混合体，共 10 it。

## 一、原测试逐条判断（改前，295 行 / 10 it）

| it | 原形态 | 判定 | 处置 |
| --- | --- | --- | --- |
| 基线 | `failuresOf(source)).toEqual([])` 聚合 6 个 GUARDS | 源码文本断言聚合元测试 | 删；GUARDS ①/②/③/⑤ 由行为 it 覆盖、④/⑥无法行为化改正则 |
| ① | `managerSection().toContain('data-testid="..."')` 入口位置 | 模板接线源码文本断言 | 保留原意，改容忍空白/引号正则（新①）；node 环境无 DOM，见第六节 |
| ② | `evalWith(toggleRenameForm)` 真执行 + 模板 `toContain` v-model/aria-label | 行为断言 + 模板源码文本 | 行为部分原样保留；模板断言改容忍空白正则（新②） |
| ③ | `evalWith(renameActiveCalendar)` 真执行 | **行为断言（调用覆盖）** | 原样保留为新③：断言 api.post 路径/body、trim、toast、刷新、activeCal/表单状态 |
| ④ | `evalWith(removeActiveCalendar)` 确认通过分支 | **行为断言** | 原样保留为新④：确认原文、POST remove、清空、刷新 |
| ⑤ | `evalWith(removeActiveCalendar)` 确认取消分支 | **行为断言** | 原样保留为新⑤：不发请求、状态不变 |
| ⑥ | `evalWith(renameActiveCalendar)` 失败分支 | **行为断言** | 原样保留为新⑥：activeCal 不变、提示后端原因、不刷新 |
| 反证①②③ | `replaceOnce` 改源码字符串 + `failuresOf` 判红 | 内存变异元测试 | 删除；由外部注入反证（第三节，改产品源码真实行为）覆盖 |

GUARDS ①-⑥ 的覆盖去向：①改名端点→新③ `calls` 断言；②删除确认+端点→新④ `confirms`/`calls` 断言；③成功后刷新→新③/④ `loads` 断言；⑤改名预填→新② `evalWith` 断言 `calRenameForm.value.name`；④入口位置→新①正则；⑥死分支清理→新⑦正则。

`replaceOnce`/`failuresOf`/`GUARDS` 全部移除；`sliceFunction`/`toJs`/`evalWith`/`managerSection` 保留（行为执行机制 + 分区定位）。

## 二、重写后断言（7 个 it，6 行为 + 1 源码级）

- ①改名/删除入口在日程管理分区内（容忍空白正则）。
- ②改名表单预填 `activeCal.name`（evalWith 行为）+ 输入绑定 v-model/aria-label（正则）。
- ③改名 `POST /calendar/calendar/update {id,name}`（trim）、toast、刷新 my、更新 activeCal、关表单、复位的 renamingCal。
- ④删除：确认原文 → `POST /calendar/calendar/remove {id}`、toast、清空 activeCal、刷新 my。
- ⑤删除点取消：不发请求、activeCal 不变。
- ⑥改名失败：activeCal 不变、提示「日历改名失败: 后端拒绝」、不刷新、renamingCal 复位。
- ⑦calWriteCE 不含真实 API 路径字面量 `'/calendar/core/entity/'`、`prompt(`、死分支 `op === 'cal(Update|Remove)'|'event'`（源码级负面守卫，理由见第六节）。

行为断言机制：`sliceFunction` 从源码切出真实函数声明 → `toJs` 去类型标注 → `new Function` 注入 mock scope（`api.post`/`toast`/`loadCalendars`/`confirmMsg` + ref 形态的 `{value}`）执行 → 断言调用序列与状态变更。这是「调用覆盖」行为断言，非源码字符串比对。

## 三、注入反证（改坏行为 → 精确红）

- 变异：CalendarApp.vue:294 `api.post('/calendar/calendar/update'` → `api.post('/calendar/core/entity/calendar/update'`（改名落到不可用轨道）。
- 结果：`1 failed | 6 passed`，**仅 ③ 红**：`AssertionError: expected [ { …(2) } ] to deeply equal [ { …(2) } ]`（`calls` path 断言，:113）；其余 ①②④⑤⑥⑦ 绿。精确红成立。
- 还原 SHA256：`1D6DDCE5...F0599D699` = 基线，MATCH=True；`git diff --stat` 产品源码 0 行。

## 四、格式无关证明（只改空白）

- 变异：模板 `data-testid="calendar-rename-entry"` → `data-testid = "calendar-rename-entry"`（等号两侧加空格）。纯空白，语义不变。
- 旧 needle：`OLD_NEEDLE_PRESENT=False`（原①的 `toContain('data-testid="calendar-rename-entry"')` 必红）。
- 新断言：`NEW_REGEX_WOULD_MATCH=True`，7 passed（仍绿，EXIT=0）。
- 还原 SHA256：`1D6DDCE5...F0599D699` = 基线，MATCH=True。

## 五、门禁

| 命令 | exit |
| --- | --- |
| `cd oa4rust; node_modules\.bin\vitest.cmd run frontend/apps/desktop/src/views/R577.calendarRenameRemove.contract.test.ts`（7 passed） | 0 |
| `cd oa4rust; pnpm typecheck`（`pnpm --recursive run typecheck`，7/8 workspace 项目含 desktop，全 Done） | 0 |
| `cd 仓库根; node scripts/check-docs-integrity.mjs`（58 solutions/失效 0/tracked 7537/.tmp 0/规模 5 项） | 0 |

全部 EXIT=0。定向测试在格式/注入还原后复跑仍 7 passed、EXIT=0。产品源码 CalendarApp.vue 全程零净改动。

## 六、理由备忘

- ①入口位置源码级保留理由：本文件 `@vitest-environment node`，无 DOM；入口是模板 `data-testid` 接线，真挂载需切 jsdom + 铺开 CalendarApp.vue（793 行）的 SDK/router 依赖，成本高且不验证端点行为；用容忍空白/引号的正则仅钉住「两个入口在日程管理分区内」这一接线事实，改名/删除的真实行为已由新③④断言。格式无关证明中该正则仍绿。
- ⑦死分支清理源码级保留理由：该守卫是「某 API 路径/prompt 分支**不存在**」的负面断言，行为上无法证明（无法触发一个已删除的分支去观察）；calWriteCE 保留的 calCreate 分支行为不在 R577 验收范围。用精确匹配真实 API 路径字面量（带引号+前导斜杠，避免误伤注释里的「core/entity」字样）的正则钉住，格式无关。
- 内存变异元测试（反证①②③）只验证「helper 随源码字符串变化」，不验证用户行为；外部注入反证（第三节）直接改产品源码真实行为、更严格且落在真实端点上，故删除。
