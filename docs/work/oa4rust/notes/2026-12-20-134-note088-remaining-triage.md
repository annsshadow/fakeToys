# note 088 剩余 P1 分诊（t792）

- 日期：2026-12-20
- 剩余未处理 P1：**62** 条（脚本从 note 088 解析，排除已带「已处理/已判定」的行）。
- 规模口径：S ≤ 80 行 / M ≤ 200 行 / L > 200 行（按测试文件真实行数）。
- 先例：同一目标视图已有别的行标「已处理/已判定」，可抄它的 harness/判据。
- 样式/几何：目标名是 .css 或测试文件里读了 .css → jsdom 不可断言，预计保留并写理由（或走 Playwright）。
- 建议：同一目标的多个契约文件标「合并」；L 且无先例标「跳过」。

## 排序清单（S 优先，其次有先例）

| # | 文件 | 目标 | 断言数 | 行数 | 规模 | 同族先例 | 样式/几何 | 建议 |
|---|---|---|---|---|---|---|---|---|
| 1 | `apps/desktop/src/views/R491.uiCopyNoDevJargon.contract.test.ts` | (slice/var) | 2 | 77 | S | 是 | 待读 | 合并 |
| 2 | `apps/desktop/src/views/RecycleApp.business.contract.test.ts` | RecycleApp.vue | 1 | 45 | S | 是 | 待读 | 合并 |
| 3 | `apps/desktop/src/views/Settings.business.contract.test.ts` | Settings.vue | 0 | 49 | S | 是 | 待读 | 已处理（t797，见 note 137）：断言数 0 系脚本漏判，实为 5 组源码文本断言，已改真挂载行为版 |
| 4 | `apps/desktop/src/views/Settings.saveGuard.test.ts` | Settings.vue | 1 | 43 | S | 是 | 待读 | 合并 |
| 5 | `apps/desktop/src/views/R484.orgPersonCreate.contract.test.ts` | OrgDirectoryView.vue, domainFacades.ts | 0 | 26 | S | 否 | 待读 | 可做 |
| 6 | `apps/desktop/src/views/SearchApp.business.contract.test.ts` | SearchApp.vue | 1 | 43 | S | 否 | 待读 | 合并 |
| 7 | `apps/desktop/src/views/SearchApp.searchEnvelope.R315.contract.test.ts` | SearchApp.vue | 0 | 55 | S | 否 | 待读 | 合并 | 已处理（t1005，见 note `2026-12-21-t1005-note088-next-p1.md`）：5 条转行为断言，契约留真调用守卫 |
| 8 | `apps/desktop/src/views/R23.logViewerSections.contract.test.ts` | LogViewerApp.vue | 0 | 98 | M | 是 | 待读 | 可做 |
| 9 | `apps/desktop/src/views/R496.rawKeyTitles.contract.test.ts` | (slice/var) | 2 | 93 | M | 是 | 待读 | 合并 |
| 10 | `apps/desktop/src/views/R497.processListNames.contract.test.ts` | (slice/var) | 4 | 93 | M | 是 | 待读 | 合并 |
| 11 | `apps/desktop/src/views/R499.jpushPlatformLabel.contract.test.ts` | (slice/var) | 3 | 101 | M | 是 | 待读 | 合并 |
| 12 | `apps/desktop/src/views/R501.recyclePrimaryContrast.contract.test.ts` | RecycleApp.vue | 0 | 115 | M | 是 | 样式 | 合并 |
| 13 | `apps/desktop/src/views/R508.logEmptyColumns.contract.test.ts` | (slice/var) | 1 | 101 | M | 是 | 待读 | 合并 |
| 14 | `apps/desktop/src/views/R509.approvalCcMarkRead.contract.test.ts` | (slice/var) | 11 | 158 | M | 是 | 待读 | 合并 |
| 15 | `apps/desktop/src/views/R510.approvalCcDone.contract.test.ts` | (slice/var) | 3 | 176 | M | 是 | 待读 | 合并 |
| 16 | `apps/desktop/src/views/R521.logOperationText.contract.test.ts` | (slice/var) | 2 | 138 | M | 是 | 待读 | 合并 |
| 17 | `apps/desktop/src/views/R527.messageCenterDateTime.contract.test.ts` | (slice/var) | 5 | 136 | M | 是 | 待读 | 合并 |
| 18 | `apps/desktop/src/views/R540.attendanceDetailColumns.contract.test.ts` | (slice/var) | 3 | 154 | M | 是 | 待读 | 合并 |
| 19 | `apps/desktop/src/views/R543.personDetailAccount.contract.test.ts` | (slice/var) | 2 | 170 | M | 是 | 待读 | 合并 |
| 20 | `apps/desktop/src/views/R547.approvalFormDirty.contract.test.ts` | (slice/var) | 4 | 187 | M | 是 | 待读 | 合并 |
| 21 | `apps/desktop/src/views/R595.attendanceDetailRealTime.contract.test.ts` | AttendanceApp.vue | 0 | 185 | M | 是 | 待读 | 合并 |
| 22 | `apps/desktop/src/views/R600.desktopPasswordRule.contract.test.ts` | Personal.vue | 0 | 200 | M | 是 | 待读 | 可做 |
| 23 | `apps/desktop/src/views/R611.attendanceLeaveStat.contract.test.ts` | AttendanceApp.vue | 0 | 173 | M | 是 | 待读 | 合并 |
| 24 | `apps/desktop/src/views/R615.approvalDoneReadable.contract.test.ts` | (slice/var) | 4 | 169 | M | 是 | 待读 | 合并 |
| 25 | `apps/desktop/src/views/R616.workbenchTodoAppName.contract.test.ts` | (slice/var) | 3 | 177 | M | 是 | 待读 | 合并 |
| 26 | `apps/desktop/src/views/R618.draftProcessName.contract.test.ts` | (slice/var) | 5 | 188 | M | 是 | 待读 | 合并 |
| 27 | `apps/desktop/src/views/R73.orgDetailRender.contract.test.ts` | (slice/var) | 3 | 137 | M | 是 | 待读 | 合并 |
| 28 | `apps/desktop/src/views/R503.folderUpload.contract.test.ts` | ContentFilesView.vue | 0 | 132 | M | 否 | 待读 | 合并 |
| 29 | `apps/desktop/src/views/R523.contentDateTime.contract.test.ts` | ContentDetailView.vue, ContentReviewView.vue | 0 | 167 | M | 否 | 待读 | 可做 |
| 30 | `apps/desktop/src/views/R571.searchResultDesc.contract.test.ts` | SearchApp.vue | 0 | 168 | M | 否 | 待读 | 合并 |
| 31 | `apps/desktop/src/views/R594.searchResultDestination.contract.test.ts` | SearchApp.vue | 0 | 188 | M | 否 | 待读 | 合并 |
| 32 | `apps/desktop/src/views/R607.fileSizeUnit.contract.test.ts` | ContentFilesView.vue | 0 | 173 | M | 否 | 待读 | 合并 |
| 33 | `apps/desktop/src/views/R614.approvalTodoReadable.contract.test.ts` | ApprovalTodo.vue | 0 | 170 | M | 否 | 待读 | 可做 |
| 34 | `apps/desktop/src/views/R507.ccWriteEntry.contract.test.ts` | StartedWorkView.vue | 1 | 251 | L | 是 | 待读 | 可做 |
| 35 | `apps/desktop/src/views/R532.flowLogReadable.contract.test.ts` | (slice/var) | 1 | 273 | L | 是 | 待读 | 合并 |
| 36 | `apps/desktop/src/views/R537.documentDetailFields.contract.test.ts` | (slice/var) | 1 | 226 | L | 是 | 待读 | 合并 |
| 37 | `apps/desktop/src/views/R563.loginAccountAdmin.contract.test.ts` | (slice/var) | 5 | 208 | L | 是 | 待读 | 合并 |
| 38 | `apps/desktop/src/views/R569.loginAccountCursor.contract.test.ts` | (slice/var) | 2 | 206 | L | 是 | 待读 | 合并 |
| 39 | `apps/desktop/src/views/R577.calendarRenameRemove.contract.test.ts` | CalendarApp.vue | 0 | 295 | L | 是 | 待读 | 可做 |
| 40 | `apps/desktop/src/views/R587.attendanceConfigForm.contract.test.ts` | AttendanceApp.vue | 0 | 251 | L | 是 | 待读 | 合并 |
| 41 | `apps/desktop/src/views/R593.attendanceGroupEdit.contract.test.ts` | AttendanceApp.vue | 0 | 307 | L | 是 | 待读 | 合并 |
| 42 | `apps/desktop/src/views/R601.documentPublishTime.contract.test.ts` | (slice/var) | 5 | 288 | L | 是 | 待读 | 合并 |
| 43 | `apps/desktop/src/views/RecycleApp.writeEnvelope.contract.test.ts` | RecycleApp.vue | 0 | 347 | L | 是 | 待读 | 合并 |
| 44 | `apps/desktop/src/views/R511.searchDomains.contract.test.ts` | SearchApp.vue | 1 | 259 | L | 否 | 待读 | 合并、跳过（L，无先例） |
| 45 | `apps/desktop/src/views/R535.documentEditContent.contract.test.ts` | ContentDocumentsView.vue | 0 | 231 | L | 否 | 待读 | 跳过（L，无先例） |
| 46 | `apps/desktop/src/views/R579.announcementEdit.contract.test.ts` | AnnouncementAdmin.vue | 0 | 243 | L | 否 | 待读 | 跳过（L，无先例） |
| 47 | `packages/apis/src/index.test.ts` | index.ts | 4 | ? | ? | 是 | 待读 | 可做 |
| 48 | `packages/core/src/loginLanding.contract.test.ts` | (slice/var) | 5 | ? | ? | 是 | 待读 | 合并 | 已处理（t1028，见 note `2026-12-21-t1028-note134-next-p1.md`）：2 条源码文本断言迁到 `apps/desktop/src/loginLanding.mainRoutes.behavior.test.ts`（真 router + 真守卫，4 条），其余 5 条保留；注入精确红、格式无关绿 |
| 49 | `packages/core/src/safeRedirect.contract.test.ts` | (slice/var) | 2 | ? | ? | 是 | 待读 | 合并 | 已处理（t1027，见 note `2026-12-21-t1027-note134-next-p1.md`）：4 条全为真调用/真挂载行为断言（t904 已行为化），无源码文本/CSS/元测试；无需改动 |
| 50 | `packages/ui/src/components/AppShell.focusTrap.contract.test.ts` | AppShell.vue | 0 | ? | ? | 是 | 待读 | 合并 | 已处理（t1026，见 note `2026-12-21-t1026-note134-next-p1.md`）：8 条全为真调用/真挂载行为断言，无源码文本/CSS/元测试；无需改动 |
| 51 | `packages/ui/src/components/AppShell.keyboardA11y.contract.test.ts` | AppShell.vue | 0 | ? | ? | 是 | 待读 | 合并 | 已处理（t1025，见 note `2026-12-21-t1025-note134-next-p1.md`）：模板全量 @click 结构不变量，DOM 不可枚举，保留为互补守卫；无需改动 |
| 52 | `packages/ui/src/components/LoginScreen.errorAnnouncement.contract.test.ts` | (slice/var) | 3 | ? | ? | 是 | 待读 | 合并 | 已处理（t1024，见 note `2026-12-21-t1024-note134-next-p1.md`）：已是真挂载 DOM 断言，无源码文本/CSS/元测试，无需改动 |
| 53 | `packages/ui/src/components/LoginScreen.lifecycle.contract.test.ts` | LoginScreen.vue | 0 | ? | ? | 是 | 待读 | 合并 | 已处理（t1023，见 note `2026-12-21-t1023-note134-next-p1.md`）：已是真挂载/卸载行为断言，无源码文本/CSS/元测试，无需改动 |
| 54 | `packages/ui/src/components/LoginScreen.passwordA11y.contract.test.ts` | LoginScreen.vue | 0 | ? | ? | 是 | 待读 | 合并 | 已处理（t1022，见 note `2026-12-21-t1022-note134-next-p1.md`）：已是真渲染 DOM 断言，无源码文本/CSS/元测试，无需改动 |
| 55 | `packages/ui/src/components/OrganizationSelector.test.ts` | (slice/var) | 6 | ? | ? | 是 | 待读 | 合并 | 已处理（t1020，见 note `2026-12-21-t1021-note134-next-p1.md`）：6 条均已是真挂载行为断言（t840），无源码文本/CSS/元测试，无需改动 |
| 56 | `packages/ui/src/components/navLandmarkA11y.contract.test.ts` | AppShell.vue | 0 | ? | ? | 是 | 待读 | 合并 | 已处理（t1019，见 note `2026-12-21-t1019-note134-next-p1.md`）：3 条源码文本断言改为真挂载 DOM 断言（两处 nav aria-label 可区分 + 每处恰好一个 aria-current） |
| 57 | `packages/apis/src/domainFacades.contract.test.ts` | StartedWorkView.vue, WorkbenchToday.vue | 0 | ? | ? | 否 | 待读 | 可做 | 已处理（t1017，见 note `2026-12-21-t1017-note134-next-p1.md`）：2 条源码文本 it 迁到 desktop 真挂载行为测试，3 条调用级 it 保留 |
| 58 | `packages/sdk/src/theme.themeColor.contract.test.ts` | theme.ts | 0 | ? | ? | 否 | 待读 | 可做 | 已处理（t1016，见 note `2026-12-21-t1016-note134-next-p1.md`）：行为断言保留，静态声明断言保留并写理由，无需改动 |
| 59 | `packages/ui/src/components/AppShell.navIntegrity.contract.test.ts` | AppShell.vue, main.ts, pcPrimaryNav.ts | 0 | ? | ? | 否 | 待读 | 可做 | 已处理（t1013，见 note `2026-12-21-t1013-note134-next-p1.md`）：路由注册断言迁到 apps/desktop 行为测试，死代码断言保留 |
| 60 | `packages/ui/src/components/LoginScreen.performance.contract.test.ts` | LoginScreen.vue, unocss.config.ts | 0 | ? | ? | 否 | 待读 | 可做 | 已处理（t1011，见 note `2026-12-21-t1011-note134-next-p1.md`）：5 条真挂载行为断言保留，UnoCSS 构建期配置断言保留并写理由，无需改动 |
| 61 | `packages/ui/src/components/OrganizationSelector.ariaState.contract.test.ts` | OrganizationSelector.vue | 0 | ? | ? | 否 | 待读 | 可做 | 已处理（t1010，见 note `2026-12-21-t1010-note134-next-p1.md`）：t840 已是真挂载行为断言，无源码文本/CSS/元测试，无需改动 |
| 62 | `packages/ui/src/components/R49.pcLabels.contract.test.ts` | main.ts, pcPrimaryNav.ts | 0 | ? | ? | 否 | 待读 | 可做 | 已处理（t1008，见 note `2026-12-21-t1008-note134-next-p1.md`）：meta.title 转真实路由记录断言（新 behavior 文件），导航真实数据断言保留 |

## 读数提示

- 先做 S 且「先例=是」的行；M 行看目标是否是纯组件/util（可便宜挂载）。
- 「合并」的行建议一个单里一起改（同视图同 harness）。
