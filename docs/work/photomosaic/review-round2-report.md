# t12 独立复评报告（F-01/F-02/F-03 修复与全量门禁）

- 评审人：solution-architect（t12，独立复评；未参与 t11 修复）
- 时间：2027-01-02 03:36–03:41（Asia/Shanghai）
- 评审对象：t11 修复后的 `photomosaic/` 工程、`docs/work/photomosaic/` 文档、根 `README.md` 与 `.github/workflows/photomosaic-ci.yml`
- 判定依据：t10 [review-report.md](review-report.md) 的 F-01/F-02/F-03 与 R1–R6、[acceptance-criteria.md](acceptance-criteria.md)（AC-F13/F15/D05/D10、H01–H09）、[engineering-contract.md](engineering-contract.md) §10.3/§10.6
- 口径：本机 `[BUILD]/[JVM]/[STATIC]` 与 `[DEVICE]` 严格分开；**所有 `[DEVICE]` 项继续记为未验证，不标通过**

## 结论：**needs_revision（不通过）**

F-01（R1–R5）与 F-02 已按推荐方案有效修复并通过确定性 JVM 门控回归测试；F-03 针对 Gallery `IS_PENDING=0` 转正窗口已修复并有确定性测试。全量离线 clean 门禁、隐私/XML/Manifest/依赖黑名单与 docs-integrity 门禁全部通过，无回退。但复评发现两项待修问题：**F-04 文档同步矛盾（README §5 与 t9 历史报告仍称 P1 阻塞产品验收）**、**F-05 SAF 导出路径未接入提交门，写入完成后取消窗口仍可能吞掉 `Succeeded` 并显示「未保存任何文件」**。因此本机工程门禁通过，但不能给出最终 `pass`。

## 1. 独占全量门禁复跑（本机，离线）

命令：`source tmp/android-toolchain/env.sh && cd photomosaic && ./gradlew --no-daemon --console=plain clean assembleDebug assembleRelease testDebugUnitTest lintDebug --offline`

| 项 | 结果 | 证据 |
|---|---|---|
| Gradle 全量 clean 构建 | **通过**，exit 0，BUILD SUCCESSFUL in 1m 17s（102 tasks: 100 executed / 2 up-to-date） | `clean assembleDebug assembleRelease testDebugUnitTest lintDebug --offline` |
| JVM 单测 | **通过**：127 tests / 0 failures / 0 errors / 0 skipped（12 个 JUnit XML 套件） | `app/build/test-results/testDebugUnitTest/TEST-*.xml`；较 t9 的 122 项新增 5 项 |
| lintDebug / lintVitalRelease | **通过**：0 error、33 Warning（19 未使用字符串、Kotlin 弃用/未使用返回值等），不阻断 H08 | `app/build/reports/lint-results-debug.xml`（severity Counter: Warning 33） |
| 产物 | debug APK 39,307,440 B；release unsigned APK 29,877,289 B（本地开发预期，未签名，D13 真机/发布态未验证） | `app/build/outputs/apk/{debug,release}/` |
| 文档完整性门禁 | **通过**：`node scripts/check-docs-integrity.mjs` exit 0，失效 0；59 份 solutions 校验 67 module 路径 / 51 正文路径 / 18 互链；tracked 8352 文件、`.tmp-*` 0 | 队长同步根 `README.md:292` 为 15 条 CI 流水线后复跑 |
| releaseRuntimeClasspath 黑名单 | **通过**：`./gradlew :app:dependencies --configuration releaseRuntimeClasspath --offline` 中 `work-manager|okhttp|ktor|firebase|webview|coil-network|google-play-services|Sentry` 0 命中 | 无回退 |
| Manifest / 权限（源码与 release APK） | **通过**：源码 `<uses-permission>` 0；`aapt2 dump permissions` 仅 `com.faketoys.photomosaic.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`（签名级）；only `.MainActivity` exported=true | `aapt2 dump permissions|badging app-release-unsigned.apk` |
| application 属性 | **通过**：`allowBackup=false`、`fullBackupContent=@xml/backup_rules`、`dataExtractionRules=@xml/data_extraction_rules`、`hasFragileUserData=false`、`networkSecurityConfig=@xml/network_security_config`、`usesCleartextTraffic=false`、`requestLegacyExternalStorage=false` | `AndroidManifest.xml` |
| 备份/迁移/网络安全 XML | **通过**：`backup_rules.xml` 9 域 exclude；`data_extraction_rules.xml` 三节（`cloud-backup`/`device-transfer`/`cross-platform-transfer platform="ios"`）各 9 域 exclude、0 include、无 `device-to-device`；`network_security_config.xml` 仅 `<base-config cleartextTrafficPermitted="false"/>` | ElementTree 解析 |

## 2. F-01 / R1–R6 逐条核实（P1 共享 journal 竞态）

