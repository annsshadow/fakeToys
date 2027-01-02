# 工程契约 v1.0（冻结）— 照片马赛克画布

- 日期：2027-01-02；状态：**t4 冻结**。本契约把[需求基线](requirements.md)与 [ADR](adr/2027-01-02-architecture-decisions.md)落成可直接执行的结构、版本、公共 API、数据模型、算法公式、导出格式、文件所有权与占位实现要求。
- 约束优先级：硬约束 H1–H8 ＞ 本契约 ＞ 各调研建议。冲突时以本契约 + ADR 为准；下游不得自行更改 `contract/`、构建版本、文件路径或表结构。
- 记号：`[t5]` 骨架/构建/清单/契约/占位、`[t6]` 存储与导入、`[t7]` 引擎/渲染/导出、`[t8]` UI、`[t9]` 验证。除非明确写「协调后可改」，文件由所列 owner 独占。

## 1. 仓库布局与所有权

```text
photomosaic/                                   # 新 Gradle 根工程（仓库根下）
├─ settings.gradle.kts                         [t5]
├─ build.gradle.kts                            [t5]
├─ gradle.properties                           [t5]
├─ gradle/libs.versions.toml                   [t5] 冻结版本目录
├─ gradle/wrapper/*（可选；若提交须锁 sha256）   [t5]
└─ app/
   ├─ build.gradle.kts                         [t5]
   ├─ proguard-rules.pro                       [t5]
   ├─ schemas/                                 [t6] Room 导出的 schema JSON（提交）
   └─ src/
      ├─ main/AndroidManifest.xml              [t5]
      ├─ main/res/xml/backup_rules.xml         [t5]
      ├─ main/res/xml/data_extraction_rules.xml[t5]
      ├─ main/res/xml/network_security_config.xml [t5]
      ├─ main/res/values/{strings,themes,colors}.xml  [t5] 基础键；t8 可加 UI 文案到 strings.xml（仅追加键）
      ├─ main/res/mipmap-*/ic_launcher*        [t5] 最简可用图标
      ├─ main/java/com/faketoys/photomosaic/
      │  ├─ PhotoMosaicApp.kt                  [t5] Application：持有 AppContainer，启动恢复调用
      │  ├─ MainActivity.kt                    [t5] 单 Activity，setContent { PhotoMosaicRoot(container) }
      │  ├─ contract/*.kt                      [t5] **冻结公共契约**（本文 §5）
      │  ├─ di/AppContainer.kt                 [t5] 手工 DI，构造签名冻结
      │  ├─ platform/AndroidDeviceProfileProvider.kt [t5]
      │  ├─ ui/PhotoMosaicRoot.kt              [t5 占位 → t8] @Composable fun PhotoMosaicRoot(container)
      │  ├─ ui/**（theme、screens、components、viewmodel） [t8]
      │  ├─ data/                              [t6]
      │  │  ├─ RoomProjectRepository.kt        [t6] 替换 t5 占位（类名/构造签名不变）
      │  │  ├─ PreferencesSettingsRepository.kt[t6]
      │  │  ├─ FileWorkingCopyStore.kt         [t6]
      │  │  ├─ DefaultImportCoordinator.kt     [t6]
      │  │  ├─ local/{ProjectEntity,PhotoEntity,PhotoDao,ProjectDao,PhotoMosaicDatabase}.kt [t6]
      │  │  └─ media/WorkingCopyEncoder.kt     [t6] ImageDecoder 解码/白底合成/JPEG 编码
      │  ├─ engine/                            [t7] **纯 Kotlin，无 android.*/androidx.* import**
      │  │  ├─ WallGridPlanner.kt
      │  │  ├─ MosaicGridPlanner.kt
      │  │  ├─ CropMath.kt
      │  │  ├─ ColorMath.kt
      │  │  ├─ MosaicMatcher.kt
      │  │  ├─ RenderPlanBuilder.kt
      │  │  └─ CacheBudget.kt
      │  ├─ media/                             [t7]
      │  │  ├─ DefaultPreviewTileProvider.kt
      │  │  ├─ ImageDecoderWorkCopyDecoder.kt  [t7] L3 软件解码
      │  │  └─ ByteLruCache.kt
      │  ├─ render/                            [t7]
      │  │  └─ AndroidCanvasPlanRenderer.kt    [t7] 把 RenderPlan 画到软件 Canvas（供导出）
      │  ├─ export/                            [t7]
      │  │  ├─ DefaultExportCoordinator.kt     [t7] 替换 t5 占位
      │  │  ├─ ExportJournal.kt
      │  │  ├─ ExportRenderer.kt               [t7] 流式逐格解码+绘制+LRU
      │  │  ├─ JpegEncoder.kt
      │  │  └─ GalleryPublisher.kt / DocumentPublisher.kt
      │  ├─ render/DefaultGenerationCoordinator.kt [t7] 生成编排器（ImageDecoder + 引擎；行为见 §8）
      ├─ test/java/com/faketoys/photomosaic/
      │  ├─ engine/**                         [t7] 网格/颜色/匹配/裁剪/预算单测
      │  ├─ data/**                           [t6] 导入规划/仓储/清理单测
      │  ├─ export/**                         [t7] 档位/导出状态机/journal 单测
      │  ├─ contract/**                       [t5] 策略表/契约常量单测
      │  └─ acceptance/**                     [t9] 验收级 JVM 测试
      └─ androidTest/**（可选，设备可用后）    [t9]
verification/                                  # 仓库根下静态门禁与报告 [t9]
├─ photomosaic_gates.py                        # [t9] XML/清单/依赖/源码/版本门禁
└─ reports/                                    # [t9] 机器可读结果（不含敏感值）
```

> 纯 Kotlin 边界：`engine/` 只放无 Android 依赖的算法与规划；依赖 `ImageDecoder` 的 `DefaultGenerationCoordinator` 放在 `render/`（包名 `com.faketoys.photomosaic.render` 或 `engine.runtime` 均可，但必须在 `verification` 的纯 Kotlin import 检查白名单之外）。本契约后文统称 `DefaultGenerationCoordinator`，构造签名见 §4.8。

**并行规则**：t5 完成后，t6 只改 `data/` 与 `app/schemas/`；t7 只改 `engine/`、`media/`、`render/`、`export/`；t8 只改 `ui/`（`PhotoMosaicRoot.kt` 起）与 `res/values/strings.xml` 追加键；t9 只写 `verification/`、`app/src/test/.../acceptance/` 及验收报告。发现契约缺口 → 报告队长，由队长协调 t5 改 `contract/` 并通知所有受影响方；禁止各自复制一份模型或修改他人文件。

## 2. 构建配置（[t5]）

### 2.1 Gradle 项目

- `settings.gradle.kts`：`pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }`；`dependencyResolutionManagement { repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS); repositories { google(); mavenCentral() } }`；`rootProject.name = "photomosaic"`；`include(":app")`。
- `build.gradle.kts`（根）：仅声明 `alias(libs.plugins.android.application) apply false`、`alias(libs.plugins.kotlin.compose) apply false`、`alias(libs.plugins.ksp) apply false`。
- 插件：`com.android.application` 9.5.3、`org.jetbrains.kotlin.plugin.compose` 2.5.0（Compose 编译器）、`com.google.devtools.ksp` 2.3.16。**不应用 `org.jetbrains.kotlin.android`**（AGP 9 内建 Kotlin 2.5.0；以队长探针实测配置为准，若探针日志显示不同，由 t5 记录并在 `app/build.gradle.kts` 注释说明，不得升级/降级版本）。
- `app/build.gradle.kts`：`namespace = "com.faketoys.photomosaic"`；`compileSdk = 37`；`defaultConfig { applicationId = "com.faketoys.photomosaic"; minSdk = 28; targetSdk = 37; versionCode = 1; versionName = "1.0.0" }`；`buildFeatures { compose = true }`；Java/Kotlin 编译目标 17（AGP 9 基线）；`compileOptions { isCoreLibraryDesugaringEnabled = false }`；`kotlin { jvmToolchain(17) }` 或 AGP 9 内建 Kotlin 等价 DSL；`ksp { arg("room.schemaLocation", "$projectDir/schemas") }`；`testOptions.unitTests.all { it.useJUnit() }`（可选）。不启用 minify/shrink（MVP 无混淆需求，`debuggable=false` 由 release 构建类型保证；release 不配置签名 → 本机产物为未签名 release APK，仅用于静态门禁；t9 门禁对未签名 APK 仍可用 `aapt2 dump`）。不使用任何 `debugImplementation` 进入 release。
- `gradle.properties`：`org.gradle.jvmargs=-Xmx2g -Dfile.encoding=UTF-8`、`android.useAndroidX=true`、`android.nonTransitiveRClass=true`、`kotlin.code.style=official`。是否启用 configuration cache 由 t5 依探针决定。
- 工具链：`source tmp/android-toolchain/env.sh` 后 `cd photomosaic && gradle --no-daemon :app:assembleDebug :app:testDebugUnitTest :app:lintDebug`。若生成 wrapper，`distributionUrl` 指向 Gradle 9.9.4 且写 `distributionSha256Sum`。

### 2.2 `gradle/libs.versions.toml`（冻结）

