# 2026-12-20 note 088/134 可核实剩余清单重建（终结重复派单）

- 任务：t839（attempt 2），只读为主：只读代码 + 写本 note；不改测试、不碰 `.local.keys`、不 git 操作。
- 背景：连续重复派单（t835=R594 已由 t822 做、t838=R607 已由 t823 做、t836 的 R596 不存在）。note 134 分诊表已不可信，本单重建可核实清单。

## 方法（可复现）

1. `git ls-files "oa4rust/**/*.contract.test.ts"` → 368 个契约测试文件；`oa4rust/frontend/**` 范围 256 个。
2. note 088 分诊表 `2026-12-20-088-source-assertion-inventory.md` 提取 151 个反引号包裹的测试文件路径（原始范围）。
3. note 目录提取 88 个已收口 R 编号（文件名 `rNNN` + note 正文标"已处理/已删/覆盖者/已行为化/真挂载行为版/不可行为化/已收口/复查"）。
4. 交叉过滤：分诊表未标已处理 **且** 文件名 R 编号不在 note 集合 → **38 个真实剩余**。
5. 对这 38 个只统计廉价信号（readFileSync / toContain+toMatch+includes 数 / 内存变异 replace / 行数 / 头注释 tNNN 标记），未逐个精读；抽样 5 个核实断言性质全是源码文本断言（readFileSync + toContain/toMatch）。

## 为何 note 134 不可信

- 分诊表行号漂移：R594 在 note 148 记 #31、t835 派单写 #42；R607 在 note 123 记 #32、t838 派单不给行号；R596 根本不存在（t836）。
- "0 条断言"多为脚本漏判：断言被 helper 包裹（`expect(guard().run())`）、带 message 参数（`expect(s,'msg').toContain`）、或 `not.toContain` 形式，脚本只识别 `expect(source).toContain(...)` 单参。
- 已处理标记散落在 note 正文而非测试文件头注释，靠头注释判断会大量误报（如 R523/R587/R607/R611/R614/R618 头注释写"反证改真实源文件"而非"已处理"）。

## 真实剩余清单（38 行；文件 / 行数 / 源码断言数 / 内存变异 / 分级 / 建议）

分级口径：S=行数<130 且断言<15 且可真挂载视图/组件；M=行数 130–250 或断言 15–40；L=断言>40 或行数>250，或装配配置/架构/工具源码类（不可 import、jsdom 难断言，保留并写理由）。

### S（小，最值得做，详见下节）
| 文件 | 行 | 断言 | 变异 | 建议 |
|---|---|---|---|---|
| `apps/desktop/src/pcIa.uxFlow.contract.test.ts` | 56 | 8 | 0 | S · 可做：读 main.ts 导航装配 + 6 域常量，部分可 import 数据行为化 |
| `apps/desktop/src/utils/shortcutMarker.contract.test.ts` | 31 | 2 | 0 | S · 可做：AppShell/main.ts marker 接线，小 |
| `packages/ui/src/components/OrganizationSelector.ariaState.contract.test.ts` | 21 | 2 | 0 | S · 可做：组件 aria 状态，真挂载 |
| `packages/ui/src/components/LoginScreen.passwordA11y.contract.test.ts` | 53 | 2 | 0 | S · 可做：登录页密码 a11y，真挂载 |
| `packages/ui/src/components/navLandmarkA11y.contract.test.ts` | 49 | 3 | 0 | **已收口（t849，note 133）**：侧栏 aria-label 与当前项 aria-current 改挂载 DOM 断言，①⑤ 删除；②③④ 保留并写理由 |
| `packages/ui/src/components/LoginScreen.lifecycle.contract.test.ts` | 54 | 4 | 0 | S · 可做：登录页生命周期，真挂载 |
| `packages/core/src/safeRedirect.contract.test.ts` | 61 | 2 | 0 | S · 可做（node 环境）：纯函数重定向，调用级行为断言 |
| `packages/ui/src/components/LoginScreen.errorAnnouncement.contract.test.ts` | 46 | 5 | 0 | S · 可做：错误播报 a11y，真挂载 |
| `apps/desktop/src/utils/reducedMotion.contract.test.ts` | 60 | 11 | 0 | S · 可做：reduced-motion 偏好，真挂载 |
| `packages/ui/src/components/LoginScreen.performance.contract.test.ts` | 46 | 8 | 0 | S · 可做：登录页性能（注意 unocss 配置断言可能需保留） |

