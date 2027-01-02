# Android 媒体导入 / 解码 / 渲染 / 导出调研（1000 张照片）

- 日期：2027-01-02；角色：android-media-researcher（t1 research-platform）
- 范围：1000 张照片场景下的平台版本基线、选图导入、解码与内存、渲染与导出、取消/恢复、备选方案对比、风险与验收。布局算法、数据模型、Room 表结构不在本文范围。
- 证据标签：
  - **[官方]** 本次（2027-01-02）直接读取的 Android 开发者文档 / AndroidX 发布说明 / 项目发布页；
  - **[基线]** 队长在仓库 worktree 内实测的稳定版本（`tmp/android-toolchain`，JDK 25.0.5+8 / Gradle 9.9.4 / Android CLI 24 / SDK Platform android-37.2 / Build-Tools 37.0.0 / Platform-Tools 37.0.3），本文引用但未重复实测；
  - **[推断]** 工程计算或建议，不是官方基准；
  - **[未核实]** 明确未拿到一手来源的项，列入第 7 节。

## 0. 结论速览

| 决策点 | 推荐 | 核心理由 |
| --- | --- | --- |
| 构建基线 | AGP 9.5.3 + Gradle 9.9.4 + JDK 25（AGP 最低 17）+ Kotlin 2.5.0 + Compose BOM 2026.12.00 | 均为当前稳定版；Compose 依赖要求 compileSdk ≥ 37.1、AGP ≥ 9.2.0 |
| SDK | compileSdk 37（本机 37.2），targetSdk 37，**minSdk 28** | API 28 起 `ImageDecoder`、硬件位图、HEIF 8-bit 解码、通知渠道全部原生可用，省掉 `BitmapFactory` 双路径；主流 Android 版本机均覆盖 |
| 导入 | `androidx.activity:activity-ktx:1.13.1` 的 `PickMultipleVisualMedia`，**分批追加**到 1000 张，按 `MediaStore.getPickImagesMaxLimit()` 取批大小，URI 去重并持久化授权 | stable；Photo Picker 为系统级隐私安全选图；单批上限由系统决定，不能假设一次可选 1000 张 |
| 内嵌连续选图 | `androidx.photopicker:photopicker-embedded-*:1.0.0-beta01` **仅列为后续增强**，不作 MVP 唯一路径 | 连续多选体验好，但库仍为 beta，且需 Android 14 (API 34)+SDK Extensions 15 |
| 列表缩略图 | Coil 3.7.0（`coil-compose`）+ `LazyVerticalGrid` | 默认硬件位图（API 26+）、按目标尺寸采样、随 composition 生命周期取消、内存/磁盘缓存可调 |
| 工作瓦片 / 导出解码 | 自研薄层：`ImageDecoder.decodeBitmap` + `OnHeaderDecodedListener` 按目标像素设置 `setTargetSize`；预览用 `ALLOCATOR_HARDWARE`，导出用软件位图 | 1000 张不能驻留全分辨率图；解码目标=最终显示/绘制像素，瓦片是唯一可控的内存闸门 |
| 预览渲染 | Compose `Canvas` / `DrawScope.drawImage`，按视口只画可见单元 | 1000 个单元用 Canvas 单节点绘制，避免 1000 个 heavyweight composable |
| 导出渲染 | 与预览**共用同一套单元绘制逻辑**，目标是 `android.graphics.Canvas` + 单个软件 `ARGB_8888` Bitmap；默认上限 4096×4096（64 MiB），按设备内存类降级到 3072 / 2048 | 硬件位图不能修改、不能作为软件导出源；单张输出位图是峰值内存主项，必须封顶并自适应 |
| 导出并发模型 | 协程 1.11.0；解码并行度 2–4（`limitedParallelism`）；导出任务交 WorkManager 2.12.0 `CoroutineWorker`，进度用 `setProgress` + `WorkInfo` Flow | 后台/进程被杀可续；普通 Worker 10 分钟上限，超长导出需前台服务或分块续跑 |
| 内存原则 | **永不**同时持有 1000 张全分辨率位图，也**不**默认常驻 1000 张 256px 瓦片；预览按视口懒解码 + 有界 LRU，导出逐格流式解码 + 小 LRU | 1000×128px 瓦片即 62.5 MiB，已超过官方屏幕图像缓存公式给出的约 19.8 MiB 上界 |

---

## 1. 版本与兼容性矩阵

| 组件 | 版本 | 状态 | 来源 / 备注 |
| --- | --- | --- | --- |
| Android Gradle Plugin | 9.5.3 | [基线] | 9.5.0 发布说明：最高 API 37、最低/默认 Gradle 9.6.0、Build Tools 36.0.0、最低 JDK 17、NDK 28.2；9.5.3 为补丁版 [官方] |
| Gradle | 9.9.4 | [基线] | ≥ AGP 9.5 要求的 9.6.0；实测可构建 |
| JDK（运行 Gradle） | 25.0.5+8 | [基线] | AGP 最低 17；实测 25 可用 |
| Kotlin | 2.5.0（2026-12-02 发布） | [官方][基线] | 当前最新稳定；2.5.20-Beta1 为预发布，不用 |
| Compose BOM | 2026.12.00 | [官方][基线] | BOM 映射页：Compose UI/Runtime/Animation 库版本 1.13.1；BOM 仅约束 Compose 组，Material3 等需另看映射 |
| compileSdk | 37（本机安装 android-37.2，API 37.2 / SDK Extension 24） | [基线] | Compose 库发布说明要求 app 传递升到 compileSdk 37.1；使用 Compose 最低 AGP 9.2.0 [官方] |
| targetSdk | 37 | [推断] | 新建应用取最新稳定目标；大屏方向/尺寸限制放宽、后台 FGS 新约束等均需按 targetSdk 37 行为验证 |
| minSdk | **28** | [推断] | 依据：[官方] load-bitmap 明确 API 28+ 用 `ImageDecoder` 取代两遍 `BitmapFactory`；硬件位图 API 26+；WorkManager 2.11+ 最低 23。选 28 可只保留一条解码路径。代价：放弃 Android 8.x（API 26–27） |
| Room | 2.8.5 | [基线] | KSP 2.3.16 [基线] |
| core-ktx / lifecycle / activity | 1.20.0 / 2.11.1 / 1.13.1 | [基线] | lifecycle 2.11.1 含 `collectAsStateWithLifecycle`；activity 1.13.x 提供 `PickVisualMedia` / `PickMultipleVisualMedia` 及 `isPhotoPickerAvailable(Context)` |
| Coil | 3.7.0 | [基线] | Coil 3 + `coil-compose`；BOM 不管 Coil，需显式版本 |
| kotlinx-coroutines | 1.11.0（2026-05-08） | [官方][基线] | 当前 latest（GitHub releases） |
| WorkManager | 2.12.0（2026-09-23 稳定） | [官方] | 发布页显示 2.12.0 stable；2.11.0 起 minSdk 23。"Important changes since 2.11.0" 正文未读取，见第 7 节 |
| photopicker | 1.0.0-beta01 | [官方] | 仅 beta；见 2.4 |