```toml
[versions]
agp = "9.5.3"
kotlin = "2.5.0"
ksp = "2.3.16"
composeBom = "2026.12.00"
coreKtx = "1.20.0"
lifecycle = "2.11.1"
activity = "1.13.1"
room = "2.8.5"
datastore = "1.3.0"
coil = "3.7.0"
coroutines = "1.11.0"
junit = "4.13.2"

[libraries]
androidx-compose-bom = { group = "androidx.compose", name = "compose-bom", version.ref = "composeBom" }
androidx-compose-ui = { group = "androidx.compose.ui", name = "ui" }
androidx-compose-ui-graphics = { group = "androidx.compose.ui", name = "ui-graphics" }
androidx-compose-foundation = { group = "androidx.compose.foundation", name = "foundation" }
androidx-compose-material3 = { group = "androidx.compose.material3", name = "material3" }
androidx-compose-ui-tooling-preview = { group = "androidx.compose.ui", name = "ui-tooling-preview" }
androidx-compose-ui-tooling = { group = "androidx.compose.ui", name = "ui-tooling" }
androidx-activity-compose = { group = "androidx.activity", name = "activity-compose", version.ref = "activity" }
androidx-lifecycle-runtime-compose = { group = "androidx.lifecycle", name = "lifecycle-runtime-compose", version.ref = "lifecycle" }
androidx-lifecycle-viewmodel-compose = { group = "androidx.lifecycle", name = "lifecycle-viewmodel-compose", version.ref = "lifecycle" }
androidx-core-ktx = { group = "androidx.core", name = "core-ktx", version.ref = "coreKtx" }
androidx-room-runtime = { group = "androidx.room", name = "room-runtime", version.ref = "room" }
androidx-room-ktx = { group = "androidx.room", name = "room-ktx", version.ref = "room" }
androidx-room-compiler = { group = "androidx.room", name = "room-compiler", version.ref = "room" }
androidx-datastore-preferences = { group = "androidx.datastore", name = "datastore-preferences", version.ref = "datastore" }
coil-compose = { group = "io.coil-kt.coil3", name = "coil-compose", version.ref = "coil" }
kotlinx-coroutines-android = { group = "org.jetbrains.kotlinx", name = "kotlinx-coroutines-android", version.ref = "coroutines" }
kotlinx-coroutines-test = { group = "org.jetbrains.kotlinx", name = "kotlinx-coroutines-test", version.ref = "coroutines" }
junit = { group = "junit", name = "junit", version.ref = "junit" }

[plugins]
android-application = { id = "com.android.application", version.ref = "agp" }
kotlin-compose = { id = "org.jetbrains.kotlin.plugin.compose", version.ref = "kotlin" }
ksp = { id = "com.google.devtools.ksp", version.ref = "ksp" }
```

`app/build.gradle.kts` 依赖（冻结；不得新增其它 `implementation`/`api`）：

```kotlin
plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.ksp)
}

android {
    namespace = "com.faketoys.photomosaic"
    compileSdk = 37
    defaultConfig {
        applicationId = "com.faketoys.photomosaic"
        minSdk = 28
        targetSdk = 37
        versionCode = 1
        versionName = "1.0.0"
    }
    buildFeatures { compose = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

ksp { arg("room.schemaLocation", "$projectDir/schemas") }

dependencies {
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.foundation)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.ui.tooling.preview)
    debugImplementation(libs.androidx.compose.ui.tooling)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.room.runtime)
    implementation(libs.androidx.room.ktx)
    ksp(libs.androidx.room.compiler)
    implementation(libs.androidx.datastore.preferences)
    implementation(libs.coil.compose)
    implementation(libs.kotlinx.coroutines.android)
    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)
}
```

> 不引入：`coil-network-*`、OkHttp/Ktor、WorkManager、Navigation Compose、security-crypto、ExifInterface（运行时）、GMS、任何遥测。Coil 只加载本地 `File`；`ImageLoader` 必须显式配置 `diskCache { directory = File(context.cacheDir, "image_cache") }`，且不注册网络 fetcher。Room 的 KSP 生成物（`ProbeDatabase_Impl` 类似物）由 `assembleDebug` 验证。

### 2.3 `AndroidManifest.xml`（冻结骨架）

```xml
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">

    <!-- 刻意不声明任何 uses-permission：无 INTERNET、无媒体/存储/位置/通知/唤醒权限。 -->

    <application
        android:name=".PhotoMosaicApp"
        android:allowBackup="false"
        android:fullBackupContent="@xml/backup_rules"
        android:dataExtractionRules="@xml/data_extraction_rules"
        android:hasFragileUserData="false"
        android:networkSecurityConfig="@xml/network_security_config"
        android:usesCleartextTraffic="false"
        android:debuggable="false"
        android:requestLegacyExternalStorage="false"
        android:label="@string/app_name"
        android:icon="@mipmap/ic_launcher"
        android:supportsRtl="true"
        android:theme="@style/Theme.PhotoMosaic">

        <activity
            android:name=".MainActivity"
            android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>

</manifest>
```

- 不添加任何 `<uses-permission>`、`<uses-permission-sdk-23>`、`<permission>`、`<service>`、`<receiver>`、`<provider>`、`<uses-library>`、`backupAgent`、`fullBackupOnly`。不设置 `screenOrientation`、`resizeableActivity`、`maxAspectRatio`。`Theme.PhotoMosaic` 由 t5 定义（`parent="@android:style/Theme.Material.Light.NoActionBar"` 即可，实际配色由 Compose 主题负责）。
- 若 AndroidX 合并出 `${applicationId}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`（`protectionLevel=signature`），t5 记录来源与声明库版本；除该自签名权限外不允许任何权限进入 allowlist。

### 2.4 三份 XML 资源（与 t2 一致，冻结）

`app/src/main/res/xml/backup_rules.xml`：

```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- Android 11 (API 30) and lower. Keep in sync with data_extraction_rules.xml. -->
<full-backup-content>
    <exclude domain="root" path="." />
    <exclude domain="file" path="." />
    <exclude domain="database" path="." />
    <exclude domain="sharedpref" path="." />
    <exclude domain="external" path="." />
    <exclude domain="device_root" path="." />
    <exclude domain="device_file" path="." />
    <exclude domain="device_database" path="." />
    <exclude domain="device_sharedpref" path="." />
</full-backup-content>
```

`app/src/main/res/xml/data_extraction_rules.xml`：

```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- Android 12+ backup / device-transfer / cross-platform-transfer rules. Everything is excluded. -->
<data-extraction-rules>

    <cloud-backup>
        <exclude domain="root" path="." />
        <exclude domain="file" path="." />
        <exclude domain="database" path="." />
        <exclude domain="sharedpref" path="." />
        <exclude domain="external" path="." />
        <exclude domain="device_root" path="." />
        <exclude domain="device_file" path="." />
        <exclude domain="device_database" path="." />
        <exclude domain="device_sharedpref" path="." />
    </cloud-backup>

    <device-transfer>
        <exclude domain="root" path="." />
        <exclude domain="file" path="." />
        <exclude domain="database" path="." />
        <exclude domain="sharedpref" path="." />
        <exclude domain="external" path="." />
        <exclude domain="device_root" path="." />
        <exclude domain="device_file" path="." />
        <exclude domain="device_database" path="." />
        <exclude domain="device_sharedpref" path="." />
    </device-transfer>

    <cross-platform-transfer platform="ios">
        <exclude domain="root" path="." />
        <exclude domain="file" path="." />
        <exclude domain="database" path="." />
        <exclude domain="sharedpref" path="." />
        <exclude domain="external" path="." />
        <exclude domain="device_root" path="." />
        <exclude domain="device_file" path="." />
        <exclude domain="device_database" path="." />
        <exclude domain="device_sharedpref" path="." />
    </cross-platform-transfer>

</data-extraction-rules>
```

`app/src/main/res/xml/network_security_config.xml`：

```xml
<?xml version="1.0" encoding="utf-8"?>
<network-security-config>
    <base-config cleartextTrafficPermitted="false" />
</network-security-config>
```

> 三份 XML 的语义、风险（`device-transfer` vs `device-to-device`、API 36.1 的 `cross-platform-transfer` 未实测）见 ADR-003；t9 的 `verification/photomosaic_gates.py` 必须解析源码与打包产物双重检查。

## 3. 包名与命名规范

- 包名/namespace/applicationId：`com.faketoys.photomosaic`。Debug 变体可加 `.debug` 后缀（由 t5 决定）；release 必须为 `com.faketoys.photomosaic`。
- 资源前缀：字符串 `app_name`（值 `照片马赛克`）。其余 UI 字符串由 t8 追加到 `res/values/strings.xml`，键以 `ui_` 开头；数据库/DataStore/文件名常量见 §7。
- ID：项目 `projectId = UUID.randomUUID().toString()`；照片 `photoId = UUID.randomUUID().toString()`。路径拼接前必须校验 ID 匹配 `^[0-9a-fA-F-]{1,64}$`，防止路径穿越。
- 时间：`clock: () -> Long` 毫秒；ID 生成器可注入以便测试。生产默认 `System.currentTimeMillis()` / `UUID.randomUUID()`。

## 4. 公共契约（`contract/`，[t5] 原样落盘，冻结）

以下代码是跨 owner 的编译契约。`[t5]` 拆成若干文件放入 `contract/` 包（建议 `Limits.kt`、`Models.kt`、`ProjectContracts.kt`、`GenerationContracts.kt`、`ExportContracts.kt`、`ExportTierPolicy.kt`）。除实现占位所需外不得改签名；注解/格式可由 t5 微调，但字段名、类型、默认值、枚举值、常量值不得变。

### 4.1 常量与枚举

```kotlin
package com.faketoys.photomosaic.contract

const val MAX_PHOTOS = 1000
const val MIN_MOSAIC_VALID_PHOTOS = 4          // 主图 + 至少 3 张素材
const val WORKING_COPY_MAX_EDGE_PX = 2048
const val WORKING_COPY_JPEG_QUALITY = 90
const val EXPORT_JPEG_QUALITY = 92
const val MAX_SOURCE_PIXELS = 100_000_000L
const val FALLBACK_PICKER_BATCH_LIMIT = 100    // 仅 API < 33 的保守请求上界，非平台返回值
const val GENERATION_DEBOUNCE_MILLIS = 120L
const val L3_MAX_BYTES = 12L * 1024 * 1024
const val L3_MAX_ENTRIES = 16
const val L2_HARD_CAP_BYTES = 32L * 1024 * 1024

enum class ProjectMode { MOSAIC, WALL }

enum class FrameRatio(val widthRatio: Int, val heightRatio: Int) {
    SQUARE(1, 1), PORTRAIT_4_5(4, 5), PORTRAIT_3_4(3, 4), LANDSCAPE_16_9(16, 9)
}

enum class Density(val numerator: Int, val denominator: Int) {
    LOW(1, 4), MEDIUM(1, 2), FULL(1, 1)
}

enum class WallSpacing(val gapFraction: Float) {
    NONE(0f), STANDARD(0.012f), LOOSE(0.024f)
}

enum class BackgroundPreset(val argb: Int) {
    PAPER_WHITE(0xFFFBF8F1.toInt()),
    WARM_BEIGE(0xFFEDE0CC.toInt()),
    LIGHT_GRAY(0xFFE6E6E8.toInt()),
    NEAR_BLACK(0xFF161618.toInt())
}

enum class ExportTier(val longEdge: Int) {
    HIGH(4096), BALANCED(3072), MEMORY_SAVER(2048)
}

enum class ExportFormat(val mimeType: String, val extension: String) {
    JPEG("image/jpeg", "jpg")
}

enum class ThemeMode { SYSTEM, LIGHT, DARK }
```

