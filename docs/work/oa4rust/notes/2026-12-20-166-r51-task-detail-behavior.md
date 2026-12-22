# R51.taskDetail 源码文本断言 → 行为断言（t856 / note 152 M 行）

- 任务：t856（attempt 2 / `cf3c137b-da3c-450b-9ada-e07979e76ff3`，attempt 1 被重分配），note 152 M 行。
- 目标文件：`oa4rust/frontend/apps/desktop/src/views/R51.taskDetail.contract.test.ts`（原 159 行 / 4 it / 21 断言 / 0 变异）。
- 目标源码：`ApprovalTaskDetail.vue`（SHA256 `CEE2F8DA...BEA90A`）、`packages/apis/src/domainFacades.ts`（SHA256 `A337BA11...99D95AAA`）—— 本任务**零改动**，两次注入后 SHA256 均还原一致。
- 范围：只改该族测试 + 本 note；未编辑 note 088/134/152；未碰 `.local.keys`；未做 git 操作。
- note 编号避撞：已有 150/151/154/160/161 多份，用 162。

## 一、原断言逐条判断（改前，4 it / 21 断言）

| it | 原形态 | 判定 | 处置 |
| --- | --- | --- | --- |
| it1 `has()` 视图存在 | 文件存在 | 无法行为化（文件存在守卫） | 保留 |
| it1 `data-testid="approval-task-detail-view"` | 模板接线源码文本 | 真挂载 DOM 可覆盖 | 删，覆盖者=新 it3 `querySelector` |
| it1 `route.params.id` | 源码接线 | 真挂载 calls 命中 DETAIL_PATH 可覆盖 | 删，覆盖者=新 it3 calls 含 id |
| it1 `approvalTaskService.getTaskDetail/listAttachments/listFlowLog` | 门面调用接线源码文本 | 真挂载 calls 三端点可覆盖 | 删，覆盖者=新 it3 三端点断言 |
| it1 `not.toMatch(api.get\|post\|put\|delete)` | 源码级负向守卫 | jsdom 无法断言「源码没写某代码」 | 保留，改容忍空白正则 + 理由 |
| it1 `MAIN_TS` 路由 path/name 正则 + redirect 负向 | 路由配置源码文本 | main.ts 入口有副作用不可 import、路由未 export | 保留，改容忍空白正则 + 理由 |
| it2 `basic.title/activity/person/start_time/task_status/work/end_time` 字段名 | 模板接线源码文本 | 真挂载 DOM 值可覆盖 | 删，覆盖者=新 it4 真实字段进 DOM |
| it2 伪字段 `basic.processName/applicationName/creator/createTime` 禁止 | 源码负向 + fixture 形状 | 真渲染 DOM 不含伪值可覆盖 | 删，覆盖者=新 it4 DOM 不含「流程名称：/应用名称：」 |
| it2 语义标签 当前环节/处理人/任务状态/开始时间/截止时间/工作编号 | 模板接线源码文本 | 真挂载 DOM 可覆盖 | 删，覆盖者=新 it4/it5 |
| it2 数据源说明文案 | 模板接线源码文本 | 真挂载 DOM 可覆盖 | 删，覆盖者=新 it4 `toContain` |
| it2 `?? '—'` 缺值占位 | 模板接线源码文本 | 真挂载 DOM 占位可覆盖 | 删，覆盖者=新 it5 标签+破折号正则 |
| it2 `not.toMatch(split/parts[n])` 位置拆分 | 源码级负向守卫 | jsdom 无法断言 | 保留，改容忍空白正则 + 理由 |
| it3 门面真调用 `calls === [GET DETAIL_PATH]` | **真调用行为断言** | 保留 | 原样保留为新 it2 |
| it3 `Object.keys(REAL_DETAIL).sort()` + 4×`not.toHaveProperty` | **fixture 自证**（只锁测试自己的常量） | 无产品行为，且被真渲染覆盖 | 删除并注明 |
| it4 真渲染（真实字段进 DOM / 分钟精度 / 中文状态 / 数据源说明 / 空洞注入占位） | **真挂载行为断言** | 保留 | 拆为新 it4（真渲染）+ it5（缺值占位）两独立 it |

「本文件本来就没有内存变异元测试」：原 4 it 无 `replaceOnce`/`new Function` 内存变异，故无此类可删；外部注入反证见第三节。

## 二、重写后断言（5 个独立 it）

