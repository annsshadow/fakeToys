# note 088 源码断言清单现状盘点（T716，只读）

- 日期：2026-12-20
- 性质：只读盘点。除本 note 外未改任何文件；未 git 操作。
- 方法：逐行解析 note 088 的表；末列有「已处理」标记 ⇒ 已完成；否则看测试文件是否仍存在、是否仍有 `readFileSync` / `toContain` / `toMatch` 等源码文本断言，并用一次 `git log --name-only -60` 与 `git status --porcelain` 判断「最近动过 / 工作树有改动」⇒ 在途可能。
- 汇总：表行 **151**；已完成 **25**、在途可能 **11**、未处理 **115**。

## 1. 逐行现状

| 行号 | 族（文件） | 对象 | 条数 | 判定 | 证据 |
|---|---|---|---|---|---|
| 19 | `apps/desktop/src/components/EChartsView.performance.contract.test.ts` | EChartsView.vue | 13 | 已完成 | —— **已处理（t703）**：4 条行为断言覆盖 resize/reuse/dispose/主题令牌，2 条模块装配/immediate 保留（理由见 note 106） |
| 20 | `apps/desktop/src/components/ScriptCodeEditor.completion.contract.test.ts` | ScriptCodeEditor.vue | 0 | 已完成 | 已处理（t710，见 note 107） |
| 21 | `apps/desktop/src/components/ScriptWorkbench.detailRace.contract.test.ts` | ScriptWorkbench.vue | 1 | 已完成 | 已处理（t714，见 note 108） |
| 22 | `apps/desktop/src/components/scriptWorkbenchConfirm.test.ts` | ScriptWorkbench.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 23 | `apps/desktop/src/components/XformRuntime.requiredA11y.contract.test.ts` | XformRuntime.vue | 5 | 已完成 | P0 已处理（t705，见 note 107） |
| 24 | `apps/desktop/src/contracts/C9.designSystemConvergence.contract.test.ts` | vite.config.ts | 0 | 未处理 | readFileSync×5；有 toContain/toMatch |
| 25 | `apps/desktop/src/contracts/R505.blankValueDash.contract.test.ts` | (slice/var) | 1 | 已完成 | P1 已处理（t706，见 note 093） |
| 26 | `apps/desktop/src/contracts/R514.fileFolderAdmin.contract.test.ts` | ContentFilesView.vue, domainFacades.ts | 0 | 已完成 | P1 已处理（t711，见 note 108） |
| 27 | `apps/desktop/src/contracts/R525.desktopVisualRhythm.contract.test.ts` | (slice/var) | 1 | 已完成 | P1 已处理（t712，见 note 109） |
| 28 | `apps/desktop/src/contracts/R538.approvalFormFields.contract.test.ts` | (slice/var) | 3 | 已完成 | P1 已处理（t713，见 note 109） |
| 29 | `apps/desktop/src/pcIa.uxFlow.contract.test.ts` | main.ts | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 30 | `apps/desktop/src/R494.calendarMessageLoop.contract.test.ts` | CalendarApp.vue, index.ts | 0 | 已完成 | —— **已处理（t709）**：harness 先行（jsdom+createApp），读调用/留言渲染/写调用+写后重拉/文案均行为断言，门面源码字面冗余删除；见 note 108 |
| 31 | `apps/desktop/src/utils/aiDesignTokens.contract.test.ts` | index.ts | 0 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 32 | `apps/desktop/src/utils/captchaRefreshA11y.contract.test.ts` | LoginScreen.vue | 0 | 已完成 | 已处理（t707，见 note 106） |
| 33 | `apps/desktop/src/utils/chartA11y.contract.test.ts` | EChartsView.vue | 5 | 已完成 | —— **已处理（t702）**：role/aria-label、等价表格、逐行渲染改为真挂载断言；computed/import 与 sr-only 样式保留（理由见 note 092） |
| 34 | `apps/desktop/src/utils/loadingA11y.contract.test.ts` | main.ts | 0 | 未处理 | readFileSync×1；有 toContain/toMatch |
| 35 | `apps/desktop/src/utils/loginVisualFacade.contract.test.ts` | App.vue | 0 | 在途可能 | 最近 60 提交内动过；readFileSync×4；有 toContain/toMatch |
| 36 | `apps/desktop/src/utils/progressA11y.contract.test.ts` | main.ts | 0 | 未处理 | readFileSync×1；有 toContain/toMatch |
| 37 | `apps/desktop/src/utils/R302Announcer.contract.test.ts` | routeAnnouncer.ts | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 38 | `apps/desktop/src/utils/reducedMotion.contract.test.ts` | index.ts | 0 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 39 | `apps/desktop/src/utils/routeAnnouncer.contract.test.ts` | main.ts | 0 | 未处理 | readFileSync×1；有 toContain/toMatch |
| 40 | `apps/desktop/src/utils/shortcutMarker.contract.test.ts` | main.ts | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 41 | `apps/desktop/src/views/ApprovalTaskDetail.actions.contract.test.ts` | ApprovalTaskDetail.vue | 6 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 42 | `apps/desktop/src/views/ApprovalTaskDetail.assign.contract.test.ts` | ApprovalTaskDetail.vue | 24 | 已完成 | 已处理（t695，note 105，提交 27aaf27cf） |
| 43 | `apps/desktop/src/views/ApprovalTaskDetail.rollback.contract.test.ts` | ApprovalTaskDetail.vue | 10 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 44 | `apps/desktop/src/views/ApprovalTaskDetail.transfer.contract.test.ts` | ApprovalTaskDetail.vue | 11 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 45 | `apps/desktop/src/views/AttendanceApp.appealRefresh.contract.test.ts` | AttendanceApp.vue | 0 | 未处理 | readFileSync×2 |
| 46 | `apps/desktop/src/views/AttendanceApp.attendanceFix.contract.test.ts` | AttendanceApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 47 | `apps/desktop/src/views/AttendanceApp.stats.contract.test.ts` | AttendanceApp.vue | 1 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 48 | `apps/desktop/src/views/AttendanceApp.status-values.contract.test.ts` | AttendanceApp.vue | 0 | 未处理 | readFileSync×2 |
| 49 | `apps/desktop/src/views/AttendanceApp.writeEnvelope.contract.test.ts` | AttendanceApp.vue | 0 | 未处理 | readFileSync×2 |
| 50 | `apps/desktop/src/views/CalendarApp.business.contract.test.ts` | CalendarApp.vue | 1 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 51 | `apps/desktop/src/views/CalendarApp.businessToday.contract.test.ts` | CalendarApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 52 | `apps/desktop/src/views/CalendarCreateEntry.R311.contract.test.ts` | CalendarApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 53 | `apps/desktop/src/views/ContentReviewView.reviewBusy.contract.test.ts` | ContentReviewView.vue | 6 | 在途可能 | 最近 60 提交内动过；readFileSync×2；有 toContain/toMatch |
| 54 | `apps/desktop/src/views/EndpointFold.contract.test.ts` | EndpointFold.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 55 | `apps/desktop/src/views/JPushApp.test.ts` | JPushApp.vue | 68 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 56 | `apps/desktop/src/views/JPushApp.writeEnvelope.contract.test.ts` | JPushApp.vue | 0 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 57 | `apps/desktop/src/views/ListLoadError.a11y.contract.test.ts` | ListLoadError.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 58 | `apps/desktop/src/views/Personal.business.contract.test.ts` | Personal.vue | 5 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 59 | `apps/desktop/src/views/R138.calendarType.contract.test.ts` | CalendarApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 60 | `apps/desktop/src/views/R14.workbenchTodo.contract.test.ts` | ApprovalTodo.vue, main.ts | 4 | 已完成 | 已处理/复查 |
| 61 | `apps/desktop/src/views/R15.contentReview.contract.test.ts` | main.ts | 28 | 在途可能 | 最近 60 提交内动过；readFileSync×4；有 toContain/toMatch |
| 62 | `apps/desktop/src/views/R16.approvalDone.contract.test.ts` | domainFacades.ts, main.ts | 11 | 在途可能 | 最近 60 提交内动过；readFileSync×4；有 toContain/toMatch |
| 63 | `apps/desktop/src/views/R21.contentDetail.contract.test.ts` | ContentDocumentsView.vue, main.ts | 5 | 已完成 | 已处理/复查 |
| 64 | `apps/desktop/src/views/R23.logViewerSections.contract.test.ts` | LogViewerApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 65 | `apps/desktop/src/views/R25.personDetail.contract.test.ts` | main.ts | 5 | 未处理 | readFileSync×4；有 toContain/toMatch |
| 66 | `apps/desktop/src/views/R27.messageCenter.contract.test.ts` | main.ts | 11 | 在途可能 | 最近 60 提交内动过；readFileSync×4；有 toContain/toMatch |
| 67 | `apps/desktop/src/views/R29.approvalCc.contract.test.ts` | ApprovalDoneView.vue, main.ts | 12 | 已完成 | 已处理/复查 |
| 68 | `apps/desktop/src/views/R31.contentChannels.contract.test.ts` | main.ts | 10 | 未处理 | readFileSync×4；有 toContain/toMatch |
| 69 | `apps/desktop/src/views/R35.workbenchStarted.contract.test.ts` | StartedWorkView.vue, WorkbenchToday.vue, domainFac | 7 | 已完成 | 已处理/复查 |
| 70 | `apps/desktop/src/views/R4.iaPageContent.contract.test.ts` | main.ts | 4 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 71 | `apps/desktop/src/views/R474.recycleGradientTitle.contract.test.ts` | RecycleApp.vue | 6 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 72 | `apps/desktop/src/views/R483.simulatedTableA11y.contract.test.ts` | AttendanceApp.vue | 10 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 73 | `apps/desktop/src/views/R484.orgPersonCreate.contract.test.ts` | OrgDirectoryView.vue, domainFacades.ts | 0 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 74 | `apps/desktop/src/views/R487.startProcess.contract.test.ts` | StartedWorkView.vue, main.ts, pcPrimaryNav.ts | 9 | 已完成 | 已处理/复查 |
| 75 | `apps/desktop/src/views/R488.contentWrites.contract.test.ts` | ContentChannelsView.vue, ContentFilesView.vue | 4 | 已完成 | 已处理（t696，见 note 095） |
| 76 | `apps/desktop/src/views/R489.personalErrorA11y.contract.test.ts` | Personal.vue | 12 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 77 | `apps/desktop/src/views/R491.uiCopyNoDevJargon.contract.test.ts` | (slice/var) | 2 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 78 | `apps/desktop/src/views/R493.accountUnitLabel.contract.test.ts` | (slice/var) | 5 | 在途可能 | 最近 60 提交内动过；readFileSync×2；有 toContain/toMatch |
| 79 | `apps/desktop/src/views/R495.teamAttendanceExceptions.contract.test.ts` | AsyncState.vue, MyTeamView.vue, domainFacades.ts | 27 | 已完成 | 已处理（t691，见 note 103） |
| 80 | `apps/desktop/src/views/R496.rawKeyTitles.contract.test.ts` | (slice/var) | 2 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 81 | `apps/desktop/src/views/R497.processListNames.contract.test.ts` | (slice/var) | 4 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 82 | `apps/desktop/src/views/R498.paginationTotalSource.contract.test.ts` | (slice/var) | 2 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 83 | `apps/desktop/src/views/R499.jpushPlatformLabel.contract.test.ts` | (slice/var) | 3 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 84 | `apps/desktop/src/views/R5.approvalDetail.contract.test.ts` | main.ts | 5 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 85 | `apps/desktop/src/views/R5.logReadonlyExport.contract.test.ts` | LogViewerApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 86 | `apps/desktop/src/views/R501.recyclePrimaryContrast.contract.test.ts` | RecycleApp.vue | 0 | 未处理 | readFileSync×4；有 toContain/toMatch |
| 87 | `apps/desktop/src/views/R503.folderUpload.contract.test.ts` | ContentFilesView.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 88 | `apps/desktop/src/views/R506.personalProfileEdit.contract.test.ts` | Personal.vue | 1 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 89 | `apps/desktop/src/views/R507.ccWriteEntry.contract.test.ts` | StartedWorkView.vue | 1 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 90 | `apps/desktop/src/views/R508.calendarBorderFix.contract.test.ts` | CalendarApp.vue | 8 | 未处理 | readFileSync×4；有 toContain/toMatch |
| 91 | `apps/desktop/src/views/R508.logEmptyColumns.contract.test.ts` | (slice/var) | 1 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 92 | `apps/desktop/src/views/R509.approvalCcMarkRead.contract.test.ts` | (slice/var) | 11 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 93 | `apps/desktop/src/views/R51.taskDetail.contract.test.ts` | main.ts | 2 | 未处理 | readFileSync×4；有 toContain/toMatch |
| 94 | `apps/desktop/src/views/R510.approvalCcDone.contract.test.ts` | (slice/var) | 3 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 95 | `apps/desktop/src/views/R511.searchDomains.contract.test.ts` | SearchApp.vue | 1 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 96 | `apps/desktop/src/views/R515.collectPage.contract.test.ts` | AppShell.vue, CollectView.vue, collectError.ts, do | 0 | 已完成 | 已处理/复查 |
| 97 | `apps/desktop/src/views/R516.draftBox.contract.test.ts` | (slice/var) | 21 | 已完成 | 已处理（36d0ac0c5 + 95f85638c） |
| 98 | `apps/desktop/src/views/R521.logOperationText.contract.test.ts` | (slice/var) | 2 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 99 | `apps/desktop/src/views/R523.contentDateTime.contract.test.ts` | ContentDetailView.vue, ContentReviewView.vue | 0 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 100 | `apps/desktop/src/views/R527.messageCenterDateTime.contract.test.ts` | (slice/var) | 5 | 在途可能 | 最近 60 提交内动过；readFileSync×2；有 toContain/toMatch |
| 101 | `apps/desktop/src/views/R528.contentFileDownload.contract.test.ts` | ContentFilesView.vue, main.ts | 2 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 102 | `apps/desktop/src/views/R532.flowLogReadable.contract.test.ts` | (slice/var) | 1 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 103 | `apps/desktop/src/views/R535.documentEditContent.contract.test.ts` | ContentDocumentsView.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 104 | `apps/desktop/src/views/R536.startedWorkStatus.contract.test.ts` | StartedWorkView.vue | 4 | 在途可能 | 最近 60 提交内动过；readFileSync×2；有 toContain/toMatch |
| 105 | `apps/desktop/src/views/R537.documentDetailFields.contract.test.ts` | (slice/var) | 1 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 106 | `apps/desktop/src/views/R53b.worklogFlow.contract.test.ts` | main.ts | 4 | 未处理 | readFileSync×4；有 toContain/toMatch |
| 107 | `apps/desktop/src/views/R540.attendanceDetailColumns.contract.test.ts` | (slice/var) | 3 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 108 | `apps/desktop/src/views/R541.calendarEventTime.contract.test.ts` | CalendarApp.vue | 6 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 109 | `apps/desktop/src/views/R542.orgPersonAccount.contract.test.ts` | (slice/var) | 3 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 110 | `apps/desktop/src/views/R543.personDetailAccount.contract.test.ts` | (slice/var) | 2 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 111 | `apps/desktop/src/views/R547.approvalFormDirty.contract.test.ts` | (slice/var) | 4 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 112 | `apps/desktop/src/views/R55.logViewer.contract.test.ts` | api.ts, lib.rs, response.rs, routes.rs | 2 | 已完成 | 已处理/复查 |
| 113 | `apps/desktop/src/views/R559.collectLinkResolve.contract.test.ts` | (slice/var) | 1 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 114 | `apps/desktop/src/views/R563.loginAccountAdmin.contract.test.ts` | (slice/var) | 5 | 在途可能 | 最近 60 提交内动过；readFileSync×3；有 toContain/toMatch |
| 115 | `apps/desktop/src/views/R567.fileTimeDisplay.contract.test.ts` | (slice/var) | 1 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 116 | `apps/desktop/src/views/R569.loginAccountCursor.contract.test.ts` | (slice/var) | 2 | 未处理 | readFileSync×4；有 toContain/toMatch |
| 117 | `apps/desktop/src/views/R571.searchResultDesc.contract.test.ts` | SearchApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 118 | `apps/desktop/src/views/R577.calendarRenameRemove.contract.test.ts` | CalendarApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 119 | `apps/desktop/src/views/R579.announcementEdit.contract.test.ts` | AnnouncementAdmin.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 120 | `apps/desktop/src/views/R581.jpushDeviceDomain.contract.test.ts` | JPushApp.vue | 13 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 121 | `apps/desktop/src/views/R583.attendanceDevToolsGate.contract.test.ts` | AttendanceApp.vue | 9 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 122 | `apps/desktop/src/views/R585.orgPersonLinkAccount.contract.test.ts` | OrgDirectoryView.vue | 4 | 在途可能 | 最近 60 提交内动过；readFileSync×2；有 toContain/toMatch |
| 123 | `apps/desktop/src/views/R587.attendanceConfigForm.contract.test.ts` | AttendanceApp.vue | 0 | 未处理 | readFileSync×2 |
| 124 | `apps/desktop/src/views/R593.attendanceGroupEdit.contract.test.ts` | AttendanceApp.vue | 0 | 未处理 | readFileSync×2 |
| 125 | `apps/desktop/src/views/R594.searchResultDestination.contract.test.ts` | SearchApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 126 | `apps/desktop/src/views/R595.attendanceDetailRealTime.contract.test.ts` | AttendanceApp.vue | 0 | 未处理 | readFileSync×2 |
| 127 | `apps/desktop/src/views/R6.orgDirectory.contract.test.ts` | main.ts | 8 | 未处理 | readFileSync×4；有 toContain/toMatch |
| 128 | `apps/desktop/src/views/R600.desktopPasswordRule.contract.test.ts` | Personal.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 129 | `apps/desktop/src/views/R601.documentPublishTime.contract.test.ts` | (slice/var) | 5 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 130 | `apps/desktop/src/views/R603.logOperationTypeLabel.contract.test.ts` | LogViewerApp.vue, logOperation.ts | 5 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 131 | `apps/desktop/src/views/R607.fileSizeUnit.contract.test.ts` | ContentFilesView.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 132 | `apps/desktop/src/views/R611.attendanceLeaveStat.contract.test.ts` | AttendanceApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 133 | `apps/desktop/src/views/R612.attendanceCoreEntityForms.contract.test.ts` | AttendanceApp.vue | 6 | 在途可能 | 最近 60 提交内动过；readFileSync×2；有 toContain/toMatch |
| 134 | `apps/desktop/src/views/R614.approvalTodoReadable.contract.test.ts` | ApprovalTodo.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 135 | `apps/desktop/src/views/R615.approvalDoneReadable.contract.test.ts` | (slice/var) | 4 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 136 | `apps/desktop/src/views/R616.workbenchTodoAppName.contract.test.ts` | (slice/var) | 3 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 137 | `apps/desktop/src/views/R617.startedWorkTitleReadable.contract.test.ts` | StartedWorkView.vue | 9 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 138 | `apps/desktop/src/views/R618.draftProcessName.contract.test.ts` | (slice/var) | 5 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 139 | `apps/desktop/src/views/R73.orgDetailRender.contract.test.ts` | (slice/var) | 3 | 未处理 | readFileSync×4；有 toContain/toMatch |
| 140 | `apps/desktop/src/views/R80.contentReviewList.contract.test.ts` | backend-registered-routes.fixture.ts, backend-rout | 9 | 已完成 | 已处理（t668，3471ef9e2） |
| 141 | `apps/desktop/src/views/R91.workbenchPendingContent.contract.test.ts` | R35.workbenchStarted.contract.test.ts, R4.iaPageCo | 0 | 已完成 | 已处理/复查 |
| 142 | `apps/desktop/src/views/RecycleApp.business.contract.test.ts` | RecycleApp.vue | 1 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 143 | `apps/desktop/src/views/RecycleApp.writeEnvelope.contract.test.ts` | RecycleApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 144 | `apps/desktop/src/views/SearchApp.business.contract.test.ts` | SearchApp.vue | 1 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 145 | `apps/desktop/src/views/SearchApp.searchEnvelope.R315.contract.test.ts` | SearchApp.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 146 | `apps/desktop/src/views/Settings.business.contract.test.ts` | Settings.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 147 | `apps/desktop/src/views/Settings.real-config.test.ts` | Settings.vue | 9 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 148 | `apps/desktop/src/views/Settings.saveGuard.test.ts` | Settings.vue | 1 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 149 | `packages/apis/src/domainFacades.contract.test.ts` | StartedWorkView.vue, WorkbenchToday.vue | 0 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 150 | `packages/apis/src/index.test.ts` | index.ts | 4 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 151 | `packages/core/src/loginLanding.contract.test.ts` | (slice/var) | 5 | 未处理 | readFileSync×5；有 toContain/toMatch |
| 152 | `packages/core/src/safeRedirect.contract.test.ts` | (slice/var) | 2 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 153 | `packages/sdk/src/theme.themeColor.contract.test.ts` | theme.ts | 0 | 未处理 | readFileSync×4；有 toContain/toMatch |
| 154 | `packages/ui/src/components/AppShell.aiShell.contract.test.ts` | AppShell.vue | 25 | 已完成 | 已处理（t692 行为化 + t694 主题修复 + t700 核实，note 104/091） |
| 155 | `packages/ui/src/components/AppShell.focusTrap.contract.test.ts` | AppShell.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 156 | `packages/ui/src/components/AppShell.keyboardA11y.contract.test.ts` | AppShell.vue | 0 | 未处理 | readFileSync×2 |
| 157 | `packages/ui/src/components/AppShell.layoutTokens.contract.test.ts` | AppShell.vue | 11 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 158 | `packages/ui/src/components/AppShell.navIntegrity.contract.test.ts` | AppShell.vue, main.ts, pcPrimaryNav.ts | 0 | 未处理 | readFileSync×4；有 toContain/toMatch |
| 159 | `packages/ui/src/components/AppShell.offsetGeometry.contract.test.ts` | AppShell.vue | 5 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 160 | `packages/ui/src/components/LoginScreen.errorAnnouncement.contract.test.ts` | (slice/var) | 3 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 161 | `packages/ui/src/components/LoginScreen.lifecycle.contract.test.ts` | LoginScreen.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 162 | `packages/ui/src/components/LoginScreen.passwordA11y.contract.test.ts` | LoginScreen.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 163 | `packages/ui/src/components/LoginScreen.performance.contract.test.ts` | LoginScreen.vue, unocss.config.ts | 0 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 164 | `packages/ui/src/components/navActive.contract.test.ts` | AppShell.vue, pcPrimaryNav.ts | 3 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 165 | `packages/ui/src/components/navLandmarkA11y.contract.test.ts` | AppShell.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 166 | `packages/ui/src/components/OrganizationSelector.ariaState.contract.test.ts` | OrganizationSelector.vue | 0 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 167 | `packages/ui/src/components/OrganizationSelector.test.ts` | (slice/var) | 6 | 未处理 | readFileSync×3；有 toContain/toMatch |
| 168 | `packages/ui/src/components/R469.reflow.contract.test.ts` | AppShell.vue | 3 | 未处理 | readFileSync×2；有 toContain/toMatch |
| 169 | `packages/ui/src/components/R49.pcLabels.contract.test.ts` | main.ts, pcPrimaryNav.ts | 0 | 未处理 | readFileSync×3；有 toContain/toMatch |