### 4.2 数据模型

```kotlin
data class PixelSize(val width: Int, val height: Int)

data class PhotoRecord(
    val id: String,
    val projectId: String,
    val orderIndex: Int,
    val state: PhotoState,
    val width: Int?,                 // 方向校正后的工作副本像素；READY 时非空
    val height: Int?,
    val sourceMime: String?,
    val sourceUriHash: String?,      // SHA-256(uri.toString()) hex；仅去重，绝不用于读取
    val failureReason: PhotoFailureReason?,
    val createdAtMillis: Long,
    val updatedAtMillis: Long
)

enum class PhotoState { IMPORTING, READY, UNAVAILABLE }

enum class PhotoFailureReason {
    UNSUPPORTED_FORMAT, DECODE_FAILED, READ_FAILED, TOO_LARGE,
    OUT_OF_SPACE, WRITE_FAILED, INTERNAL_COPY_MISSING
}

data class ProjectSettings(
    val frame: FrameRatio = FrameRatio.SQUARE,
    val density: Density = Density.FULL,              // MOSAIC 使用
    val mosaicMainPhotoId: String? = null,             // MOSAIC：项目内 READY 照片 id
    val mainFocalX: Float = 0.5f,                      // 0..1，主图 cover 焦点
    val mainFocalY: Float = 0.5f,
    val wallSpacing: WallSpacing = WallSpacing.STANDARD, // WALL 使用
    val wallBackground: BackgroundPreset = BackgroundPreset.PAPER_WHITE,
    val wallShuffleSeed: Long? = null                  // null = 导入顺序；非 null = 确定性打乱
)

data class ProjectRecord(
    val id: String,
    val name: String,
    val mode: ProjectMode,
    val settings: ProjectSettings,
    val createdAtMillis: Long,
    val updatedAtMillis: Long
)

data class ProjectSummary(
    val project: ProjectRecord,
    val acceptedCount: Int,          // N
    val validCount: Int,             // V
    val coverPhotoId: String?        // 主图（MOSAIC 且可用）或第一张 READY 照片
)

data class AppSettings(
    val onboardingSeen: Boolean = false,
    val themeMode: ThemeMode = ThemeMode.SYSTEM,
    val lastExportTier: ExportTier? = null
)

data class DeviceProfile(
    val memoryClassMiB: Int,
    val maxHeapMiB: Int,
    val isLowRam: Boolean
)
```

### 4.3 仓库与设置接口

```kotlin
package com.faketoys.photomosaic.contract

import kotlinx.coroutines.flow.Flow
import java.io.File

interface ProjectRepository {
    fun observeProjects(): Flow<List<ProjectSummary>>
    fun observeProject(projectId: String): Flow<ProjectRecord?>
    fun observePhotos(projectId: String): Flow<List<PhotoRecord>>   // orderIndex 升序
    suspend fun getProject(projectId: String): ProjectRecord?
    suspend fun getPhotos(projectId: String): List<PhotoRecord>
    suspend fun createProject(mode: ProjectMode): ProjectRecord
    suspend fun renameProject(projectId: String, name: String)
    suspend fun updateSettings(projectId: String, transform: (ProjectSettings) -> ProjectSettings): ProjectRecord?
    suspend fun setMainPhoto(projectId: String, photoId: String?): Boolean   // 校验属于项目且 READY；null 清除
    suspend fun markPhotoUnavailable(projectId: String, photoId: String, reason: PhotoFailureReason = PhotoFailureReason.INTERNAL_COPY_MISSING)
    suspend fun deleteProject(projectId: String)
    suspend fun deleteAllLocalData()
}

interface SettingsRepository {
    val settings: Flow<AppSettings>
    suspend fun setOnboardingSeen(seen: Boolean)
    suspend fun setThemeMode(mode: ThemeMode)
    suspend fun setLastExportTier(tier: ExportTier)
    suspend fun clear()
}

interface WorkingCopyStore {
    fun projectDir(projectId: String): File
    fun fileFor(projectId: String, photoId: String): File           // <noBackupFilesDir>/working/<projectId>/<photoId>.jpg
    suspend fun deletePhoto(projectId: String, photoId: String)
    suspend fun deleteProject(projectId: String)
}

interface DeviceProfileProvider {
    fun current(): DeviceProfile
}
```

实现约束：`createProject` 默认名 MOSAIC = `"未命名马赛克"`、WALL = `"未命名照片墙"`，默认设置见 `ProjectSettings`；`updateSettings` 同步刷新 `updatedAtMillis`；`setMainPhoto` 仅接受该项目 READY 照片；`markPhotoUnavailable` 将该行置 `UNAVAILABLE`、`failureReason=INTERNAL_COPY_MISSING`；`deleteProject` 同时清理 `WorkingCopyStore` 与 `cacheDir/image_cache`；`deleteAllLocalData` 清 Room 全部表、working 目录、`cacheDir/image_cache`、`cacheDir/export-tmp` 与 DataStore。

### 4.4 导入契约

```kotlin
data class ImportFailure(val sourceUri: String, val reason: PhotoFailureReason)

data class ImportBatchResult(
    val projectId: String,
    val receivedCount: Int,
    val acceptedCount: Int,
    val readyCount: Int,
    val failedCount: Int,
    val duplicateCount: Int,
    val overQuotaCount: Int,
    val cancelledCount: Int,
    val failures: List<ImportFailure>,
    val busyRejected: Boolean = false
)
// 不变量：received = accepted + duplicate + overQuota；accepted = ready + failed + cancelled（非 busy 时）。

sealed interface ImportState {
    data object Idle : ImportState
    data class Running(val projectId: String, val total: Int, val processed: Int, val currentPhotoId: String?) : ImportState
    data class Finished(val result: ImportBatchResult) : ImportState
}

interface ImportCoordinator {
    val state: StateFlow<ImportState>
    fun nextBatchLimit(remaining: Int): Int                 // max(1, min(remaining, platformMax))
    fun startImport(projectId: String, sourceUris: List<String>): Boolean   // 应用作用域启动；忙/空列表返回 false
    fun cancelImport()
    fun clearTerminalState()                                // Finished -> Idle
    suspend fun retryUnavailable(projectId: String, photoId: String): Boolean
    suspend fun removePhotos(projectId: String, photoIds: List<String>)
    suspend fun removeUnavailable(projectId: String)
    suspend fun clearPhotos(projectId: String)
    suspend fun recoverOnStartup()                          // 清 IMPORTING 行/半成品/孤儿文件
}
```

`ImportFailure.sourceUri` 仅存在于本次内存结果中用于提示，不写库、不写日志。

### 4.5 生成契约

```kotlin
data class NormRect(val left: Float, val top: Float, val right: Float, val bottom: Float)
data class SourceCrop(val left: Float, val top: Float, val right: Float, val bottom: Float)

data class DrawOp(
    val photoId: String?,            // null 仅用于纯色填充（背景）
    val dst: NormRect,               // 相对输出画布宽高归一化 [0,1]
    val srcCrop: SourceCrop?,        // 相对方向校正后的源位图归一化 [0,1]；纯色填充为 null
    val fillArgb: Int? = null        // 非 null 表示纯色填充
)

data class RenderPlan(
    val projectId: String,
    val mode: ProjectMode,
    val frame: FrameRatio,
    val canvasAspect: Float,         // width/height = widthRatio/heightRatio
    val gridCols: Int,               // WALL = 最大行单元格数；MOSAIC = c
    val gridRows: Int,               // WALL = r；MOSAIC = r
    val ops: List<DrawOp>,           // 背景填充在首位；其后按行优先的单元格绘制指令
    val usedPhotoIds: List<String>,  // 实际参与绘制的照片 id（不重复）；WALL=打乱/导入顺序全部 V 张；MOSAIC=按格顺序的 G 张不同素材
    val cellCount: Int,              // 照片单元数（不含背景 op）
    val layoutHash: String           // SHA-256 hex，见 §5.7
)

enum class GenerationStage { PREPARING_MATERIALS, MATCHING, BUILDING_PLAN }

sealed interface GenerationError {
    data class MainMissing(val validCount: Int) : GenerationError
    data class InsufficientMaterials(val validCount: Int, val requiredValidPhotos: Int) : GenerationError
    data class MaterialUnreadable(val photoId: String) : GenerationError
    data class Internal(val detail: String) : GenerationError
}

sealed interface GenerationState {
    data object Idle : GenerationState
    data class Stale(val projectId: String, val plan: RenderPlan) : GenerationState
    data class Generating(val projectId: String, val previousPlan: RenderPlan?, val stage: GenerationStage) : GenerationState
    data class Ready(val plan: RenderPlan) : GenerationState
    data class Failed(val projectId: String, val previousPlan: RenderPlan?, val error: GenerationError) : GenerationState
}

interface GenerationCoordinator {
    val state: StateFlow<GenerationState>
    fun observeProject(projectId: String)    // 开始观察项目与照片；切换项目时取消旧任务
    fun requestNow()                         // 跳过防抖立即生成/重试当前输入
    fun cancelGeneration()                   // 仅作用于 Generating
    fun close()                              // 停止观察、取消任务、Idle
}
```

### 4.6 预览与导出契约