### M（中）
| 文件 | 行 | 断言 | 变异 | 建议 |
|---|---|---|---|---|
| `apps/desktop/src/utils/aiDesignTokens.contract.test.ts` | 90 | 11 | 0 | M · 令牌常量，部分可 import 行为化 |
| `apps/desktop/src/utils/loadingA11y.contract.test.ts` | 94 | 1 | 0 | M · 断言少，先确认是否脚本漏判再定 |
| `apps/desktop/src/utils/progressA11y.contract.test.ts` | 112 | 2 | 0 | M · 同上 |
| `apps/desktop/src/utils/routeAnnouncer.contract.test.ts` | 114 | 2 | 0 | M · 同上 |
| `apps/desktop/src/views/R4.iaPageContent.contract.test.ts` | 68 | 20 | 0 | M · 五领域内容，真挂载视图可覆盖 |
| `apps/desktop/src/views/R51.taskDetail.contract.test.ts` | 159 | 21 | 0 | M · 真挂载视图 |
| `apps/desktop/src/views/R53b.worklogFlow.contract.test.ts` | 153 | 16 | 0 | M · main.ts 装配配置，保留写理由（不可 import） |
| `apps/desktop/src/views/R579.announcementEdit.contract.test.ts` | 243 | 10 | 1 | M · 真挂载视图 + 内存变异待删 |
| `apps/desktop/src/views/R535.documentEditContent.contract.test.ts` | 231 | 20 | 1 | M · 真挂载视图 + 内存变异待删 |
| `apps/desktop/src/views/R511.searchDomains.contract.test.ts` | 259 | 33 | 1 | M · 真挂载视图 + 内存变异待删 |
| `apps/desktop/src/views/R25.personDetail.contract.test.ts` | 154 | 26 | 1 | M · 真挂载视图 + 内存变异待删 |
| `packages/apis/src/domainFacades.contract.test.ts` | 89 | 10 | 0 | M · 门面装配，保留写理由 |
| `packages/core/src/loginLanding.contract.test.ts` | 73 | 9 | 0 | M · node 环境，纯逻辑 |
| `packages/sdk/src/theme.themeColor.contract.test.ts` | 175 | 5 | 0 | M · node 环境，主题逻辑 |
| `packages/ui/src/components/AppShell.focusTrap.contract.test.ts` | 118 | 9 | 0 | M · 真挂载组件 |
| `packages/ui/src/components/AppShell.keyboardA11y.contract.test.ts` | 73 | 0 | 1 | M · 断言脚本漏判，先核实 |
| `packages/ui/src/components/AppShell.navIntegrity.contract.test.ts` | 68 | 16 | 0 | M · 导航完整性，部分可 import 数据 ｜ **已处理（t890，note 2026-12-21-t890-appshell-navintegrity.md）** |
| `packages/ui/src/components/OrganizationSelector.test.ts` | 65 | 6 | 0 | M · 组件真挂载 |
| `packages/ui/src/components/R49.pcLabels.contract.test.ts` | 82 | 9 | 0 | M · 头注释已标迁移，先核实 |

### L（大 / 不可行为化，建议跳过或仅写理由）
| 文件 | 行 | 断言 | 变异 | 建议 |
|---|---|---|---|---|
| `apps/desktop/src/views/AttendanceApp.writeEnvelope.contract.test.ts` | 493 | 3 | 1 | L · AttendanceApp.vue 2408 行整页 mock 成本高，源码写入口 token 检查保留写理由（同 t812/t814） |
| `apps/desktop/src/views/R15.contentReview.contract.test.ts` | 235 | 89 | 1 | L · 断言最多，t650 已做空白归一化，大改造 |
| `apps/desktop/src/views/R16.approvalDone.contract.test.ts` | 150 | 51 | 1 | L · 高断言，视图真挂载 |
| `apps/desktop/src/views/R27.messageCenter.contract.test.ts` | 135 | 36 | 0 | L · 高断言 |
| `apps/desktop/src/views/R31.contentChannels.contract.test.ts` | 148 | 40 | 0 | L · 高断言 |
| `apps/desktop/src/views/R511.searchDomains.contract.test.ts` | 259 | 33 | 1 | L（同 M 行，取大者）· 高断言 + 变异 |
| `apps/desktop/src/views/R6.orgDirectory.contract.test.ts` | 99 | 26 | 0 | L · main.ts 装配配置，不可 import，保留写理由 |
| `apps/desktop/src/views/RecycleApp.writeEnvelope.contract.test.ts` | 347 | 12 | 0 | L · 大文件，node 环境写守卫 |
| `packages/apis/src/index.test.ts` | 20 | 1 | 0 | L（头注释已标迁移 proc=1）· 先核实是否已完成 |
| `apps/desktop/src/views/SearchApp.searchEnvelope.R315.contract.test.ts` | 55 | 14 | 0 | L（头注释已标 proc=1）· 先核实 |

