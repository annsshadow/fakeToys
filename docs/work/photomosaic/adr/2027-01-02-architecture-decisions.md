# 架构决策记录（ADR）— 照片马赛克画布 v1.0

- 日期：2027-01-02；状态：Accepted（t4 冻结）；决策人：solution-architect（t4），D1 由队长裁决
- 格式：每条含 背景 / 决策 / 后果 / 备选与否决理由 / 依据。所有决策服从[需求基线](../requirements.md)的硬约束 H1–H8。
- 修订规则：已接受的 ADR 不改写历史；新证据出现时新增 ADR 并标注 `Supersedes ADR-xxx`，同步更新需求、验收与工程契约。

## 索引

| ADR | 主题 | 关键裁决 |
|---|---|---|
| [ADR-001](#adr-001) | 平台基线、构建版本与最新稳定策略 | minSdk 28 / compileSdk 37.2 / targetSdk 37；版本目录锁定并记录发布日期 |
| [ADR-002](#adr-002) | 导入模型 | 系统 Photo Picker 分批 + 应用私有工作副本；不持久化来源 URI |
| [ADR-003](#adr-003) | 纯本地隐私硬边界 | 零权限、无网络、三段备份排除、无遥测 |
| [ADR-004](#adr-004) | 解码与内存 | Coil L1 + 自研硬件 L2 有界 LRU + 软件 L3 流式导出 |
| [ADR-005](#adr-005) | 导出格式与分辨率 | 单软件位图 + 共享 RenderPlan；JPEG q92；4096/3072/2048 |
| [ADR-006](#adr-006) | 导出执行与失败恢复 | **不引入 WorkManager/FGS**；应用进程作用域协程 + 临时文件原子发布 + 日志恢复 |
| [ADR-007](#adr-007) | 数据模型与存储载体 | Room 元数据 + DataStore 小设置 + noBackup 工作副本 + cache 临时/缩略图 |
| [ADR-008](#adr-008) | 工作副本规范 | 长边 ≤2048 px、JPEG q90、方向烘焙、去元数据、透明合成白底、仅存 URI 哈希去重 |
| [ADR-009](#adr-009) | 生成算法与一致性 | 规则网格 + CIELAB ΔE76 + 确定性贪心；RenderPlan 为唯一绘制真相 |
| [ADR-010](#adr-010) | 依赖白名单与禁入项 | 仅本地 AndroidX/Kotlin/Coil 本地；无网络/遥测/WorkManager/security-crypto |
| [ADR-011](#adr-011) | 并行交付与文件所有权 | 单一 `:app`；`contract/` 由 t5 冻结；t6/t7/t8 各写其包；无设备验证策略 |
| [ADR-012](#adr-012) | 零权限本地导出目的地 | API 29+ MediaStore 默认；SAF 全版本且为 API 28 唯一通道；pending/journal 清理 |

---

## ADR-001

### 平台基线、构建版本与「最新稳定」策略

**背景**：用户要求「在兼容与稳定前提下能用最新就用最新，禁用已弃用 API 或无依据的旧版本，涉及版本必须核实发布日期与官方依据」。t1/t2 给出 2027-01-02 的元数据与官方页面；队长在 `tmp/android-toolchain` 探针实测构建通过。

**决策**：
1. 构建基线（`[基线实测]`）：AGP 9.5.3、Gradle 9.9.4、JDK 25.0.5+8、内建 Kotlin 2.5.0（2026-12-02）、KSP 2.3.16（2026-12-16）、Compose BOM 2026.12.00、Room 2.8.5（2026-09-09）。队长探针证明 AGP 9.5.3 + 内建 Kotlin 不需额外 Kotlin Android 插件，`ksp(libs...room.compiler)` 可生成 Room 实现。
2. SDK：compileSdk 37（本机安装 android-37.2，SDK Extension 24）、targetSdk 37、**minSdk 28**（队长裁决保留）。API 28 起 `ImageDecoder`、硬件位图、Android 17 memory limiter 测试工具覆盖目标；代价是放弃 Android 8.x 与 API 28 上 MediaStore 免权限导出（由 ADR-012 解决）。
3. 依赖版本全部进 `gradle/libs.versions.toml`，禁止 `+`/`SNAPSHOT`/动态版本；每个版本附发布日期或官方发布页/元数据依据与核实状态（见综合报告 §5）。
4. 「最新稳定」判定以 2027-01-02 官方发布页 / AndroidX 发布页 / Maven 元数据 / GitHub Release 为准；预发布版（如 photopicker 1.0.0-beta01、Kotlin 2.5.20-Beta1）不进入 release。可选库（navigation-compose、work-runtime-ktx、security-crypto、material-icons-extended）不被采用不等于使用旧版，理由见 ADR-010。
5. 新版本只有在同时满足「官方稳定发布 + 兼容矩阵（compileSdk/AGP/Kotlin/KSP）+ 本机探针构建 + 既有单测/门禁通过」后才允许升级；升级必须新增 ADR 或修订记录并更新发布日期证据。

**后果**：版本可复现、可审计；升级有明确门禁。发布日期缺失的条目（AGP 9.5.3 补丁日期、Compose BOM 2026.12.00 发布日期）如实标注「页面未显示/未单独核实」，不编造日期；以官方页面存在 + 本机实测构建为据。

**备选**：minSdk 29（t2 建议，可全版本用 MediaStore 免权限）被否——队长已定 28，且 API 28 走 SAF 即可零权限；WorkManager 2.12.0 被否（ADR-006）；嵌入式 Photo Picker 被否（beta、Android 14+/SDK Ext 15）。

**依据**：t1 §1、§7；t2 §6.2；队长探针消息；`tmp/acp-probe/build.log`、`room-build.log`；官方发布页（综合报告 §5）。

---

## ADR-002

### 导入模型：系统 Photo Picker 分批 + 应用私有工作副本

**背景**：t1 原方案假定 takePersistableUriPermission 后直接从 picker URI 解码；t2 以 AOSP 证据指出 SAF 逐文件持久授权上限 512（超限静默淘汰最旧），Photo Picker 的 5000 授权也非可靠项目存储；用户删图/清授权/重装会使项目失效。平台单批上限 100（AOSP `MediaStore.PICK_IMAGES_MAX_LIMIT`，运行时查询）。

**决策**：
- 使用 `ActivityResultContracts.PickMultipleVisualMedia(limit)`，`limit = min(剩余名额, 平台单批上限)`；平台上限在 API 33+ 运行时查询 `MediaStore.getPickImagesMaxLimit()`，API 28–32 使用保守回退常量 `FALLBACK_PICKER_BATCH_LIMIT = 100`（设备待核实）；回调中再按剩余名额截断，超出部分计入 `overQuotaCount` 并明确告知。
- **不调用 `takePersistableUriPermission`**；来源 URI 仅在本次导入回调内存中使用，用于读取与计算 `sourceUriHash = SHA-256(uri.toString())` 后即丢弃，不写入 Room、日志或导出。
- 选中的 URI 立即按顺序登记（占位行 `IMPORTING`），随即由 `ImportCoordinator` 逐张解码并重编码为私有工作副本写入 `noBackupFilesDir/working/<projectId>/<photoId>.jpg`，成功后该行 `READY`，失败则删除行并计入本次失败报告。
- 项目只引用内部工作副本；之后不再访问来源 URI。用户删原图不影响项目；`UNAVAILABLE` 仅在内部工作副本缺失/损坏时出现。
- 去重键为持久化的 `sourceUriHash`（不可逆摘要，仅用于同项目去重，随项目删除）；不做内容哈希去重。

**后果**：项目自包含、离线可靠、无持久授权配额问题；代价是导入需重编码（耗时与磁盘占用，目标 1000 张约 0.4–1.2 GB，实际按样本测量并做剩余空间检查），且源图细节超过 2048 px 长边不保留（MVP 不承诺原图分辨率导出）。MVP 不再有「源照片被移除→不可用」场景，t3 对应示例按本模型修正；「重试读取」仅重校验内部副本。

**备选**：直接保存 picker URI + 持久授权（否决：配额、失联、生命周期不可控）；SAF 逐文件持久授权（否决：512 上限）；SAF 目录树 + 复制（可作为后续「导入文件夹」增强，不替代 Photo Picker）；embedded picker（否决：beta 与 API 34+/SDK Ext 15）。

**依据**：t2 C4/§4；t1 §2；AOSP `UriGrantsManagerService`、`MediaStore`；Photo Picker 官方文档。

---

## ADR-003

### 纯本地隐私硬边界：零权限、无网络、三段备份排除、无遥测

**背景**：产品承诺「纯本地」；t2 证明仅 `allowBackup=false` 不足（targetSdk 31+ D2D 忽略 allowBackup 与旧 fullBackupContent；data-extraction-rules 缺省 section 等于全开）。

**决策**：
- 不声明任何 `<uses-permission>`；release 合并清单不得出现 `android.permission.*`（仅允许经人工 allowlist 的 AndroidX 自签名 `protectionLevel=signature` 权限，若实际出现须记录来源）。
- `android:allowBackup="false"`、`android:fullBackupContent="@xml/backup_rules"`、`android:dataExtractionRules="@xml/data_extraction_rules"`、`android:hasFragileUserData="false"`、`android:networkSecurityConfig="@xml/network_security_config"`、`android:usesCleartextTraffic="false"`、`android:debuggable="false"`、`android:requestLegacyExternalStorage="false"`；不实现自定义 BackupAgent。
- `backup_rules.xml`：`<full-backup-content>` 9 个 domain 全 `exclude path="."`。
- `data_extraction_rules.xml`：`<cloud-backup>`、`<device-transfer>`、`<cross-platform-transfer platform="ios">` 三段各 9 个 exclude，0 个 include；**绝不使用 `<device-to-device>`**（DataStore 文档示例与 Auto Backup/AOSP 冲突，未知 section 会被忽略导致全量迁移）。
- 唯一 `exported="true"` 组件是 MAIN/LAUNCHER Activity 且无 data/其它 filter；其余 `exported="false"`。
- 不引入任何网络/广告/统计/崩溃/推送/GMS/WebView 库；不写 `Log.d/Log.v` 敏感参数；release 不打印 URI/路径/文件名/像素/EXIF；不读 GPS EXIF；输出重新编码无 EXIF/GPS。
- 对外文案只陈述已证明事实；威胁模型外（root、调试版、已解锁取证、OEM 备份例外、导出后云相册同步、系统 picker 云端来源）如实披露。

**后果**：`<cross-platform-transfer>` 在 API 36.1 的真实解析行为、D2D 在厂商设备的行为、AndroidX 是否注入自签名权限均为 `[未核实]`，需 t9 设备/产物验证；即使规则失效，`allowBackup=false`、无 BackupAgent 与工作副本位于 noBackup 目录仍提供多层防线。

**备选**：仅 allowBackup=false（否决：D2D 可绕过）；把工作副本放 cacheDir（否决：系统低存储时可被清理，破坏项目；工作副本是项目资产应放 noBackupFilesDir）；SQLCipher/EncryptedSharedPreferences（MVP 不采用：密钥管理与性能成本，威胁模型边际收益有限）。

**依据**：t2 C1–C7、§2、§3、§5、§8；AOSP `BackupAgent/FullBackup/BackupUtils`；Android 12 兼容框架变更；Auto Backup 文档。

---

## ADR-004

### 解码与内存：三层管线、有界缓存、硬件/软件位图分工

**背景**：1000 张 12MP 全分辨率位图约 45.8 GiB；1000×128px 瓦片 62.5 MiB，已超官方缓存公式在 1080×2400、256 MiB memoryClass 下的约 19.8 MiB 上界。Android 17 还有基于设备 RAM 的应用内存限制。

**决策**：
- **L1 列表缩略图**：Coil 3.7.0 `coil-compose`（禁止 `coil-network-*`），仅本地 `File`/应用内数据；`diskCache` 显式指向 `cacheDir/image_cache`；`LazyVerticalGrid` 只保留可见项请求。
- **L2 预览瓦片**：自研 `PreviewTileProvider`：`ImageDecoder.decodeBitmap` + `OnHeaderDecodedListener.setTargetSize` + `ALLOCATOR_HARDWARE`（失败回退软件）；有界 `LruCache`，键 `(photoId, bucket)`，档位 96/192/384 px（单档 ≤384）；仅可见单元 + 少量预取；预算取 `min(官方公式上界 × 0.75, 32 MiB)`（前台 state_multiplier=1.0；`onTrimMemory` ≥ RUNNING_LOW 时收缩到 0.5 倍并清非可见项）。硬件位图只用于 UI 绘制，绝不用于导出或 CPU 像素访问；不常驻 1000 张。
- **L3 导出解码**：自研薄层，`ImageDecoder` + `setTargetSize(单元格像素)` + `ALLOCATOR_SOFTWARE`，小 LRU（容量按字节封顶 12 MiB，最多 16 项）；逐格流式解码→绘制→可淘汰；不使用 `RGB_565`、`RGBA_F16`、`BitmapRegionDecoder` 做千图、`BitmapFactory` 两遍解码、RenderScript。
- 解码并行：L2 与 L3 使用 `Dispatchers.Default.limitedParallelism(2)`（范围 2–4，MVP 固定 2 以压低峰值和取消收尾）；导入固定 2；协程取消在 1 个在途阻塞解码内生效（`decodeBitmap` 无 CancellationSignal）。
- 不采用 `ImageDecoder` 的 `MEMORY_POLICY_LOW_RAM` 作为默认（牺牲画质），仅在后续低内存档试验。

**后果**：预览峰值与缓存有明确上界；硬件解码器在个别设备上的行为、`onTrimMemory` 回调语义、Android 17 graphics 内存是否计入 limiter 仍待真机压测。L2 的 LRU 大小以字节计并由单元测试验证预算计算。

**依据**：t1 §3、§4.1、§5.1；Android 官方 load-bitmap 与 Bitmap 内存指南；Coil 3.7.0 发布物元数据（t2 §6.1）。

---

## ADR-005

### 导出格式、分辨率与渲染：单软件位图 + 共享 RenderPlan

**背景**：导出必须有确定、可离屏、可测试的路径，且峰值可控。Compose 没有稳定通用的任意尺寸离屏 API；硬件位图不能修改/编码/作为软件 Canvas 源。

**决策**：
- 预览与导出共用引擎产出的 **`RenderPlan`**（有序 `DrawOp` 列表：背景填充 + 各单元 `photoId/dst/srcCrop`）。预览用 Compose `Canvas` 只画视口相交 op；导出用 `android.graphics.Canvas` 把同一 `RenderPlan` 画到单个软件 `ARGB_8888` 位图，按画布像素 1:1 绘制（`srcCrop` 取源裁剪，`dst` 取目标矩形）。
- **MVP 导出格式只有 JPEG，质量 92**（`Bitmap.compress(JPEG, 92, stream)`），无应用水印；不提供 PNG/WebP（P1）。透明 PNG 素材在导入时已合成白底，导出背景不透明。
- **长边档位**：`HIGH(4096)`、`BALANCED(3072)`、`MEMORY_SAVER(2048)`；按画幅四舍五入得出 W×H（4096: 4096²、4:5→3277×4096、3:4→3072×4096、16:9→4096×2304；3072: 3072²、2458×3072、2304×3072、3072×1728；2048: 2048²、1638×2048、1536×2048、2048×1152）。不提供 6144/8192。
- **档位策略**（`ExportTierPolicy`）：`HIGH` 需 `!isLowRam && memoryClassMiB ≥ 256 && maxHeapMiB ≥ 256`；`BALANCED` 需 `!isLowRam && memoryClassMiB ≥ 192 && maxHeapMiB ≥ 192`；`MEMORY_SAVER` 始终可用。默认最高可用档；不可用高档不显示或置灰说明。阈值只允许在真机基准后收紧，放宽需新 ADR。
- 编码与发布分离：先渲染并编码到 `cacheDir/export-tmp/<uuid>.jpg.part`，成功后原子改名为 `.jpg`；再发布到 MediaStore/SAF；任何失败/取消删除临时文件并释放位图。

**后果**：4096² 方图输出位图 64 MiB，在 256 MiB memoryClass 设备上仍有编码临时缓冲与 OOM 风险 → 由 ADR-006 自动降档与真机压测兜底；`Pixel` 结果与 UI 显示必须用同一 `ExportTierPolicy.dimensions()`。编码器临时内存未定量，属于待测风险。

**备选**：PNG/WebP 多格式（P1，增加编码时间与体积）；6144/8192（否决：144/256 MiB 单输出）；Compose 离屏（否决：无稳定 API）；硬件位图导出（否决：不可编码/回读）；RGB_565（否决：色带，官方不推荐）。

**依据**：t1 §4.2、§3.5、§3.1；Android `Bitmap`/`ImageDecoder` 文档；t3 D5。

---

## ADR-006

### 导出执行与失败恢复：不引入 WorkManager/FGS，应用进程作用域协程 + 日志恢复

**背景（冲突裁决）**：
- t1 建议用 WorkManager 2.12.0 `CoroutineWorker` 做导出，以在后台/进程被杀后恢复；并指出普通 Worker 约 10 分钟上限、超长需 FGS + `foregroundServiceType` + 权限，且 2.12.0 相对 2.11.0 的变更与 targetSdk 37 下 FGS 条件未核实。
- t2 将 `androidx.work` 列入 release 依赖黑名单，明确「不使用 WorkManager（会引入多余系统权限/组件与复杂度，且导出应是前台用户可见任务）」，且不声明 `WAKE_LOCK`、`POST_NOTIFICATIONS` 或任何权限。
- t3 P0 要求「导出中可离开页面到后台继续（通知 / 返回时可见状态）」，同时把是否真正后台/续跑交由 t4/t7 裁定，硬要求是「不假成功、不损坏草稿」。

**决策**：**MVP 不引入 WorkManager、不声明前台服务、不申请通知/唤醒权限。**
1. 导出由 `DefaultExportCoordinator`（应用进程单例，`CoroutineScope(SupervisorJob() + Dispatchers.Default)`）执行；`startExport(request, target)` 非挂起，立即返回；进度/结果通过 `StateFlow<ExportState>` 暴露。转屏、页面切换、应用内导航不中断。
2. 应用退到后台时，导出仅在进程仍存活时尽力继续；**不承诺通知、不承诺保活、不承诺后台必完成**。UI 文案与验收按此口径，不再宣称「后台继续并通知」。
3. 进程被杀/设备重启：不发布临时文件；每个导出 run 使用独立 `runId` 与 journal `active-<runId>.json`（兼容旧 `active.json`），取消/重启后旧 run 的延迟收尾只清理自身临时文件与 journal，不覆盖新 run。下次启动 `DefaultExportCoordinator` 构造时用 `ExportJournals.scan` 合并扫描全部 journal（按 `startedAtMillis`、runId 排序）与临时目录：对每个 `pendingUri` 按 URI 类别分派删除——SAF 文档 `DocumentsContract.deleteDocument`、MediaStore 行 `ContentResolver.delete`（仅本应用刚插入的 URI），再删除全部 `.part`/`.jpg`/journal，状态置为 `Interrupted(最新有效 journal.projectId)`（无有效 journal 但有残留文件则 `Interrupted(null)`）；UI 显示「上次导出被中断，未完成」，用户确认后 `acknowledgeTerminal()` 回到 `Idle`，重新导出从第一格开始。**MVP 不做断点续跑**（行级检查点、FGS、WorkManager 均为 P1，且需先修订权限政策与 ADR）。
4. 取消：`cancelExport()` 在提交门前取消协调器 Job（非阻塞）；渲染循环在每个单元前 `ensureActive()`，阻塞解码至多 1 个在途完成；编码阶段在编码结束后检查取消并删除临时文件；发布阶段在复制循环中检查取消，按 SAF/MediaStore 分派删除 pending 行/已创建 SAF 文档；Gallery `IS_PENDING=0` 转正前与 SAF 复制完成返回前均设置同一把锁的原子提交门，取消先胜出则不发布并删除待发布目标，提交已胜出则不再撤销可见成品、如实进入 `Succeeded`（不得发 `Cancelled`）。门前终态 `Cancelled`。
5. 内存不足：捕获 `OutOfMemoryError`（仅在导出入口/渲染/编码边界），释放位图与 LRU，按 `ExportTierPolicy.availableTiers()` 从当前档位向下逐级重试（同一档不重试第二次）；结果 `autoDowngraded` 如实报告；全部失败 → `Failed(OUT_OF_MEMORY)`。

**后果**：依赖面与权限面最小，符合 H2/H4；本机无设备即可对状态机、降档、journal 恢复逻辑（以假发布器/假时钟）做 JVM 单测；代价是应用被系统回收时导出会中断而非后台续传，属已披露的产品取舍。若首轮真机显示中端/低端耗时接近上限，或产品坚持通知/后台完成，再以新 ADR 评估 FGS/WorkManager 并同步修改隐私黑名单与权限门禁。

**依据**：t2 §6.1、C1/C6、§8 C1；t1 §5.2、§7.1 第 5 条；t3 §4.8 第 6 条；Android WorkManager/FGS 文档（t1 已列）。

---

## ADR-007

### 数据模型与存储载体：Room 元数据 + DataStore 小设置 + noBackup 工作副本

**决策**：
- **Room 2.8.5（KSP 2.3.16）**：数据库 `photomosaic.db`，version 1，`exportSchema = true`，schema 输出 `app/schemas/`；表 `projects`、`photos`（无 BLOB）；详见工程契约 §6.1。不用 `fallbackToDestructiveMigration`。
- **Preferences DataStore 1.3.0**：文件 `settings`，仅存 `onboarding_seen`、`theme_mode`、`last_export_tier` 三个小键；单实例；不存像素、URI、文件名；不用 SharedPreferences。
- **文件系统**：工作副本 `noBackupFilesDir/working/<projectId>/<photoId>.jpg`；Coil 磁盘缓存 `cacheDir/image_cache/`；导出临时 `cacheDir/export-tmp/`；无外部存储写入，除用户主动导出。
- **删除**：项目删除先删 Room 行（事务），再删工作副本目录；删除失败由下次启动孤儿扫描补删（`working/` 中无对应项目/照片行的目录与文件）。`deleteAllLocalData()` 清 Room 全部表、工作副本、`cacheDir/image_cache`、`cacheDir/export-tmp` 与 DataStore；导出件不删。
- 不把外部绝对路径、原始文件名、来源 URI 写入数据库。

**后果**：结构化查询、事务、迁移可审查；Room schema 变化需迁移测试。文件系统 I/O 与 DB 非同一事务，采用「DB 为准 + 启动对账」保证最终一致。

**备选**：裸 SQLite（否决：Room 官方推荐且已有基线）；全部塞 Room BLOB（否决：WAL 膨胀、缓存失效不可回收）；全部 JSON 文件（否决：事务/查询弱）；SharedPreferences（否决：默认备份且过时）。

**依据**：t2 §5.1、§5.3、§6.2；Room/DataStore 官方文档。

---

## ADR-008

### 工作副本规范：有界、去元数据、自包含

**决策**：
- 导入时 `ImageDecoder` 直接按目标尺寸解码来源（`setTargetSize`，长边 ≤ **2048 px**，保持宽高比，`ALLOCATOR_SOFTWARE`）；解码器负责 EXIF Orientation 应用；源像素 > 100,000,000 → `TOO_LARGE`。
- 若解码结果 `hasAlpha`（如透明 PNG），先绘制到白底 `ARGB_8888` 位图再编码；否则直接编码。统一 `Bitmap.compress(JPEG, 90, out)` 写入 `working/<projectId>/<photoId>.jpg.part` → 原子改名 `.jpg`。重编码天然剥离全部 EXIF/GPS/XMP 等元数据。
- 记录方向校正后的 `width/height`、`sourceMime`、`sourceUriHash`、时间戳。读取失败按原因分类：`UNSUPPORTED_FORMAT`、`DECODE_FAILED`、`READ_FAILED`、`TOO_LARGE`、`OUT_OF_SPACE`、`WRITE_FAILED`、`INTERNAL_COPY_MISSING`。
- 删除项目/照片时释放对应工作副本；`clearPhotos` 等同理。
- 工作副本是唯一像素真相；预览缩略图、L2 瓦片、导出解码都只读工作副本（或其缓存），不再读来源 URI。

**后果**：1000 张工作副本磁盘占用估算：2048 px 长边 JPEG q90 单张约 0.3–1.2 MB（随内容变化）→ 约 0.3–1.2 GB；导入前/中检查可用空间，不足则失败 `OUT_OF_SPACE` 并汇总，不崩溃。导入耗时（解码+重编码）需真机基准；MVP 接受这一成本以换取可靠性。源图 2048 px 以上细节不保留，单格很大（如 1–2 张照片墙）时导出高清档会对工作副本上采样，UI 不宣称「原始分辨率」。

**依据**：t2 §4.3、§4.4、§5.2；t1 §2.5、§3.2；ADR-002。

---

## ADR-009

### 生成算法与一致性：RenderPlan 是唯一绘制真相

**决策**：
- **照片墙**：行数 `r = clamp(round(sqrt(V / a)), 1, V)`（`a = 画幅宽/高`）；`q = V / r`，前 `V % r` 行各 `q+1` 张、其余行 `q` 张；各行等高、行内等宽并铺满可用区域；间距/外边距按 `WallSpacing.gapFraction × min(W,H)`；单格 cover 居中裁剪。详见工程契约 §5.1。
- **主图马赛克网格**：`P = V − 1`；目标格数 `G_target = max(1, floor(P × density.fraction))`；在 `1 ≤ c·r ≤ G_target` 且格子宽高比 `(a·r/c) ∈ [0.5, 2.0]` 的候选中取格数最多，其次 `|ln(a·r/c)|` 最小，其次 `c` 较大；至少 1×1 合法。详见 §5.2。
- **颜色匹配**：素材签名 = 工作副本 `setTargetSize(8,8)` 解码后 64 个像素的 CIELAB 算术平均；主图每格目标色 = 主图按画幅 cover + 焦点裁剪后该格对应源像素区域的 CIELAB 平均；距离为 ΔE76 欧氏距离。所有 `(格, 素材)` 对按 `(距离, 格索引, 素材顺序)` 升序排序，贪心取未被占用的格与素材，保证每格与每素材至多一次，`G ≤ P` 可全部指派。详见 §5.5。
- **确定性**：相同照片集合/顺序/尺寸/焦点/参数与相同解码像素 → 相同网格、相同指派、相同 `RenderPlan`（`layoutHash` 相等）。网格与算法常数在纯 JVM 上确定；平台解码器缩放/色彩转换的跨设备微小差异可能改变边界情况下的选片，属于已披露风险（R-08），同设备同输入必须完全一致。
- 预览与导出都只消费 `RenderPlan`，渲染器不含任何布局/选片逻辑；`RenderPlan` 为不可变快照，导出使用用户点击时的快照。

**后果**：算法可纯 JVM 单测；t7 负责实现与生成耗时/质量校准；MVP 不提供重复使用、局部替换、手动锁定（P1）。

**依据**：t3 §4.5–§4.7、D4/D6；t1 §4.1–§4.2；CIELAB ΔE76 为公开标准公式（D65）。

---

## ADR-010

### 依赖白名单与禁入项

**决策**：
- **采用**：AGP 9.5.3、Kotlin 2.5.0（内建）、KSP 2.3.16、Compose BOM 2026.12.00（ui、ui-graphics、foundation、material3、ui-tooling-preview；debug 加 ui-tooling）、activity-compose 1.13.1、lifecycle-runtime-compose / lifecycle-viewmodel-compose 2.11.1、core-ktx 1.20.0、Room 2.8.5（runtime/ktx/compiler）、DataStore Preferences 1.3.0、Coil 3.7.0（coil-compose，仅本地）、kotlinx-coroutines-android 1.11.0；测试：JUnit 4.13.2、kotlinx-coroutines-test 1.11.0。完整目录见工程契约 §2.2。
- **明确不采用**：WorkManager 2.12.0（ADR-006）、navigation-compose 2.10.2（MVP 屏幕少，用状态驱动切换即可，减少依赖；并非使用旧版）、exifinterface 1.4.2 进入运行时（仅设备验收测试侧可选，不在 release）、material-icons-extended（体积大；用内置核心图标/文字按钮）、security-crypto 1.1.0（t2 否决）、任何 `coil-network-*`、OkHttp/Retrofit/Ktor Client/Volley/Cronet、GMS/Play Core、Firebase/Sentry/分析/广告/推送/远程配置、WebView/JS 引擎、动态加载。
- 不引入 Robolectric（与 SDK 37/AGP 9.5 兼容性未核实）；纯逻辑用无 Android 依赖的 Kotlin 实现 + JUnit；Android 胶水用编译/lint/静态门禁，设备验证单列。
- 每个新增依赖必须：官方稳定、记录发布日期、说明不可替代性、更新白名单与黑名单门禁、通过本机 probe 构建。

**后果**：release 依赖树最小；t2 C1 的 `androidx.work` 黑名单得以保留；UI 不使用 Navigation 库，由 t8 用单一 Activity + 状态切换实现。

**依据**：t2 §6.1；t1 §1；ADR-006。

---

## ADR-011

### 并行交付、包边界与文件所有权

**决策**：
- 单 Gradle 项目 `photomosaic/`（根 `settings.gradle.kts`、`build.gradle.kts`、`gradle/libs.versions.toml`）+ 单 Android 模块 `:app`；namespace/applicationId `com.faketoys.photomosaic`。
- **`contract/` 包（模型、枚举、接口、策略）由 t5 按工程契约原样落盘并冻结**；t6/t7/t8 只依赖 `contract/`，不改 `contract/`、`di/AppContainer.kt`、构建文件。确需新增字段/方法时报告队长，由队长协调 t5 修订契约并通知受影响方。
- t5 同时提供各实现类的**占位实现**（同名同构造签名、可编译、返回空/Idle），并在 `ui/PhotoMosaicRoot.kt` 提供占位首页，使 t8 只依赖 t5 即可开工。
- t6 拥有 `data/` 与 `platform/`（Room、DataStore、FileWorkingCopyStore、DefaultImportCoordinator、AndroidDeviceProfileProvider 等）；t7 拥有 `engine/`、`media/`、`render/`、`export/`；t8 拥有 `ui/`（替换占位 Root，新增 ViewModel/屏幕/主题）；t9 拥有 `verification/` 脚本与 `acceptance/` 测试及设备验收报告，不改产品代码（发现问题回报队长派修）。
- 无设备验证：`./gradlew :app:assembleDebug :app:testDebugUnitTest :app:lintDebug`（经 `tmp/android-toolchain/env.sh`）必须通过；release 产物用 `aapt2`/`apkanalyzer` + Python 解析做静态门禁。设备项（t1 A2/A4/A6 实测等）不得冒充已执行。
- 不提交 `tmp/`、keystore、口令；不以 debug 签名发布 release；本阶段只提交文档与后续实现，不主动 `git commit` 除非队长要求。

**后果**：t6/t7 可并行；t8 不被后端阻塞（依赖占位）；t5 骨架是集成点。文件路径与构造函数冻结见[工程契约](../engineering-contract.md)。

**依据**：队长指令（t8 只依赖 t5）；仓库现状（无既有 Android 模块）。

---

## ADR-012

### 零权限本地导出目的地：MediaStore（API 29+）与 SAF（全版本）

**背景**：t2 指出 MediaStore 写自有媒体在 API 29+ 免权限；若 minSdk 28 且用 MediaStore 则需 `WRITE_EXTERNAL_STORAGE`（违背零权限）。t1 指出导出可写相册或 SAF。

**决策**：
- **API 29+ 默认**：`MediaStore.Images.Media.getContentUri(VOLUME_EXTERNAL_PRIMARY)` 插入 `DISPLAY_NAME=PhotoMosaic_yyyyMMdd_HHmmss_SSS.jpg`、`MIME_TYPE=image/jpeg`、`RELATIVE_PATH=Pictures/PhotoMosaic`、`IS_PENDING=1` → 写临时编码文件字节 → `update(IS_PENDING=0)` 转正；失败/取消删除 pending 行。不申请任何存储权限。
- **SAF（全版本，用户可选「选择保存位置」）**：UI 用 `ActivityResultContracts.CreateDocument("image/jpeg")` 让用户选位置/文件名，回调得到 `documentUri` 后调用 `startExport(request, ExportTarget.Document(uri))`；实现把已编码临时 JPEG 复制到该 URI；不 takePersistableUriPermission；失败/取消尽力 `DocumentsContract.deleteDocument` 清理半写文档；用户取消选择器不启动导出。
- **API 28**：只提供 SAF 通道（不调用 MediaStore 写入、不声明 WRITE_EXTERNAL_STORAGE）；UI 在 API 28 上默认按钮直接走 SAF。
- 已插入但未转正的 pending 行 URI 记入 `ExportJournal`；启动恢复时尝试 `resolver.delete(pendingUri)`（仅限本应用刚插入的 URI）。发布阶段复制字节时循环检查取消/进度。
- 导出成功后返回真实 `outputUri`、`displayName`、`relativeLocation`（MediaStore 为 `Pictures/PhotoMosaic`；SAF 由系统显示，应用标记为「你选择的位置」）、W×H、格式、字节数。
- 可选「分享」：仅在成功后由用户点击，对 `ExportSuccess.outputUri`（MediaStore/SAF 内容 URI）直接 `Intent.ACTION_SEND` + `FLAG_GRANT_READ_URI_PERMISSION` → `Intent.createChooser`；不复制到 `cacheDir/share/`、不引入 `FileProvider`、不自动分享；接收方行为不在应用控制范围。
- 文件名只由应用时间戳生成，不含源文件名；重复导出新文件，不覆盖已有文件。

**后果**：全 minSdk 范围零权限；pending 行的进程死亡清理仍为 `[未核实]`（依赖本应用对自有 pending 行的删除权限，设备验证）；SAF 半写文档的删除取决于 DocumentsProvider 实现，失败时在结果中如实说明。分享用 FileProvider 需 `androidx.core`（已含 core-ktx）。

**依据**：t2 C5/C7、§7.1；t1 §4.2；Android MediaStore/SAF/CreateDocument 官方文档；t3 §4.8。
