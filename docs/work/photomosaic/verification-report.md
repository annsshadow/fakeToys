# t9 质量验证报告（纯本地 Android 照片拼贴/马赛克）

- 验证人：qa-verifier（t9），时间：2027-01-02 02:45–03:10（Asia/Shanghai）
- 验证对象：当前工作树中的 `photomosaic/` 工程（未提交，未改动生产代码；仅新增 3 个 JVM 验证测试文件）
- 判定口径：`docs/work/photomosaic/acceptance-criteria.md` v1.0 冻结版；`[BUILD]/[STATIC]/[JVM]` 失败即阻塞，`[DEVICE]` 未执行一律记为**未验证**，不得写成通过

## 结论摘要

| 类别 | 结果 |
|---|---|
| 构建 / 单测 / lint（本机） | **通过**：`:app:assembleDebug :app:assembleRelease :app:testDebugUnitTest :app:lintDebug --offline` 退出码 0；122 项 JVM 单测 0 失败/0 错误/0 跳过；lintDebug 0 errors、32 warnings |
| H 硬约束（STATIC/BUILD/JVM 部分） | H01、H04、H05、H07、H08、H09 已验证通过；H02、H03 源码/打包产物已验证通过，**真机安装态/传输态未验证**；H06 文案人工复核通过 |
| 新增独立 JVM 覆盖 | 新增 25 项测试，补齐此前 97 项测试完全未覆盖的 F06/F07/F08/F09/F10/F16/P01/P02 引擎与缓存状态机；全部通过 |
| 新发现缺陷 | **P1（已复现）**：`DefaultExportCoordinator` 取消导出后立即启动新导出时，旧运行的异步清理会删除新运行的共享 `active.json`，进程死亡后恢复丢失 `projectId` 与 `pendingUri`（详见 §4.1） |
| 真机/性能/备份/签名 | **全部未验证**（无 adb/emulator；本地 release APK 未签名，不满足发布签名 D13） |
| 产品验收判定 | **不得宣称通过**：存在 1 个已复现 P1 竞态缺陷，且 `[DEVICE]` 条目全部未执行；可认定为“本机工程交付的部分验证完成”，修复 P1 后需复验并补做真机验证 |

## 1. 环境、工具链与复现命令

- 本机 PATH 中无 `java`、`javac`、`adb`、`emulator`、`sdkmanager`、`aapt2`；无设备/模拟器可用。
- 使用仓库 gitignored 工具链（仅通过 `source tmp/android-toolchain/env.sh` 注入环境变量，未读取仓库外路径）：
  - JDK 17 / Gradle 9.9.4 / Android SDK build-tools 37.0.0 / platform-tools；`gradlew` 在 NTFS 无执行位，须以 `./gradlew` 调用 Git Bash（不能 `bash ./gradlew`）。
- 最终验证命令与退出码：

| 命令（均在 `source tmp/android-toolchain/env.sh && cd photomosaic` 后执行） | 退出码 |
|---|---|
| `./gradlew --no-daemon --console=plain :app:clean :app:assembleDebug :app:assembleRelease :app:testDebugUnitTest :app:lintDebug --offline` | 0（BUILD SUCCESSFUL in 1m 23s，102 tasks: 100 executed / 2 up-to-date） |
| `./gradlew --no-daemon --console=plain :app:assembleDebug :app:assembleRelease :app:testDebugUnitTest :app:lintDebug --offline`（新增 25 项测试后复验） | 0（BUILD SUCCESSFUL in 28s） |
| `./gradlew --no-daemon --console=plain :app:dependencies --configuration releaseRuntimeClasspath --offline` | 0 |
| `build-tools/37.0.0/aapt2 dump permissions\|badging\|xmltree\|resources`、`zipalign -c -P 16 -v 4`、`apksigner verify --verbose --print-certs` | 见 §2 |

