# t10 独立评审报告（需求符合性、隐私边界与实现质量）

- 评审人：solution-architect（技术负责人 / 独立评审）
- 评审对象：`photomosaic/` 工程与 `docs/work/photomosaic/verification-report.md`（t9），对照 t4 冻结的 `requirements.md`、`acceptance-criteria.md`、`engineering-contract.md`、`adr/2027-01-02-architecture-decisions.md` 与 `README.md`
- 时间：2027-01-02 03:11–03:16（Asia/Shanghai）
- 评审结论：**不通过（`needs_revision`）**。t9 已复现的 P1 竞态缺陷仍在源码中，另有 2 项同族边界问题；所有 `[DEVICE]` 条目保持「未验证」，本评审不把 `[BUILD]/[STATIC]/[JVM]` 通过冒充真机通过，也不批准产品验收。

## 1. 独立复核证据与判定口径

| 复核项 | 结果 | 说明 |
|---|---|---|
| 复跑 `:app:testDebugUnitTest :app:lintDebug --offline` | **通过** | 退出码 0；汇总 JUnit XML：122 tests / 0 failures / 0 errors / 0 skipped；lint 0 error |
| 复核 t9 报告 §4.1 P1 与源码 | **确认未修复** | `DefaultExportCoordinator.kt` 仍使用共享 `active.json` 且 `cancelExport()` 非阻塞返回 |
| 需求 / AC / 隐私边界 | **口径一致，实现基本符合** | H01–H09 的 `[STATIC]/[JVM]` 部分与 t9 证据一致；文案准确、无夸大；详见 §4 |
| `[DEVICE]` 全部条目 | **未验证** | 本机无 adb/emulator/真机；H02/H03 仅完成源码与打包产物静态验证，F/P/D 设备项一律不宣称通过 |

判定：t11 必须先修复 F-01（并建议同步修复 F-02、F-03），完成 §3 回归验收后重新评审；真机验证仍须在具备设备/模拟器的环境中另行执行，不能在本次闭环中标记为通过。

## 2. F-01 阻塞项根因与修复边界（对应 t9 §4.1）

### 2.1 事实链（已逐行核对）

1. `DefaultExportCoordinator.kt:196–197`：`val dir = env.workDir`、`val journal = ExportJournalFile(dir)`；`ExportJournal.kt:176–210` 写死 `active.json` 与 `active.json.tmp`（单一共享文件，无 runId 字段）。
2. `DefaultExportCoordinator.kt:149–162`：`cancelExport()` 在锁内 `runToken++`、`job = null`、置 `Cancelled(projectId)`，锁外 `toCancel?.cancel()` 后**立即返回**，不等待旧运行收尾。
3. `DefaultExportCoordinator.kt:596–598`：旧运行在 `catch (CancellationException)` 中 `withContext(NonCancellable) { cleanupAfterAbort() }`；`cleanupAfterAbort()`（281–293）无条件 `journal.delete()`（仅以本地 `journalOnDisk` 为条件），删除的是**当前磁盘上的** `active.json`，而非旧运行自己的 journal。
4. 因状态已为 `Cancelled` 而非 `Running`，`startExport()`（118–147）可立即启动新 run：`runToken++`、写新 `active.json`（新 `projectId`/`tempBase`/`displayName`）、进入 `SAVING` 并写入新 `pendingUri`（518–534）。旧清理稍后执行即删除新 run 的 journal。
5. `recoverOnStartup()`（85–103）只读一个 `active.json`；journal 丢失时即使目录里残留 `.part`/`.jpg`，也只能返回 `Interrupted(null)`，丢失 `projectId` 与 `pendingUri`，不会调用 `env.deletePendingUri()`，可能留下 `IS_PENDING=1` 的 MediaStore 行或半成品 SAF 文档。

t9 归档的复现证据（`tmp/t9-logs/repro/ExportCancelRaceReproTest.kt`、`repro-race.log`、对应 JUnit XML）与上述代码路径一致：`recovery should identify the interrupted project and pending URI expected:<Interrupted(projectId=p1)> but was:<Interrupted(projectId=null)>`。

### 2.2 影响与违反的验收项

- 违反 `AC-F13`（取消后可立即再次 `startExport` 成功且收尾干净）、`AC-F15`（进程死亡后 `Interrupted(projectId)`、准确删除 pending URI）、`AC-D10`（进程被杀后无半成品发布、重开如实提示）、`AC-D05`（失败/取消无 pending 行）以及隐私硬约束 C7（未转正副本不得残留）。
- 失败模式不是「状态显示错误」而是**恢复元数据丢失**，会留下应用私有但用户不可见/不可清理的 pending 记录；属于产品验收阻断项。

### 2.3 修复方案比较与推荐