- it1 文件存在 + 源码级负向守卫（不直连 api、禁 split/parts、main.ts 路由未 redirect）——容空白正则。
- it2 门面 `getTaskDetail(DETAIL_ID)` 真调用 → `calls` 精确等于 `[{get, DETAIL_PATH}]`。
- it3 真挂载：根 testid 进 DOM、`calls` 命中 getTaskDetail/listAttachments/listFlowLog 三端点、详情加载零 POST。
- it4 真渲染：title/activity/person/work 真实值进 DOM、起止时间分钟精度、任务状态中文、数据源说明、伪字段不伪造。
- it5 缺值诚实占位：空洞响应下 6 个语义标签均以 `破折号` 占位。

行为断言机制：`mountDetail()` 真挂载视图（mock vue-query/router/sdk 隔离外部依赖），从 DOM `textContent` 读渲染结果、从共享 `calls` 数组读真实发出的端点调用；门面真调用由 `await import(FACADE)` 后真调用门面、断言 `calls`。均为调用覆盖 / DOM 覆盖，非源码字符串比对。

## 三、注入反证（改坏产品代码 → 精确红）

**注入① 门面端点（验 it2/3/4 真调用链）**：`domainFacades.ts:105` `/processing/task/${id}` → `/processing/taskX/${id}`。
- 结果：`3 failed | 2 passed`，仅 it2/3/4 红（it2 `calls` 不匹配、it3 `未调 getTaskDetail 真端点`、it4 `真实字段未渲染：R51-真实标题`），it1/5 绿。精确命中所有依赖真端点的行为断言。
- 还原 SHA256 `A337BA11...99D95AAA` = 基线，MATCH=True。

**注入② 视图标题渲染（验 it4 DOM 真渲染）**：`ApprovalTaskDetail.vue` `displayTaskTitle(basic.title)` → `displayTaskTitle(basic.work)`。
- 结果：`1 failed | 4 passed`，仅 it4 红：`AssertionError: 真实字段未渲染：R51-真实标题-审批任务: expected '任务基本信息数据源不提供...' to contain 'R51-真实标题-审批任务'`（:139）；其余 4 it 绿。**单点精确红**。
- 还原 SHA256 `CEE2F8DA...BEA90A` = 基线，MATCH=True。

## 四、格式无关证明（只改空白）

- MAIN_TS 路由：内存把 `path: '/approval/detail/:id',` → `path :  '/approval/detail/:id'  ,`（冒号前后加空格）。
  - 旧 needle `/path: '\/approval\/detail\/:id',\s*name: 'ApprovalTaskDetail'`：命中 0（OLD_NEEDLE_HITS_IN_MUTATED=false）。
  - 新容忍空白正则 `/path\s*:\s*'\/approval\/detail\/:id'\s*,\s*name\s*:\s*'ApprovalTaskDetail'/`：命中 1（NEW_REGEX_HITS_IN_MUTATED=true），原文亦命中。
- api 负向守卫：`api.get(x)` → `api. get (x)`（加空格）。旧 needle `/api\.(get|post|put|delete)\(/` 命中 0；新正则 `/api\.\s*(?:get|post|put|delete)\s*\(/` 命中 1。视图当前无直连 api（VIEW_HAS_NO_DIRECT_API=true）。
- 全程在内存中用 `node -e` 对比，未改任何产品文件；测试文件正则放宽后复跑仍 5 passed。

## 五、门禁

| 命令 | exit |
| --- | --- |
| `cd oa4rust; node_modules\.bin\vitest.cmd run frontend/apps/desktop/src/views/R51.taskDetail.contract.test.ts`（5 passed） | 0 |
| `cd oa4rust; pnpm typecheck`（`pnpm --recursive run typecheck`，7/8 workspace 项目含 desktop，全 Done） | 0 |
| `cd 仓库根; node scripts/check-docs-integrity.mjs`（58 solutions/失效 0/tracked 7563/.tmp 0/规模 5 项） | 0 |

全部 EXIT=0。定向测试在两次注入还原 + 格式证明后复跑仍 5 passed、EXIT=0。产品源码两文件全程零净改动。

## 六、理由备忘

- 源码级负向守卫（不直连 api / 禁 split/parts / main.ts 路由未 redirect）保留理由：这三条断言的是「源码没写某代码」，jsdom 挂载后无法从 DOM 或调用序列证明其反面——门面内部本就调 api.get，真挂载 calls 里一定有 api.get，无法区分「视图直连」与「门面直连」；位置拆分属于实现细节非用户可观察行为；main.ts 入口 import 即启动 app、路由未 export，无法真挂载断言。三者都用容忍空白正则钉住，格式无关证明已给。
- fixture 自证删除理由：`Object.keys(REAL_DETAIL).sort()` 与 `not.toHaveProperty` 只锁测试自己定义的常量，不触发产品代码，零行为价值；「端点无伪字段」的产品语义已由注入①的端点真调用 + it4 DOM 不含伪值覆盖。