| 要求 | 结论 | 代码与测试证据 |
|---|---|---|
| R1 journal(含 `.tmp`) 与临时文件按 runId 独占 | **通过** | `DefaultExportCoordinator.kt:217,225,232,498–499,533`：`runId=env.newId()`、`ExportJournals.fileNameFor(runId)`、`tempBase=runId`、`.part/.jpg` 均带 runId；`ExportJournalFile.kt:231–233` 的 `.tmp` 随 filename 隔离；`cleanupAfterAbort()` 仅删本 run 的 `journal` 对象（`:320–332`） |
| R2 `cancelExport()` 非阻塞立即返回 | **通过** | `DefaultExportCoordinator.kt:152–167`：锁内 `runToken++`、`state=Cancelled`、`job=null`，锁外 `toCancel?.cancel()` |
| R3 启动合并扫描 + 旧 `active.json` 兼容 | **通过** | `ExportJournal.kt:291–334` `ExportJournals.scan()` 扫 `active-<runId>.json` 与旧 `active.json`，按 `startedAtMillis`（升序）+ runId 字典序；`DefaultExportCoordinator.kt:86–106` 先逐条删 pendingUri，再清目录，最新 journal 决定 `Interrupted(projectId)`，无有效 journal 有残留则 `Interrupted(null)` |
| R4 门控回归测试（旧清理不能删新 run） | **通过** | `DefaultExportCoordinatorTest.kt:985` `cancelAndImmediatelyRestart_keepsRunScopedJournalsAndTempFilesIsolated`（`releaseLateA` 门控旧 A 清理，断言 B journal/.jpg 存活、A 提交门返回 false、A 只清理自身 pendingUri、B 成功）；`:1070` `cancelRestartThenProcessDeath_preservesBJournalUntilRecovery_andDeletesBothPendingUris`（断言进程死亡恢复 `Interrupted(newProjectId)`、两个 pendingUri 均被删、workDir 清空）；`:957` 多 run + legacy 合并恢复 |
| R5 全量 clean 门禁 | **通过** | §1：127 tests 0 fail/0 skip、lint 0 error |
| R6 文档同步 | **部分通过，见 F-04** | 契约 §10.3/§10.6（`:839,884,899,906,910,927–928`）、ADR-006 第 3 步（`:143`）、AC-F13/F15（`:42,44`）已同步 runId 隔离、双路径 pending 删除与提交门；但 docs/work/photomosaic/README.md §5 与 verification-report.md 结论未同步 |

**判定**：F-01 的共享文件竞态根因已消除，取消后重启、活动 journal/pendingUri 清理与进程死亡恢复在 JVM 可验证范围内无共享文件竞态；`[DEVICE]`（真实进程被杀/MediaStore/SAF 实写）仍为**未验证**。

## 3. F-02 / F-03 核实

### F-02 SAF 与 MediaStore pending 删除双路径 — **通过（JVM），真机未验证**
- `PendingUriDeleteRouter.kt:10–31` 纯 JVM 分类与分派：`/document/`、`/tree/`、`com.android.providers.documents` 或 `*.documents` → `deleteSafDocument`，其余 → `deleteMediaRow`。
- `AndroidExportEnvironment.kt:38–54,74–76`：`DocumentsContract.deleteDocument(resolver, Uri.parse(uri))` 与 `contentResolver.delete(...)` 分派，均吞异常以保证启动恢复不崩溃。
- `DefaultExportCoordinatorTest.kt:1194` `pendingUriDeleteRouter_dispatchesSafAndMediaStoreToTheirOwnApis` 断言三类 URI 准确分派；`:957` 与 `:1070` 覆盖启动恢复联合删除。
- `[DEVICE]`：真实 SAF DocumentsContract URI 删除、MediaStore pending 行删除仍未验证。

### F-03 Gallery 转正后取消窗口 — **通过（JVM），但存在 SAF 同类残窗（F-05）**
- `DefaultExportCoordinator.kt:78,157–158,182–202,598–599` 引入 `committedRunToken` 与 `claimPublication()/rollbackPublication()`：转正前 `onCommit()` 与 `cancelExport()` 共用 `lock` 原子判定；`cancelExport()` 若发现 `committedRunToken == runToken` 则不再发 `Cancelled`；`emitIfCurrent()` 对已提交的 `Succeeded` 放行。
- `ExportPublisher.kt:124–139` Gallery 在 `IS_PENDING=0` 前执行 `onCommit()`，false → 删除 pending 行并抛 `CancellationException`；转正失败 → `onCommitFailed()` 回滚并 `SAVE_FAILED`。
- `DefaultExportCoordinatorTest.kt:1155` `cancelAfterPendingDestinationIsCommitted_reportsSucceededHonestly` 确定性断言：提交后取消不产生 `Cancelled`、最终 `Succeeded`、无 cleanup、journal/临时文件清空；`:985` 与 `:1070` 覆盖提交门拒绝旧 run 迟到转正。