```kotlin
import androidx.compose.ui.graphics.ImageBitmap

interface PreviewTileProvider {
    /** 立即返回可画的位图（精确档或较低档放大）；未命中则异步调度加载并返回 null。requiredPx = 目标物理像素（取较长边）。 */
    fun get(projectId: String, photoId: String, requiredPx: Int): ImageBitmap?
    /** 每次有瓦片加载完成/缓存清空后自增；预览在绘制时读取以触发重绘。 */
    val version: StateFlow<Int>
    /** ComponentCallbacks2 的 onTrimMemory level：>=10 驱逐到 0.5×预算；>=20 清空。 */
    fun trim(level: Int)
    fun clear()
}

sealed interface ExportTarget {
    data object Gallery : ExportTarget
    data class Document(val documentUri: String) : ExportTarget
}

enum class ExportStage { PREPARING, RENDERING, ENCODING, SAVING }

enum class ExportErrorCode {
    OUT_OF_MEMORY, MATERIAL_UNAVAILABLE, STORAGE_FULL, ENCODE_FAILED, SAVE_FAILED, INVALID_REQUEST
}

data class ExportFailure(
    val code: ExportErrorCode,
    val detail: String? = null,                 // 技术短码，不含 URI/路径/文件名
    val affectedPhotoIds: List<String> = emptyList()
)

data class ExportRequest(val projectId: String, val plan: RenderPlan, val tier: ExportTier)

data class ExportSuccess(
    val projectId: String,
    val outputUri: String,
    val displayName: String,
    val relativeLocation: String?,              // Gallery: "Pictures/PhotoMosaic"；Document: null（用户选择的位置）
    val width: Int,
    val height: Int,
    val tier: ExportTier,
    val requestedTier: ExportTier,
    val autoDowngraded: Boolean,
    val format: ExportFormat,
    val byteCount: Long,
    val elapsedMillis: Long
)

sealed interface ExportState {
    data object Idle : ExportState
    data class Running(
        val projectId: String,
        val requestedTier: ExportTier,
        val activeTier: ExportTier,
        val stage: ExportStage,
        val completedCells: Int,
        val totalCells: Int,
        val isRetryAfterOom: Boolean
    ) : ExportState
    data class Succeeded(val result: ExportSuccess) : ExportState
    data class Failed(val projectId: String, val failure: ExportFailure) : ExportState
    data class Cancelled(val projectId: String) : ExportState
    data class Interrupted(val projectId: String?) : ExportState
}

interface ExportCoordinator {
    val state: StateFlow<ExportState>
    /** 非挂起、应用作用域执行；Running 时或请求无效返回 false。 */
    fun startExport(request: ExportRequest, target: ExportTarget): Boolean
    fun cancelExport()
    /** Succeeded/Failed/Cancelled/Interrupted -> Idle；其它状态 no-op。 */
    fun acknowledgeTerminal()
}
```

### 4.7 档位与尺寸策略（[t5] 在 `contract/ExportTierPolicy.kt` 实现，冻结）

```kotlin
object ExportTierPolicy {
    /** 降序：最高可用档在前。 */
    fun availableTiers(profile: DeviceProfile): List<ExportTier> {
        val tiers = ArrayList<ExportTier>(3)
        if (!profile.isLowRam && profile.memoryClassMiB >= 256 && profile.maxHeapMiB >= 256) tiers += ExportTier.HIGH
        if (!profile.isLowRam && profile.memoryClassMiB >= 192 && profile.maxHeapMiB >= 192) tiers += ExportTier.BALANCED
        tiers += ExportTier.MEMORY_SAVER
        return tiers
    }

    fun defaultTier(profile: DeviceProfile): ExportTier = availableTiers(profile).first()

    /** 从请求档位开始向下的可尝试序列（若请求档位本机不可用，从 ≤ 它的最高可用档开始）。 */
    fun attemptTiers(profile: DeviceProfile, requested: ExportTier): List<ExportTier> =
        availableTiers(profile).filter { it.longEdge <= requested.longEdge }

    fun dimensions(frame: FrameRatio, tier: ExportTier): PixelSize {
        val longEdge = tier.longEdge
        return if (frame.widthRatio >= frame.heightRatio) {
            PixelSize(longEdge, Math.round(longEdge.toDouble() * frame.heightRatio / frame.widthRatio).toInt())
        } else {
            PixelSize(Math.round(longEdge.toDouble() * frame.widthRatio / frame.heightRatio).toInt(), longEdge)
        }
    }
}
```

`dimensions` 结果表（测试基准）：4096 → SQUARE 4096×4096、4:5 3277×4096、3:4 3072×4096、16:9 4096×2304；3072 → 3072×3072、2458×3072、2304×3072、3072×1728；2048 → 2048×2048、1638×2048、1536×2048、2048×1152。

### 4.8 手工 DI（[t5]，构造签名冻结）

```kotlin
package com.faketoys.photomosaic.di

class AppContainer(context: Context) {
    private val appContext: Context = context.applicationContext
    private val appScope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    val deviceProfile: DeviceProfileProvider = AndroidDeviceProfileProvider(appContext)
    val workingCopies: WorkingCopyStore = FileWorkingCopyStore(appContext)
    val settings: SettingsRepository = PreferencesSettingsRepository(appContext, appScope)
    val projects: ProjectRepository = RoomProjectRepository(appContext, workingCopies, appScope)
    val importer: ImportCoordinator = DefaultImportCoordinator(appContext, projects, workingCopies, appScope)
    val generation: GenerationCoordinator = DefaultGenerationCoordinator(projects, workingCopies, appScope)
    val exporter: ExportCoordinator = DefaultExportCoordinator(appContext, projects, workingCopies, deviceProfile, appScope)
    val previewTiles: PreviewTileProvider = DefaultPreviewTileProvider(workingCopies, appScope)
}
```

- 包位置：`AndroidDeviceProfileProvider`、`RoomProjectRepository`、`PreferencesSettingsRepository`、`FileWorkingCopyStore`、`DefaultImportCoordinator` 在 `data/`（或 `platform/`）；`DefaultGenerationCoordinator`、`DefaultExportCoordinator`、`DefaultPreviewTileProvider` 在 t7 的包中（`render/`、`export/`、`media/`）。`import` 由 t5 在 `AppContainer.kt` 中写好。
- `AndroidDeviceProfileProvider`：`ActivityManager.memoryClass`、`Runtime.getRuntime().maxMemory()/(1024*1024)`、`ActivityManager.isLowRamDevice`。
- `PhotoMosaicApp.onCreate()`：`container = AppContainer(this)`；在 `appScope` 启动 `container.importer.recoverOnStartup()`；`DefaultExportCoordinator` 在构造时完成导出中断恢复（见 §11.8）。`MainActivity`：`setContent { PhotoMosaicRoot(container) }`，并在 `onTrimMemory` 或 Compose 生命周期中调用 `container.previewTiles.trim(level)`（t8/t5 协作，可在 `PhotoMosaicApp.onTrimMemory` 转发并加 `ComponentCallbacks2`）。
- t5 占位实现：类名与构造签名同上；`projects` 返回空流/空列表/抛 `NotImplementedError` 仅限写方法（UI 占位不触发）；`settings` 返回默认 `AppSettings`；`importer.state=MutableStateFlow(Idle)`、`startImport=false`、`nextBatchLimit` 仍按公式实现；`generation.state=MutableStateFlow(Idle)`；`exporter.state=MutableStateFlow(Idle)`、`startExport=false`；`previewTiles.get=null`；`workingCopies.fileFor` 路径正确。占位实现必须让 `assembleDebug`/`lintDebug` 通过。

## 5. 纯 Kotlin 算法契约（[t7] 实现，[t7]/[t9] 测试）

记号：`a = frame.widthRatio / frame.heightRatio`（Float，输出宽高比）；`min(a,1f)` 为单位高度画布下的短边。所有归一化矩形 `NormRect` 的 x 分量除以画布宽、y 分量除以画布高；`SourceCrop` 相对方向校正后的源图宽高。数值比较用 Float 但测试容差 1e-4（面积/交集 1e-5）。

### 5.1 照片墙 `WallGridPlanner`

输入：`frame, spacing, background, photos: List<PhotoRef(id,width,height)>（READY，按导入序）, shuffleSeed: Long?`。`PhotoRef` 由 `width/height` 非空保证。

1. `ordered = if (shuffleSeed == null) photos else fisherYates(photos, kotlin.random.Random(shuffleSeed))`。Fisher–Yates：`for (i in n-1 downTo 1) { val j = rng.nextInt(i + 1); swap(i, j) }`。
2. `V = ordered.size`；`r = clamp(round(sqrt(V.toDouble() / a)), 1, V)`（四舍五入取整）；`q = V / r`；`rem = V % r`；行 `i ∈ [0,r)` 的照片数 `cnt(i) = q + (if (i < rem) 1 else 0)`。
3. 单位高度画布（宽 `a`，高 `1`）：`g = spacing.gapFraction * min(a, 1f)`；行高 `hr = (1 - (r + 1) * g) / r`；行 `i` 顶 `y = g + i * (hr + g)`；行内格宽 `wc = (a - (cnt(i) + 1) * g) / cnt(i)`；格 `j` 左 `x = g + j * (wc + g)`。
4. 归一化：`left = x / a`，`right = (x + wc) / a`，`top = y`，`bottom = y + hr`。当 `g = 0` 时每行铺满 `[0,1]` 宽；`g > 0` 时外边距=内间距=`g`。
5. `srcCrop = coverCentered(photo.width, photo.height, cellAspect = wc / hr)`：`photoAspect = w/h`；若 `photoAspect > cellAspect`：`cropW = cellAspect / photoAspect`，`left=(1-cropW)/2`，`right=left+cropW`，`top=0`，`bottom=1`；否则 `cropH = photoAspect / cellAspect`，`left=0,right=1,top=(1-cropH)/2,bottom=top+cropH`。
6. `ops = [DrawOp(null, NormRect(0,0,1,1), null, background.argb)] + 按行优先依次 ordered 的照片 op`。`usedPhotoIds = ordered.map{id}`；`cellCount = V`；`gridRows = r`；`gridCols = cnt(0)`（= q + if(rem>0) 1 else 0，即最大行格数）；`mode=WALL`。

### 5.2 主图马赛克网格 `MosaicGridPlanner`

输入：`P（候选数 ≥... 由调用方保证 V≥4 → P≥3）, a, density`。