基线可行性（[基线]）：队长已在 `tmp/android-toolchain` 用上述工具链完成构建验证。依赖落地时，WorkManager 2.12.0 与上述矩阵的组合尚未见实测记录，首次接入需 `assembleDebug` + 真机/模拟器验证。

---

## 2. 导入：系统 Photo Picker + 分批追加

### 2.1 机制与官方事实 [官方]

- Photo Picker 有两种形态：**standard**（系统选图界面，通过 Activity Result 返回所选 URI）和 **embedded**（直接嵌入应用 UI，通过 SurfaceView 承载）。
- Android 官方文档（standard 页）明确建议：优先使用 Jetpack 库 `androidx.photopicker` 与 `androidx.activity`，而不是直接调用平台 API；standard 场景继续使用 `PickVisualMedia` / `PickMultipleVisualMedia`。
- 可用性：Android 11 (API 30)+ 由系统内置；API 19–29 通过 Google Play 系统更新回传（backport，取决于设备是否有 Play 系统组件）；`PickVisualMedia` 在不可用时会回退到 `ACTION_OPEN_DOCUMENT`。
- 默认隐私：不授予广泛媒体权限，仅授权用户选中的项；位置 EXIF 默认隐去；如需位置，API 37.1 + SDK Extension 23 才支持显式 opt-in（本应用不需要位置，不开启）。
- 数量上限：多选上限由系统按设备决定，官方示例调用 `MediaStore.getPickImagesMaxLimit()`；在回退 `ACTION_OPEN_DOCUMENT` 或无法使用 picker 时最大选择数会被忽略，**应用层必须自己截断**。
  - [未核实/第三方线索] 搜索引擎收录的 AOSP `MediaProvider` 旧快照中有 `PICK_IMAGES_MAX_LIMIT = 100`，未直接打开源码确认，运行时应以实测和 `getPickImagesMaxLimit()` 为准。若该值为 100，1000 张需至少 10 个批次。

### 2.2 1000 张照片的分批策略（推荐）

1. 永久选择器：`ActivityResultContracts.PickMultipleVisualMedia(maxItems)`，**动态构造**为 `min(剩余名额, 实测 getPickImagesMaxLimit())`（正常 ≥1）。
2. 一次选批次返回后：逐个校验 → 去重 → 追加到项目；已选数量 `N` 与上限 1000 展示；剩余 0 时禁用添加并提示。
3. 去重键：优先 `MediaStore` id/`content://media/...` 规范化后的 URI；对同一文档通过 `OpenableColumns.SIZE`、`DISPLAY_NAME`、可选 `DocumentsContract.getDocumentId` 做辅助判重（不同 URI 指向同内容不强制合并，避免误删）。
4. 支持"追加更多 / 移除 / 清空重选"；分批是常态，界面必须能表达"已选 437 / 1000，可继续添加剩余 563"。
5. 每次返回后只做轻量元数据入库（URI、名称、大小、添加顺序），缩略图懒加载；不要在选择回调里同步解码 1000 张。

伪代码（契约参数为示例，接口名以 activity 1.13.1 为准）：

```kotlin
val remaining = MAX_PHOTOS - selectedCount
val limit = minOf(remaining, MediaStore.getPickImagesMaxLimit())
val launcher = rememberLauncherForActivityResult(
    ActivityResultContracts.PickMultipleVisualMedia(limit)
) { uris ->
    viewModel.appendPhotos(uris) // 截断到剩余名额、去重、持久化权限、入 Room
}
launcher.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
```

注意：`PickMultipleVisualMedia` 的最大值是构造参数，需要随剩余名额变化时应在剩余数变化时重建 launcher，或在回调里再做一次截断（更稳妥，二者都做）。`PickVisualMedia.ImageOnly` 限制图片类型，可避免视频混入。

### 2.3 URI 授权与生命周期 [官方]

- Photo Picker 返回的 URI 读取权限随结果授予；要跨进程重启/离线重开项目仍可读，必须对每个 URI 调用 `ContentResolver.takePersistableUriPermission(uri, flags)`（`PickMultipleVisualMedia` 结果带可持久化标志）。
- 单应用持久化 URI 授权上限为 **5000** 条（系统常量，Android 10 起长期如此）。1000 张上限留有充足余量，但"清空重选/删除项目"时应 `releasePersistableUriPermission` 回收，否则用户长期反复选图会耗尽配额。
- 读取失败（文件被删除/移动/云端未下载/权限被撤销）必须按项隔离：`SecurityException`、`IOException`、`FileNotFoundException` 只让该项进入"不可用"占位，不使整批导入回滚。
- 本应用纯本地：导出结果写应用私有目录或通过 MediaStore 写入相册，不发起网络；Cloud Media Provider 提供的云端 URI 由系统按需下载，失败按上条处理。

### 2.4 embedded picker（后续增强，不作 MVP）[官方]

- 文档（embedded 页）：直接把 picker 嵌进应用 UI，用 SurfaceView + `setChildSurfacePackage` 渲染；用户可连续选择/取消选择，activity 保持 resumed；安全模型与 standard 相同，只授权所选 items。
- 依赖：`photopicker-embedded-compose:1.0.0-beta01`（Compose 推荐）或 `photopicker-embedded:1.0.0-beta01`。
- 兼容性前提：**Android 14 (API 34) + SDK Extensions 15 及以上**；不满足的设备必须回退 standard / backported picker，需要双路径 UI。
- 回调：`EmbeddedPhotoPickerStateChangeListener` 的 `onSessionOpened` / `onSessionError` / `onUriPermissionGranted` / `onUriPermissionRevoked` / `onSelectionComplete`；有序选择编号徽标 API 36+（API 34+SDK Ext 15 有回退路径）。
- 发布状态：photopicker 最新更新 2026-12-02，**无 stable、无 RC、最新 beta01**。1.0.0-beta01 仅把 `EmbeddedPhotoPicker` 等从 experimental 提升为 stable API；库整体仍是 beta。
- 结论：连续点选 1000 张确实是 embedded 的强项，但 beta + Android 14+/SDK Ext 15 约束使其适合作为后续"高速连续选图"开关；MVP 用分批 standard picker，保证所有目标机型一致可用。

### 2.5 支持格式与方向 [官方]

官方媒体格式支持页：