产物（最终复验时间戳与 clean 构建一致，因源码未再变更）：
- `photomosaic/app/build/outputs/apk/debug/app-debug.apk`：39,307,440 bytes
- `photomosaic/app/build/outputs/apk/release/app-release-unsigned.apk`：29,877,289 bytes

## 2. 构建、单测与产物证据

### 2.1 单测（全部 JVM，无设备、无 Robolectric）

最终 `app/build/test-results/testDebugUnitTest/TEST-*.xml` 汇总：**122 tests, 0 failures, 0 errors, 0 skipped, 5.353s**。

| 测试类 | 数量 | 来源 |
|---|---:|---|
| ContractSnapshotTest / ExportTierPolicyTest / EntityAndSettingsCodecTest | 7 / 7 / 11 | 原有 |
| ImportCoordinatorTest / ImportPlannerTest / WorkingCopyReconcilerTest | 14 / 8 / 6 | 原有 |
| DefaultExportCoordinatorTest / ExportJournalCodecTest / PreviewMathTest | 30 / 7 / 7 | 原有 |
| `verify.EngineVerificationTest`（t9 新增） | 13 | F07/F08/F09/F10/F16 |
| `verify.GenerationCoordinatorVerificationTest`（t9 新增） | 7 | F06 |
| `verify.PreviewCacheVerificationTest`（t9 新增） | 5 | P01/P02 |

原有 97 项测试存在关键覆盖缺口：全仓测试对 `MosaicGridPlanner`、`WallGridPlanner`、`MosaicMatcher`、`MosaicSignatures`、`ColorMath`、`CropMath`、`CacheBudget`、`ByteLruCache`、`DefaultGenerationCoordinator`、`DefaultPreviewTileProvider`、`MaterialAnalyzer`、`AndroidCanvasPlanRenderer`、冻结快照资源 `engine/mosaic_grid_snapshot.tsv` 的引用数为 **0**。t9 新增 25 项测试以独立参考实现/不变量补齐；t7/t8 报告中“引擎/缓存已验证”的说法此前没有对应单测证据。

### 2.2 lint 与编译告警

- `lint-results-debug.xml`：0 Error、32 Warning（UnusedResources ×19 均指向 `strings.xml` 未使用键，如 `ui_library_error(_body)`、`ui_project_load_error(_body)`、`ui_import_failure_details`、`ui_preview_empty_wall`、`ui_regenerate`、`ui_retry`、`ui_remove`；UseKtx ×8；TypographyFractions ×2；EmptySuperCall ×1；ObsoleteSdkInt ×1 `mipmap-anydpi-v26`；UsableSpace ×1 `AndroidPhotoWorkCopyWriter.kt:110`）。
- Kotlin 编译告警 66 条 `w:`（38 条 `runCatching` 返回值未使用、6 条测试中 `File?` 不安全调用、6 条 `runCatching` 强转、Compose API 弃用提示、`ExportSheet.kt:238` 永假条件保护），无 `e:`，不阻断 H08。
- `lintVitalRelease` 随 `assembleRelease` 通过，无 error。

### 2.3 权限、Manifest 与隐私 XML（逐包校验）