> 说明：同一文件在 M/L 重复出现时以 L（大者）为准；清单共 38 行，上表行数为统计值，分级为初步估计，派单前应像本单一样抽样核实断言性质（脚本对 helper 包裹/not.toContain/带 message 的 expect 会漏判）。

## 3 个最值得做的 S 行（并排优先）

1. **`packages/ui/src/components/OrganizationSelector.ariaState.contract.test.ts`**（21 行 / 2 断言 / 0 变异）——体量最小、纯组件 aria 状态断言，最适合真挂载行为化；有 AppShell a11y 系列（focusTrap/labelA11y）harness 先例可复用，注入反证 + 格式无关都易成对，风险最低。
2. **`packages/ui/src/components/LoginScreen.passwordA11y.contract.test.ts`**（53 行 / 2 断言 / 0 变异）——断言少、目标组件独立、真挂载可行；同目录 `AppShell.focusTrap`/`navLandmarkA11y` 已建立 a11y 挂载范式，收口后可作为 LoginScreen 家族（lifecycle/errorAnnouncement/performance）的模板。
3. **`apps/desktop/src/utils/shortcutMarker.contract.test.ts`**（31 行 / 2 断言 / 0 变异）——小、marker 接线语义清晰；`data-oa-global-search` marker 与全局快捷键安装可由 DOM/事件断言覆盖（如需读 main.ts 装配部分则保留并写理由），改动面可控。

不选 `safeRedirect`（虽小但 node 环境纯逻辑，价值低于 a11y 组件家族）；不选 R4/R51（断言 20+ 且其"五领域内容"已多由其它 R 契约覆盖，重复风险高）。

## 门禁

`node scripts/check-docs-integrity.mjs`（写入本 note 后）：见回报。

## 结论

note 088/134 分诊表经交叉核实后真实剩余 38 行（非"全部待做"），其中 S 10 / M 19 / L 9（含重复计）；优先做 3 个 S 行（OrganizationSelector.ariaState、LoginScreen.passwordA11y、shortcutMarker）。派单前务必用本单方法核实目标文件，避免重复派单。

## Captain 更新（2026-12-21，按任务追加，不改上面行）

- 第 28 行 `shortcutMarker.contract.test.ts`：已处理（t898，提交 1c5dfa69e；note 2026-12-21-t898-shortcut-marker.md）。
- 第 34 行 `LoginScreen.errorAnnouncement.contract.test.ts`：已处理（t899，提交 e32d6abb5；真挂载覆盖 t845 的正则版；note 2026-12-21-t899-loginscreen-error-announcement.md）。
- `AppShell.navIntegrity.contract.test.ts`：已处理（t890，提交 a0e8a5420；note 2026-12-21-t890-appshell-navintegrity.md）。
- 并发纪律：成员不再直接编辑本 note，由 captain 在提交后统一追加，避免并行丢写。
- 第 33 行 `packages/core/src/safeRedirect.contract.test.ts`：已处理（t904，提交 61852bf29；④ 改真挂载 LoginScreen）。
- 第 41 行 `aiDesignTokens.contract.test.ts`：已处理（t908，提交 648cb4481；6 条保留，正则花括号感知 + 5 组注入）。
- 第 43 行 `progressA11y.contract.test.ts`：已处理（t906，提交 6e8c08506；拆 3 个接线 it + 3 组注入）。
- 第 49 行 `R535.documentEditContent.contract.test.ts`：已处理（t918，提交 6b54a4124）。
- 第 51 行 `R25.personDetail.contract.test.ts`：已处理（t914，提交 2716c8655）。
- 第 53 行 `packages/core/src/loginLanding.contract.test.ts`：已处理（t910，提交 bbaa26787）。
- 第 57 行 `AppShell.navIntegrity`：见上 t890。
- 复查后已收敛但此前未标：第 22 行 scriptWorkbenchConfirm（note 119）、第 44 行 routeAnnouncer（note 167）、第 45 行 R4.iaPageContent（note 159）、第 59 行 R49.pcLabels（t862）、第 70 行 R543.personDetailAccount（t810）、第 81 行 R497.processListNames。
- 2026-12-21 抽查结论（t923，note 2026-12-21-t923-note152-convergence.md）：当前无新的可注入未处理行；后续若再派，须先核实是否真的有剩余。