| 格式 | 解码支持 | 备注 |
| --- | --- | --- |
| JPEG / PNG / GIF / WebP | 长期支持 | WebP 解码 API 4.0+；无损 WebP API 10+；透明 API 4.2.1+。动图按静态首帧处理（仅接入静态解码路径） |
| HEIF | **Android 9 (API 28)+ 解码，但设备可选**；8-bit 用 `ImageDecoder.isMimeTypeSupported("image/heif")` 检查；10-bit 需可选 HEVC Main10 | 编码能力（Android 10+ 的 HeifWriter/MediaCodec）与解码无关，本应用不依赖 |
| AVIF | **Android 12 (API 31)+**；8-bit 支持，10-bit 可选（`isMimeTypeSupported("image/avif")`） | 在 minSdk 28 的 API 28–30 设备上通常不可解码 → 必须优雅降级 |
| 10-bit / HDR（HEIC gain map、Ultra HDR） | 可解码，但 10-bit 路径需可选硬件/格式支持 | MVP 明确不支持 HDR 渲染：统一转 8-bit SDR；RGBA_F16（8 B/px）仅用于 HDR 场景，不采用（官方内存指南） |

- `ImageDecoder` 支持 PNG/JPEG/WEBP/GIF/HEIF；`ImageDecoder` 实例由系统创建，`OnHeaderDecodedListener` 中可读取 `ImageInfo` 后设置 `setTargetSize`、`allocator` 等。
- EXIF Orientation：Coil 与 `ImageDecoder` 均需按"方向正确"验收（[未核实] 本次未逐字读取"自动旋转"条款），验收用例包含 Orientation=3/6/8 的 JPEG，要求预览与导出方向一致、不出现拉伸/黑边。Photo Picker 隐藏的是位置等敏感 EXIF，不应假设其他 EXIF 一定保留。
- 不支持项策略：格式不支持或解码失败 → 该项显示统一"不可解码"占位，可被替换/移除；导出时用占位格并在完成摘要报告 `skippedCount`，不静默丢弃，也不因单张失败中断整次导出。

---

## 3. 解码与内存预算

### 3.1 为什么不能持有全分辨率图 [推断，基于字节计算]

ARGB_8888 = 4 B/px：

| 位图 | 单张字节 | 1000 张合计 |
| --- | ---: | ---: |
| 4000×3000（12MP）全分辨率 | 48,000,000 B ≈ 45.8 MiB | ≈ 45.8 GiB |
| 8000×6000（48MP） | 192,000,000 B ≈ 183.1 MiB | ≈ 183 GiB |
| 256×256 瓦片 | 262,144 B = 256 KiB | 262,144,000 B ≈ 250 MiB |
| 192×192 | 147,456 B = 144 KiB | ≈ 140.6 MiB |
| 128×128 | 65,536 B = 64 KiB | ≈ 62.5 MiB |
| 96×96 | 36,864 B = 36 KiB | ≈ 35.2 MiB |
| 64×64 | 16,384 B = 16 KiB | ≈ 15.6 MiB |
| 4096×4096 输出 | 67,108,864 B = 64 MiB | — |
| 3072×3072 输出 | 37,748,736 B = 36 MiB | — |
| 6144×6144 输出 | 150,994,944 B = 144 MiB | — |
| 8192×8192 输出 | 268,435,456 B = 256 MiB | — |

结论：哪怕只留"小瓦片"，1000 张也进入几十到几百 MiB 量级；单张 48MP 原图就接近低内存设备的整堆。**内存上限必须来自"同时解码多少、每张解码到多大"，而不是来自原图数量。**

### 3.2 三级解码管线

| 层级 | 用途 | 实现 | 驻留策略 |
| --- | --- | --- | --- |
| L1 列表缩略图 | 选图网格/已选列表 | Coil 3.7.0 `AsyncImage`/`ImageRequest`，按控件尺寸请求，交叉淡入关闭；默认硬件位图（Coil 在 API 26+ 默认启用硬件位图 [官方]） | Coil memory cache + disk cache；`LazyVerticalGrid` 只保留可见项请求，离开 composition 自动取消 |
| L2 工作瓦片（预览） | 拼贴/马赛克的单元内容 | Coil 或自研 `TileProvider`：`ImageDecoder` + `setTargetSize` + `ALLOCATOR_HARDWARE`（失败回退软件）+ 有界 `LruCache<PhotoId, Bitmap>` | **仅缓存可见 + 少量预取**；目标像素 = 单元在屏幕上的物理像素 × 当前缩放，上限封顶（如 256/384px） |
| L3 导出解码 | 最终输出逐格绘制 | 自研：`ImageDecoder` + `setTargetSize`（目标=该照片在导出画布上的最大占位像素）+ **软件位图**；小 LRU（如 8–16 张）复用 | 顺序流式：解码 → 画入输出 Canvas → 释放；绝不复用 L2 硬件位图做软件绘制 |

要点：

- L1 与 L2 职责分开：Coil 负责列表缩略图的加载、缓存、取消；L2 需要确定的像素内容与可控的字节预算，用自研薄层（也可配置 Coil 的自定义 Fetcher，但 MVP 薄层更直接）。不要把 Coil memory cache 当作 1000 张工作瓦片的存储。
- `ImageDecoder.setTargetSize(w, h)` 在 `onHeaderDecoded` 中设置，使解码器直接按目标尺寸输出，避免"先解全图再缩放"的峰值；官方 load-bitmap 示例即是按容器尺寸计算 scale 并 `setTargetSize`。
- `ImageDecoder` 返回的位图配置：MVP 统一 `ARGB_8888`（软件导出必需），预览可用 `ALLOCATOR_HARDWARE`；不使用 `RGBA_F16`（8 B/px，仅 HDR）、不全局 `RGB_565`（官方：易色带，且广色域转换时可能产生 4 B/px 临时缓冲、降低 bitmap pool 命中；只适用于确认不透明的表面）。
- 动图（GIF/WebP animation）、HEIF/AVIF 由同一 `ImageDecoder` 入口处理；`decodeBitmap` 只走静态路径（动图取静态首帧的行为需实测确认，若不可靠则用 `decodeDrawable` 判断并仅取首帧）。

### 3.3 缓存预算：用官方公式，不拍脑袋 [官方 + 推断计算]

Android 官方内存指南给出的自适应缓存上界：

```
cache_bytes = state_multiplier × min(2 × window_width × window_height × 4, 0.20 × memory_class_bytes)
state_multiplier: 前台/正常 1.0，后台/内存压力 0.5 等
```

以 1080×2400、`memoryClass = 256 MiB` 为例 [推断计算]：

- 屏幕项：2 × 1080 × 2400 × 4 = 20,736,000 B ≈ 19.8 MiB
- 堆比例项：0.20 × 256 MiB = 51.2 MiB
- 取小 → **约 19.8 MiB**。该预算能装：64px 瓦片 ≈ 1280 张；96px ≈ 569 张；128px ≈ 320 张；160px ≈ 204 张；256px ≈ 80 张。

这意味着：即便按官方缓存上界，也放不下"1000 张 × 128px"（62.5 MiB）。所以：

