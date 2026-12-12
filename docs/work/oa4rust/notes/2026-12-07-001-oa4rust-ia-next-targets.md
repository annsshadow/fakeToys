# OA4Rust IA 下一批目标审计（t162）

> 元信息：审计轮次 R1–R45 之后；源任务 t162，attempt_id=9bd3262f-0ce4-4812-bc42-aa63e5d67652；角色 产品架构师/用户研究负责人。
> 性质：**纯侦察/审计**，未改任何代码；本文是给 captain 排期用的候选清单，不是实施记录。
> 用户约束（持续有效）：「完全的业务逻辑梳理和 IA 重构」「功能和页面对应跟着走」「每页内容合情合理」。

## 0. 审计范围与方法

- 三条主线：①后端字段吞噬（最高优先）；②PC 语义错配（对照 t3 蓝图 P1–P5 与 `pcPrimaryNav.ts` 标签、`main.ts` 路由）；③移动端剩余（`message.vue` 四态链是否有安全三分区方案，及其他实质改进）。
- 证据取自源码定点行号读取（OPS 只读 API），不臆测；不确定项显式标注「待核实」。
- 合规：全文无密钥、无真实域名/IP、无个人路径；旧 URL redirect 与既有契约一律视为不可破坏的边界。

## 1. 结论摘要

1. **最高价值且高可行性：后端字段吞噬**。handler 已 SELECT 出真实业务字段，却在序列化时只返回 `id/createTime/updateTime` 三字段，导致前端「工作台待办/已办/待阅」「审批任务」页面展示字段恒为 `undefined` 或占位符。这是「功能和页面对应跟着走」被破坏的系统性根因，一次修复可同时救活多个页面，应优先排期。
2. **次优先：PC 侧栏标签与 IA 蓝图语义错配**。五域分组本身正确，但多处标签仍用技术/历史口径（如「已办」「文档」「项目配置」），与蓝图 P1–P5 的任务视角命名不一致；可分「低风险批」和「契约敏感批」处理。
3. **移动端：无安全三分区方案**。`message.vue` 是 loading/error/empty/list 四态**互斥链**，强行三分区违背 minimal/surgical 原则且有既有契约约束，**不建议改**；其余已重组页面未发现实质改进空间。

## 2. 主线一：后端字段吞噬（最高优先）

### 2.1 铁证清单（handler 行号 + SELECT 列数 + 实际序列化字段数）

证据文件：`oa4rust/backend/crates/processplatform_assemble_surface/src/lib.rs`

| 编号 | handler / 行号 | SELECT 实际列数 | 序列化输出字段 | 证据行 |
|---|---|---|---|---|
| B-1 | `taskcompleted_list_my_paging_page_size_size_core` / L19020 | 17 列（xid, xjob, xtitle, xstartTime, xcompletedTime, xcreatorPerson, xcreatorIdentity, xcreatorUnit, xapplication, xapplicationName, xapplicationAlias, xprocess, xprocessName, xserial, xperson, xactivityUnique, xcreateTime, xupdateTime） | 仅 3 字段：id, createTime, updateTime | L19026–L19050 |
| B-2 | `taskcompleted_list_my_filter_page_size_size_core` / L18951 | 17 列（同上组） | 仅 3 字段：id, createTime, updateTime | L18957–L18979 |
| B-3 | `task_list_my_filter_page_size_size_core` / L16340 | 22 列 | 仅 3 字段：id, createTime, updateTime | L16346–L16370 |
| B-4 | `task_filter_attribute_filter` / L16048 | 22 列 | 仅 3 字段：id, createTime, updateTime | L16056–L16075 |
| B-5 | PP_C_RECORD 相关端点 / L13473、L13515、L13567 | 各 5 列 | 字段未完整透出（待核实具体序列化映射） | 同文件对应行 |

### 2.2 前端受害面（页面 → 症状）

- `oa4rust/frontend/packages/apis/src/domainFacades.ts`：L20 `getMyTodos/listMyTodos`、L33 `approvalTaskService.listDone`、L54 `listMyReads` 均消费上述端点；契约类型是「完整任务视图」，后端只给三字段。
- `WorkbenchTodo.vue` L31–L34：模板读 `row.title` / `row.source` / `row.dueTime` / `row.status`，因后端未序列化这些字段，界面恒为 `undefined` 或 `—`（页面「合情合理」被破坏）。
- `AccountManagementView.vue` L13：自述字段占位，账号列表同样存在字段吞噬（**待核实**：具体 handler 行号尚未定位，避免编造）。
- 关联历史：R41-F1、R16c 已连续暴露该根因；本次审计确认其为**系统性**而非单点 bug。

