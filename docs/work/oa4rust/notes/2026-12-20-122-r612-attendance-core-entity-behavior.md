# R612 考勤核心实体六入口：源码截取 → 真挂载行为测试（t750）

- 尝试：attempt 2，`attempt_id = e410876d-7960-42bb-bac5-dc64a4005f49`
- 盘点行：note 088 第 133 行 `apps/desktop/src/views/R612.attendanceCoreEntityForms.contract.test.ts`（对象 `AttendanceApp.vue`，6 条源码断言，P0）

## 为什么改

旧文件把 `AttendanceApp.vue` 里的 `async function attCoreEntity(op: string)` 整段截出来，用 `new Function` 执行，断言的是源码文本与截取函数在沙箱里的行为。它测不到真实页面：入口按钮是否真的渲染、表单是否真的用 v-model 绑定、`guardedWrite`/`toast`/`confirmMsg`/`loadData` 是否真的被接线。另带 3 条变异体元测试（⑥⑦⑧），只自证测试自身。

## 换成什么

同文件改为真挂载 `AttendanceApp`（`@vitest-environment jsdom` + `createApp`）：

- mock `@oa4rust/sdk` 传输层：记录写请求；明细列表路径 `/attendance/assemble/control/attendancedetail/filter/list?month=` 计次；其余读请求返回空数据。
- mock `@oa4rust/sdk/vue` 的 `useSession`、`../utils/toast`（捕获 success/error，`confirmMsg` 记录并返回可配置结果）、`../utils/localPrompt`（`LocalPromptHost` 桩 + 调用计数）、`@tanstack/vue-query`（`useQuery` 执行真实 `queryFn`；`useQueryClient().invalidateQueries` 按 queryKey 重跑已注册查询）。

5 条行为断言：

1. 六个入口（建/改/删考勤记录、建/改/删考勤规则）各自打开内联表单与对应输入框，全程浏览器 prompt 调用计数为 0。
2. 表单 label 全中文；空值提交出现 `role="alert"` 的中文错误，且不发请求（人员账号、规则开始时间两例）。
3. `recordCreate` 的真实请求体逐字：`POST /attendance/core/entity/record/create`，`{ userId, checkInTime, status: 'normal' }`。
4. 删除类保留二次确认：取消不发请求，确认才发 `POST /attendance/core/entity/record/{id}/delete`；规则删除同理。
5. 成功后有 toast 且明细列表请求次数 +1（`loadData()` 真的接线）。

⑥⑦⑧ 删除：覆盖者 = 本单外部注入证明，不再用「改回坏代码 → 测试必红」的自证元测试。

## 可证伪

- 注入：删掉 `attCoreEntity` 里的 `if (!userId) { form.error = '请输入人员账号'; return }` → 只有 ② 失败：`AssertionError: expected '请输入打卡时间' to contain '请输入人员账号'`。
- 还原：`AttendanceApp.vue` SHA256 前后均 `383934EEDD3F865BEF40D24DBE86FA2B8C70E566FBB3A8BCFF737530DDD199AE`（`git status` 干净）。
- 格式无关：把模板里 `@click="openConfigForm('recordCreate')"` 改成 `@click='openConfigForm("recordCreate")'`、`data-testid="attendance-config-error"` 改成单引号 → 旧源码测试 3 条红（①、②、⑥），新行为测试 5/5 绿。还原后 SHA 同上。

## 门禁

- `npx vitest run src/views/R612.attendanceCoreEntityForms.contract.test.ts` → 5 passed。
- `pnpm typecheck` / 全量 `pnpm test` / docs-integrity 结果见任务报告。
- 未 `git add`/commit/push；未触碰 `.local.keys`。