- **预览**：按视口只加载可见单元（1000 格全览时约几十到百余格可见/预取，取 96px 瓦片约 3–9 MiB；放大后可见格更少但单格更大）。
- **可选整批常驻**（仅在需要"任意时刻零等待重绘"时）：把瓦片边长自适应压到预算内，公式见 3.4；或者接受从磁盘缓存/原图按需重解。
- 实现上以 `ActivityManager.getMemoryClass()` 与 `Runtime.getRuntime().maxMemory()` 读取设备真实值，不写死设备档位；`onTrimMemory(TRIM_MEMORY_RUNNING_LOW/MODERATE)` 时收缩瓦片缓存。注意官方提示：`TRIM_MEMORY_BACKGROUND` 在应用处于前台服务运行期间不会回调，不能作为唯一回收信号。

### 3.4 自适应瓦片边长（可选整批缓存的保底）[推断]

```
budget_bytes = state_multiplier × min(2 × w × h × 4, 0.20 × memoryClass_bytes)
edge_px = floor(clamp(sqrt(budget_bytes / (4 × N)), 48, 256))
```

N=1000、budget=19.8 MiB 时：sqrt(20,736,000 / 4000) ≈ 72 px → 取 64px（16 KiB/张，合计 15.6 MiB，安全落在预算内）；若设备 memoryClass 更大或只缓存部分，可到 96/128px。屏幕全览（1080px 宽、32×32 网格）时单元物理像素约 93px，64px 略软；因此**首选方案仍是视口懒解码到 96–128px**，而不是为"整批常驻"牺牲清晰度。

> 若产品形态是"少量大图拼贴"（1000 张中每张显示尺寸不同、最大格可能占输出 1/3），则按槽位计算解码目标：槽位像素 = 槽位尺寸（vp）× density × 当前缩放（预览），或槽位在导出画布中的像素（导出）。不是所有图都需要同一目标尺寸。

### 3.5 硬件位图 vs 软件位图 [官方]

| 维度 | `Bitmap.Config.HARDWARE` / `ALLOCATOR_HARDWARE` | 软件 `ARGB_8888` / `ALLOCATOR_SOFTWARE` |
| --- | --- | --- |
| 像素位置 | Graphics memory（DMABuf），不占 Java/native heap（官方 load-bitmap 示例注释；Android vitals 的 bitmap memory 仍会计入并应按容器尺寸缩放） | Native heap / 堆内，计入内存预算；bitmap 像素是官方内存指南点名的头号内存消耗 |
| 绘制 | GPU 绘制极快；可被硬件加速的 View/Compose/`android.graphics.Canvas`（硬件加速）绘制 | 硬件/软件 Canvas 都能画 |
| 可变性/回读 | 不可变；`getPixel` 等 CPU 回读极慢；需缩放/裁剪时用 `Canvas` 或以源重新解码 | 可修改、可 `compress`、可作为导出目标 |
| 本应用定位 | **仅 L1/L2 预览缩略图**；用 `isMutableRequired=false`，圆角/裁剪交给 Compose `Modifier.clip`，不做 CPU 像素变换 | **L3 导出输出位图与导出解码中间图**；须用软件位图并按 `memoryClass` 控制峰值 |

风险：硬件位图不吃 Java 堆，不代表"免费"。1000 张硬件位图仍占 GPU/graphics 内存并计入 Android vitals；[未核实] 低端 GPU 驱动对大量硬件位图分配的行为需真机压测。因此 L2 仍必须是有界缓存，不能因为"不占堆"就常驻 1000 张。`ALLOCATOR_HARDWARE` 若在个别设备上分配失败，回退软件分配并让小 LRU 更紧。

### 3.6 Android 17 的新内存约束（与图片应用直接相关）[官方]

- **App memory limits（Android 17）**：Android 17 引入基于设备总 RAM 的应用内存限制，目的是处理内存泄漏与异常占用；超限时应用进程可能被杀死。Android 17 QPR2（API 37.2）起可通过 `ApplicationExitInfo.getReason() == REASON_MEMORY_LIMITER`（17）识别此类退出。公开文档未给出具体 RAM 阈值，不能按"Java 堆没满就安全"设计；大图解码峰值与硬件位图占用都要纳入实测。
- 文档给出可测试开关：`adb shell am memory-limiter ignore <uid>|none|all`、`adb shell am memory-limiter manual <pid> <limit MB>|max|none`、`adb shell am memory-limiter status`。可用于验收时模拟收紧限制、验证导出降级与不崩溃。
- **App memory budgets（API 37.2 新能力，可选）**：AGP 9.5.0+、compileSdk 37 + `minorApiLevel = 2` 可在 release 构建声明 `<memory-budget>` / `MemoryBudgetManager`；文档说明它是"软限制"，不直接杀进程，而是回收冷页/swap 等；`maxMb` 建议取基线之上 10–20%。这是全应用级调优选项，**不纳入 MVP 必经路径**，待应用有稳定内存基线后再评估。
- targetSdk 37 的其他行为：大屏（sw ≥ 600dp）不再遵从应用的方向/尺寸/宽高比限制，界面必须能在大屏横竖屏下正确重排与重绘预览；RemoteViews 位图上限（6×w×h 字节）只影响 widget，与本应用图片管线无关（widget 才考虑 RGB_565）。

---

## 4. 渲染与导出

### 4.1 预览：Compose Canvas [官方]

- 官方 Graphics 概览：`Modifier.drawBehind` / `drawWithContent` / `drawWithCache` 可拿到 `DrawScope`；`Canvas` 内用 `drawImage(ImageBitmap, ...)`；需要原生 Canvas 时 `drawIntoCanvas { canvas -> ... }`（`canvas.nativeCanvas` 即 `android.graphics.Canvas`）；`drawWithCache` 用于在尺寸变化前缓存昂贵对象。
- 推荐：
  - 外层 `LazyVerticalGrid`（导入/选择区）用 Coil 缩略图；
  - 编辑/预览区用**单个 Compose `Canvas`**，在 `DrawScope` 内遍历布局模型，只绘制与视口相交的单元；每个单元用 `clipRect` + 变换矩阵 + `drawImage`。
  - 单元内容由 L2 `TileProvider` 提供；未就绪时画低清占位/纯色，加载完成后触发重绘。不要为每个单元建一个 composable + 一个大 Bitmap 状态。
  - 缩放/平移只改绘制变换；当缩放级别导致需要更高像素时，以去抖方式重新计算可见单元的 target size 并请求 L2（同一 `PhotoId` 可有多档尺寸缓存，档位取整如 96/192/384，避免频率抖动）。加载中保留旧档位位图放大显示（渐进清晰）。

### 4.2 导出：一个输出位图 + 流式逐格 [推断，基于官方 Canvas/位图/编码能力]

