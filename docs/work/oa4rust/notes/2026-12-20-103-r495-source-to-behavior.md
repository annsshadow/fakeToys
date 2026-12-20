# 2026-12-20 R495 源码断言转行为断言（t691）

> 任务：按 note 088 的 P0 排序取第一个未处理族，把源码文本断言转成行为断言；能行为化→真挂载/真调用断言 DOM 或请求，冗余→删除并注明覆盖者。
> 范围：仅 `oa4rust/frontend/apps/desktop/src/views/R495.teamAttendanceExceptions.contract.test.ts` + 两份 note。不改产品代码。

## 选族与判据

note 088 逐文件表 + Top 10 排序：第 1 名 JPushApp.test.ts（68 条）已由 t690 处理；R487 已由 t678 处理——跳过。下一个未处理 P0 族即 **R495.teamAttendanceExceptions.contract.test.ts（27 条，对象 AsyncState.vue / MyTeamView.vue / domainFacades.ts）**。git status 取证时该文件与三对象源码均干净、无 concurrent 占用。

原文件 59 行、5 个 it，27 条断言全部是源码文本断言（`STARTED.includes('processStartService.xxx')` / `toContain('v-model="values"')` 类：断言门面端点字符串、视图源码片段、AsyncState/StatusTag 源码片段）。判定：**全部可行为化**——对象是可挂载 Vue 组件 + 门面方法 + 已有 R589/T3 的 jsdom 挂载 harness 先例。

## 逐条判断表

| 原断言族 | 判定 | 新行为断言（it） |
|---|---|---|
| ① 门面走 `/attendance/.../filter/list` 端点，不改团队成员方法端点 | 可行为化 | ① 真调用 `orgPersonService.listTeamAttendanceExceptions()`→挂载期 GET 该端点一次；`teamMembers`/`addTeamMembers` 端点不变（真调用断言） |
| ② 视图 useQuery 消费该端点、渲染真实数据 | 可行为化 | ② 真挂载视图 + late 行夹具→断言 GET 发生一次、行渲染、不含"数据源暂不可用"旧文案 |
| ③ isAttendanceException 非 normal 过滤（normal/数字别名 1 不计）+ StatusTag 中文 + tone-map/label-map | 可行为化 | ③ 四行夹具（late/normal/'1'/bogus）→断言只渲染 2 行、中文状态、英文枚举不出现、`.o2-status--warn`/`--danger` class 真渲染 |
| ④ AsyncState 三态 + role=alert + retry | 可行为化 | ④ 空/失败/加载三态→断言空态文案、`role=alert`+后端原文、重试按钮点击后再发一次请求、`role=status` 加载文案 |
| ⑤ 行渲染日期/人员/中文状态（缺字段显示 —）+ 区块 role/aria-label | 可行为化 | ⑤ 两行夹具→断言 `aria-label`/`role`、日期/人员/中文状态文本、缺字段显示 `—` |

无冗余删除项、无「不可行为化保留」项——5/5 全部转为行为断言。

## 实现要点

- 全文重写为 `// @vitest-environment jsdom` + `createApp`/`h`/`nextTick`/`ref` 真挂载 MyTeamView，router-link 桩；沿用 R589.teamLeaderGuidance.contract.test.ts 的 `useQuery` mock（data/error/isLoading 为 ref，挂载自动跑 queryFn，返回 `{data,error,isLoading,refetch}`）。
- `vi.mock('@oa4rust/sdk')` 的 `api.get` 按 path 分发：成员/部门/账号返回 okEnvelope；考勤明细端点按夹具返回 okEnvelope / errEnvelope / 永不 resolve 的 Promise（加载态）。门面 `guardEnvelope` 对 `type:'error'` 抛 ApiError，加载错误文案经 `extractErrorMessage` 传到 AsyncState。
- 关键口径：非 normal 且非数字别名 `'1'` 才计异常（`isAttendanceException`）；状态经 `StatusTag` 的 label-map/tone-map 中文化，未知状态兜底"其他异常"、`o2-status--danger`。

## 证伪（两条，均还原 SHA 一致）

1. **注入证明**：把 `MyTeamView.vue` 的 `function isAttendanceException(row): boolean { const s = attendanceStatus(row); return s !== 'normal' && s !== '1' }` 临时改为 `return true` → it③ 精确红：`expected [ …(4) ] to have a length of 2 but got 4`（line 140 `expect(rows).toHaveLength(2)`）；其余 4 it 仍绿。还原后 SHA256 前后均 `3B96E387233B21B865A9ADA7D8AD32F0744FC397B39EA9E8CEAC13D4BA59C02D`，`SHA_MATCH=True`。
2. **格式无关证明**：只把源码中 `:tone-map="ATTENDANCE_TONES"` 改成单引号 `:tone-map='ATTENDANCE_TONES'` → 旧 needle `contains` 由 True 变 False（旧源码文本断言必红），而新行为断言 5/5 仍绿（`FORMAT_TEST_EXIT=0`）；还原后 SHA 同上一致。证明新断言不绑源码文本形态。

> 过程中一次假阳性：it③ 测试数据 `personId: 'p-late'` 被 `/\blate\b/` 命中导致红，改为 `p-1..p-4` 后绿；教训——行为断言里检查英文枚举不出现时，测试数据标识符不得含该枚举词。

## 门禁（exit code）

- 定向 `vitest run apps/desktop/src/views/R495.teamAttendanceExceptions.contract.test.ts`：`5 passed (5)`，`EXIT=0`
- `pnpm typecheck`（7 个 workspace 项目）：`EXIT=0`
- `node scripts/check-docs-integrity.mjs`：58 solutions / 0 失效，`EXIT=0`
- 全量 `vitest run --reporter=dot`：首轮 1 失败（`R487.startProcess.contract.test.ts` 的源码文本断言，因 `StartProcessView.vue` 正被并发 teammate 改动而漂移）；单跑 R487 `4 passed` 确认稳定绿、git status 确认该文件已收口干净后重跑全量 → `366 passed (366)` / `2705 passed (2705)`，`EXIT=0`。该失败非本任务改动引入、不在本任务 in-scope，未越界修。

## 变更文件

- `oa4rust/frontend/apps/desktop/src/views/R495.teamAttendanceExceptions.contract.test.ts`（全文重写为行为断言）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（标注 R495 族已处理）
- 本 note