### 2.3 修复要点（供实施轮参考，不在本次执行）

- 后端：在 handler 序列化处补齐 SELECT 已有字段（禁止再降维成三字段）；保持 URL/契约不破坏。
- 前端：`domainFacades.ts` 类型与消费页面字段同步；必要时在门面层加防腐映射，避免页面直接依赖后端字段名。
- 验收：以「页面可见字段 = handler SELECT 字段」为断言，写 test-first 用例覆盖 B-1–B-4。

## 3. 主线二：PC 语义错配（对照 t3 蓝图与路由）

证据文件：`oa4rust/frontend/packages/ui/src/components/pcPrimaryNav.ts`、`oa4rust/frontend/src/main.ts`、`oa4rust/docs/ops/oa4rust-ia-t3-target-ia-blueprint.md`、各 View 顶部自述注释。

| 编号 | 行号 | 当前标签 | 蓝图目标语义 | 契约敏感度 / 风险 |
|---|---|---|---|---|
| P-1 | :71 | 我的消息 | P1-04 消息与通知 | 中：消息页契约名固定，需确认改名是否牵涉路由 label 快照 |
| P-2 | :79 | 已办 | P2 我已办理 | 低：纯文案对齐，无路由变化 |
| P-3 | :88 | 人员目录 | P3-01 通讯录 | 中：需同步侧栏与页头，不能破坏 `/org` 路由 |
| P-4 | :90 | 账号管理 | P3-05 用户与授权 | **高**：`AccountManagementView.vue`:6 已定名「账号管理」，且有 R41 契约，改名须 captain 裁决 |
| P-5 | :97 | 文档 | P4-01 我的文档 | 低：纯文案 |
| P-6 | :98 | 频道 | P4-02 栏目与站点 | **待核实**：`ContentChannelsView` 实际展示的是栏目还是频道，需读页面内容再定 |
| P-7 | :107 | 运行总览 | 运行概览 | 低：纯文案 |
| P-8 | :108 | 系统设置 | 字典与配置 | 低：纯文案，注意与 `/app/settings` redirect 区分 |
| P-9 | :109 | 日志 | 日志与审计 | 低：纯文案 |
| P-10 | :110 | 通知配置 | 通知与推送 | 低：纯文案 |
| P-11 | :111 | 项目配置 | 程序与部署 | 中：`AdminProgramsView.vue`:6 已定名「程序与部署」，宜随页头统一 |

路由边界证据（不可破坏）：`main.ts`:125–227 五域 22 路由；:239–284 `/app/admin/settings→/app/settings`、`logs→log-viewer`、`notifications→jpush` 及 studio 六项 redirect；:644–654 designers 旧别名 redirect。R45 已修 `org/team`，不作为下一批目标。

## 4. 主线三：移动端剩余（结论：不建议改）

- `oa4rust/mobile/src/pages/message/message.vue` 全文 178 行：loading 骨架（L86–88）、error（L89–92）、empty（L93–98）、list（L99–108）是**四态互斥链**，不存在可并列的多个数据区块。
- 强行三分区需要新增数据结构与状态机，违背 surgical/最小改动原则；R542、`R1.mobileIA` 等契约将该页锁为单页，强行改会破坏既有契约。
- `messageFeed.ts` 仅为 `loadList` 封装，无并列数据源。
- 结论：**无安全三分区方案**；其余 18 页已完成三分区重组，未发现新的实质改进候选。若未来仍要动 `message.vue`，须 captain 专项裁决并变更契约，不列入本批 Top10 可执行项。

## 5. Top10 候选清单（按 价值×可行性 排序）