| 方案 | 机制 | 优点 | 风险 / 边界 |
|---|---|---|---|
| A. 同步清理屏障 | `cancelExport()` 返回前（或 `startExport()` 放行前）等待旧 run 的 `NonCancellable` 清理完成；journal 删除加 run token 归属判断 | 保持单文件 `active.json` 与现有格式/测试 | `cancelExport()` 是同步方法，主线程阻塞等待后台清理存在 ANR/死锁风险；若改为「`Cancelling` 中间态 + 清理完成后才 `Cancelled`」，会与 `AC-F13`「可立即再次 `startExport`」措辞冲突，需同步修订 AC 并获队长批准；仅解决时序，不解决共享文件名本身 |
| **B. runId 隔离（推荐）** | 每次运行生成 `runId`；journal 与临时文件均按 runId 命名（`active-<runId>.json` / `active-<runId>.json.tmp` 与 `<runId>.part`、`<runId>.jpg`，或 `runs/<runId>/` 子目录）；`cleanupAfterAbort()` 只删本 runId 名下文件；`recoverOnStartup()` 扫描全部 run 目录/journals 与遗留 `active.json`，逐个清理 pending URI 与临时文件，按最近 `startedAtMillis` 报告 `Interrupted(projectId)` | `cancelExport()` 保持非阻塞、「立即再次 startExport」语义不变；从根上消除共享文件竞争；恢复可处理多 run 残留 | 需迁移 `ExportJournal` schema / 文件名与现有面向 `active.json` 的测试；启动恢复逻辑须兼容旧版单文件并可处理损坏/多 journal |

推荐 **B**，并允许在 B 之上加轻量 token 归属校验（清理前二次确认 token 或文件名含自身 runId），不推荐以主线程阻塞实现 A。若 t11 选择 A，必须证明无主线程阻塞/死锁，并同步修订 `AC-F13` 与相关 UI 文案，且通过 §3 同一回归测试。

## 3. 给 t11 的可执行修复验收（必须逐条满足）

- **R1 所有权隔离**：所有 journal 文件（含 `.tmp`）与 `<base>.part`/`<base>.jpg` 均由唯一 `runId` 归属；旧 run 的 `cleanupAfterAbort()` / `cleanupAfterSuccess()` / `cleanupAttemptForOom()` / `deleteTempFiles()` 只能删除自身 runId 名下文件，代码层面不得出现对共享 `active.json` 的无条件 `delete()`。
- **R2 非阻塞取消**：`cancelExport()` 不在主线程同步等待后台清理；新 run 在旧 run 清理尚未结束时可立即 `startExport()` 成功（或按 A 方案经队长批准改为屏障语义并更新 AC/文案）。
- **R3 启动合并恢复**：`recoverOnStartup()` 扫描 `workDir` 下所有 journal 与临时文件（含兼容旧 `active.json`），对每个 journal 的 `pendingUri` 调用删除器；删除全部临时文件与 journal；有多个 journal 时按 `startedAtMillis` 最新者（同值按 runId 字典序）报告 `Interrupted(projectId)`；损坏 journal 或全部无 projectId 时报告 `Interrupted(null)`，不崩溃、不自动发布。
- **R4 必须落地的回归测试**（加入 `DefaultExportCoordinatorTest.kt`，禁止仅留临时测试）：以 `tmp/t9-logs/repro/ExportCancelRaceReproTest.kt` 的门控手法，① 旧运行取消且其清理被 gate 挂起；② 立即启动新导出并推进至 `SAVING`，写入 `content://pending/2`；③ 放行旧清理；④ 断言新 journal 仍存在且 `projectId` 为新项目、`pendingUri=="content://pending/2"`，新 run 的 `.part/.jpg` 未被删除，旧 run 自己的 pending URI（如有）已删除；⑤ 用同一 `ExportEnvironment` 构造新 coordinator 模拟进程死亡，断言 `ExportState.Interrupted(新projectId)`、`deletedPendingUris` 包含 `content://pending/2`、`workDir` 清空。另补一条不杀进程时新 run 正常 `Succeeded` 的测试。
- **R5 全量门禁**：`source tmp/android-toolchain/env.sh && cd photomosaic && ./gradlew --no-daemon --console=plain :app:clean :app:assembleDebug :app:assembleRelease :app:testDebugUnitTest :app:lintDebug --offline` 退出 0；测试数 ≥122、0 失败/0 跳过；lint 0 error；无新增权限、网络依赖或敏感日志；隐私 XML/Manifest 门禁保持通过。
- **R6 文档同步**：如变更文件布局或语义，同步更新 `engineering-contract.md` §10.3/§10.6、`adr/2027-01-02-architecture-decisions.md` ADR-006 步骤 3 及 `acceptance-criteria.md` AC-F13/F15；不修改 `[DEVICE]` 的「未验证」状态。

## 4. 需求符合性与隐私边界复核