## 2. 在途可能（近期提交或工作树有改动，派单前先确认归属）

- `apps/desktop/src/utils/loginVisualFacade.contract.test.ts`（P1）
- `apps/desktop/src/views/ContentReviewView.reviewBusy.contract.test.ts`（P0）
- `apps/desktop/src/views/R15.contentReview.contract.test.ts`（P2）
- `apps/desktop/src/views/R16.approvalDone.contract.test.ts`（P2）
- `apps/desktop/src/views/R27.messageCenter.contract.test.ts`（P2）
- `apps/desktop/src/views/R493.accountUnitLabel.contract.test.ts`（P1）
- `apps/desktop/src/views/R527.messageCenterDateTime.contract.test.ts`（P1）
- `apps/desktop/src/views/R536.startedWorkStatus.contract.test.ts`（P0）
- `apps/desktop/src/views/R563.loginAccountAdmin.contract.test.ts`（P1）
- `apps/desktop/src/views/R585.orgPersonLinkAccount.contract.test.ts`（P0）
- `apps/desktop/src/views/R612.attendanceCoreEntityForms.contract.test.ts`（P0）

## 3. 未处理按优先级分组

### P0（19）

- `apps/desktop/src/views/ApprovalTaskDetail.actions.contract.test.ts`
- `apps/desktop/src/views/ApprovalTaskDetail.rollback.contract.test.ts`
- `apps/desktop/src/views/ApprovalTaskDetail.transfer.contract.test.ts`
- `apps/desktop/src/views/JPushApp.test.ts`
- `apps/desktop/src/views/Personal.business.contract.test.ts`
- `apps/desktop/src/views/R474.recycleGradientTitle.contract.test.ts`
- `apps/desktop/src/views/R483.simulatedTableA11y.contract.test.ts`
- `apps/desktop/src/views/R489.personalErrorA11y.contract.test.ts`
- `apps/desktop/src/views/R508.calendarBorderFix.contract.test.ts`
- `apps/desktop/src/views/R541.calendarEventTime.contract.test.ts`
- `apps/desktop/src/views/R581.jpushDeviceDomain.contract.test.ts`
- `apps/desktop/src/views/R583.attendanceDevToolsGate.contract.test.ts`
- `apps/desktop/src/views/R603.logOperationTypeLabel.contract.test.ts`
- `apps/desktop/src/views/R617.startedWorkTitleReadable.contract.test.ts`
- `apps/desktop/src/views/Settings.real-config.test.ts`
- `packages/ui/src/components/AppShell.layoutTokens.contract.test.ts`
- `packages/ui/src/components/AppShell.offsetGeometry.contract.test.ts`
- `packages/ui/src/components/navActive.contract.test.ts`
- `packages/ui/src/components/R469.reflow.contract.test.ts`