- `aapt2 dump permissions` + `badging`（debug/release）：**仅**应用自有 `com.faketoys.photomosaic.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`（`androidx.core` 生成，`protectionLevel=0x2` signature，declared+used）。无 `INTERNET`、`ACCESS_NETWORK_STATE`、`CHANGE_NETWORK_STATE`、`ACCESS_WIFI_STATE`、`AD_ID`、`READ_MEDIA_*`、`READ/WRITE_EXTERNAL_STORAGE`、`MANAGE_EXTERNAL_STORAGE`、`ACCESS_MEDIA_LOCATION`、`POST_NOTIFICATIONS`、`WAKE_LOCK`、`FOREGROUND_SERVICE*`。该签名级自有权限应写入 H02 白名单。
- `aapt2 dump xmltree <APK> AndroidManifest.xml`：
  - release **无 `debuggable`**；debug 含 `debuggable=true` 与仅 debugImplementation 的 `androidx.compose.ui.tooling.PreviewActivity`（release 中不存在）。
  - release 含 `allowBackup=false`、`hasFragileUserData=false`、`fullBackupContent=@0x7f0c0000`、`dataExtractionRules=@0x7f0c0001`、`networkSecurityConfig=@0x7f0c0002`、`usesCleartextTraffic=false`、`requestLegacyExternalStorage=false`、`supportsRtl=true`；无 `backupAgent`。
  - 组件：`MainActivity exported=true MAIN/LAUNCHER`；`androidx.startup.InitializationProvider exported=false`（含 EmojiCompat/ProcessLifecycle/ProfileInstaller initializer）；`androidx.room.MultiInstanceInvalidationService exported=false`；`androidx.profileinstaller.ProfileInstallReceiver exported=true permission=android.permission.DUMP`（库组件，受系统 DUMP 权限保护）；库项 `androidx.window.extensions`/`sidecar required=false`。
- `aapt2 dump resources` 定位打包后重命名资源：`@0x7f0c0000→res/Qq.xml`、`@0x7f0c0001→res/4j.xml`、`@0x7f0c0002→res/8G.xml`。对 debug `res/xml/*` 与 release 上述三文件 `aapt2 dump xmltree` 确认与源码一致：
  - `backup_rules`：`full-backup-content` 下 9 个 `<exclude path="."/>`（root/file/database/sharedpref/external/device_root/device_file/device_database/device_sharedpref），0 include；
  - `data_extraction_rules`：根 `data-extraction-rules` 下仅 `cloud-backup`、`device-transfer`、`cross-platform-transfer platform="ios"`，各含同样 9 个 `exclude path="."`，0 include、0 device-to-device；
  - `network_security_config`：`cleartextTrafficPermitted="false"`。
- `zipalign -c -P 16 -v 4` debug/release 均退出 0。release APK 含 147 项，3 个 dex、仅 `libandroidx.graphics.path.so` 与 `libdatastore_shared_counter.so`（4 ABI）；debug 159 项含 ui-tooling。

### 2.4 依赖与静态隐私扫描

- `releaseRuntimeClasspath` 解析出 172 个唯一模块，无 `FAILED`，无 `+`/`SNAPSHOT`；禁网/遥测黑名单词（androidx.work、coil-network-*、okhttp、retrofit、ktor、volley、cronet、firebase、play-services、sentry、datadog、mixpanel、amplitude、appsflyer、adjust、admob、conscrypt、security-crypto、junit、robolectric、leakcanary、WorkManager）全部 **0 命中**；存在的 `okio 3.18.2` 是 datastore/协程传递依赖，不是 HTTP 客户端；另含 `androidx.exifinterface 1.4.2`、`accompanist-drawablepainter`、`profileinstaller`、`emoji2`、`tracing`、`startup`、`kotlinx-serialization-core`、`atomicfu`。
- 对 `app/src/main` 73 个文本文件扫描：`HttpURLConnection`、`okhttp`、`WebView`、`loadUrl`、`Socket(`、`InetAddress`、`DownloadManager`、`Firebase`、`Sentry`、`DexClassLoader`、`PathClassLoader`、`Runtime.exec`、`System.load`、`java.net`、`URL(`、`HttpClient`、`android.util.Log`/`Log.*`、`println`、`printStackTrace`、`BitmapFactory`、`RenderScript`、`isShareable`、`getExternalFilesDir`、`MODE_WORLD_READABLE`、`androidx.work`、`takePersistableUriPermission`、`ExifInterface` 全部 **0 命中**；`INTERNET`/`uses-permission` 仅出现在 Manifest 注释。`MediaStore` 仅用于 API33+ 选图批量上限查询与导出发布器。
- 324 条 `strings.xml` 资源中隐私文案（welcome/privacy/library_empty/export 提示）准确表述“纯本地、无网络权限、无广告/统计/崩溃上报、应用私有数据不进备份/设备迁移、仅用户主动导出/分享产生副本、系统选择器可能展示云端来源由系统服务取回、导出文件可被相册/云同步读取、删除应用数据不删除已导出文件、分享后接收方不受控”；无“绝对/永不/100%/无损/印刷级/原始分辨率/不上传”等夸大措辞。
- Coil `ImageLoaderFactory`：内存缓存 32 MiB + `cacheDir/image_cache` 磁盘缓存 128 MiB，未配置网络 fetcher；`clearCaches()` 与项目/全量删除逻辑均清理该目录。
- `engine/` 源码 `import android.*` / `import androidx.*` 为 **0 行**（H09 通过）。