1. 解析导出参数：输出宽高（正方形或按模板比例），默认最长边 4096。按设备内存类选定档位：例如尝试 4096（64 MiB）→ 若可用内存余量/设备档位不足则 3072（36 MiB）或 2048（16 MiB）；用户选择更高（如 6144=144 MiB）需显式风险提示并在低档设备直接禁用。MVP 不提供 8192（256 MiB 单张输出即不可接受）。
2. 创建单个软件 `Bitmap.createBitmap(outW, outH, ARGB_8888)`，`android.graphics.Canvas(output)`，先铺背景。
3. 按绘制顺序（背景 → 底层大图 → 上层单元 → 边框/遮罩）遍历布局：
   - 为每个出现位置计算目标解码像素 `tw × th`（按导出画布像素，cover/contain 取实际绘制需求，`setTargetSize` 直接产出接近最终尺寸的位图，绘制时尽量 1:1 或仅做小比例缩放）；
   - 若源尚未在导出小 LRU 中：`ImageDecoder.decodeBitmap(ImageDecoder.createSource(contentResolver, uri)) { decoder, info, _ -> decoder.allocator = ALLOCATOR_SOFTWARE; decoder.setTargetSize(...); ... }`（若需兼顾内存可另设 `setMemorySizePolicy(MEMORY_POLICY_LOW_RAM)`，但会牺牲画质，仅在低内存档试验）；
   - 以 `Canvas.drawBitmap(src, srcRect, dstRect, paint)` 绘制（cover 裁剪用 `srcRect`，`Paint` 关闭不必要抗锯齿/滤镜按质量要求）；
   - 同一源在一张导出里可能被多次使用（重复纹理/图案），小 LRU 命中即复用；若解码后的 `info.size` 与原始宽高比用于裁剪，需按方向处理后的尺寸计算（验收覆盖 EXIF 旋转）。
4. 每完成一行/一批单元，更新进度（已处理/总数），并协作式检查取消。
5. 编码：`output.compress(Bitmap.CompressFormat.JPEG, quality, outStream)`（默认 JPEG 92；可选 PNG 无损、WebP 有损/无损均通过 `Bitmap.compress`，无需 HeifWriter/MediaCodec）。编码本身是另一段耗时与临时内存开销，进度状态切为"编码中"。
6. 写入与清理：先写临时文件，成功后再原子改名/发布；失败或取消删除临时文件与输出位图。最终发布到相册（MediaStore）或分享的细节在实现阶段按 Scoped Storage 核实。
7. 释放：`output.recycle()`（不再使用后）、清空导出 LRU、关闭流。

**峰值内存模型（[推断]）**：`Peak ≈ 输出位图（64 MiB @4096²）+ 导出解码 LRU（如 8×256²×4 ≈ 2 MiB，或 16×128²×4 ≈ 1 MiB）+ 编码器临时缓冲（未精确核实，量级数 MiB–数十 MiB）+ 应用基线`。在 256 MiB heap class 设备上，4096² 导出有 OOM/触发 Android 17 内存限制风险，必须真机验证；3072²（36 MiB）和 2048²（16 MiB）是安全退路。**不要**为了省解码内存而把硬件位图画进软件 Canvas——不支持；也**不要**把输出位图改成 `RGB_565`（官方明确不推荐用于照片，色带）。

**导出与预览一致性**：把"单元 → 源裁剪矩形 + 目标矩形 + 变换 + 圆角/边框"抽成与位图来源无关的绘制指令列表，预览（Compose `DrawScope`/`nativeCanvas`，硬件位图或软件位图）与导出（软件 Canvas，软件位图）复用同一套指令生成与 `Canvas` 绘制函数。验收：同参数下预览与导出在尺寸归一后结构、裁剪、方向一致，允许分辨率差异。

**为什么不用 Compose 离屏渲染导出**：Compose 没有稳定的"把任意 composable 直接渲染成任意尺寸位图"的公开 API；`GraphicsLayer.toImageBitmap()` 受屏幕尺寸与硬件限制，且大位图风险高。导出直接用 `android.graphics.Canvas` 是确定、可测、可离屏的路径。

### 4.3 BitmapRegionDecoder 的定位 [官方]

- 适用于单张**超大图**的区域解码/放大查看（`decodeRegion(Rect, BitmapFactory.Options)` 可重复调用；API 31+ 支持 `newInstance(String|ParcelFileDescriptor|InputStream)` 且限 JPEG/PNG/WebP/HEIF/AVIF；旧 `isShareable` 重载 31 起弃用；硬件位图不能 `inMutable`，不支持 `inPurgeable`）。
- **不用它做 1000 张缩略图**：每次仍需打开文件、解析头部、多次调用；整图缩小用 `ImageDecoder.setTargetSize` 一步到位。若未来做"单张大图细节检查器"，可再评估按 tile 的 `BitmapRegionDecoder` 或直接高分辨率重解码。

---

## 5. 并发、取消、恢复

### 5.1 协程与解码并行 [官方指南 + 推断]

- 结构化并发：导入（读元数据/登记）、L2 瓦片加载、导出各自绑定生命周期；UI 用 `StateFlow` + `collectAsStateWithLifecycle`。用户移除照片/离开预览时取消对应加载 job。
- 解码并行度：不要为 1000 张各起一个无界协程。官方内存指南示例用 `Dispatchers.IO.limitedParallelism(2)` 限制并行解码；本应用建议解码并行度 **2–4**（`Dispatchers.Default.limitedParallelism(n)` 或 `Dispatchers.IO.limitedParallelism(n)`，`n` 可按 CPU 核数/设备档位在 2–4 内取），高分辨率解码可能同时占用硬件解码器与大量 native 内存，并行过高反而触发内存峰值与调度抖动。导入前的元数据查询/权限登记是 I/O 密集，可用 4–8 并行。
- **取消粒度**：`ImageDecoder.decodeBitmap` 是阻塞调用，不接收 `CancellationSignal`；协程取消只能在两次解码之间通过 `ensureActive()`/`isActive` 生效，在途解码会跑完再丢弃（[未核实] 从另一线程 `close()` 能否中断解码未在文档中确认，不依赖）。因此"取消"的语义定为：**停止调度新项，在 1 个在途解码内完成收尾**；低并行度（2）让收尾时间有界。单张解码耗时随分辨率/编码（HEIF、48MP）增大，验收用真实样本测量收尾延迟。
- `ContentResolver.loadThumbnail(uri, Size, CancellationSignal)`（API 29+）可取消，但只适合单张快速预览/作为备选，[未核实] 其方向处理、质量与对云端 URI 的行为；不作为千图主路径。
- 错误隔离：每项解码在 `try/catch` 内映射为 `DecodeError(Unsupported/Corrupt/PermissionRevoked/OutOfMemory)`；`OutOfMemoryError` 不作为常规控制流，但导出入口应捕获并触发降档重试或失败收尾。

### 5.2 导出任务：WorkManager 2.12.0 [官方]

已核实事实：

