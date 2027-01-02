# t14 第三轮独立复评报告（F-04/F-05 与全量门禁）

- 评审人：solution-architect（t14，独立复评；未参与 t13 修复）
- 时间：2027-01-02 03:48–03:51（Asia/Shanghai）
- 评审对象：t13 修复后的 `photomosaic/` 工程、`docs/work/photomosaic/` 文档与全量离线门禁
- 判定依据：t12 [review-round2-report.md](review-round2-report.md) 的 F-04/F-05、[acceptance-criteria.md](acceptance-criteria.md)（AC-F13/F15、H01–H09）、[engineering-contract.md](engineering-contract.md) §10.3/§10.6
- 口径：`[BUILD]/[JVM]/[STATIC]` 与 `[DEVICE]` 严格分开；**所有 `[DEVICE]` 项继续记为未验证，本机门禁通过不等于真机产品验收通过**

## 结论：**pass（本机工程门禁通过）**

F-05 SAF `DocumentPublisher` 提交门及两条确定性 JVM 测试已按 t12 要求落地；F-04 文档口径已区分 t9 历史 P1 现场与 t11/t12/t13 已修复状态；F-01（R1–R5）、F-02、F-03 无回退。独占全量离线 clean 门禁、文档完整性门禁及隐私/XML/Manifest/依赖黑名单全部通过，无新增阻断缺陷。

## 1. 独占全量离线门禁复跑

命令：`source tmp/android-toolchain/env.sh && cd photomosaic && ./gradlew --no-daemon --console=plain clean assembleDebug assembleRelease testDebugUnitTest lintDebug --offline`

| 项 | 结果 | 证据 |
|---|---|---|
| 全量 clean 构建 | **通过**，exit 0，BUILD SUCCESSFUL in 1m 13s（102 tasks: 100 executed / 2 up-to-date） | `clean assembleDebug assembleRelease testDebugUnitTest lintDebug --offline` |
| JVM 单测 | **通过**：12 套件 / **130 tests / 0 failures / 0 errors / 0 skipped**（≥129，较 t12 的 127 新增 3） | `app/build/test-results/testDebugUnitTest/TEST-*.xml` |
| lintDebug / lintVitalRelease | **通过**：**0 error** / 33 Warning（19 未使用字符串、Kotlin 弃用与未使用返回值等，不阻断 H08） | `app/build/reports/lint-results-debug.xml` |
| 产物 | debug APK 39,323,824 B；release unsigned APK 29,893,673 B（本地开发预期，未签名，D13 发布态未验证） | `app/build/outputs/apk/{debug,release}/` |
| 文档完整性 | **通过**：`node scripts/check-docs-integrity.mjs` exit 0；59 份 solutions、67 module 路径、51 正文路径、18 互链，失效 0；tracked 8352 文件、`.tmp-*` 0、5 项规模校验 | 根 `README.md:292` CI 流水线数 15 |
| releaseRuntimeClasspath 黑名单 | **通过**：`work-manager|okhttp|ktor|firebase|webview|coil-network|google-play-services|Sentry` 0 命中 | `:app:dependencies --configuration releaseRuntimeClasspath --offline` |
| Manifest / release APK 权限 | **通过**：源码 0 `<uses-permission>`；`aapt2 dump permissions` 仅自有签名级 `com.faketoys.photomosaic.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`；only `.MainActivity` exported=true | `AndroidManifest.xml`、`app-release-unsigned.apk` |
| application 属性 | **通过**：`allowBackup=false`、`fullBackupContent=@xml/backup_rules`、`dataExtractionRules=@xml/data_extraction_rules`、`hasFragileUserData=false`、`networkSecurityConfig=@xml/network_security_config`、`usesCleartextTraffic=false`、`requestLegacyExternalStorage=false` | `AndroidManifest.xml:11–17` |
| 隐私/备份/迁移 XML | **通过**：`backup_rules.xml` 9 域 exclude；`data_extraction_rules.xml` 三节（`cloud-backup`/`device-transfer`/`cross-platform-transfer platform="ios"`）各 9 域 exclude、0 include、无 `device-to-device`；`network_security_config.xml` 仅 `<base-config cleartextTrafficPermitted="false"/>` | `app/src/main/res/xml/` |

## 2. F-05 核实：SAF 提交门与两条确定性 JVM 测试

- `ExportPublisher.kt:169–258` `DocumentPublisher.publish()` 已接入 `onCommit`/`onCommitFailed`：
  - `:220–223` 若 `pendingDocument == null`（并发取消已删除文档）抛 `CancellationException("saf_publish_cancelled")`；
  - `:225–229` 复制完成后、返回 `Publication` 前调用 `onCommit()`；false → `deleteDocumentBestEffort()` + `CancellationException("saf_cancelled_before_commit")`，绝不发布；
  - `:230–236` `queryDisplayName()` 失败 → `onCommitFailed()` 回滚提交声明 + 删除文档 + `SAVE_FAILED`；
  - `:237–238` 成功后清空 `pendingDocument` 并返回 `Publication`；`cleanupPending()` 仍走 `deleteDocumentBestEffort()`。