## 3. 新增验证测试覆盖明细（全部通过）

- `verify.EngineVerificationTest`（13）：逐行比对冻结快照 `engine/mosaic_grid_snapshot.tsv`（11,964 行）覆盖 P=3..999 ×4 画幅 ×3 密度；暴力参考实现交叉验证全部网格不变量；Wall 网格对 V∈{1,2,3,4,5,7,8,31,32,33,100,999,1000}×4×3 验证行数、行内等宽等高、边距、无洞无重叠、间距 0 时 100% 覆盖、裁切宽高比误差 <1e-4、种子确定性；ColorMath 对 7 个 sRGB→Lab 参考向量误差 <1e-3、ΔE76 对称/非负/自零；Matcher 全局贪心/并列稳定/唯一性与 999×999 最坏耗时（~0.17s JVM）；Signatures/CropMath 采样与主图 cell 分区；RenderPlanBuilder 几何与 SHA-256 指纹敏感度。
- `verify.GenerationCoordinatorVerificationTest`（7）：真实 `DefaultGenerationCoordinator` 状态机；Wall 首次 Ready 与指纹/布局哈希、`requestNow()` 确定性、120ms 防抖内 10 次连续设置变化仅产出 1 次最终 Ready；真实线程门控验证取消后旧结果被 token 丢弃并返回 `Stale(previous)`（无前序计划时回 `Idle`）、取消后可再次成功生成；Mosaic P=3（4 张有效）全局贪心产出 2×1 不同素材计划；单张素材损坏→`MaterialUnreadable` + `markPhotoUnavailable` + 保留 `previousPlan`、恢复后重试成功；`MainMissing`/`InsufficientMaterials(3,4)` 边界且不做无谓解码。
- `verify.PreviewCacheVerificationTest`（5）：P01 公式实测值（1080×2400/256MiB→official 20,736,000 B=19.775390625 MiB、L2 预算 15,552,000 B=14.83154296875 MiB；RUNNING_LOW 0.5→7,776,000 B；内存受限分支 1440×3200/128MiB→26,843,545/20,132,658 B；32 MiB 硬顶）；P02 ByteLruCache 按字节/条目/LRU 驱逐、替换、超容拒绝、remove/clear/setCapacityBytes/trimTo；L3 常量 12 MiB/16 项；`DefaultPreviewTileProvider` 1000 个不同瓦片请求后常驻 ≤14 张（14,680,064 B ≤ 15,552,000 B）、缓存命中不重复解码、低档回退与精确档优先、trim(10)/trim(15)/trim(20) 驱逐与预算恢复、失败负缓存与 clear 重置。
- 测试实现期修正了 3 处**测试自身参考实现/期望值**错误（并非生产缺陷）：(1) 契约 §5.1 使用 Float 画幅比，V=4 LANDSCAPE_16_9 时 `sqrt(4/1.7777778)=1.49999997` 向下舍入为 1 行×4 列，oracle 改为 Float；(2) 贪心全局按 ΔE 排序而非按 cell 顺序；(3) 调用计数与 focal 变更对布局哈希的影响。上述修正后 25/25 通过。