- WorkManager 2.12.0 为当前稳定版（2026-09-23）；2.11.0 起 minSdk 23。
- 常规 Worker 执行时长上限约 **10 分钟**；超时会被停止/取消。长任务可通过前台服务执行更久：`CoroutineWorker` + 挂起式 `setForeground()` 更新通知；targetSdk 34+ 必须声明 `foregroundServiceType`，并在 manifest 中通过 `tools:node="merge"` 在 `androidx.work.impl.foreground.SystemForegroundService` 上合并类型；需要对应 FGS 权限。
- Expedited work：`setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST | DROP_WORK_REQUEST)`；配额基于 App Standby Buckets 滚动窗口，只在应用处于后台时受限（前台不受配额限制）；Android 12 以下兼容实现走前台服务，需要 `getForegroundInfo`/`getForegroundInfoAsync` 提供通知信息；expedited job 被重调度后降级为普通 job。
- `setForegroundAsync`/`setForeground` 在系统不允许启动 FGS 时可能失败（`ForegroundServiceStartNotAllowedException`/`IllegalStateException`），官方建议捕获处理。2.7.0 曾用 `setExpedited` 替代二者，后续版本 `setForegroundAsync` 恢复为可用且官方推荐"能 expedited 就 expedited，否则 setForegroundAsync"。
- 进度：`setProgress(workDataOf(...))`，通过 `getWorkInfoByIdFlow`/`observe` 获得 `WorkInfo.progress`。
- 约束：`setExpedited` 不允许与 `setConstraints` 等其他排队策略混用（按 API 文档约束，接入时核对）；导出不需要网络约束。可选 `setRequiresBatteryNotLow(true)` 避免低电量导出，按产品决定。
- [未核实] 2.12.0 相对 2.11.0 的变更正文、以及 `setForeground` 触发的 FGS 类型选择与 Android 14+/15+ 各版本前置条件（如 `dataSync` 与 `mediaProcessing` 的适用条件、时长限制）尚未逐条核对；实现前须查 WorkManager 2.12.0 发布说明与 FGS 类型文档。

推荐用法：

- **导出**：`OneTimeWorkRequestBuilder<ExportWorker>()` + `uniqueWork`（如 "export-<projectId>"，`ExistingWorkPolicy.KEEP` 或 `REPLACE` 视产品语义）入队；`ExportWorker : CoroutineWorker`，在 `doWork()` 中运行导出管线，`setProgress` 汇报阶段（解码/绘制/编码）与进度，`onStopped()`/协程取消时清理临时文件。
  - 典型 1000 张 → 4096² 导出预计远小于 10 分钟（见 7.2 估算），普通 Worker 足够；但为保证低端机/大尺寸不超时：可检测耗时，或直接对"超出预期时长"的场景设计**行级检查点续跑**（记录已完成行/已编码分块，失败重试只补未完成部分），或改前台服务（需补齐 manifest 类型、通知渠道、权限与 Android 12+ FGS 启动限制处理）。MVP 建议：**普通 Worker + 预估超时前主动失败并提示 + 分块检查点列为增强**；若首轮实测低端机接近 10 分钟，再升前台服务。
  - 应用在后台/进程被杀后 WorkManager 会按持久化任务重新调度；导出输出为临时文件 + 原子改名，避免半成品被当作成品。
- **不要**用 WorkManager 驱动高频缩略图加载或滚动预取（官方明确其用于可延迟、需保证执行的后台工作；高频短任务走协程/Coil）。
- **导入**：选图回调必须由前台 Activity 发起；把"URI 列表 → 去重 → 权限 → 入库"放在 ViewModel 协程即可（是前台交互）。若要做"大批量原图离线预处理/缩略图落盘"的保证型任务，可再评估 WorkManager，但非 MVP 必需。
- 可选加急：用户点"导出"后应用通常在前台，前台不受 expedited 配额限制；可对导出用 `setExpedited(RUN_AS_NON_EXPEDITED_WORK_REQUEST)` 缩短排队，但必须实现 `getForegroundInfo`。若觉得 FGS 兼容复杂，MVP 可先普通入队，实测后台/前台调度延迟再决定。

### 5.3 配置变更与进程死亡 [推断]

- 选中的 URI 列表、布局、导出参数放 ViewModel + 持久化（Room/DataStore）；`SavedStateHandle` 仅放轻量恢复句柄（如 projectId、picker 阶段），不放 1000 个 URI 大列表。
- 旋转/分屏/大屏重排不重建导入状态；L2 缓存与请求随新尺寸重新计算目标档位，旧缓存可复用低档位。
- 进程死亡后：导出由 WorkManager 恢复（唯一 work 名防重复）；导入结果已入库可恢复；纯预览缓存可丢弃重建。

---

## 6. 备选方案与不采用项

| 方案 | 结论 | 原因 |
| --- | --- | --- |
| 直接 `Intent`/平台 Photo Picker API | 不采用 | 官方建议优先 Jetpack `activity`/`photopicker` 库；直接 API 要自己处理版本/回退/结果解析 |
| 自定义 MediaStore 相册 + `READ_MEDIA_IMAGES` / Android 14 "Selected Photos Access" | 不作主路径 | 需要广泛媒体权限，体验与商店审核成本高；Android 14 部分授权（仅选中的照片）还要处理"重新选择"；官方 Photo Picker 无广泛权限、隐私默认更好。若未来需要"目录内全选"，再评估作为可选导入方式 |
| embedded Photo Picker 作为 MVP 唯一导入 | 不采用（列为增强） | 仅 `1.0.0-beta01`；需 Android 14+SDK Ext 15、不满足需回退双路径 |
| 一次性 `PickMultipleVisualMedia(1000)` | 不采用 | 数量上限由系统决定（线索显示约 100）；回退路径可能忽略最大值；不保证内存与结果大小 |
| 自建相册 + 缩略图数据库 + 直接解码原图列表 | 部分不采用 | 列表缩略图直接复用 Coil 的采样、缓存、取消与生命周期；仅工作瓦片/导出用自研薄层 |
| Glide | 不采用 | Compose 原生集成、与基线栈一致性、官方内存指南以 Coil 为例；Coil 3 已支持 KMP/Compose。无功能缺口驱动引入第二套图片框架 |
| 全量 1000 张全分辨率 / 256px 瓦片常驻 | 不采用 | 见 3.1/3.3 的字节计算，必然超预算 |
| 硬件位图做导出/修改 | 不采用 | 硬件位图不可变、CPU 回读极慢，不能修改或作为软件导出源；只用于 UI 绘制 |
| `RGB_565` 全局省内存 | 不采用 | 官方内存指南：易色带；广色域转换时可能产生 4 B/px 临时缓冲；只用于确认不透明的 RemoteViews 等；照片场景不用 |
| `RGBA_F16` | 不采用 | 8 B/px，仅 HDR 用途；MVP 不支持 HDR |
| `BitmapFactory` 两遍解码（inJustDecodeBounds + inSampleSize） | 不采用（minSdk 28 下无线程/路径必要） | API 28+ 官方推荐 `ImageDecoder`；两遍解码只适合更低 minSdk 或需要 `BitmapRegionDecoder` 的场景 |
| `BitmapRegionDecoder` 做千图瓦片 | 不采用 | 适合单张超大图区域解码；千图缩略用 `setTargetSize` |
| `RenderScript` / `ScriptIntrinsicBlur` | 不采用 | RenderScript API 31 起已废弃；模糊/调色如需实现另查新版方案（MVP 不含） |
| `ContentResolver.loadThumbnail` 作主路径 | 备选（MVP 不用） | API 29+ 有可取消信号是优点；但方向/质量/云端 URI 行为未核实，且无法控制目标画质到导出需求 |
| `ComposeView`/`GraphicsLayer` 离屏渲染导出 | 不采用 | 无稳定公开通用离屏 API；用 `android.graphics.Canvas` + 软件位图更确定 |
| 8192² 导出默认 | 不采用 | 单张输出 256 MiB，必然触碰堆/Android 17 限制；默认上限 4096²，按设备降档 |
| WorkManager 驱动缩略图滚动加载 | 不采用 | 高频短任务不适合；Coil/协程处理 |
| 用 `ExifInterface` 手工读方向后再自转 | 默认不采用 | 让 Coil/ImageDecoder 负责方向，先验收；仅在发现特定格式方向不正确时针对性补偿 |