- `AndroidExportEnvironment.kt` 与 `AndroidSafDocumentAccess` 提供真实 `openOutputStream(uri,"w")`、`queryDisplayName`、`deleteDocument()` 边界；JVM 可测状态机通过 `SafDocumentAccess` 注入，不依赖 Android 静态类。
- 两条要求的确定性 JVM 测试（`DefaultExportCoordinatorTest.kt`）：
  1. `:1217` `documentPublisher_commitGateRejectsCancelBeforeFinalize_deletesSafDocument`：`onCommit={false}` → 断言 `CancellationException`、仅 1 次 `deleteDocument`、`pendingReported=safUri`、`rollbackCalls=0`、字节确已写入后删除，验证「转正前取消不发布」。
  2. `:1270` `safDocumentPublisher_commitWinsThenCancel_reportsSucceededHonestly`：提交门胜出后 `cancelExport()` → 断言状态历史**无 `Cancelled`**、保持 `Running(SAVING)`、`access.deleteCalls=0`；放行后 `Succeeded(safUri, "chosen.jpg", relativeLocation=null)`、0 次删除、journal 与临时文件清空，验证「转正后诚实 Succeeded」。
  3. 额外覆盖：`:1245` `documentPublisher_finalizeFailureAfterCommit_rollsBackAndDeletesSafDocument` 断言 query 失败 `onCommitFailed` 回滚 + 删除 + `SAVE_FAILED`。
- 契约/验收/ADR 同步：`engineering-contract.md:886,907,910`、`acceptance-criteria.md:42`、`adr/2027-01-02-architecture-decisions.md:144` 均已写明 SAF 与 Gallery 共用同一把锁的原子提交门，提交胜出后如实 `Succeeded`。

## 3. F-04 核实：历史 P1 与当前状态区分

- `docs/work/photomosaic/README.md:62–79`：标题改为「t9 历史证据保留；t11/t12 修复复验与 t13 口径」，P1 行明确「**已修复（t11 修复、t12 独立复评确认）**；保留 t9 历史复现证据」；统一判定为「**P1 已修复；本机门禁通过；`[DEVICE]` 全部未验证，仍不得宣称真机产品验收通过**」。
- `verification-report.md:92–110`：§4.1 保留 t9 原始命令、断言、日志与 `P1（已复现，阻塞产品验收）` 历史标题，末尾追加 `t11/t12/t13 复验注记`，说明 runId 隔离、门控回归、F-02/F-03/F-05 收尾及统一口径。历史证据未被改写，当前状态清晰。
- 核查 README §5 表格中的 122 tests / 32 warning 已标注为 t9 历史数值，并另注 t12 复评的 127 tests 与 t13 全量复跑；无口径矛盾。

## 4. F-01/F-02/F-03 无回退核实

| 项 | 结论 | 证据 |
|---|---|---|
| F-01 / R1–R4 runId 隔离与合并恢复 | **无回退** | `ExportJournals.fileNameFor(runId)`、`active-<runId>.json`/`<runId>.part/.jpg`、非阻塞 `cancelExport()`、合并扫描与双路径 pending 删除；门控测试 `:957,985,1070` 仍存在并随 130 tests 通过 |
| F-02 SAF/MediaStore pending 删除分派 | **无回退** | `PendingUriDeleteRouter`、`AndroidExportEnvironment.deletePendingUri` 及测试 `:1194` 通过 |
| F-03 Gallery `IS_PENDING=0` 提交门 | **无回退** | `claimPublication()/rollbackPublication()` + `GalleryPublisher.onCommit/onCommitFailed` 及测试 `:1155` 通过 |

## 5. `[DEVICE]` 未验证清单（始终未验证）

本机无 adb/emulator/真机，以下全部**未验证**，不得写成通过：真机安装态 H02/H03 与 Auto Backup/Device Transfer/Cross-platform transfer 实机排除、MediaStore `IS_PENDING` 与 SAF `DocumentsContract` 真实写入及 pending 删除、真实进程死亡与启动恢复、1000 张真机导入/生成/导出性能与内存峰值（含 Android 17 memory limiter）、屏幕旋转与大屏 sw≥600dp、后台进程被杀、导出 JPEG EXIF/GPS 真机校验、正式签名与发布态 D13（本地 release APK 未签名）。

## 6. 非阻断记录（不构成本次通过条件）

- 33 条 lint Warning、Kotlin 编译告警（含 4 条 Compose 弃用提示、若干未使用 `runCatching` 返回值、2 处冗余 `!!`），0 error。
- `DocumentPublisher.pendingDocument` 非 `@Volatile`，但 `onCommit()`/`cancelExport()` 在同一把锁下原子决定发布归属，`:220` 的空值检查仅作冗余保护，不构成诚实状态矛盾。
- 已提交目的地后 `cancelExport()` 不响应（不可撤销），属已批准设计取舍；UI 在极短窗口内直至 `Succeeded` 出现前无即时取消反馈。

## 7. 总结

本机 `[BUILD]/[JVM]/[STATIC]` 全量门禁 **pass**：130 tests 0 失败/0 跳过、lint 0 error、docs-integrity 0 失效、隐私/XML/Manifest/依赖黑名单无回退，F-01/F-02/F-03 无回退，F-04/F-05 已闭环。该 pass **仅代表本机工程门禁通过，不等于真机产品验收通过**；所有 `[DEVICE]` 项仍为未验证，需在有设备环境补验后方可作产品验收结论。