## 4. 已证实缺陷与警告

### 4.1 P1（已复现，阻塞产品验收）：取消导出后立刻重启，旧运行异步清理删除新运行 journal

- 文件：`photomosaic/app/src/main/java/com/faketoys/photomosaic/export/DefaultExportCoordinator.kt`（`cancelExport()`、`runExport()` 的 `NonCancellable { cleanupAfterAbort() }`、`startExport()`）；共享 journal 由 `ExportJournalFile` 写入 `<cacheDir>/export-tmp/active.json`。
- 机理：`cancelExport()` 在设置 `Cancelled(projectId)` 并 `job.cancel()` 后立即返回；旧协程的 `NonCancellable` 清理在后台稍后执行 `journal.delete()`（共享文件名，无 runId 隔离）。由于状态已不是 Running，`startExport()` 立刻允许新运行；新运行在 `active.json` 写入自己的 `RENDER`/`SAVING` 与 `pendingUri` 后，旧清理把它删掉。
- 后果：若此时进程死亡，重建 coordinator 的 `recoverOnStartup()` 因无 journal 而报 `Interrupted(null)`，**丢失 projectId**，且不会调用 `deletePendingUri(pendingUri)`，可能留下未完成的 MediaStore/SAF pending 记录；UI 也无法展示「上次导出被中断，未完成」对应的项目提示。`acknowledgeTerminal()` + `onAgain`/`retryLastExport` 正是真实 UI 路径。
- 复现证据（临时测试 `ExportCancelRaceReproTest`，已归档至 `tmp/t9-logs/repro/`，未留在最终源码以免污染后续门禁）：
  - 门控旧运行 `release()`，取消后立刻启动第二次导出，第二次在 `SAVING` 写入 `content://pending/2`；放行旧清理后 `active.json` 消失；重建 coordinator 得到：
  - `java.lang.AssertionError: recovery should identify the interrupted project and pending URI expected:<Interrupted(projectId=p1)> but was:<Interrupted(projectId=null)>`
  - 原始日志：`tmp/t9-logs/repro-race.log`，JUnit XML：`tmp/t9-logs/repro/TEST-com.faketoys.photomosaic.verify.ExportCancelRaceReproTest.xml`。
- 建议修复（供 t10/t11，本任务不私自改生产代码）：取消时等待旧运行清理结束后再返回/再允许新运行（同步 cleanup barrier），或把 journal/临时目录按 runToken/runId 隔离并在启动时合并扫描恢复，确保旧清理只删除本 run 的文件且恢复永不丢 pendingUri。修复后需重跑本复现用例并确认 `Interrupted(p1)` + `deletedPending=["content://pending/2"]`。

#### t11/t12/t13 复验注记（保留上述 t9 历史现场，不改变历史证据）

- **P1 已修复（t11，t12 独立复评确认）**：`DefaultExportCoordinator` 改为按 `runId` 隔离 `active-<runId>.json` 与 `<runId>.part/.jpg`；`cancelExport()` 非阻塞立即返回；启动 `ExportJournals.scan()` 合并新旧 journal、先删各 `pendingUri` 再清目录，并按最新有效 journal 恢复 `Interrupted(projectId)`。已按 `tmp/t9-logs/repro/ExportCancelRaceReproTest.kt` 手法落地门控回归 `cancelAndImmediatelyRestart_keepsRunScopedJournalsAndTempFilesIsolated` 与 `cancelRestartThenProcessDeath_preservesBJournalUntilRecovery_andDeletesBothPendingUris`，同时修复 SAF/MediaStore pending 删除分派（F-02）与 Gallery `IS_PENDING=0` 转正提交门（F-03）。
- **t12 复评结果**：F-01/R1–R6、F-02、F-03 在 JVM 范围通过；独占离线 `clean assembleDebug assembleRelease testDebugUnitTest lintDebug --offline` 通过，127 tests / 0 failures / 0 errors / 0 skipped，lint 0 error，`node scripts/check-docs-integrity.mjs` exit 0。t12 另提出 F-04（本历史报告与 `README.md` §5 口径未同步）与 F-05（SAF `DocumentPublisher` 未接入提交门）。
- **t13 收尾**：`DocumentPublisher` 接入 `onCommit()`/`onCommitFailed()` 提交门并补确定性 JVM 回归（转正前取消阻挡并删除文档、转正后诚实 `Succeeded` 无 cleanup），同步本注记与 `README.md` §5 口径；t9 历史复现命令、日志与断言原文仍保留于上文及 `tmp/t9-logs/repro/`。
- **统一口径**：**P1 已修复；本机门禁通过；`[DEVICE]` 全部未验证，仍不得宣称真机产品验收通过**。真实进程被杀、MediaStore/SAF 实写与 pending 清理、1000 张真机性能与发布签名等均未验证（见 §5）。