- **1000 硬约束（AC-H01 / D1）**：主图计入项目总配额，mosaic = 1 主图 + ≤999 素材、photo wall ≤1000；`requirements.md`、`acceptance-criteria.md` 与 t9 `[JVM]` 证据一致，未见放宽。
- **零权限与导出边界（AC-H02 / H04 / H05 / H06）**：release 清单无 `<uses-permission>`（仅 androidx.core 自签名 `DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`，allowlist 已记录）；`releaseRuntimeClasspath` 172 模块无禁入家族；`app/src/main` 无网络/WebView/敏感日志；`strings.xml` 隐私文案准确披露云来源、相册云同步、导出副本与后台非保活，无「绝对不泄露/无损/原始分辨率」等夸大。分享走 `Intent.ACTION_SEND` + 直接 `outputUri`（ADR-012），未引入 FileProvider/额外导出组件。
- **备份/迁移排除（AC-H03）**：`backup_rules.xml`（9 exclude/0 include）、`data_extraction_rules.xml`（`cloud-backup`/`device-transfer`/`cross-platform-transfer platform="ios"` 各 9 exclude/0 include/0 `device-to-device`）、`network_security_config.xml`（cleartext=false）与打包产物一致；`allowBackup=false`、`hasFragileUserData=false` 均在位。以上为 `[STATIC]` 结论，设备备份/迁移行为仍属 `[DEVICE]` 未验证。
- **纯本地引擎与缓存（AC-H09/P01/P02）**：`engine/` 无 Android import，L2/L3 预算公式与测试通过；仅覆盖 JVM 逻辑，真机内存峰值/帧率未验证。
- **冻结版本与依赖（AC-H07）**：`libs.versions.toml` 与综合报告 §5 一致，无预发布版或 `+`/`SNAPSHOT`；release APK 未签名（仅本地开发预期），但 `AC-D13` 发布签名未满足（发布前门禁）。
- **非阻塞观察项（不列为修复门禁）**：`PhotoMosaicApp.onTrimMemory()` 仅转发 `previewTiles.trim`（契约 §11.8 即如此，导出/生成不响应 trim 属设备 P04 风险）；`AndroidPhotoWorkCopyWriter` 压缩中途 ENOSPC 归类 `WRITE_FAILED`；19 条未使用字符串与 66 条 Kotlin 编译告警；`ExportSuccess.autoDowngraded = tier != attempts.first()` 与契约 §10.3 第 7 条一致，非缺陷。

## 5. Findings 汇总

| ID | 严重度 | 位置 | 问题 | 必改 |
|---|---|---|---|---|
| F-01 | blocker | `photomosaic/app/src/main/java/com/faketoys/photomosaic/export/DefaultExportCoordinator.kt:118–162,196–197,281–293,518–534,596–598`；`ExportJournal.kt:176–210` | P1：取消后立即重启导出，旧运行 `NonCancellable` 清理删除新 run 共享 `active.json`；进程死亡后 `Interrupted(null)`，丢失 `projectId`/`pendingUri`，pending 记录可能残留 | 按 §3 R1–R6 实施 runId 隔离（推荐）或经批准的清理屏障，并落地回归测试 |
| F-02 | medium | `photomosaic/app/src/main/java/com/faketoys/photomosaic/export/AndroidExportEnvironment.kt:55–61`；`ExportPublisher.kt:210–218` | 启动恢复的 `deletePendingUri()` 对所有 URI 统一 `contentResolver.delete()`；SAF `DocumentsContract` 文档 URI 的正确删除应走 `DocumentsContract.deleteDocument()`（`DocumentPublisher` 已如此）。失败会遗留写了一半的用户选定文档，违反 AC-D05/C7 | 按 URI 类型分派：MediaStore 用 `resolver.delete`，SAF 文档用 `DocumentsContract.deleteDocument`；补 JVM 双路径测试；设备项仍标未验证 |
| F-03 | medium | `photomosaic/app/src/main/java/com/faketoys/photomosaic/export/DefaultExportCoordinator.kt:525–588`；`ExportPublisher.kt:117–128`；`strings.xml:307` | `IS_PENDING=0` 转正后至 `emitIfCurrent(Succeeded)` 之间无取消/token 复查；若此窗口内 `cancelExport()`（runToken++），`Succeeded` 被吞、状态停在 `Cancelled`，但文件已发布且 UI 文案称「未保存任何文件」，违反 AC-F13 的诚实收尾 | 转正前复查 `isActive`/token；若取消严格发生在转正之后，必须如实发出 `Succeeded` 而非 `Cancelled`，或让取消等待提交决策；补确定性单测 |

## 6. 评审结论与后续门槛

- 本评审**不通过**：F-01 为已复现阻断项，F-02/F-03 为同族隐私与诚实收尾风险；t11 完成后须重新独立评审（`needs_revision` 不得由 t11 自行改为 pass）。
- `[DEVICE]` 项（H02/H03 设备安装态、F01/F04/F12–F16 真机部分、P03–P06、D01–D13）**全部未验证**，发布前必须补测并留证；本机 JVM 122 项通过不构成真机通过。