### P1（84）

- `apps/desktop/src/components/scriptWorkbenchConfirm.test.ts`
- `apps/desktop/src/contracts/C9.designSystemConvergence.contract.test.ts`
- `apps/desktop/src/utils/aiDesignTokens.contract.test.ts`
- `apps/desktop/src/utils/R302Announcer.contract.test.ts`
- `apps/desktop/src/utils/reducedMotion.contract.test.ts`
- `apps/desktop/src/views/AttendanceApp.appealRefresh.contract.test.ts`
- `apps/desktop/src/views/AttendanceApp.attendanceFix.contract.test.ts`
- `apps/desktop/src/views/AttendanceApp.stats.contract.test.ts`
- `apps/desktop/src/views/AttendanceApp.status-values.contract.test.ts`
- `apps/desktop/src/views/AttendanceApp.writeEnvelope.contract.test.ts`
- `apps/desktop/src/views/CalendarApp.business.contract.test.ts`
- `apps/desktop/src/views/CalendarApp.businessToday.contract.test.ts`
- `apps/desktop/src/views/CalendarCreateEntry.R311.contract.test.ts`
- `apps/desktop/src/views/EndpointFold.contract.test.ts`
- `apps/desktop/src/views/JPushApp.writeEnvelope.contract.test.ts`
- `apps/desktop/src/views/ListLoadError.a11y.contract.test.ts`
- `apps/desktop/src/views/R138.calendarType.contract.test.ts`
- `apps/desktop/src/views/R23.logViewerSections.contract.test.ts`
- `apps/desktop/src/views/R484.orgPersonCreate.contract.test.ts`
- `apps/desktop/src/views/R491.uiCopyNoDevJargon.contract.test.ts`
- `apps/desktop/src/views/R496.rawKeyTitles.contract.test.ts`
- `apps/desktop/src/views/R497.processListNames.contract.test.ts`
- `apps/desktop/src/views/R498.paginationTotalSource.contract.test.ts`
- `apps/desktop/src/views/R499.jpushPlatformLabel.contract.test.ts`
- `apps/desktop/src/views/R5.logReadonlyExport.contract.test.ts`
- `apps/desktop/src/views/R501.recyclePrimaryContrast.contract.test.ts`
- `apps/desktop/src/views/R503.folderUpload.contract.test.ts`
- `apps/desktop/src/views/R506.personalProfileEdit.contract.test.ts`
- `apps/desktop/src/views/R507.ccWriteEntry.contract.test.ts`
- `apps/desktop/src/views/R508.logEmptyColumns.contract.test.ts`
- `apps/desktop/src/views/R509.approvalCcMarkRead.contract.test.ts`
- `apps/desktop/src/views/R510.approvalCcDone.contract.test.ts`
- `apps/desktop/src/views/R511.searchDomains.contract.test.ts`
- `apps/desktop/src/views/R521.logOperationText.contract.test.ts`
- `apps/desktop/src/views/R523.contentDateTime.contract.test.ts`
- `apps/desktop/src/views/R528.contentFileDownload.contract.test.ts`
- `apps/desktop/src/views/R532.flowLogReadable.contract.test.ts`
- `apps/desktop/src/views/R535.documentEditContent.contract.test.ts`
- `apps/desktop/src/views/R537.documentDetailFields.contract.test.ts`
- `apps/desktop/src/views/R540.attendanceDetailColumns.contract.test.ts`
- `apps/desktop/src/views/R542.orgPersonAccount.contract.test.ts`
- `apps/desktop/src/views/R543.personDetailAccount.contract.test.ts`
- `apps/desktop/src/views/R547.approvalFormDirty.contract.test.ts`
- `apps/desktop/src/views/R559.collectLinkResolve.contract.test.ts`
- `apps/desktop/src/views/R567.fileTimeDisplay.contract.test.ts`
- `apps/desktop/src/views/R569.loginAccountCursor.contract.test.ts`
- `apps/desktop/src/views/R571.searchResultDesc.contract.test.ts`
- `apps/desktop/src/views/R577.calendarRenameRemove.contract.test.ts`
- `apps/desktop/src/views/R579.announcementEdit.contract.test.ts`
- `apps/desktop/src/views/R587.attendanceConfigForm.contract.test.ts`
- `apps/desktop/src/views/R593.attendanceGroupEdit.contract.test.ts`
- `apps/desktop/src/views/R594.searchResultDestination.contract.test.ts`
- `apps/desktop/src/views/R595.attendanceDetailRealTime.contract.test.ts`
- `apps/desktop/src/views/R600.desktopPasswordRule.contract.test.ts`
- `apps/desktop/src/views/R601.documentPublishTime.contract.test.ts`
- `apps/desktop/src/views/R607.fileSizeUnit.contract.test.ts`
- `apps/desktop/src/views/R611.attendanceLeaveStat.contract.test.ts`
- `apps/desktop/src/views/R614.approvalTodoReadable.contract.test.ts`
- `apps/desktop/src/views/R615.approvalDoneReadable.contract.test.ts`
- `apps/desktop/src/views/R616.workbenchTodoAppName.contract.test.ts`
- `apps/desktop/src/views/R618.draftProcessName.contract.test.ts`
- `apps/desktop/src/views/R73.orgDetailRender.contract.test.ts`
- `apps/desktop/src/views/RecycleApp.business.contract.test.ts`
- `apps/desktop/src/views/RecycleApp.writeEnvelope.contract.test.ts`
- `apps/desktop/src/views/SearchApp.business.contract.test.ts`
- `apps/desktop/src/views/SearchApp.searchEnvelope.R315.contract.test.ts`
- `apps/desktop/src/views/Settings.business.contract.test.ts`
- `apps/desktop/src/views/Settings.saveGuard.test.ts`
- `packages/apis/src/domainFacades.contract.test.ts`
- `packages/apis/src/index.test.ts`
- `packages/core/src/loginLanding.contract.test.ts`
- `packages/core/src/safeRedirect.contract.test.ts`
- `packages/sdk/src/theme.themeColor.contract.test.ts`
- `packages/ui/src/components/AppShell.focusTrap.contract.test.ts`
- `packages/ui/src/components/AppShell.keyboardA11y.contract.test.ts`
- `packages/ui/src/components/AppShell.navIntegrity.contract.test.ts`
- `packages/ui/src/components/LoginScreen.errorAnnouncement.contract.test.ts`
- `packages/ui/src/components/LoginScreen.lifecycle.contract.test.ts`
- `packages/ui/src/components/LoginScreen.passwordA11y.contract.test.ts`
- `packages/ui/src/components/LoginScreen.performance.contract.test.ts`
- … 另有 4 条