### 4.2 非阻塞警告与待确认事项

1. **SAF pending 删除路径**：`AndroidExportEnvironment.deletePendingUri()` 统一 `contentResolver.delete(Uri.parse(uri))`；对 MediaStore pending item 成立，但对 SAF `DocumentsContract` 文档 URI 的删除行为未做真机验证（D13 设备项）。
2. **`autoDowngraded` 语义**：`ExportSuccess.autoDowngraded = tier != attempts.first()`（非 `!= request.tier`）。当请求档位高于设备可用档位时首轮即降档，但 `autoDowngraded=false`；与 AC-F14「OOM 后降档」措辞可能一致（仅 OOM 降级算自动降档），需队长确认口径。
3. **导出不响应 trim**：`PhotoMosaicApp.onTrimMemory()` 仅调用 `previewTiles.trim(level)`；`GenerationCoordinator` 与 `ExportCoordinator` 未接收内存压力信号（设备 P04 风险）。
4. **ENOSPC 分类边界**：工作副本压缩中途 ENOSPC 归入 `WRITE_FAILED` 而非 `OUT_OF_SPACE`（`AndroidPhotoWorkCopyWriter.kt` 仅压缩前 `usableSpace < 8MiB` 判 `OUT_OF_SPACE`），低严重度。
5. **lint/编译告警**：19 条未使用字符串与 66 条 Kotlin 编译告警（详见 §2.2），无功能阻断；`ExportSheet.kt:238` 永假条件属冗余保护。
6. **发布签名**：本地 release APK 未签名（`apksigner verify` 退出 1，Missing META-INF/MANIFEST.MF），符合本地开发预期但不满足 D13 发布要求；正式发布须使用非 debug 签名密钥。
7. **Float 画幅比舍入**：契约 §5.1 使用 Float `a`，例如 V=4 + 16:9 + STANDARD 得到 1 行 4 列（sqrt(4/1.7777778)=1.49999997）；与双精度直觉不同但符合冻结契约与快照。

## 5. `[DEVICE]` 未验证清单（一律记为未执行，不得宣称通过）

本机无 `adb`/emulator/真机，以下条目全部**未验证**：

- H02/H03 的设备安装态权限、备份与设备迁移行为（仅完成源码 + 打包 XML/Manifest 静态校验）。
- F01 生命周期/自动保存真机验证；F04 工作副本真实解码/EXIF 方向/透明转白/无 GPS EXIF；F12/F13/F15 真机 MediaStore/SAF 实写、pending 清理与中断恢复；F16 预览/导出像素级一致性。
- P03 首帧 ≤1.5s、生成 p95 ≤8s、4096² 导出 p95 ≤60s/180s、1000 张导入 p95 ≤300s/600s、无 ANR；P04 峰值内存与 `am memory-limiter manual` 自动降档；P05 1000 格预览滚动流畅度；P06 编码耗时与内存。
- D01–D13 全部：API 28..37 零权限选图至 1000、平台批量上限、URI 不持久化/强停/删除原图后仍可用、真机备份/迁移与恢复、双通道导出（API29+ MediaStore + 全版本 SAF、IS_PENDING 与 pending 清理）、导出无 GPS EXIF、取消/磁盘满/损坏图导入、删除应用/卸载、大屏/旋转/深色/字体缩放、后台与进程死亡提示「上次导出被中断，未完成」、飞行模式、预览/导出一致性、非 debug 签名发布与 Play Data Safety。
- 1000 张合成照片的**真机**压力与耗时验证未执行；本机仅完成纯 JVM 1000 格几何/匹配/瓦片缓存常驻上界验证。

