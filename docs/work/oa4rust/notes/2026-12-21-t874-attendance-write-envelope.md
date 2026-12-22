# AttendanceApp.writeEnvelope 断言收口

- 日期：2026-12-21
- 任务：t874（attempt 1，attempt_id `d54684f3-52a0-4bc3-a8d6-42d7a4e43fb7`）
- 目标文件：`oa4rust/frontend/apps/desktop/src/views/AttendanceApp.writeEnvelope.contract.test.ts`（493 行 / 3 个 describe / 1 内存变异）
- 被测源码：`oa4rust/frontend/apps/desktop/src/views/AttendanceApp.vue`（2408 行）

## 一、清单（改前）

| # | 行 | 类型 | 内容 |
| --- | --- | --- | --- |
| ① | 12–45 `extractFn` | 源码切片 | 用精确签名字符串 `indexOf` 定位函数，再按括号配对截取 |
| ② | 47–69 `stripTs` | **内存变异** | 22 条正则手写改写源码（去 TS 类型、`as`、泛型） |
| ③ | 71–78 | 静默兜底 | 提取失败时 `succeeded = () => true`、`guarded = 透传` |
| ④ | 434–451 | 真执行 | `writeSucceeded` / `guardedWrite` 6 条信封语义 |
| ⑤ | 453–493 | 真执行 | 29 个写入口 × 2（type:error 不误报成功且透传 message；type:success 成功 toast 与副作用） |

`git ls-files` 确认存在；`git status --porcelain` 对该文件无输出。

## 二、判断表

| # | 判定 | 处理 |
| --- | --- | --- |
| ① | 整页真挂载需 mock 2408 行页面的全部依赖，成本过高；按分诊保留源码写入口检查并写理由 | 保留，但改为**按函数名正则**定位（参数换行/空白/默认值不影响），并显式 throw 替代静默兜底 |
| ② | 手写正则在内存里改写源码，属内存变异 | **删除**；改用真实 TypeScript 编译器 `ts.transpileModule` |
| ③ | 提取失败会静默通过 | 删除；改为 `throw new Error(...)` |
| ④ | 真执行的信封语义 | 保留（每条独立 it） |
| ⑤ | 真实写入口的 token 检查（每个都经过 guardedWrite） | 保留（每个入口独立 it） |

结果：64 个 it 全保留；0 条内存变异；1 组源码级检查带理由保留。

## 三、测试结果

`npx vitest run src/views/AttendanceApp.writeEnvelope.contract.test.ts` → 64 passed。

## 四、注入反证（对 AttendanceApp.vue）

| 注入 | 结果 |
| --- | --- |
| `writeSucceeded` 的 null 分支改成 `return true` | 仅「undefined/null 判失败」红 |
| `reciveDetailById` 里 `guardedWrite(api.post(...))` 去掉守护 | 仅该入口的 type:error 用例红 |
| `archiveOne` 成功文案 `已归档` → `完成` | 仅该入口的 type:success 用例红 |

三次注入后均还原，SHA256 `383934EEDD3F865BEF40D24DBE86FA2B8C70E566FBB3A8BCFF737530DDD199AE` 前后一致。

## 五、格式无关证明

把 `async function auditAppealV2(a: A, auditStatus: string) {` 重排为多行参数：

- 旧精确签名 needle 命中 = False。
- 新按名正则提取：64 passed。
- 之后已还原（SHA 一致）。

## 六、门禁

- 定向 vitest：64 passed。
- typecheck：`apps/desktop` `npx tsc --noEmit` → exit 0。
- docs-integrity：exit 0（失效 0，tracked 7579）。

## 七、纪律

只改该族测试与本 note；未碰 `.local.keys`；未做任何 git 操作。