### P2（12）

- `apps/desktop/src/pcIa.uxFlow.contract.test.ts`
- `apps/desktop/src/utils/loadingA11y.contract.test.ts`
- `apps/desktop/src/utils/progressA11y.contract.test.ts`
- `apps/desktop/src/utils/routeAnnouncer.contract.test.ts`
- `apps/desktop/src/utils/shortcutMarker.contract.test.ts`
- `apps/desktop/src/views/R25.personDetail.contract.test.ts`
- `apps/desktop/src/views/R31.contentChannels.contract.test.ts`
- `apps/desktop/src/views/R4.iaPageContent.contract.test.ts`
- `apps/desktop/src/views/R5.approvalDetail.contract.test.ts`
- `apps/desktop/src/views/R51.taskDetail.contract.test.ts`
- `apps/desktop/src/views/R53b.worklogFlow.contract.test.ts`
- `apps/desktop/src/views/R6.orgDirectory.contract.test.ts`

### 其它（0）


## 4. 推荐下一批 5 个族（只推荐，不派单）

1. `apps/desktop/src/views/ApprovalTaskDetail.actions.contract.test.ts`（P0）
1. `apps/desktop/src/views/ApprovalTaskDetail.rollback.contract.test.ts`（P0）
1. `apps/desktop/src/views/ApprovalTaskDetail.transfer.contract.test.ts`（P0）
1. `apps/desktop/src/views/Personal.business.contract.test.ts`（P0）
1. `apps/desktop/src/views/R474.recycleGradientTitle.contract.test.ts`（P0）

排序口径：先 P0/P1/P2；只从「未处理」里挑（跳过在途可能的族）；表行已标已处理的族不重复派；
Top10 里已标「已处理」但表行未标的（如 JPushApp.test.ts，t690 行为用例已加、文本断言待删）本轮不推荐。

## 5. 边界

- 判定是启发式的（末列标记 + 文件存在性 + 源码断言关键词 + 近期提交/工作树），不代替逐条人工复核。
- 未碰 `.local.keys`，未 git add/commit/push。