## 6. 证据文件索引

- 构建/测试/lint/告警摘要：`tmp/t9-logs/gradle-full.log`、`gradle-full.status`、`gradle-final.log`、`compile-warnings.txt`、`test-inventory.txt`、`test-engine.log`、`test-generation.log`、`test-previewcache.log`、`lint-counts.txt`（如生成）、`deps-release-runtime.log`、`deps-summary.txt`、`static-scan.py`、`static-scan.txt`、`strings-privacy.txt`。
- APK/Manifest/XML 转储：`tmp/t9-logs/apk/`（`*-permissions.txt`、`*-badging.txt`、`*-manifest-xmltree.txt`、`*-xmltree.txt`）、`tmp/t9-logs/apk/debug-apksigner.txt`、`release-apksigner.txt`。
- P1 复现归档：`tmp/t9-logs/repro/ExportCancelRaceReproTest.kt`、`tmp/t9-logs/repro-race.log`、`tmp/t9-logs/repro/TEST-...xml`。
- t9 新增源码（仅测试）：`photomosaic/app/src/test/java/com/faketoys/photomosaic/verify/EngineVerificationTest.kt`、`GenerationCoordinatorVerificationTest.kt`、`PreviewCacheVerificationTest.kt`。
- 本报告：`docs/work/photomosaic/verification-report.md`；验收状态索引同步更新 `docs/work/photomosaic/README.md` §5。

## 7. 判定矩阵简表

| 条目 | 本机判定 | 说明 |
|---|---|---|
| H01（1000 张配额/计数） | `[JVM]` 通过 | ImportPlanner/ImportCoordinator 14+8 项 + Wall 1000 格几何验证 |
| H02（零敏感权限/网络） | `[STATIC]` 通过；`[DEVICE]` 未验证 | 仅签名级自有 DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION |
| H03（备份/迁移 XML/Manifest） | `[STATIC]` 通过；`[DEVICE]` 未验证 | 源码 + debug/release 打包 xmltree 均一致 |
| H04（依赖白名单） | `[STATIC]` 通过 | 172 模块，黑名单 0 命中 |
| H05（源码无网络/敏感日志） | `[STATIC]` 通过 | 73 文件，0 命中 |
| H06（隐私文案） | 人工复核通过 | 准确无夸大 |
| H07（版本/弃用 API） | `[STATIC]` 通过 | 0 命中 |
| H08（构建/lint/测试） | `[BUILD]` 通过 | 122 tests 0 跳过，lint 0 errors |
| H09（engine 纯 Kotlin） | `[STATIC]` 通过 | android/androidx import 0 |
| F02–F05、F11–F15、F17–F18 | `[JVM]` 通过（原有 97 项） | 设备部分未验证 |
| F06–F10、F16、P01–P02 | `[JVM]` 通过（t9 新增 25 项） | 设备视觉/性能部分未验证 |
| F13（取消后立即重启的 journal 隔离） | **失败（P1，见 §4.1）** | 原有测试未覆盖重叠清理；已复现 |
| P03–P06、D01–D13 | **未验证** | 无设备 |