1. `G_target = max(1, (P * density.numerator) / density.denominator)`（整数除法）。
2. `best = null`；对 `c in 1..G_target`：对 `rr in (G_target / c) downTo 1`：`cells = c * rr`；`aspect = (a * rr) / c`；若 `aspect < 0.5f || aspect > 2.0f` 继续内层；否则该 `c` 的首个合法 `rr` 即其最大格数，比较：`cells` 更大胜；相等时 `abs(ln(aspect))` 更小胜；仍相等时 `c` 更大胜；记录后 `break` 内层。
3. 必有合法候选：`c=1, rr=1` 的 `aspect=a ∈ {0.75, 0.8, 1.0, 1.7777…}` 都在 `[0.5,2]`（且 `G_target ≥ 1`）。
4. 输出 `cols = best.c, rows = best.rr, G = cols * rows`。格子行优先：`row = i / cols`，`col = i % cols`；`dst = NormRect(col/cols, row/rows, (col+1)/cols, (row+1)/rows)`（无间隙）。
5. 例子（必须由测试锁定；下表由 t4 以参考实现逐项计算核对，`列×行` 记法）：
   - `P=999`：SQUARE → LOW `19×13=247`（目标 249）、MEDIUM `31×16=496`（目标 499）、FULL `37×27=999`；PORTRAIT_4_5 → LOW `13×19=247`、MEDIUM `16×31=496`、FULL `27×37=999`；PORTRAIT_3_4 → LOW `13×19=247`、MEDIUM `16×31=496`、FULL `27×37=999`；LANDSCAPE_16_9 → LOW `19×13=247`、MEDIUM `31×16=496`、FULL `37×27=999`。
   - `P=3`：SQUARE FULL `G_target=3`，`c=1,r=2`（aspect 2.0）与 `c=2,r=1`（aspect 0.5）格数同为 2、`|ln|` 同为 ln2，平局取更大 `c` → `2×1`；PORTRAIT_3_4 FULL → `1×2`（aspect 1.5）；LANDSCAPE_16_9 FULL → `3×1`（aspect 0.5926）；三种画幅的 LOW/MEDIUM 均 `1×1`。
   - `P=4`：SQUARE FULL → `2×2`；PORTRAIT_4_5 FULL → `2×2`；LANDSCAPE_16_9 FULL → `2×2`；SQUARE MEDIUM → `2×1`；SQUARE LOW → `1×1`。
   - 说明：实际格数 G 可小于 `G_target`（宽高比约束或整数网格无法恰好达到时），UI 必须显示实际 G 与候选数 P；t7 应把 P=3..999 全范围快照写入测试，防止公式漂移。

### 5.3 颜色 `ColorMath`

- 输入 8-bit sRGB `(r,g,b)`：先 `/255.0`；线性化 `c ≤ 0.04045 → c/12.92`，否则 `((c+0.055)/1.055)^2.4`。
- XYZ（D65）：`X = 0.4124564R + 0.3575761G + 0.1804375B`；`Y = 0.2126729R + 0.7151522G + 0.0721750B`；`Z = 0.0193339R + 0.1191920G + 0.9503041B`；白点 `Xn=0.95047, Yn=1.0, Zn=1.08883`。
- `f(t) = cbrt(t)` 若 `t > 216/24389`，否则 `((24389/27)*t + 16)/116`；`L = 116 f(Y) − 16`；`A = 500 (f(X/Xn) − f(Y))`；`B = 200 (f(Y) − f(Z/Zn))`。
- `data class LabColor(val l: Float, val a: Float, val b: Float)`；`deltaE76(x,y) = sqrt((x.l-y.l)^2 + (x.a-y.a)^2 + (x.b-y.b)^2)`。

### 5.4 素材签名与主图单元格签名

- **素材签名**：对每张候选的工作副本 `ImageDecoder` 软件解码 `setTargetSize(8, 8)`，对返回位图的全部像素（最多 64 个）逐个转 Lab 后取算术平均。结果按 `(photoId, fileLength, lastModified)` 内存缓存（可选优化，不得影响确定性）。
- **主图单元格签名**：把主图工作副本解码为方向校正后的原始工作副本像素（长边 ≤2048，软件分配，用后释放）。按画幅 `a` 做 cover 裁剪：源宽高 `W,H`；若 `W/H > a`：`cropW = H*a, cropH = H`，否则 `cropW = W, cropH = W/a`；`x0 = (W - cropW) * clamp(mainFocalX,0,1)`，`y0 = (H - cropH) * clamp(mainFocalY,0,1)`。对每个格子 `(col,row)`（`cols×rows` 网格），其裁剪区域为 `[x0 + col*cropW/cols, x0+(col+1)*cropW/cols) × [y0 + row*cropH/rows, y0+(row+1)*cropH/rows)`。在该区域内按源像素取最多 `16×16` 个采样点（把区域分成 16×16 子块，取每个子块中心像素的整数坐标；区域小于 16px 时取全部像素），逐个转 Lab 后取平均作为该格目标色。
- 任何一步解码失败/工作副本缺失：`MaterialUnreadable(photoId)` → 调 `projects.markPhotoUnavailable`，状态 `Failed(previous, MaterialUnreadable(photoId))`。

### 5.5 匹配 `MosaicMatcher`

输入：`targets: List<LabColor>`（长度 G，行优先）、`tiles: List<Pair<photoId, LabColor>>`（候选按 `orderIndex` 升序，长度 P）。输出 `assignment: IntArray(G)`，每项为 tiles 下标。

1. 生成全部 `(distance = deltaE76(targets[i], tiles[j].color), i, j)`，按 `distance` 升序；距离相等时 `i` 小者优先，再 `j` 小者优先（`j` 是候选顺序，不是 photoId 字典序）。
2. 顺序扫描：若格 `i` 未占用且素材 `j` 未占用则指派 `assignment[i]=j`，标记两者已占用；当全部 G 格已指派时停止。
3. `G ≤ P` 保证必然全部指派（每步至少有一个空闲素材给当前格：已指派格数 < G ≤ P，已用素材数 < P）。
4. 结果每格恰 1 张、每张素材至多用 1 次，使用张数 `U = G`。算法为确定性贪心（非全局最优），MVP 不追求最优指派。复杂度 `O(G·P·log(G·P))`，G,P ≤ 999。

### 5.6 组装 `RenderPlanBuilder`

- **WALL**：§5.1 直接得到完整 `RenderPlan`（无需解码）。
- **MOSAIC**：`ops = [DrawOp(null, full, null, BackgroundPreset.PAPER_WHITE.argb)] + G 个照片 op`：第 `i` 格照片 = `tiles[assignment[i]].photoId`；`dst` 同 §5.2；`srcCrop = coverCentered(tile.width, tile.height, cellAspect = (a * rows) / cols)`（居中，不支持单格手动取景）。`usedPhotoIds = 按 i 升序的 assignment 对应 photoId`（G 个、不重复）；`cellCount = G`；`gridCols=cols`；`gridRows=rows`；`canvasAspect=a`；`mode=MOSAIC`；`frame=frame`。

### 5.7 `layoutHash` 规范（确定性指纹）

- 用 UTF-8 的规范字符串做 SHA-256，输出小写 hex。字符串字段以 `|` 分隔，照片项以 `;` 分隔，每项 `photoId:width x height`（小写 `x`）：
  - WALL：`plan-v1|WALL|frame=<name>|spacing=<name>|bg=<name>|seed=<null|十进制>|photos=<id:wxh;...按 ordered 顺序>`
  - MOSAIC：`plan-v1|MOSAIC|frame=<name>|density=<name>|main=<mainId>:wxh:fx:fy|focal` 中 `fx,fy` 用 `java.lang.Float.toString` 的规范十进制；候选 `cands=<id:wxh;...按 orderIndex>`；网格 `grid=<cols>x<rows>`；指派 `assign=<photoId,photoId,...按格顺序>`。
- 同一输入快照（项目设置、READY 照片集合及顺序/宽高、代码版本 `plan-v1`）必须产生同一 `layoutHash`。哈希只用于确定性/调试/测试，不作安全用途。

### 5.8 缓存预算 `CacheBudget`（[t7] 纯函数）

```kotlin
object CacheBudget {
    fun officialBytes(windowWidthPx: Int, windowHeightPx: Int, memoryClassBytes: Long, stateMultiplier: Double = 1.0): Long {
        val screen = 2L * windowWidthPx * windowHeightPx * 4L
        val fraction = (0.20 * memoryClassBytes).toLong()
        return (stateMultiplier * minOf(screen, fraction)).toLong()
    }
    fun l2BudgetBytes(windowWidthPx: Int, windowHeightPx: Int, memoryClassBytes: Long, stateMultiplier: Double = 1.0): Long {
        val official = officialBytes(windowWidthPx, windowHeightPx, memoryClassBytes, stateMultiplier)
        return minOf((official * 0.75).toLong(), L2_HARD_CAP_BYTES)
    }
}
```

- `windowWidthPx/windowHeightPx` 取当前预览视图/窗口物理像素（由 t7 的 provider 或 t8 传入；测试用 1080×2400、256 MiB 验证 official≈20,736,000 B、budget≈15,552,000 B）。
- L2 LRU 以位图字节 `width*height*4`（硬件位图按同公式记账）统计；插入前按预算淘汰最久未使用项；正在绘制/持有的当前帧项除外但计入总账；`trim(level)` 见 §4.6。

## 6. 数据与持久化（[t6]）

### 6.1 Room schema v1（`exportSchema = true`，输出 `app/schemas/com.faketoys.photomosaic.data.local.PhotoMosaicDatabase/1.json`）

表 `projects`：

| 列 | 类型 | 约束 |
|---|---|---|
| `id` | TEXT | PRIMARY KEY NOT NULL |
| `name` | TEXT | NOT NULL |
| `mode` | TEXT | NOT NULL；`MOSAIC`/`WALL` |
| `frame` | TEXT | NOT NULL；枚举名 |
| `density` | TEXT | NOT NULL；枚举名 |
| `mosaicMainPhotoId` | TEXT | NULL |
| `mainFocalX` | REAL | NOT NULL |
| `mainFocalY` | REAL | NOT NULL |
| `wallSpacing` | TEXT | NOT NULL |
| `wallBackground` | TEXT | NOT NULL |
| `wallShuffleSeed` | INTEGER | NULL |
| `createdAtMillis` | INTEGER | NOT NULL |
| `updatedAtMillis` | INTEGER | NOT NULL |

表 `photos`：

| 列 | 类型 | 约束 |
|---|---|---|
| `id` | TEXT | PRIMARY KEY NOT NULL |
| `projectId` | TEXT | NOT NULL；FOREIGN KEY → `projects(id)` ON DELETE CASCADE；索引 `index_photos_projectId` |
| `orderIndex` | INTEGER | NOT NULL |
| `state` | TEXT | NOT NULL；枚举名 |
| `width` | INTEGER | NULL |
| `height` | INTEGER | NULL |
| `sourceMime` | TEXT | NULL |
| `sourceUriHash` | TEXT | NULL；唯一索引 `index_photos_projectId_sourceUriHash`（`projectId, sourceUriHash`） |
| `failureReason` | TEXT | NULL |
| `createdAtMillis` | INTEGER | NOT NULL |
| `updatedAtMillis` | INTEGER | NOT NULL |