---

## 7. 风险、待核实与实测计划

### 7.1 未核实项（必须在实现阶段验证）

1. **系统单批选图上限的确切数值**：以真机/模拟器 `MediaStore.getPickImagesMaxLimit()` 为准；AOSP 搜索快照显示 100，未直接读取源码。
2. **`getPickImagesMaxLimit()` 在 API 28–29 回退路径上的行为**：回退 `ACTION_OPEN_DOCUMENT` 时该值/最大选择数可能被忽略，必须由应用在回调里二次截断到 1000，并测试一次返回 >1000 URI 时的截断、性能与内存（Intent 结果很大时 Binder 事务限制？`ACTION_OPEN_DOCUMENT` 多选返回到 ClipData，数量极大时需实测；若受限，分批更小即可缓解）。
3. **Coil 3.7.0 的 EXIF 方向处理、HEIF/AVIF 设备解码、硬件位图失败回退** 的具体表现，用 Orientation=3/6/8、HEIF（若有样本）、损坏文件测试。
4. **`ImageDecoder.decodeBitmap` 对动图 GIF/WebP 的行为**（首帧还是异常），实测定夺；必要时改用 `decodeDrawable` 判型。
5. **WorkManager 2.12.0 相对 2.11.0 的变更** 与 2.12.0 在当前 AGP 9.5.3/Kotlin 2.5.0 下的实际可用性；`setForeground` 在 targetSdk 37 上的 FGS 类型/前置条件/权限；Android 15+ `mediaProcessing` 与 dataSync 的适用性。
6. **`CoroutineWorker` 默认调度器**（搜索片段称为 `Dispatchers.Default`，未打开参考页核实）；不依赖默认值，耗时循环显式切到限制并行度的 dispatcher 并测试。
7. **Photo Picker 回退到 `ACTION_OPEN_DOCUMENT` 后 `takePersistableUriPermission` 的 flag 与上限行为**，以及 `PickMultipleVisualMedia(limit)` 在动态剩余名额变化时的重建行为（activity 1.13.1 源码/实测）。
8. **云端/云端相册 URI**: Photo Picker 可返回 Cloud Media Provider 的云端项，首次读取可能触发下载、耗时与失败模式不同；纯本地应用应按项显示加载态/错误，不能假设 1000 张全部瞬时本地可读。
9. **Android 17 app memory limits 的具体阈值与图形内存是否计入** 未公开；用 `adb shell am memory-limiter manual ...` 与真机日志（`REASON_MEMORY_LIMITER`）压测导出峰值。
10. **图片编码峰值与临时内存**（`Bitmap.compress(JPEG/PNG)` 的 native 临时缓冲量级）未定量核实；通过 4096² 真机 profiler 实测。
11. **App memory budgets（API 37.2）** 的 DSL 细节、release-only 生效与 `maxMb` 调优不纳入 MVP，不在代码中预留未验证配置。
12. **minSdk 28 的取舍**：若产品要求覆盖 Android 8.x（API 26–27），需为 `ImageDecoder` 增加 `BitmapFactory` 回退路径并重测内存；当前建议不覆盖，等产品明确市场要求再评估。

### 7.2 性能预估（[推断]，非官方基准，仅用于设定首轮测试预期）

- 单张 12MP JPEG → 128px 瓦片：现代中端机约 5–30 ms（硬件解码器 + 缩放）；48MP/HEIF 明显更慢（可能 20–80 ms 或更高，取决于设备解码器）。1000 张串行约 5–30 s，并行 2–4 路理论降至约 2–10 s，受存储读取、解码器并发与内存带宽限制，实际需基准测试。
- 4096² JPEG 编码：约 0.5–3 s 量级（取决于 SoC/质量）；1000 格绘制开销相对解码很小。
- 因此 1000 张 → 4096² 导出总体在数十秒量级；低端机可能到 1–2 分钟。**首轮必须在参考中端机与低端机实测并据实校准验收阈值**；若低端机接近 10 分钟，启用前台服务/检查点或降低输出档位。
- 内存是硬约束、速度是体验目标：任何速度优化不得以常驻全量高位图换取。

---

## 8. 验收清单（建议纳入实现阶段质量验证）

内存/预算类为硬性；速度类阈值为建议初始值，首轮基准后由队长校准。