> t11/t12/t13 复验后更新：上表 F13 行保留 t9 当时失败现场；P1 已修复并复验（见 §4.1 末尾复验注记），当前统一口径为「P1 已修复；本机门禁通过；`[DEVICE]` 全部未验证，仍不得宣称真机产品验收通过」。

## 8. 后续真机/模拟器设备验证补记（2027-01-02 11:40–14:00，Asia/Shanghai）

- 环境：Android SDK 36 Google APIs x86_64 模拟器 `emulator-5580`（Android 15，1080×2400），`source tmp/android-toolchain/env.sh` 注入工具链；另检查了 `emulator-5554`（SM-S9210，API 35），未在其上安装调试包。
- 1007 张合成测试照片由 `tmp/device-tests/` 脚本生成至 `tmp/media/`，推送至 `/sdcard/Pictures/PhotoMosaicTest/bulk/` 并全部完成 MediaStore `is_pending=0`；受 Android Photo Picker 单次选择上限影响，实际在真机界面一次导入 99 张。1000 张上限仍以 ImportPlanner/ImportCoordinator 的 130 项 JVM 单测为证据，**未在设备上完成 1000 张导入压力测试**。
- 发现并修复真实设备缺陷 P2：`photomosaic/app/src/main/java/com/faketoys/photomosaic/ui/preview/PlanPreview.kt` 的 Canvas draw lambda 直接读取 `latestTiles?.version?.value`（`StateFlow<Int>`），异步 tile 解码完成后不触发 Compose 重绘，导致打开项目后预览长期停在灰色占位图；点击「放大」触发其他状态变更后才刷新。改为 `val tileVersion by previewTiles?.version?.collectAsState(initial = 0) ?: remember { mutableStateOf(0) }` 并在 draw lambda 读取 `tileVersion`；同步撤销 `DefaultPreviewTileProvider.kt` 的临时诊断日志。force-stop 后重新启动并打开项目，不作后续交互，4 秒后自动显示 99 张彩色预览（截图 `tmp/device-shots/28-preview-auto-refresh.png`），回归通过。
- 设备实测通过：
  - 预览缩放按钮由 100% 到 140% 正常重绘；导入 99 张与网格 10×10 统计一致；工作副本在 `no_backup/working`，设置与顶层数据仅在独立应用沙箱。
  - 安装态 `aapt2 dump permissions` 只有 `com.faketoys.photomosaic.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`，**无 INTERNET、无 READ_MEDIA_IMAGES 等敏感权限**；照片通过系统 Photo Picker 只读授权选取。
  - 「导出到系统相册」成功：生成 `/sdcard/Pictures/PhotoMosaic/PhotoMosaic_20270102_133353_093.jpg`，902,924 bytes，JPEG SOF 3072×3072，0 个 EXIF/GPS 标记，视觉核查 99 格拼贴与预览一致。
  - 「选择保存位置并导出」经 SAF 保存到 `/sdcard/Documents/PhotoMosaicOut/PhotoMosaic_20270102_055215_052.jpg` 成功，902,924 bytes，与系统相册导出字节完全一致，导出成功页与系统分享入口可见。
- 设备环境限制与未验证项：向 SAF 的 Downloads 根保存时，Android 15 模拟器 `android.process.media` 崩溃（`java.lang.FileNotFoundException: No item at content://media/external_primary/file/1034`，`DownloadProvider.updateMediaProvider` 更新失效 MediaProvider 行），属系统/测试夹具状态问题；改存内部存储 Documents 后同一应用代码成功。性能基线、进程死亡恢复后导出、1000 张设备导入、真实签名发布包与不同品牌机型兼容性仍未完成设备验证。
- 最终回归命令：`./gradlew :app:testDebugUnitTest :app:lintDebug :app:assembleDebug --offline` BUILD SUCCESSFUL；130 tests / 0 failures / 0 errors / 0 skipped；lintDebug 0 errors；最终 debug APK 已安装至 `emulator-5580`。