- 数据库名 `photomosaic.db`，version 1；`exportSchema = true`；不启用 destructive migration。枚举以 `name` 存 TEXT，映射函数处理未知值（迁移保护）。
- 列表查询 `ORDER BY orderIndex ASC`；项目列表 `ORDER BY updatedAtMillis DESC`；`ProjectSummary.acceptedCount` = 全部行数，`validCount` = `state='READY'` 行数，`coverPhotoId` = MOSAIC 时 `mosaicMainPhotoId`（若 READY）否则首张 READY 照片。

### 6.2 DataStore Preferences（文件名 `settings`）

| key | 类型 | 默认 |
|---|---|---|
| `onboarding_seen` | Boolean | `false` |
| `theme_mode` | String（`ThemeMode.name`） | `SYSTEM` |
| `last_export_tier` | String（`ExportTier.name`） | 缺省（无值） |

单实例；`clear()` 清空全部键。不存像素/URI/文件名/项目数据。

### 6.3 文件系统路径

| 用途 | 路径 | 清理 |
|---|---|---|
| 工作副本 | `<noBackupFilesDir>/working/<projectId>/<photoId>.jpg`（写入期 `.jpg.part`） | 删项目/删照片/清空数据/启动孤儿扫描 |
| Coil 缩略图磁盘缓存 | `<cacheDir>/image_cache/` | 删项目、清空数据、系统低存储回收（可重建） |
| 导出临时/日志 | `<cacheDir>/export-tmp/<runId>.part`、`<runId>.jpg`、`active-<runId>.json`、`active-<runId>.json.tmp`（兼容旧版 `active.json`） | 仅本 run 成功/取消/失败立即清；启动恢复合并清 |
| 导出成品（用户主动） | MediaStore `Pictures/PhotoMosaic/PhotoMosaic_yyyyMMdd_HHmmss_SSS.jpg` 或 SAF 用户选择位置 | 仅用户/相册管理，应用不自动删除 |

`FileWorkingCopyStore.fileFor` 必须 `require(projectId/photoId 匹配正则)` 并确保规范路径位于 `working/` 根内。

## 7. 导入与工作副本流水线（[t6] `DefaultImportCoordinator`，固定行为）

1. `nextBatchLimit(remaining)`：`if (remaining <= 0) 0 else max(1, min(remaining, platformMaxBatch()))`。`platformMaxBatch()`：API ≥ 33 调 `MediaStore.getPickImagesMaxLimit()`（结果 ≤0 时回退 `FALLBACK_PICKER_BATCH_LIMIT`）；API < 33 返回 `FALLBACK_PICKER_BATCH_LIMIT`（100，`[未核实]` 回退行为，设备测试）。UI 在每次打开选择器前按 `nextBatchLimit(remaining)` 动态构造 `PickMultipleVisualMedia(limit)`，并在回调再次截断。
2. `startImport(projectId, sourceUris)`：若 `state is Running` 或 `sourceUris.isEmpty()` 返回 `false`；否则在应用作用域 `appScope` 启动任务、立即返回 `true`，状态进入 `Running(projectId, total=sourceUris.size, processed=0, current=null)`。
3. **登记阶段**（在主线程外单协程顺序执行，先于任何解码）：
   - 读取 `projects.getPreferences`/`getPhotos`；`existingHashes = photos.mapNotNull{sourceUriHash}.toSet()`；`remaining = MAX_PHOTOS - photos.size`（photos 含 READY/UNAVAILABLE；静止时无 IMPORTING）。
   - `nextOrder = (photos.maxOfOrNull{orderIndex} ?: -1) + 1`；`batchHashes = HashSet`。
   - 按 `sourceUris` 返回顺序逐个：`h = sha256Hex(uri.toString())`；若 `h in existingHashes || h in batchHashes` → `duplicateCount++`；否则若 `remaining == 0` → `overQuotaCount++`；否则：`photoId = UUID.randomUUID().toString()`，在 Room 事务插入 `PhotoRecord(id, projectId, orderIndex=nextOrder++, state=IMPORTING, width=null, height=null, sourceMime=resolver.getType(uri), sourceUriHash=h, failureReason=null, createdAt=now, updatedAt=now)`；`batchHashes += h`；`remaining--`；把 `(photoId, uri)` 加入待处理队列。
4. **处理阶段**：从队列取任务，`Dispatchers.IO.limitedParallelism(2)` 并行（结果按完成顺序提交；`orderIndex` 已在登记时确定，不受完成顺序影响）。每项：
   - `ensureActive()`（取任务前检查取消；已开始项不中断，直到落盘/失败）。
   - 解码：拒绝显式非图像 MIME（如 `image/svg+xml`、非 `image/*`）→ `UNSUPPORTED_FORMAT`；`ImageDecoder.createSource(contentResolver, uri)`；`decodeBitmap` + `OnHeaderDecodedListener`：`allocator = ALLOCATOR_SOFTWARE`；`info.size` 的 `w*h > MAX_SOURCE_PIXELS` → 抛出内部 `TooLarge`；`scale = min(1.0, 2048.0 / max(info.width, info.height))`；`decoder.setTargetSize(max(1, round(info.width*scale)), max(1, round(info.height*scale)))`。异常映射：`FileNotFoundException`/`SecurityException`/`IOException` → `READ_FAILED`；`DecodeException`/`UnsupportedOperationException`/动图首帧不可得 → `UNSUPPORTED_FORMAT` 或 `DECODE_FAILED`（按异常类型细分，无法区分时 `DECODE_FAILED`）；`OutOfMemoryError` → `DECODE_FAILED` 并记录（不崩溃）。
   - 透明处理：若 `bitmap.hasAlpha()`：分配同尺寸白底 `ARGB_8888` 位图，`Canvas(white).drawColor(WHITE)` 后 `drawBitmap(bitmap,0f,0f,null)`，回收原 bitmap，使用合成结果；否则直接使用。
   - 编码：先检查 `projectDir` 可用空间（`File.usableSpace`，要求至少 8 MiB 余量；不足 → `OUT_OF_SPACE`）；输出到 `<photoId>.jpg.part`，`bitmap.compress(JPEG, 90, FileOutputStream)`；flush/close；`renameTo(<photoId>.jpg)`（失败 → `WRITE_FAILED`）；记录 `width=bitmap.width`、`height=bitmap.height`；回收位图。
   - 提交：Room 更新 `state=READY, width, height, updatedAt`；`processed++`，更新 `Running`。任何失败：删除 `.part/.jpg`，Room 删除该行，`failures += ImportFailure(uri.toString(), reason)`，`failedCount++`，`processed++`；继续其余。
5. **取消**：`cancelImport()` 取消任务 Job；工作协程不再取新任务，在途 ≤2 项完成或失败并提交；随后删除仍为 `IMPORTING` 的本次占位行（及文件），`cancelledCount = 删除行数`；不把未处理项留在 N 中。
6. **收尾**：`ImportBatchResult(projectId, received=sourceUris.size, accepted, ready, failed, duplicate, overQuota, cancelled, failures, busyRejected=false)`；状态 `Finished(result)`；`clearTerminalState()` 才回 `Idle`。忙拒绝时返回 `false`（不产生结果）；如需可观测，仅记录 `busyRejected=true` 的结果由后续调用路径处理，默认不覆盖正在运行的 `Running` 状态。
7. **照片变更操作**：`removePhotos(projectId, photoIds)`：若包含主图 → `settings.mosaicMainPhotoId=null`；删 Room 行（单事务）后删工作副本；`removeUnavailable` 等价于移除所有 `UNAVAILABLE`；`clearPhotos` 移除项目全部照片并清主图；`retryUnavailable(projectId, photoId)`：仅当该行 `UNAVAILABLE` 且工作副本可读、`ImageDecoder` header 可解析（取宽高）→ 更新为 `READY` 并返回 true，否则 false（不读来源 URI）。
8. **启动恢复 `recoverOnStartup()`**：对每个项目：删除所有 `state=IMPORTING` 行（及 `working/<projectId>/<photoId>.jpg(.part)`），不计入 N；扫描 `working/`：删除不是「现存项目目录」的条目、删除项目目录内无对应照片行或文件名不符合 `<32-36位UUID>.jpg` 的文件及所有 `.part`；`UNAVAILABLE` 行保留。可由 `PhotoMosaicApp` 启动时调用一次，重复调用幂等。

## 8. 生成协调器行为（[t7] `DefaultGenerationCoordinator`，固定行为）

1. `observeProject(projectId)`：取消旧观察与旧任务、token++；收集 `projects.observeProject(id)` 与 `projects.observePhotos(id)` 组合（`combine`）。首次/每次发射得到输入快照 `(project, photos)`；若项目为 null → `Idle`。输入指纹 = `projectId|mode|settings 全字段|photos(READY 的 id:order:width x height; UNAVAILABLE 只影响计数与错误提示不进入指纹? 进入计数器：有效集合变化即指纹变化)`；实现可对有序的 READY 列表 + 设置计算指纹。指纹未变则忽略。
2. 指纹变化时：`token++`，取消正在运行的生成 Job；若当前已有成功计划 `prev: RenderPlan` → 立即发射 `Stale(projectId, prev)`；否则发射 `Idle`（或保持 `Generating(null,...)` 由下一阶段接管）。防抖 `GENERATION_DEBOUNCE_MILLIS = 120` 后，若 token 仍为最新且项目存在，进入第 3 步。
3. 开始生成：`previousPlan = 最近一次成功 plan（若仍属于该项目）`；发射 `Generating(projectId, previousPlan, PREPARING_MATERIALS)`。在 `Dispatchers.Default.limitedParallelism(2)` 上：
   - **WALL**：若 `V == 0` → `Failed(projectId, previousPlan, InsufficientMaterials(validCount=0, requiredValidPhotos=1))`；否则 `ordered = shuffle(READY photos, wallShuffleSeed)`，验证每张 `width/height != null` 且工作文件存在（缺失→标记 UNAVAILABLE 并 `Failed(previousPlan, MaterialUnreadable(photoId))`）；发射 `Generating(..., BUILDING_PLAN)`；构建 `RenderPlan`；`ensureActive()`；若 token 过期丢弃，否则 `Ready(plan)`。
   - **MOSAIC**：`V = READY 且文件存在（先校验文件存在，不存在的调用 markPhotoUnavailable 并视为不可用）`；`mainId = settings.mosaicMainPhotoId`；若 `mainId == null` 或主图不在有效集合 → `Failed(projectId, previousPlan, MainMissing(V))`；若 `V < MIN_MOSAIC_VALID_PHOTOS` → `Failed(..., InsufficientMaterials(validCount=V, requiredValidPhotos=4))`；`P = V-1`；`G_target` 与网格（§5.2）；发射阶段 `PREPARING_MATERIALS`：解码主图取 G 个目标 Lab（§5.4），顺序解码每张候选取 8×8 Lab（每个解码前 `ensureActive()`；每张解码失败→标记 UNAVAILABLE 并 `Failed(previousPlan, MaterialUnreadable(photoId))`）；发射 `MATCHING`：`MosaicMatcher`；发射 `BUILDING_PLAN`：组装 `RenderPlan`；token 校验后 `Ready(plan)`；清理临时位图。
   - 任何 `CancellationException` 不写终态（由取消/新输入流程负责）；其它异常 → `Failed(projectId, previousPlan, Internal("generation_failed"))`（detail 不含路径/URI）。