| ID | 验收项 | 方法 | 通过标准 |
| --- | --- | --- | --- |
| A1 | 1000 张分批导入 | 系统 picker 连续分批追加，每批上限取 `getPickImagesMaxLimit()`；含一次超限/重复选择 | 累计恰好 1000 张（第 1001 张被拒并提示）；重复 URI 不重复计数；取消某批不丢已选；每批后只做轻量入库，无 ANR |
| A2 | 回退兼容 | API 28/29 无 backport 的模拟器（或强制回退路径），一次返回超过剩余名额/超过 1000 的结果 | 自动回退可用；应用层截断到剩余名额；`takePersistableUriPermission` 成功；重启后仍可读；无崩溃 |
| A3 | 授权回收 | 清空/删除项目后检查持久化授权数 | 对应 URI 授权被释放，不随反复导入线性增长至 5000 上限 |
| A4 | 1000 张预览不 OOM | 选择 1000 张混合尺寸（含 48MP/HEIF 样本）滚动网格与拼贴预览并缩放；Android Studio Memory Profiler + `adb shell dumpsys meminfo <pkg>`；API 37.2 上用 `am memory-limiter manual <pid> <MB>` 加压 | 无 OOM/无 `REASON_MEMORY_LIMITER` 退出；瓦片缓存占用不超过运行时预算（3.3 公式）；硬件位图不常驻 1000 张；`onTrimMemory` 后缓存收缩 |
| A5 | 解码目标生效 | 在 ImageDecoder 监听器断言输出尺寸；对比原图与瓦片内存 | 输出位图尺寸等于 `setTargetSize` 目标（按比例适配，不超过目标）；不存在全分辨率中间位图驻留 |
| A6 | 预览/导出内存峰值 | 4096² 导出期间连续采样 meminfo/Profiler；低内存档强制降级 | 4096²：增量峰值目标 ≤ 约 110 MiB（64 MiB 输出 + 解码 LRU + 编码缓冲，估算）；超预算设备自动降到 3072/2048 并成功；任何档位均不 OOM/不被 memory limiter 杀 |
| A7 | 导出一致性与正确性 | 多模板 + 含 EXIF 3/6/8 方向、透明 PNG（转不透明背景）、竖横混合、重复使用同一照片；比对预览与导出 | 输出尺寸精确；每格照片对应正确、方向正确、裁剪符合 cover/contain 规则、无错位/漏格/拉伸；同一源多次出现复用正确；文件可被系统相册/解码器打开 |
| A8 | 导出格式/编码 | JPEG（默认质量）、PNG、WebP 各导出一次 | 编码成功、文件 MIME/扩展名正确、像素尺寸正确；JPEG 透明区域按背景色合成 |
| A9 | 不支持/损坏项隔离 | 混入损坏文件、权限被撤销 URI、无 HEIF/AVIF 解码能力的设备上选入 HEIF/AVIF | 导入不整批失败；预览显示占位；导出用占位并输出 `skippedCount`；无崩溃；不静默丢失计数 |
| A10 | 取消与收尾 | 导入中、缩略图加载中、导出中分别取消 | UI 立即响应；导出在 1 个在途解码 + 当前批检查后停止（实测并记录收尾 ms）；不再写入进度；临时文件/输出位图释放；状态为已取消；可立即重新发起 |
| A11 | 导出进度 | 观察 WorkInfo progress 与通知/UI | 进度单调不回退；区分解码/绘制/编码阶段；完成时 100% 且可打开结果 |
| A12 | 后台/进程死亡恢复 | 导出中 Home 键切后台；`adb shell am kill <pkg>`（需可杀后台进程的测试环境）或强制停止后重开；旋转屏幕 | 后台继续并按期完成；进程被杀后 WorkManager 重新调度并完成（或明确失败可重试），无半成品被当作成品；旋转/分屏不丢布局与进度、不重启已完成任务 |
| A13 | 大屏/旋转（targetSdk 37） | 平板/折叠屏/模拟器 sw≥600dp 横竖屏切换、分屏 | 布局重排正确、预览重绘无花屏/拉伸、可继续操作与导出；不依赖方向锁定 |
| A14 | 深色/主题/密度无关性 | 不同 density/字体缩放/深色模式 | 预览与导出一致（导出不依赖主题）；无硬编码 px 导致的错位 |
| A15 | 性能基准 | 参考中端机 + 低端机：1000 张本地 12MP JPEG 的首次入库、首屏可见、全部 1000 缩略图加载完成、4096² 导出总时长；记录解码并行度/缓存档位/峰值内存 | 记录基线并达标（建议初始目标：首屏 ≤ 1.5 s 可交互；1000 图 4096² 导出中端机 p95 ≤ 60 s；低端机不得触发 10 分钟 Worker 超时；具体数值首轮实测后校准） |
| A16 | 无网络也可用 | 飞行模式完成导入/预览/导出 | 全流程纯本地成功；无任何网络权限/调用（除系统 Photo Picker 的 Cloud Media Provider 由系统代理外，应用自身不发起网络） |

---

## 9. 主要来源（均为 2027-01-02 读取或检索）

官方文档与发布说明：

- AGP 9.5.0 发布说明（最高 API 37、Gradle/JDK/NDK 要求）：https://developer.android.com/build/releases/agp-9-5-0-release-notes
- AGP 发布节奏：https://developer.android.com/build/releases/gradle-plugin
- Compose BOM 版本映射：https://developer.android.com/develop/ui/compose/bom/bom-mapping
- Kotlin releases：https://github.com/JetBrains/kotlin/releases
- kotlinx.coroutines releases：https://github.com/Kotlin/kotlinx.coroutines/releases
- WorkManager 发布说明：https://developer.android.com/jetpack/androidx/releases/work
- WorkManager 入门/定义工作与 expedited：https://developer.android.com/topic/libraries/architecture/workmanager/getting-started
- WorkManager 长任务与前台服务：https://developer.android.com/develop/background-work/background-tasks/persistent/how-to/long-running
- ListenableWorker 参考：https://developer.android.com/reference/androidx/work/ListenableWorker
- Photo Picker 概览：https://developer.android.com/training/data-storage/shared/photo-picker
- Photo Picker（standard）：https://developer.android.com/training/data-storage/shared/photo-picker/standard
- Photo Picker（embedded）：https://developer.android.com/training/data-storage/shared/photo-picker/embedded
- photopicker 发布说明：https://developer.android.com/jetpack/androidx/releases/photopicker
- MediaStore 参考（`getPickImagesMaxLimit`）：https://developer.android.com/reference/android/provider/MediaStore
- 媒体格式支持：https://developer.android.com/media/platform/supported-formats
- `ImageDecoder` 参考：https://developer.android.com/reference/android/graphics/ImageDecoder
- 缩小加载位图（ImageDecoder + ALLOCATOR_HARDWARE）：https://developer.android.com/topic/performance/graphics/load-bitmap
- 位图内存指南：https://developer.android.com/topic/performance/memory/guide/bitmaps
- 应用内存管理与缓存公式：https://developer.android.com/topic/performance/memory/bitmaps
- `BitmapRegionDecoder` 参考：https://developer.android.com/reference/android/graphics/BitmapRegionDecoder
- Compose Graphics 概览：https://developer.android.com/develop/ui/compose/graphics/draw/overview
- Android 17 行为变更（所有应用）：https://developer.android.com/about/versions/17/behavior-changes-all
- Android 17 行为变更（targetSdk 37）：https://developer.android.com/about/versions/17/behavior-changes-17
- App memory budgets：https://developer.android.com/topic/performance/memory/budgets（2026 年页面）

仓库内工具链与基线：`tmp/android-toolchain/env.sh` 与队长实测记录（AGP 9.5.3 / Kotlin 2.5.0 / Compose BOM 2026.12.00 / Room 2.8.5 / core-ktx 1.20.0 / lifecycle 2.11.1 / activity 1.13.1 / Coil 3.7.0 / coroutines 1.11.0 / KSP 2.3.16）。

> 说明：搜索摘要（AOSP `PICK_IMAGES_MAX_LIMIT` 快照、`CoroutineWorker` 默认调度器等）未被当作一手来源；对应结论均标注"未核实"并给出验证方法。