| 序 | 编号 | 目标页/端点 | 价值 | 可行性 | 数据源 | 风险 | 复杂度 |
|---|---|---|---|---|---|---|---|
| 1 | T-01 | B-1/B-2：已办列表两 handler + `domainFacades.ts:33 listDone` + `WorkbenchTodo.vue` 已办区 | 极高：直接修复「已办」页面字段全空 | 高：SELECT 已有字段，补序列化即可 | lib.rs:18951/19020；domainFacades.ts:33；WorkbenchTodo.vue:31–34 | 字段类型需与前端契约对齐；不能改 URL | 中 |
| 2 | T-02 | B-3/B-4：待办任务列表两 handler + `domainFacades.ts:20 getMyTodos/listMyTodos` | 极高：工作台核心待办内容可见性 | 高：同上 | lib.rs:16048/16340；domainFacades.ts:20 | 同上；需 test-first 覆盖 22 列字段 | 中 |
| 3 | T-03 | B-5：`listMyReads` 相关 PP_C_RECORD 端点 + `domainFacades.ts:54` | 高：待阅列表内容可见性 | 高（具体映射**待核实**） | lib.rs:13473/13515/13567；domainFacades.ts:54 | 5 列端点归属待核实，需先定位再动手 | 中低 |
| 4 | T-04 | `AccountManagementView.vue`:13 字段占位对应的账号列表端点 | 中高：账号管理页「合情合理」 | 中：handler 未定位，**待核实** | AccountManagementView.vue:13 | 需先侦察后端 handler，禁止臆造行号 | 中 |
| 5 | T-05 | PC 标签低风险批：P-2/P-5/P-7/P-8/P-9/P-10（已办、文档、运行总览、系统设置、日志、通知配置） | 中：侧栏语言回归用户任务视角，零路由变更 | 高：纯文案 | pcPrimaryNav.ts:79/97/107/108/109/110 | 需同步快照测试；勿触碰 redirect | 低 |
| 6 | T-06 | P-11 项目配置 → 程序与部署（页头已定名） | 中：消除同页双名 | 高 | pcPrimaryNav.ts:111；AdminProgramsView.vue:6 | 仅 label，路由不变 | 低 |
| 7 | T-07 | P-3 人员目录 → 通讯录 | 中：对齐 P3-01 蓝图命名 | 中高 | pcPrimaryNav.ts:88；蓝图 P3-01 | `/org` 路由与既有 label 快照需同步 | 低中 |
| 8 | T-08 | P-1 我的消息 → 消息与通知 | 中：通知语义合并表达 | 中 | pcPrimaryNav.ts:71；蓝图 P1-04 | 消息页契约名固定，需裁决 label 快照 | 低中 |
| 9 | T-09 | P-4 账号管理 vs 用户与授权 | 中：术语统一 | **低**（契约敏感） | pcPrimaryNav.ts:90；AccountManagementView.vue:6；R41 契约 | 已有定名与契约，贸然改名会破坏 R41，**须 captain 裁决** | 中 |
| 10 | T-10 | P-6 频道 vs 栏目与站点（语义核实优先） | 中：术语统一 | **待核实** | pcPrimaryNav.ts:98；ContentChannelsView | 页面真实语义未确认，不可先改 label | 低（核实后） |

> 排序说明：T-01～T-04 为字段吞噬（价值极高/高 × 可行性高/中）；T-05～T-08 为低风险文案批；T-09/T-10 因契约或语义未明降底。移动端 `message.vue` 三分区作为**审计结论项（不建议执行）**，不占 Top10 名额。

## 6. 给 captain 的排期建议

1. 先派 T-01/T-02（同属 `processplatform_assemble_surface/src/lib.rs`，可合并一轮 test-first RED→GREEN），T-03 随后。
2. T-04 先安排一轮只读侦察定位 handler，再决定是否排期。
3. T-05～T-08 可合并一轮纯 UI 文案修正 + 快照测试。
4. T-09/T-10 需 captain 裁决后再派；不得由实施轮自行改名。
5. 全程遵守：旧 URL redirect 保留、既有契约不破、OPS API 读写、禁 shell/Node IO、禁真值入仓、仅免费 workbuddy 模型，遇 429/502 Fail Loud 上报。

## 7. 待核实项（Fail Loud 声明）

- B-5 三处 PP_C_RECORD 端点的具体序列化映射未逐行确认，仅确认 SELECT 5 列；实施前必须核实。
- `AccountManagementView.vue`:13 占位字段对应的后端 handler 未定位；不得编造行号。
- `ContentChannelsView` 实际语义（栏目 vs 频道）未读页面正文；T-10 先核实再动。
- 以上三项均不影响 Top10 排序结论，但影响对应候选的可行性评级。