4. `requestNow()`：取消当前防抖 Job，立即以最新快照重新开始（若正在生成则 token++ 重启）；`cancelGeneration()`：若状态是 `Generating(prev)` → 取消任务、token++，`prev != null` 时 `Stale(projectId, prev)` 否则 `Idle`；其它状态 no-op。`close()`：取消观察/任务、token++、`Idle`。
5. 状态一致性：`Ready(plan)` 只在生成任务未被取消且 token 最新的情况下发出；任何晚到的旧结果必须丢弃。UI 只用 `Ready` 启用导出。

## 9. 预览瓦片提供者（[t7] `DefaultPreviewTileProvider`）

- 键 `(projectId, photoId, bucket)`，桶 `{96, 192, 384}`；`get` 按 `bucket = 最小满足 bucket >= requiredPx` 取（requiredPx 上限超过 384 用 384）。命中返回 `bitmap.asImageBitmap()`；若精确桶未命中但更低桶命中，可先返回更低桶并调度精确桶；否则调度异步加载并返回 null。
- 加载：`Dispatchers.Default.limitedParallelism(2)`；`ImageDecoder.createSource(workingCopies.fileFor(projectId, photoId))`（文件缺失/解码失败 → 不缓存，不崩溃）；`allocator = ALLOCATOR_HARDWARE`，`setTargetSize` 按桶缩放（保持宽高比，长边 ≤桶）；若抛 `IllegalStateException`/解码器不支持硬件分配，回退 `ALLOCATOR_SOFTWARE` 重试一次。结果按字节 `width*height*4` 记账进有界 LRU（预算见 §5.8，`memoryClassBytes = memoryClassMiB*1024*1024`，窗口尺寸由 provider 通过 `context.resources.displayMetrics`/窗口读取，t7 可实现可注入 provider 以便单测）。
- 失败/取消的 in-flight 请求不得无限重试；同一 key 同时间去重。`clear()` 清空 LRU、取消在途（或标记丢弃）并 `version++`；成功加载后 `version++`。`trim(level)`：level ≥ 20 → clear；level ≥ 10 → 驱逐到当前预算 50%。**不得**用该 LRU 做导出解码。

## 10. 导出流水线（[t7] `DefaultExportCoordinator`，固定行为）

### 10.1 状态与入口

- 构造：`(context, projects, workingCopies, deviceProfile, scope)`；构造时执行 §10.6 启动恢复（同步或 `runBlocking` 前先读取文件系统，状态置位后返回）。`state = MutableStateFlow<ExportState>`。
- `startExport(request, target)`：若 `state is Running` → false；若 `request.plan.projectId != request.projectId` → false；`attempts = ExportTierPolicy.attemptTiers(deviceProfile.current(), request.tier)`，空 → false；启动应用作用域 Job，返回 true。
- `cancelExport()`：取消当前 Job（若 Running 且尚未进入提交门）；非阻塞，不等待后台清理。若目标已通过提交门（Gallery `IS_PENDING=0` 前与 SAF 复制完成、返回 `Publication` 前的同一把锁原子检查）则不再取消已可见的成品，继续如实进入 `Succeeded`。`acknowledgeTerminal()`：终态 → `Idle`。

### 10.2 预检（PREPARING）

- 发 `Running(projectId, requestedTier=request.tier, activeTier=attempts.first(), PREPARING, 0, plan.cellCount, isRetryAfterOom=false)`。
- `photos = projects.getPhotos(projectId).associateBy{id}`；对 `plan.usedPhotoIds` 中每个 id：记录存在、`state == READY`、`width/height != null`、`workingCopies.fileFor(projectId,id).let{it.isFile && it.length()>0}`；不满足 → `fail(MATERIAL_UNAVAILABLE, affected=缺失 ids)`（尽力把仍存在但缺失文件者 `markPhotoUnavailable`，不因标记失败改变结果）。同时校验 `plan.ops.filter{it.photoId != null}.all { it.photoId in plan.usedPhotoIds }` 且 op 数 = `plan.cellCount`，否则 `fail(INVALID_REQUEST)`。任何失败不写临时文件、不触碰 MediaStore。

### 10.3 渲染 + 编码（逐档尝试）

对 `attempts` 依次尝试 `tier`（`requestedTier` 为首个时可 `autoDowngraded=false`；后续为 true）：

1. 发射 `Running(..., activeTier=tier, stage=PREPARING, completed=0, total=plan.cellCount, isRetryAfterOom = attemptIndex > 0)`。
2. `dims = ExportTierPolicy.dimensions(plan.frame, tier)`；`output = Bitmap.createBitmap(dims.width, dims.height, Bitmap.Config.ARGB_8888)`（软件位图）；`canvas = Canvas(output)`。分配或后续步骤抛 `OutOfMemoryError` → 走 §10.4。
3. 写本 run 独立 journal `active-<runId>.json`（先写 `.tmp` 再原子改名）：`version=1`、`runId=<uuid>`、`projectId`、`phase="RENDER"`、`tempBase=<runId>`、`pendingUri=null`、`displayName=PhotoMosaic_<yyyyMMdd_HHmmss_SSS>.jpg`（Gallery 预生成；Document 可同规则但最终以用户文件名为准，仅作内部临时名）、`startedAtMillis=clock()`。
4. 发 `Running(..., stage=RENDERING, completed=0)`。按 `plan.ops` 顺序：
   - 纯色填充 op（`fillArgb != null`）：`canvas.drawColor(fillArgb)`（仅首位背景）或 `drawRect`；不计入 completedCells。
   - 照片 op：`ensureActive()`；`dstPx = RectF(dst.left*W, dst.top*H, dst.right*W, dst.bottom*H)`；`crop = srcCrop`；解码目标 `tw = min(srcW, max(1, ceil(dstPx.width()/crop.width)))`、`th = min(srcH, max(1, ceil(dstPx.height()/crop.height)))`（`srcW/srcH` 来自 photo 记录）；LRU 键 `(photoId,tw,th)`（容量 `L3_MAX_BYTES=12 MiB`、最多 16 项，按 `width*height*4` 字节记账）；未命中：`ImageDecoder.createSource(workFile)` → `decodeBitmap` listener `allocator=ALLOCATOR_SOFTWARE; setTargetSize(tw,th)`；失败 → 抛 `MaterialDecodeFailure(photoId)` → `fail(MATERIAL_UNAVAILABLE, affected=[photoId])`；缓存该软件位图。`srcRect = RectF(crop.left*decoded.width, crop.top*decoded.height, crop.right*decoded.width, crop.bottom*decoded.height)`；`canvas.drawBitmap(decoded, srcRect, dstPx, paint)`（`Paint` 关 FILTER_BITMAP_FLAG 可选；默认线性过滤即可，不改变布局）；`completedCells++`；每格更新 `Running(RENDERING, completedCells)`（StateFlow 合并，无需节流）；缓存超限按 LRU 淘汰（不淘汰刚用项）。
   - 渲染完成时 `completedCells == plan.cellCount` 校验。
5. 编码：`ensureActive()`；发 `Running(stage=ENCODING, completed=cellCount)`；`partFile = File(exportTmp, "$tempBase.part")`；打开 `FileOutputStream(partFile)`；`ok = output.compress(Bitmap.CompressFormat.JPEG, EXPORT_JPEG_QUALITY, stream)`；`stream.flush(); stream.close()`；`output.recycle()`（此后不再使用 output）；`ensureActive()`；`ok` 必须为 true，否则删除 part → `ENCODE_FAILED`；`jpgFile = File(exportTmp, "$tempBase.jpg")`；`partFile.renameTo(jpgFile)` 失败 → `ENCODE_FAILED`。
6. 保存：发 `Running(stage=SAVING, completed=cellCount)`；更新 journal `phase="SAVING"`、`tempBase`、`pendingUri=null`、`displayName`。按 target：
   - **Gallery（API 29+）**：`values = ContentValues{ DISPLAY_NAME=displayName, MIME_TYPE="image/jpeg", RELATIVE_PATH="Pictures/PhotoMosaic", IS_PENDING=1 }`；`uri = resolver.insert(Images.Media.getContentUri(VOLUME_EXTERNAL_PRIMARY), values)`；null/异常 → `SAVE_FAILED`；journal 更新 `pendingUri=uri.toString()`（原子写）；`resolver.openOutputStream(uri)` 复制 `jpgFile` 字节（每 64 KiB 检查 `ensureActive()`）；`IS_PENDING=0` 前调用提交门 `onCommit()`（与 `cancelExport()` 同一把锁原子判定当前 runToken，返回 false 表示取消已先胜出 → 删除 pending 行并取消，绝不转正）；转正成功 `relativeLocation="Pictures/PhotoMosaic"`；`IS_PENDING=0` 更新失败 → `onCommitFailed()` 回滚提交声明、删除 pending 行并 `SAVE_FAILED`。
    - **Document**：`resolver.openOutputStream(Uri.parse(documentUri), "w")` 复制 `jpgFile` 字节（检查取消）；失败/取消 → 尽力 `DocumentsContract.deleteDocument(resolver, uri)`（异常吞掉并在 detail 标记 `safDeleteFailed`），`SAVE_FAILED` 或取消；复制完成后、返回 `Publication` 前调用提交门 `onCommit()`（与 `cancelExport()` 同一把锁原子判定当前 runToken；返回 false 表示取消已先胜出 → 删除用户选定文档并取消，绝不吞 `Succeeded`）；`displayName` 查询失败时调用 `onCommitFailed()` 回滚提交声明、删除文档并 `SAVE_FAILED`；成功 `relativeLocation=null`，`displayName` 用 `OpenableColumns.DISPLAY_NAME` 查询失败时回退 `lastPathSegment ?: "export.jpg"`。
   - **API < 29 + Gallery**：不应发生（UI 不提供）；若调用返回 `INVALID_REQUEST` / `SAVE_FAILED`，不尝试需要权限的路径。
