# 源码文本断言全量盘点与优先级（t689）

> 剩余 P1 的分诊清单（规模/先例/可跳过）：见 [`2026-12-20-134-note088-remaining-triage.md`](2026-12-20-134-note088-remaining-triage.md)。

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 只读盘点：未改任何测试或产品代码。
- 扫描范围：`oa4rust/frontend/**/*.test.ts`（排除 node_modules/dist）。
- 判据：测试里读源码文本（`readFileSync(... .vue/.rs/.ts)`、`tpl()`/源码切片、对 SRC/MAIN_TS/FACADE_SRC 等变量做 `toContain/toMatch`）。

## 汇总

- 涉及文件：**151**
- 源码文本断言总数（粗计）：**608**
- 可行为化（断言对象是 .vue 视图）：**343**；部分（混合/切片）：**177**；不可行为化（main.ts/门面/.rs）：**88**
- 可行为化占比：**85%**（含部分）

## 逐文件表

| 文件 | 断言对象 | 条数 | 能否行为化 | 行为化落点 | 优先级 |
|---|---|---|---|---|---|
| `apps/desktop/src/components/EChartsView.performance.contract.test.ts` | EChartsView.vue | 13 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 | —— **已处理（t703）**：4 条行为断言覆盖 resize/reuse/dispose/主题令牌，2 条模块装配/immediate 保留（理由见 note 106） |
| `apps/desktop/src/components/ScriptCodeEditor.completion.contract.test.ts` | ScriptCodeEditor.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t710，见 note 107） |
| `apps/desktop/src/components/ScriptWorkbench.detailRace.contract.test.ts` | ScriptWorkbench.vue | 1 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t714，见 note 108） |
| `apps/desktop/src/components/scriptWorkbenchConfirm.test.ts` | ScriptWorkbench.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t742，见 note 119） |
| `apps/desktop/src/components/XformRuntime.requiredA11y.contract.test.ts` | XformRuntime.vue | 5 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 已处理（t705，见 note 107） |
| `apps/desktop/src/contracts/C9.designSystemConvergence.contract.test.ts` | vite.config.ts | 0 | 部分 | 需逐个判断断言对象 | P1 | —— **已处理（t780）**：vite 相关 3 条改为真实配置数据断言（plugins 名、manualChunks 行为、package.json 依赖）；内存变异元测试删除（覆盖者 = 外部注入）；CSS/main.ts 文本保留并写理由
| `apps/desktop/src/contracts/R505.blankValueDash.contract.test.ts` | (slice/var) | 1 | 部分 | 需逐个判断断言对象 | P1 已处理（t706，见 note 093） |
| `apps/desktop/src/contracts/R514.fileFolderAdmin.contract.test.ts` | ContentFilesView.vue, domainFacades.ts | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 已处理（t711，见 note 108） |
| `apps/desktop/src/contracts/R525.desktopVisualRhythm.contract.test.ts` | (slice/var) | 1 | 部分 | 需逐个判断断言对象 | P1 已处理（t712，见 note 109） |
| `apps/desktop/src/contracts/R538.approvalFormFields.contract.test.ts` | (slice/var) | 3 | 部分 | 需逐个判断断言对象 | P1 已处理（t713，见 note 109） |
| `apps/desktop/src/pcIa.uxFlow.contract.test.ts` | main.ts | 0 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/R494.calendarMessageLoop.contract.test.ts` | CalendarApp.vue, index.ts | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | —— **已处理（t709）**：harness 先行（jsdom+createApp），读调用/留言渲染/写调用+写后重拉/文案均行为断言，门面源码字面冗余删除；见 note 108 |
| `apps/desktop/src/utils/aiDesignTokens.contract.test.ts` | index.ts | 0 | 部分 | 需逐个判断断言对象 | P1 | —— **已判定（t783）**：全部为 CSS 令牌层守卫（jsdom 不算样式），逐条保留并写理由；无可行为化项
| `apps/desktop/src/utils/captchaRefreshA11y.contract.test.ts` | LoginScreen.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t707，见 note 106） |
| `apps/desktop/src/utils/chartA11y.contract.test.ts` | EChartsView.vue | 5 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 | —— **已处理（t702）**：role/aria-label、等价表格、逐行渲染改为真挂载断言；computed/import 与 sr-only 样式保留（理由见 note 092）
| `apps/desktop/src/utils/loadingA11y.contract.test.ts` | main.ts | 0 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/utils/loginVisualFacade.contract.test.ts` | App.vue | 0 | 是 | P0 已处理（t740，见 note 118：5 条行为 + 5 条 CSS/uni-app 不可观测已保留并写明理由） | P1 |
| `apps/desktop/src/utils/progressA11y.contract.test.ts` | main.ts | 0 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/utils/R302Announcer.contract.test.ts` | routeAnnouncer.ts | 0 | 部分 | 需逐个判断断言对象 | P1 已处理（t747，见 note 103） |
| `apps/desktop/src/utils/reducedMotion.contract.test.ts` | index.ts | 0 | 部分 | 需逐个判断断言对象 | P1 已判定：全部保留（t785，见 note 132） |
| `apps/desktop/src/utils/routeAnnouncer.contract.test.ts` | main.ts | 0 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/utils/shortcutMarker.contract.test.ts` | main.ts | 0 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/views/ApprovalTaskDetail.actions.contract.test.ts` | ApprovalTaskDetail.vue | 6 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 已处理（t717，见 note 112） |
| `apps/desktop/src/views/ApprovalTaskDetail.assign.contract.test.ts` | ApprovalTaskDetail.vue | 24 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t695，note 105，提交 27aaf27cf） |
| `apps/desktop/src/views/ApprovalTaskDetail.rollback.contract.test.ts` | ApprovalTaskDetail.vue | 10 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0（已处理 t718，见 note 113） |
| `apps/desktop/src/views/ApprovalTaskDetail.transfer.contract.test.ts` | ApprovalTaskDetail.vue | 11 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 已处理（t719，见 note 114） |
| `apps/desktop/src/views/AttendanceApp.appealRefresh.contract.test.ts` | AttendanceApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | —— **已处理（t735）**：保留（AttendanceApp 函数体源码断言，需整页挂载才能行为化）；已补外部注入证明，无内置元测试
| `apps/desktop/src/views/AttendanceApp.attendanceFix.contract.test.ts` | AttendanceApp.vue | 0 | 是 | P0 已处理（t737，见 note 117） |
| `apps/desktop/src/views/AttendanceApp.stats.contract.test.ts` | AttendanceApp.vue | 1 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 已处理（t734，见 note 098） |
| `apps/desktop/src/views/AttendanceApp.status-values.contract.test.ts` | AttendanceApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 已处理（t738，见 note 099） |
| `apps/desktop/src/views/AttendanceApp.writeEnvelope.contract.test.ts` | AttendanceApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 已判定：本就行为级（t739，见 note 100） |
| `apps/desktop/src/views/CalendarApp.business.contract.test.ts` | CalendarApp.vue | 1 | 是 | P0 已处理（t733，见 note 116） |
| `apps/desktop/src/views/CalendarApp.businessToday.contract.test.ts` | CalendarApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | —— **已处理（t743）**：it1/it2 改为挂载后 calendarBusinessToday 计数（behavior 文件）；it3 保留（语义消费，行为侧未断言今天高亮）
| `apps/desktop/src/views/CalendarCreateEntry.R311.contract.test.ts` | CalendarApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t746，见 note 120） |
| `apps/desktop/src/views/ContentReviewView.reviewBusy.contract.test.ts` | ContentReviewView.vue | 6 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 已处理（t732，见 note 097） |
| `apps/desktop/src/views/EndpointFold.contract.test.ts` | EndpointFold.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 已处理（t741，见 note 101） |
| `apps/desktop/src/views/JPushApp.test.ts` | JPushApp.vue | 68 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t731，见 note 113） |
| `apps/desktop/src/views/JPushApp.writeEnvelope.contract.test.ts` | JPushApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t736，见 note 114） |
| `apps/desktop/src/views/ListLoadError.a11y.contract.test.ts` | ListLoadError.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 已处理（t744，见 note 102） |
| `apps/desktop/src/views/Personal.business.contract.test.ts` | Personal.vue | 5 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理/t720（note 115） |
| `apps/desktop/src/views/R138.calendarType.contract.test.ts` | CalendarApp.vue | 0 | 是 | P0 已处理（t745，见 note 120：5 条行为 + 1 条 CalDetail 类型声明不可行为化已保留并写明理由） | P1 |
| `apps/desktop/src/views/R14.workbenchTodo.contract.test.ts` | ApprovalTodo.vue, main.ts | 4 | 部分 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理/复查 |
| `apps/desktop/src/views/R15.contentReview.contract.test.ts` | main.ts | 28 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/views/R16.approvalDone.contract.test.ts` | domainFacades.ts, main.ts | 11 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/views/R21.contentDetail.contract.test.ts` | ContentDocumentsView.vue, main.ts | 5 | 部分 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理/复查 |
| `apps/desktop/src/views/R23.logViewerSections.contract.test.ts` | LogViewerApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | —— **部分处理（t777/t791）**：三区块 IA/搜索过滤已转为挂载行为断言（R23.logViewerSections.behavior.test.ts，3 passed），四态/列名与脚本/样式锚点保留；契约文本断言待删
| `apps/desktop/src/views/R25.personDetail.contract.test.ts` | main.ts | 5 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/views/R27.messageCenter.contract.test.ts` | main.ts | 11 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/views/R29.approvalCc.contract.test.ts` | ApprovalDoneView.vue, main.ts | 12 | 部分 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理/复查 |
| `apps/desktop/src/views/R31.contentChannels.contract.test.ts` | main.ts | 10 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/views/R35.workbenchStarted.contract.test.ts` | StartedWorkView.vue, WorkbenchToday.vue, domainFacades.ts, main.ts | 7 | 部分 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理/复查 |
| `apps/desktop/src/views/R4.iaPageContent.contract.test.ts` | main.ts | 4 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/views/R474.recycleGradientTitle.contract.test.ts` | RecycleApp.vue | 6 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t721，见 note 111） |
| `apps/desktop/src/views/R483.simulatedTableA11y.contract.test.ts` | AttendanceApp.vue | 10 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 已处理（t722，见 note 094） |
| `apps/desktop/src/views/R484.orgPersonCreate.contract.test.ts` | OrgDirectoryView.vue, domainFacades.ts | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | —— **已处理（t798）**：it1 的门面源码断言改为真调用（mock sdk 记录 POST path+body）；it2 保留（需整页挂载 OrgDirectoryView）
| `apps/desktop/src/views/R487.startProcess.contract.test.ts` | StartedWorkView.vue, main.ts, pcPrimaryNav.ts | 9 | 部分 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理/复查 |
| `apps/desktop/src/views/R488.contentWrites.contract.test.ts` | ContentChannelsView.vue, ContentFilesView.vue | 4 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t696，见 note 095） |
| `apps/desktop/src/views/R489.personalErrorA11y.contract.test.ts` | Personal.vue | 12 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0（已处理 t723，见 note 114） |
| `apps/desktop/src/views/R491.uiCopyNoDevJargon.contract.test.ts` | (slice/var) | 2 | 部分 | 需逐个判断断言对象 | P1 已判定：③ 转模板文本（t793，见 note 135） |
| `apps/desktop/src/views/R493.accountUnitLabel.contract.test.ts` | (slice/var) | 5 | 部分 | 需逐个判断断言对象 | P1 | —— **已处理（t790）**：① 源码断言与 ② 内存变异元测试删除（覆盖者 = ③④ 挂载断言 + 外部注入实证），③④ 保留；格式无关证明未成对产出（如实记录）
| `apps/desktop/src/views/R495.teamAttendanceExceptions.contract.test.ts` | AsyncState.vue, MyTeamView.vue, domainFacades.ts | 27 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t691，见 note 103） |
| `apps/desktop/src/views/R496.rawKeyTitles.contract.test.ts` | (slice/var) | 2 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R497.processListNames.contract.test.ts` | (slice/var) | 4 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R498.paginationTotalSource.contract.test.ts` | (slice/var) | 2 | 部分 | 需逐个判断断言对象 | P1 | —— **已处理（t786）**：it1 的源码断言经注入实证为冗余（:total 改 rows.length 时 ① 与 ② 同红，② 信息更精确）已删除；②③ 本就是真挂载；④ 为旧口径算术说明保留
| `apps/desktop/src/views/R499.jpushPlatformLabel.contract.test.ts` | (slice/var) | 3 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R5.approvalDetail.contract.test.ts` | main.ts | 5 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/views/R5.logReadonlyExport.contract.test.ts` | LogViewerApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 已处理（t781，见 note 131） |
| `apps/desktop/src/views/R501.recyclePrimaryContrast.contract.test.ts` | RecycleApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R503.folderUpload.contract.test.ts` | ContentFilesView.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R506.personalProfileEdit.contract.test.ts` | Personal.vue | 1 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t773，见 note 129） |
| `apps/desktop/src/views/R507.ccWriteEntry.contract.test.ts` | StartedWorkView.vue | 1 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R508.calendarBorderFix.contract.test.ts` | CalendarApp.vue | 8 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 | —— **已处理（t724）**：it4（模板/事件/绑定）改为真挂载行为断言 R508.calendarCreate.behavior.test.ts；其余 4 条是样式/令牌守卫，保留
| `apps/desktop/src/views/R508.logEmptyColumns.contract.test.ts` | (slice/var) | 1 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R509.approvalCcMarkRead.contract.test.ts` | (slice/var) | 11 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R51.taskDetail.contract.test.ts` | main.ts | 2 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/views/R510.approvalCcDone.contract.test.ts` | (slice/var) | 3 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R511.searchDomains.contract.test.ts` | SearchApp.vue | 1 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t858，见 note 162） |
| `apps/desktop/src/views/R515.collectPage.contract.test.ts` | AppShell.vue, CollectView.vue, collectError.ts, domainFacades.ts, main.ts, pcPri | 0 | 部分 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理/复查 |
| `apps/desktop/src/views/R516.draftBox.contract.test.ts` | (slice/var) | 21 | 部分 | 需逐个判断断言对象 | 已处理（36d0ac0c5 + 95f85638c） |
| `apps/desktop/src/views/R521.logOperationText.contract.test.ts` | (slice/var) | 2 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R523.contentDateTime.contract.test.ts` | ContentDetailView.vue, ContentReviewView.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R527.messageCenterDateTime.contract.test.ts` | (slice/var) | 5 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R528.contentFileDownload.contract.test.ts` | ContentFilesView.vue, main.ts | 2 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1（已处理 t715，见 note 111；it①② 源码断言→DOM 顺序，it③ 源码守卫→运行时覆盖+2 条架构断言保留，it④ 反证元测试删→外部注入证明） |
| `apps/desktop/src/views/R532.flowLogReadable.contract.test.ts` | (slice/var) | 1 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R535.documentEditContent.contract.test.ts` | ContentDocumentsView.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R536.startedWorkStatus.contract.test.ts` | StartedWorkView.vue | 4 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 | —— **已处理（t748）**：③ 列序改为挂载 DOM 断言、④ 删除（覆盖者 ②）、⑥⑦⑧ 元测试删除（覆盖者 = 外部注入）；③ 的 import/字典静态部分保留
| `apps/desktop/src/views/R537.documentDetailFields.contract.test.ts` | (slice/var) | 1 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R53b.worklogFlow.contract.test.ts` | main.ts | 4 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/views/R540.attendanceDetailColumns.contract.test.ts` | (slice/var) | 3 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R541.calendarEventTime.contract.test.ts` | CalendarApp.vue | 6 | 是 | P0 已处理（t725，见 note 115） |
| `apps/desktop/src/views/R542.orgPersonAccount.contract.test.ts` | (slice/var) | 3 | 部分 | 需逐个判断断言对象 | 已处理（t767，见 note 126） |
| `apps/desktop/src/views/R543.personDetailAccount.contract.test.ts` | (slice/var) | 2 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R547.approvalFormDirty.contract.test.ts` | (slice/var) | 4 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R55.logViewer.contract.test.ts` | api.ts, lib.rs, response.rs, routes.rs | 2 | 部分 | 需逐个判断断言对象 | 已处理/复查 |
| `apps/desktop/src/views/R559.collectLinkResolve.contract.test.ts` | (slice/var) | 1 | 部分 | 需逐个判断断言对象 | 已处理（t770，见 note 127） |
| `apps/desktop/src/views/R563.loginAccountAdmin.contract.test.ts` | (slice/var) | 5 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R567.fileTimeDisplay.contract.test.ts` | (slice/var) | 1 | 部分 | P1 已处理（t776，见 note 130：3 条真挂载行为断言 + 1 条 v-if 不可达源码保留；变异元测试已删，注入反证覆盖） | P1 |
| `apps/desktop/src/views/R569.loginAccountCursor.contract.test.ts` | (slice/var) | 2 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R571.searchResultDesc.contract.test.ts` | SearchApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R577.calendarRenameRemove.contract.test.ts` | CalendarApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R579.announcementEdit.contract.test.ts` | AnnouncementAdmin.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R581.jpushDeviceDomain.contract.test.ts` | JPushApp.vue | 13 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 已处理（t726，见 note 095） |
| `apps/desktop/src/views/R583.attendanceDevToolsGate.contract.test.ts` | AttendanceApp.vue | 9 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 | —— **已处理（t727）**：4 条内置 mutate 元测试已删（覆盖者 = 外部注入证明）；其余 8 条是构建期 dev 守卫/源码文本，保留并写理由
| `apps/desktop/src/views/R585.orgPersonLinkAccount.contract.test.ts` | OrgDirectoryView.vue | 4 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t752，见 note 121） |
| `apps/desktop/src/views/R587.attendanceConfigForm.contract.test.ts` | AttendanceApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R593.attendanceGroupEdit.contract.test.ts` | AttendanceApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R594.searchResultDestination.contract.test.ts` | SearchApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R595.attendanceDetailRealTime.contract.test.ts` | AttendanceApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R6.orgDirectory.contract.test.ts` | main.ts | 8 | 否 | 装配配置/门面源码，不可 import（保留并写理由） | P2 |
| `apps/desktop/src/views/R600.desktopPasswordRule.contract.test.ts` | Personal.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R601.documentPublishTime.contract.test.ts` | (slice/var) | 5 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R603.logOperationTypeLabel.contract.test.ts` | LogViewerApp.vue, logOperation.ts | 5 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 已处理（t749，note 121 正则方案 → t754 挂载行为版取代，见 note 123） |
| `apps/desktop/src/views/R607.fileSizeUnit.contract.test.ts` | ContentFilesView.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R611.attendanceLeaveStat.contract.test.ts` | AttendanceApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R612.attendanceCoreEntityForms.contract.test.ts` | AttendanceApp.vue | 6 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 已处理（t750，见 note 122） |
| `apps/desktop/src/views/R614.approvalTodoReadable.contract.test.ts` | ApprovalTodo.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/R615.approvalDoneReadable.contract.test.ts` | (slice/var) | 4 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R616.workbenchTodoAppName.contract.test.ts` | (slice/var) | 3 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R617.startedWorkTitleReadable.contract.test.ts` | StartedWorkView.vue | 9 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 | —— **已处理（t751）**：源码接线断言改为挂载 DOM 行为断言；3 条内存变异元测试删除（覆盖者 = 外部注入证明）；发现缺陷候选（aria-label 仍拼原始键）待拍板
| `apps/desktop/src/views/R618.draftProcessName.contract.test.ts` | (slice/var) | 5 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R73.orgDetailRender.contract.test.ts` | (slice/var) | 3 | 部分 | 需逐个判断断言对象 | P1 |
| `apps/desktop/src/views/R80.contentReviewList.contract.test.ts` | backend-registered-routes.fixture.ts, backend-route-methods.fixture.ts, lib.rs,  | 9 | 部分 | 需逐个判断断言对象 | 已处理（t668，3471ef9e2） |
| `apps/desktop/src/views/R91.workbenchPendingContent.contract.test.ts` | R35.workbenchStarted.contract.test.ts, R4.iaPageContent.contract.test.ts | 0 | 部分 | 需逐个判断断言对象 | 已处理/复查 |
| `apps/desktop/src/views/RecycleApp.business.contract.test.ts` | RecycleApp.vue | 1 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | —— **已处理（t794）**：4 条模板文本断言全部转为真挂载行为断言（RecycleApp.business.behavior.test.ts，4 passed）；契约只保留 2 条源码级负向守卫（/api/、孪生端点、loadRecycleTwin 不得加回）
| `apps/desktop/src/views/RecycleApp.writeEnvelope.contract.test.ts` | RecycleApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 |
| `apps/desktop/src/views/SearchApp.business.contract.test.ts` | SearchApp.vue | 1 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | —— **部分处理（t799）**：面板/表单 testid、文案、type=search + 提交 + v-model 已转为真挂载断言（SearchApp.business.behavior.test.ts）；结果区/tab 需精确响应形状、源码级负向守卫保留
| `apps/desktop/src/views/SearchApp.searchEnvelope.R315.contract.test.ts` | SearchApp.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | —— **已处理（t1005）**：5 条全部转为行为断言（SearchApp.business.behavior.test.ts：信封解包渲染 / 失败提示 / 只落地最后一次），契约只留真调用接线守卫；无内置元测试；注入旧实现精确红、格式无关绿；见 note `2026-12-21-t1005-note088-next-p1.md` |
| `apps/desktop/src/views/Settings.business.contract.test.ts` | Settings.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 已处理（t797，见 note 137）：note 134 标 0 属脚本漏判，实为 5 组源码文本断言；改为真挂载行为版（复用 t756/note 123 harness），5 条 DOM 断言，注入反证+格式无关均证伪；note 134 第 16 行对应行同步 |
| `apps/desktop/src/views/Settings.real-config.test.ts` | Settings.vue | 9 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 已处理（t756，见 note 123） | —— **复核已处理**（t757：t756 已改为真挂载行为版，仅此说明）
| `apps/desktop/src/views/Settings.saveGuard.test.ts` | Settings.vue | 1 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 已处理（t796，见 note 136）：2 条源码断言→3 条真挂载行为断言（deferred gate 重入/复位/三按钮 disabled），注入反证 + 格式无关证明均成对；note 088 本行已标注 |
| `packages/apis/src/domainFacades.contract.test.ts` | StartedWorkView.vue, WorkbenchToday.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | 已处理（t1017）：2 条源码文本 it 迁到 `apps/desktop/src/views/domainFacadesWiring.behavior.test.ts` 真挂载行为断言，3 条调用级 it 保留；见 note `2026-12-21-t1017-note134-next-p1.md` |
| `packages/apis/src/index.test.ts` | index.ts | 4 | 部分 | 需逐个判断断言对象 | P1 |
| `packages/core/src/loginLanding.contract.test.ts` | (slice/var) | 5 | 部分 | 需逐个判断断言对象 | P1 | 已处理（t1028）：2 条源码文本断言迁到 `apps/desktop/src/loginLanding.mainRoutes.behavior.test.ts` 真 router + 真守卫行为断言，其余 5 条保留；见 note `2026-12-21-t1028-note134-next-p1.md` |
| `packages/core/src/safeRedirect.contract.test.ts` | (slice/var) | 2 | 部分 | 需逐个判断断言对象 | P1 | 已处理（t1027）：4 条全为真调用/真挂载行为断言（t904 已行为化），无源码文本/CSS/元测试；见 note `2026-12-21-t1027-note134-next-p1.md` |
| `packages/sdk/src/theme.themeColor.contract.test.ts` | theme.ts | 0 | 部分 | 需逐个判断断言对象 | P1 | —— **已处理（t1016）**：4 条 meta 同步为真调用行为断言；index.html/manifest 2 条为构建期静态声明，保留并写理由；无元测试；注入精确红、格式无关绿；见 note `2026-12-21-t1016-note134-next-p1.md` |
| `packages/ui/src/components/AppShell.aiShell.contract.test.ts` | AppShell.vue | 25 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | 已处理（t692 行为化 + t694 主题修复 + t700 核实，note 104/091） |
| `packages/ui/src/components/AppShell.focusTrap.contract.test.ts` | AppShell.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | 已处理（t1026）：8 条全为真调用/真挂载行为断言，无源码文本/CSS/元测试；注入与格式无关证明在案；见 note `2026-12-21-t1026-note134-next-p1.md` |
| `packages/ui/src/components/AppShell.keyboardA11y.contract.test.ts` | AppShell.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | 已处理（t1025）：模板全量 @click 结构不变量，jsdom 不可枚举监听器，保留为互补守卫；注入与格式无关证明在案；见 note `2026-12-21-t1025-note134-next-p1.md` |
| `packages/ui/src/components/AppShell.layoutTokens.contract.test.ts` | AppShell.vue | 11 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 |  —— **不可行为化（jsdom 无布局引擎，需浏览器或视觉断言）**（t757 收线） owner=oa4rust-oc3 t999：11 条均为 CSS/模板语义守卫，jsdom 不可观测 → 保留并写理由；注入已证有牙
| `packages/ui/src/components/AppShell.navIntegrity.contract.test.ts` | AppShell.vue, main.ts, pcPrimaryNav.ts | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | —— **已处理（t1013）**：main.ts 路由注册正则断言迁到 `apps/desktop/src/AppShell.navRoutes.behavior.test.ts`（mock createRouter 捕获真实路由表，探针断言叶子路由）；死代码标识符断言保留并写理由；注入精确红、格式无关绿；见 note `2026-12-21-t1013-note134-next-p1.md` |
| `packages/ui/src/components/AppShell.offsetGeometry.contract.test.ts` | AppShell.vue | 5 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 |  —— **不可行为化（jsdom 无布局引擎，需浏览器或视觉断言）**（t757 收线） owner=oa4rust-oc3 t966：① 真挂载 DOM 断言已落地，其余 3 条 CSS 保留并写理由
| `packages/ui/src/components/LoginScreen.errorAnnouncement.contract.test.ts` | (slice/var) | 3 | 部分 | 需逐个判断断言对象 | P1 | 已处理（t1024）：已是真挂载 DOM 断言，无源码文本/CSS/元测试，无需改动；见 note `2026-12-21-t1024-note134-next-p1.md` |
| `packages/ui/src/components/LoginScreen.lifecycle.contract.test.ts` | LoginScreen.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | 已处理（t1023）：已是真挂载/卸载 + 监听器 spy 行为断言，无源码文本/CSS/元测试，无需改动；见 note `2026-12-21-t1023-note134-next-p1.md` |
| `packages/ui/src/components/LoginScreen.passwordA11y.contract.test.ts` | LoginScreen.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | 已处理（t1022）：已是真渲染（ssrLoadModule+SSR）DOM 断言，无源码文本/CSS/元测试，无需改动；见 note `2026-12-21-t1022-note134-next-p1.md` |
| `packages/ui/src/components/LoginScreen.performance.contract.test.ts` | LoginScreen.vue, unocss.config.ts | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | —— **已处理（t1011）**：5 条真挂载行为断言保留；UnoCSS 1 条为构建期配置、jsdom 不可观测，保留并写理由；无元测试；两种注入均精确红、格式无关绿；见 note `2026-12-21-t1011-note134-next-p1.md` |
| `packages/ui/src/components/navActive.contract.test.ts` | AppShell.vue, pcPrimaryNav.ts | 3 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 | —— **已处理（t755）**：旧路径守卫改读导出的 pcPrimaryNavGroups 数据（行为）；it4 的 AppShell 接线断言保留（需整页挂载）
| `packages/ui/src/components/navLandmarkA11y.contract.test.ts` | AppShell.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | 已处理（t1019）：改为真挂载 AppShell 的 DOM 断言（两处 nav aria-label 可区分、每处恰好一个 aria-current=page）；见 note `2026-12-21-t1019-note134-next-p1.md` |
| `packages/ui/src/components/OrganizationSelector.ariaState.contract.test.ts` | OrganizationSelector.vue | 0 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P1 | —— **已处理（t1010）**：t840 已全文重写为真挂载行为断言，无源码文本/CSS/元测试；注入精确红、格式无关绿；见 note `2026-12-21-t1010-note134-next-p1.md` |
| `packages/ui/src/components/OrganizationSelector.test.ts` | (slice/var) | 6 | 部分 | 需逐个判断断言对象 | P1 | 已处理（t1020）：6 条均已是真挂载行为断言（t840），it1 为运行时 props/emits 结构；无源码文本/CSS/元测试，无需改动；见 note `2026-12-21-t1021-note134-next-p1.md` |
| `packages/ui/src/components/R469.reflow.contract.test.ts` | AppShell.vue | 3 | 是 | 真挂载视图 + mock 门面/vue-query（harness 先例 R613/R91） | P0 |  —— **JS 半已行为化（t763，见 note 125）**；CSS/媒体查询半仍不可行为化（jsdom 无布局引擎，留给浏览器 spec，t760 审计） owner=oa4rust-oc3 已处理（t962）
| `packages/ui/src/components/R49.pcLabels.contract.test.ts` | main.ts, pcPrimaryNav.ts | 0 | 部分 | 需逐个判断断言对象 | P1 | —— **已处理（t1008）**：导航 3 条本就对真实数据断言保留；页头 meta.title 源码正则改为真实路由记录断言（`apps/desktop/src/R49.pcLabels.mainTitle.behavior.test.ts`，mock createRouter 捕获真实路由表，先例 R487）；无 CSS 项、无元测试；注入精确红、格式无关绿；见 note `2026-12-21-t1008-note134-next-p1.md` |

## Top 10 优先项（P0/P1 按条数）

1. `apps/desktop/src/views/JPushApp.test.ts`（68 条，P0，对象 JPushApp.vue）—— **已处理（t690）**：新增行为用例 JPushApp.behavior.test.ts（挂载期只 GET、不 GET 写端点、且确实取数）；文本断言待删；**t731 已把 JPushApp.test.ts 重写成请求面行为断言（note 113）**
2. `apps/desktop/src/views/R495.teamAttendanceExceptions.contract.test.ts`（27 条，P0，对象 AsyncState.vue, MyTeamView.vue, domainFacades.ts）—— **已处理（t691）**：全文重写为 5 个真挂载行为用例，注入+格式无关双证明通过（见 note 103）
3. `packages/ui/src/components/AppShell.aiShell.contract.test.ts`（25 条，P0，对象 AppShell.vue） —— **已处理（t692 行为化 + t694 主题修复 + t700 核实，note 104/091）**：行为部分已迁到 AppShell.aiShell.behavior.test.ts；剩余 2 条样式令牌断言不可行为化（已写理由）。
4. `apps/desktop/src/views/ApprovalTaskDetail.assign.contract.test.ts`（24 条，P0，对象 ApprovalTaskDetail.vue）—— **已处理（t695，note 105，提交 27aaf27cf）**：23 条转 6 个真挂载行为用例，1 条来源约束保留；注入+格式无关双证明通过。
5. `apps/desktop/src/views/R516.draftBox.contract.test.ts`（21 条，P1，对象 (slice/var)）—— 已处理（36d0ac0c5 + 95f85638c）。
6. `apps/desktop/src/components/EChartsView.performance.contract.test.ts`（13 条，P0，对象 EChartsView.vue）
7. `apps/desktop/src/views/R581.jpushDeviceDomain.contract.test.ts`（13 条，P0，对象 JPushApp.vue）
8. `apps/desktop/src/views/R489.personalErrorA11y.contract.test.ts`（12 条，P0，对象 Personal.vue）
9. `apps/desktop/src/views/ApprovalTaskDetail.transfer.contract.test.ts`（11 条，P0，对象 ApprovalTaskDetail.vue）
10. `apps/desktop/src/views/R509.approvalCcMarkRead.contract.test.ts`（11 条，P1，对象 (slice/var)）

## 已知已处理族（本轮标注，不重复）

R119, R14, R21, R29, R35, R41, R487, R495, R515, R55, R91, AppShell.aiShell, ApprovalTaskDetail.assign, R80, R143, R516

## 方法限制

- 条数是启发式：只统计「断言行里同时出现源码变量名」的行，可能高估或低估；逐条复核仍需人工。
- 「能否行为化」按断言对象推断（.vue 可挂载、main.ts/门面/.rs 不可 import），未逐条读断言。
