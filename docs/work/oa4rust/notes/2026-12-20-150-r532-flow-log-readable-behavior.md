# R532.flowLogReadable 源码文本断言 → 真挂载行为断言（t826 / note 088 #35）

- 任务：t826（attempt 2 / `29d8692a-0d29-4108-9536-fc210d1ff716`，attempt 1 被重分配），note 088 分诊表 #35。
- 目标文件：`apps/desktop/src/views/R532.flowLogReadable.contract.test.ts`（原 273 行 / 10 it）。
- 目标源码：`apps/desktop/src/views/ApprovalTaskDetail.vue`、`ApprovalDoneView.vue`（本任务**零改动**，SHA256 前后一致：Detail=`CEE2F8DA0769ACFF78923BA1DCCD1B077DC01653FDD77CDAD5B3FB7B73BEA90A`，Done=`F8F1216CCE951C2786E79ED2E2CB78D6D0BE3972A1D8E6F8C4D6BEDAE999DFE0`）。
- 范围：只改该族测试 + 本 note；未编辑 note 088/134；未碰 `.local.keys`；未做 git 操作。

## 一、原测试逐条判断（改前，273 行 / 10 it）

分诊表 #35 标注「1 条断言」是误判——断言被 helper（`expectReadable`/`composeLine`/`loadHelpers`/`mutate`）包裹，自动扫描未识别，实为「源码文本断言 + new Function 抽取执行 + 内存变异元测试 + 真挂载」混合体。

| it | 原形态 | 判定 | 处置 |
| --- | --- | --- | --- |
| ① | `detailSrc()` 源码 `toContain('{{ i + 1 }}.')`/`class="flow-action"`/`:datetime="..."`/`v-if="flowContent"` 等 | 模板接线源码文本断言 | 删，改真挂载 DOM（元素存在/文本/datetime 属性），由新①覆盖 |
| ② | `doneSrc()` 源码 `toContain` 同族字段 | 模板接线源码文本断言 | 删，由新⑦真挂载已办页四要素覆盖 |
| ③ | `loadHelpers()`→`new Function` 执行 `flowAction` 源码 | 源码抽取变体（行为可 DOM 覆盖） | 删，改真挂载注入边界行断言动作优先级，由新②覆盖 |
| ④ | `loadHelpers()` 执行 `flowTime`/`flowContent` 源码 | 源码抽取变体 | 截到分钟/去空白部分改真挂载（新③）；`flowTime({})`「时间未知」DOM 不可见 → 源码级正则保留（新⑤） |
| ⑤ | 真挂载详情：三行可区分、四要素进 DOM、空意见无段、datetime | 真挂载行为，保留原意 | 并入新① |
| ⑥ | 真挂载完成时间行 | 真挂载行为，保留原意 | 原样保留为新⑥ |
| ⑦ | 真挂载已办页只读流转四要素 | 真挂载行为，保留原意 | 原样保留为新⑦ |
| ⑧⑨ | 内存 `mutate()` 源码 + `loadHelpers` 重跑断言判红 | 内存变异元测试 | 删除，由外部注入反证（改产品源码）覆盖 |
| ⑩ | 同 ⑧⑨（丢失时间） | 内存变异元测试 | 删除，由外部注入反证覆盖 |

原 `readFileSync` 仅保留用于新⑤「时间未知」源码级正则；`toJs`/`loadHelpers`/`mutate`/`composeLine`/`expectReadable`/`HELPER_END`/`FLOW_ROWS` 常量体系全部移除。

## 二、重写后断言（7 个 it，6 真挂载行为 + 1 源码级保留）

- ①详情四要素 DOM：序号 `1.`、`.flow-action`/`.flow-person` 元素与文本、time 文本（截到分钟）+ `datetime` 属性、`.flow-content` 意见段、同标题行可区分、空意见无段。
- ②动作优先级（注入 `H.flow` 5 边界行）：`action` > `activityName` > 旧 `activity` 字段 > `start:` 标题剥前缀 > 全空「动作未知」。
- ③时间与意见（注入带微秒时间 + 前后空白意见）：时间截到分钟、不含秒、`datetime` 原样、意见去首尾空白成 `意见：同意`。
- ④空意见整段隐藏：空白意见无 `.flow-content`，非空意见保留。
- ⑤「时间未知」源码级容忍空白正则：`/return\s+raw\s*\?\s*formatBusinessDateTime\(raw\)\s*:\s*['"]时间未知['"]/`。
- ⑥完成时间行：完成任务追加「完成时间」且保留「截止时间」，进行中不追加。
- ⑦已办页：点开只读流转后每行含动作/办理人/时间/意见且可区分。

真挂载 mock 面：`@tanstack/vue-query`（useQuery 真执行 queryFn）、`vue-router`、`@oa4rust/sdk/vue`（useSession）、`@oa4rust/sdk`（api.get 按前缀返回详情/流转/已办），注入 `H.flow` 边界行 + `flush()` 驱动异步；已办页点 `[aria-label^="查看只读流转"]` 展开。

## 三、注入反证（改坏行为 → 精确红）

- 变异：ApprovalTaskDetail.vue `if (action) return action` → `if (false && action) return action`（破坏动作优先级）。
- 结果：`2 failed | 5 passed`，仅 ①② 红：`AssertionError: expected '同名标题' to be '审批通过'`（新① :118）、`expected '财务复核' to be '审批通过'`（新② :135）。精确红成立。
- 还原 SHA256：Detail=`CEE2F8DA...A90A` = 基线，MATCH=True。

## 四、格式无关证明（只改空白/属性空格）

- 变异：`<span class="flow-action">...` → `<span  class="flow-action"  >...`（双空格）；`:datetime="String(row.createTime)"` → `:datetime = "String(row.createTime)"`（等号加空格）。纯空白，语义不变。
- 旧 needle：`OLD_NEEDLE_CLASS_PRESENT=False`、`OLD_NEEDLE_DT_PRESENT=False`（原①②源码文本断言必红）。
- 新行为断言：7 passed（仍绿，EXIT=0）。
- 还原 SHA256：Detail=`CEE2F8DA...A90A` = 基线，MATCH=True。

## 五、门禁

| 命令 | exit |
| --- | --- |
| `cd oa4rust; node_modules\.bin\vitest.cmd run frontend/apps/desktop/src/views/R532.flowLogReadable.contract.test.ts`（7 passed） | 0 |
| `cd oa4rust; pnpm typecheck`（`pnpm --recursive run typecheck`，7/8 workspace 项目含 desktop，全 Done） | 0 |
| `cd 仓库根; node scripts/check-docs-integrity.mjs`（58 solutions/失效 0/tracked 7533/.tmp 0/规模 5 项） | 0 |

全部 EXIT=0。定向测试在格式/注入还原后复跑仍 7 passed、EXIT=0。产品源码 DETAIL/DONE diff 均 0 行。

## 六、理由备忘

- 「时间未知」源码级保留理由：模板 `ApprovalTaskDetail.vue:88 <time v-if="row.createTime">` 对空 `createTime` 不渲染 time 元素，`flowTime({})` 返回的「时间未知」永不进入 DOM，jsdom 无可观察行为可断言；保留一条容忍空白/引号的源码正则仅钉住该防御兜底文案，格式无关证明中该正则仍绿。其余 `flowTime` 行为（截到分钟）已由新①③真挂载覆盖。
- 内存变异元测试（⑧⑨⑩）只验证「helper 随源码字符串变化」，不验证用户行为；外部注入反证（第三节）直接改产品源码真实行为、更严格，故删除。