## 4. 新发现待修问题

### F-04（medium，文档同步）README §5 与 t9 历史报告仍把已修复的 P1 标为阻塞
- 位置：`docs/work/photomosaic/README.md:73,77`（「P1 已复现缺陷……失败，阻塞产品验收」「t9 判定……不得宣称产品验收通过」），`docs/work/photomosaic/verification-report.md:14,16,92–98`（§4.1 仍为修复前诊断、无后续解决说明）。
- 影响：契约/ADR/AC 已同步 t11 修复，但索引与验证报告未追加解决注记，最终交付文档集自相矛盾；`node scripts/check-docs-integrity.mjs` 只校验链接与结构，无法发现此类语义失同步。
- 要求：不改写 t9 历史证据，但在 `verification-report.md` §4.1 末尾追加「t11/t12 已修复并复验」注记（指向 runId 隔离与门控测试），并更新 `docs/work/photomosaic/README.md` §5 的 P1 行与 t9 判定段，明确「P1 已修复；本机门禁通过；`[DEVICE]` 全部未验证，仍不得宣称真机产品验收通过」。

### F-05（medium，F-03 同类残窗）SAF `DocumentPublisher` 未接入提交门
- 位置：`ExportPublisher.kt:175–223`（`DocumentPublisher.publish` 忽略 `onCommit`/`onCommitFailed`），`DefaultExportCoordinator.kt:598–600,652–655`，`strings.xml:307`。
- 机理：SAF 写入在 `copyFileSuspending()` 最后一次 `ensureActive()` 之后、`publish()` 返回之前若发生 `cancelExport()`，取消不会抛 `CancellationException`；`publish()` 正常返回 `Publication`，协调器删 journal 并调用 `emitIfCurrent(token, Succeeded)`，但 `token != runToken` 且 `committedRunToken == null`，`Succeeded` 被吞，状态停在 `Cancelled(projectId)`，文案仍称「已取消，未保存任何文件」，而用户选定文档已写入完整 JPEG。这与 F-03 的诚实收尾原则同源，仅是窗口更窄且发生在无 `IS_PENDING` 的 SAF 路径（API 28 唯一导出通道、API 29+ 可选通道）。
- 要求：在 `DocumentPublisher` 中按 `ExportPublisher` KDoc 调用提交门（例如复制完成后、返回 `Publication` 前调用 `onCommit()`；false 则删除文档并抛 `CancellationException`，`onCommitFailed` 用于回滚），并补一条确定性 JVM 测试：提交后取消 → 不产生 `Cancelled`、如实 `Succeeded`、无 cleanupPending；或由队长批准契约修订与对应 UI 文案后按修订口径实现并测试。**不得仅修改文案掩盖状态矛盾。**

## 5. `[DEVICE]` 未验证清单（继续标未验证）

无 adb/设备/模拟器，以下全部**未验证**，不得写成通过：真机安装态 H02/H03 与备份/迁移排除、MediaStore `IS_PENDING` 与 SAF `DocumentsContract` 实写及启动恢复、1000 张真机导入/生成/导出性能与内存（含 Android 17 memory-limiter）、屏幕旋转/大屏 sw≥600dp/后台进程死亡恢复、正式签名与发布态 D13、导出 JPEG EXIF/GPS Absence 真机校验。本地 release APK 未签名，不满足发布签名要求。

## 6. 非阻断遗留（记录，不作本次通过条件）

- 33 条 lint Warning（19 条未使用 `strings.xml` 键等）与 Kotlin 编译告警（含 4 条 Compose 弃用提示），0 error，不阻断 H08。
- `GalleryPublisher` 的 `onCommit()` 成功后 `cancelExport()` 主动不响应（已提交不可撤销），用户点击取消在该极短窗口内无即时反馈直至 `Succeeded` 出现；属设计取舍，需 UI 态如实展示。
- `autoDowngraded = tier != attempts.first()` 与契约 §10.3 第 7 步一致，保持。

## 7. 下一轮通过条件

1. 修复 F-04（README §5 + verification-report §4.1 追加解决注记，`[DEVICE]` 口径不变）。
2. 修复 F-05（SAF 提交门 + 确定性 JVM 测试，或队长批准的契约修订同步实现与测试）。
3. 复跑 §1 全量离线 clean 门禁：`clean assembleDebug assembleRelease testDebugUnitTest lintDebug --offline` 退出 0、tests ≥122 且 0 fail/0 skip、lint 0 error、`node scripts/check-docs-integrity.mjs` exit 0、隐私/XML/Manifest/依赖黑名单无回退。
4. 重新提交独立复评；`[DEVICE]` 项仍标未验证，不得宣称真机产品验收通过。