7. 成功收尾：`byteCount = jpgFile.length()`（捕获后再删）；删除 `jpgFile` 与本 run 的 `active-<runId>.json`；清空 LRU；`state = Succeeded(ExportSuccess(projectId, outputUri, displayName, relativeLocation, dims.width, dims.height, tier, requestedTier=request.tier, autoDowngraded = tier != firstAttemptOrRequestedAvailable, format=JPEG, byteCount, elapsedMillis=clock()-start))`。`autoDowngraded = (tier != ExportTierPolicy.attemptTiers(profile, request.tier).first())`。
8. 取消：提交门前任意阶段 `CancellationException` → 仅清理本 run 资源（释放 output、清 LRU、删 `<runId>.part/.jpg`；若已插入 pending uri → 按 URI 类型删除；删 `active-<runId>.json`）→ `state = Cancelled(projectId)`。旧 run 的延迟收尾不得删除新 run 的 journal/临时文件；已通过提交门的目的地不可撤销，继续如实发 `Succeeded`，不得发 `Cancelled`。

### 10.4 `OutOfMemoryError` 自动降档

- 捕获范围：单个档位尝试内的位图分配、解码、绘制、编码。捕获后：回收 output（若已分配）、清空 L3 LRU、关闭流、删除 `.part`/`.jpg`；不删除 journal（保持 RENDER 或重写为 RENDER，`pendingUri=null`）。若存在下一个尝试档位 → 继续循环（`isRetryAfterOom=true`，`completedCells=0`，状态仍 Running），成功后 `autoDowngraded=true`；无下一档 → 清理 journal 与临时文件，`Failed(OUT_OF_MEMORY)`。同一档位不重试；`OutOfMemoryError` 之外的 `Throwable` 按 `ENCODE_FAILED`/`SAVE_FAILED` 归类并清理。

### 10.5 错误映射

- `MATERIAL_UNAVAILABLE`：预检失败或渲染中单张解码失败（`affectedPhotoIds` 列出）。不产出任何成功结果。
- `STORAGE_FULL`：写 `.part`/编码/复制时捕获到 `IOException` 且可用空间不足或错误消息/errno 表明 `ENOSPC`（尽力识别；无法判定时归 `SAVE_FAILED`/`ENCODE_FAILED`）；清理并失败。
- `ENCODE_FAILED`：`compress` 返回 false 或 `.part` 写入/改名失败。
- `SAVE_FAILED`：MediaStore insert/update、SAF 打开/复制/转正失败（已尽力清理）。
- `INVALID_REQUEST`：projectId/plan 不一致、档位不可用、op 与 usedPhotoIds 不一致、API<29 调用 Gallery。
- `CANCELLED` 用独立状态 `Cancelled`，不是 `Failed`。`detail` 只允许短技术码（如 `"preflight_missing"`、`"encode_false"`、`"safDeleteFailed"`），不含 URI、路径、源文件名。

### 10.6 导出日志与启动恢复

- `ExportJournal` 文件 `cacheDir/export-tmp/active-<runId>.json`（兼容旧版 `active.json`），字段：`version:1, runId:String?, projectId, phase:"RENDER"|"SAVING", tempBase, pendingUri:String?, displayName:String, startedAtMillis:Long`。写入方式：先写 `active-<runId>.json.tmp` 再原子改名；每个活动 run 独占自己的 journal 与 tempBase（`Running` 单例，磁盘可同时遗留多个历史 run 的 journal）。
- 启动恢复（构造函数内同步执行一次）：扫描 `export-tmp` 下全部 `active-<runId>.json` 与旧 `active.json`（`ExportJournals.scan`，按 `startedAtMillis` 升序、同值按 runId 字典序；损坏文件容错跳过）。先对每个解析出的 `pendingUri` 按 URI 类别分派删除：SAF 文档（`DocumentsContract.deleteDocument`）与 MediaStore 行（`ContentResolver.delete`），异常吞掉；再删除 `export-tmp` 下所有文件/子目录（保留目录本身）。若存在有效 journal → 状态 `Interrupted(最新 journal.projectId)`；否则若目录内有遗留文件 → `Interrupted(null)`；目录为空 → `Idle`。恢复后项目草稿不受影响；不自动重新发布、不自动重试。UI 在观察到 `Interrupted` 时显示「上次导出被中断，未完成」，用户确认调用 `acknowledgeTerminal()`。

### 10.7 分享（[t8]）

- 仅在 `Succeeded` 后由用户点击：`Intent(Intent.ACTION_SEND).setType("image/jpeg").putExtra(Intent.EXTRA_STREAM, Uri.parse(result.outputUri)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)` → `Intent.createChooser`。不额外复制文件，不自动分享；分享后接收方行为不在应用控制范围。

## 11. 无设备验证策略与门禁命令（[t9]）

```bash
# 1) 构建 + JVM 单测 + lint（工具链在仓库 tmp/，gitignored）
source tmp/android-toolchain/env.sh
cd photomosaic
gradle --no-daemon :app:assembleDebug :app:testDebugUnitTest :app:lintDebug

# 2) release 产物（未签名也可供 aapt2 检查；签名项待发布密钥注入后执行）
gradle --no-daemon :app:assembleRelease
aapt2 dump permissions app/build/outputs/apk/release/app-release-unsigned.apk   # 或实际产物名
aapt2 dump xmltree  app/build/outputs/apk/release/app-release-unsigned.apk --file AndroidManifest.xml
aapt2 dump xmltree  app/build/outputs/apk/release/app-release-unsigned.apk --file res/xml/data_extraction_rules.xml
aapt2 dump xmltree  app/build/outputs/apk/release/app-release-unsigned.apk --file res/xml/backup_rules.xml

# 3) 依赖图
gradle --no-daemon :app:dependencies --configuration releaseRuntimeClasspath > ../tmp/photomosaic-arch/deps-release.txt
gradle --no-daemon :app:dependencies --configuration debugRuntimeClasspath   > ../tmp/photomosaic-arch/deps-debug.txt

# 4) 静态门禁（t9 实现；解析 XML/清单/依赖/源码/版本目录/产物，输出 JSON 报告）
python verification/photomosaic_gates.py --repo . --report verification/reports/gates.json
```

- `photomosaic_gates.py` 必须覆盖：源码与打包资源两份 `data_extraction_rules.xml`/`backup_rules.xml` 的根元素、段名、9 domain、0 include、`<device-to-device>` 禁止；合并清单属性与权限；依赖白名单/黑名单；源码禁入 API/日志/动态加载；版本目录无动态版本且与综合报告 §4 一致；`engine/` 纯 Kotlin import 检查；`contract/` 常量快照（`MAX_PHOTOS=1000` 等）。任一失败退出码非 0。
- JVM 单测所有权：`engine/`、`export/` 由 t7；`data/` 由 t6；`contract/` 由 t5；`acceptance/` 由 t9（至少覆盖[验收标准](acceptance-criteria.md)全部 `[JVM]` 条目的意图，不能只测实现细节）。
- 不可在无设备环境验证、必须留给 `[DEVICE]` 的：真实 ImageDecoder/HEIF/EXIF 方向输出、硬件位图分配与回退、MediaStore/SAF 真实写入与 pending 清理、Android 17 memory limiter、真实 OOM 降档、WorkInfo 无关（无 WorkManager）、进程死亡恢复、大屏/旋转、性能与内存峰值。不得用假测试替代这些结论。

## 12. t5 骨架完成定义（DoD）与下游进入条件

**t5 必须交付且通过 `assembleDebug`+`testDebugUnitTest`+`lintDebug`**：
1. §1 中 `[t5]` 全部文件：Gradle 工程/版本目录（§2.1–§2.2）、Manifest（§2.3）、三份 XML（§2.4）、最简图标与 `Theme.PhotoMosaic`、`app_name`。
2. `contract/` 全部类型与接口（§4.1–§4.7）原样落盘；`ExportTierPolicy` 真实实现；`contract/` 单测覆盖档位表/尺寸表/常量。
3. `di/AppContainer.kt`（§4.8）与 `platform/AndroidDeviceProfileProvider.kt` 真实实现。
4. `PhotoMosaicApp`、`MainActivity`、`ui/PhotoMosaicRoot.kt` 占位可运行（显示应用名即可）。
5. 各实现类占位文件（`data/RoomProjectRepository.kt`、`data/PreferencesSettingsRepository.kt`、`data/FileWorkingCopyStore.kt`、`data/DefaultImportCoordinator.kt`、`render/DefaultGenerationCoordinator.kt`、`export/DefaultExportCoordinator.kt`、`media/DefaultPreviewTileProvider.kt`），类名与构造签名符合 §4.8，能编译；`FileWorkingCopyStore.fileFor` 路径逻辑可用；占位不执行真实 I/O 写入。
6. 在 `docs/work/photomosaic/implementation-notes.md`（新增，不改本契约）记录：实际采用的 Gradle/插件 DSL 与探针结果、解析到的 Compose Material3/依赖版本、任何与本契约的偏差及原因（偏差不得改变公共签名/常量/路径/安全属性）。

**下游进入条件**：t6/t7/t8 等 t5 的 DoD 全部满足后开始；t9 依赖 t5 的骨架与静态门禁基础，可先行编写 `verification/photomosaic_gates.py` 与 `acceptance/` 测试，待 t6/t7/t8 合入后执行。每个实现任务完成时须在报告中列出：修改文件、运行的命令与结果、[JVM]/[STATIC]/[BUILD] 通过项、未执行的 [DEVICE] 项。

## 13. 变更控制

- 任何对 H1–H8、`contract/`、版本、表结构、导出格式/档位阈值、隐私 XML 的修改：先由提出方写明动机与证据，交队长；队长批准后由 t4 修订 ADR（新增条目或 `Supersedes`）与本契约版本号，再同步需求/验收并通知受影响 owner。
- 发现实现与契约冲突时，以硬约束优先；不得静默改代码绕过契约或改弱测试。未验证的假设一律保留 `[未核实]` 标记并列入综合报告风险登记册。
