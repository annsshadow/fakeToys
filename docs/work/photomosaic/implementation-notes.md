# PhotoMosaic Android 基础骨架 — 实现与验证记录（t5）

状态：t5 已完成并在本机离线工具链上验证；这是可编译的产品骨架，不是可用的拼贴应用。t6（真实数据层与千图导入）、t7（渲染/导出/预览实现）、t8（Compose 界面）均未在此实现。责任人：foundation-engineer。

## 1. 交付物

- 工程与构建：[settings.gradle.kts](../../../photomosaic/settings.gradle.kts)、[build.gradle.kts](../../../photomosaic/build.gradle.kts)、[app/build.gradle.kts](../../../photomosaic/app/build.gradle.kts)、[gradle/libs.versions.toml](../../../photomosaic/gradle/libs.versions.toml)、[gradle.properties](../../../photomosaic/gradle.properties)、Gradle 9.9.4 wrapper（含发行包 SHA-256）、[README.md](../../../photomosaic/README.md)。
- 冻结契约与根绑定：`app/src/main/java/com/faketoys/photomosaic/contract/` 六个文件、`platform/AndroidDeviceProfileProvider.kt`、`di/AppContainer.kt`、`ui/PhotoMosaicRoot.kt` 按任务给定合同（§5.5 文件清单及冻结 API）原样生成，未改动任何公开签名、常量或枚举。
- 可编译根骨架：`PhotoMosaicApp.kt`、`MainActivity.kt`、`res/`（主题、字符串、配色、自适应图标、备份/提取/网络安全 XML）、`AndroidManifest.xml`。
- 并行实现占位：`data/`（`FileWorkingCopyStore`、`RoomProjectRepository`、`PreferencesSettingsRepository`、`DefaultImportCoordinator`）、`render/DefaultGenerationCoordinator.kt`、`export/DefaultExportCoordinator.kt`、`media/DefaultPreviewTileProvider.kt`。仅为满足根装配与接口编译；业务写入/渲染/导出均为显式占位，详见 §3。
- JVM 单测：`contract/ExportTierPolicyTest.kt`、`contract/ContractSnapshotTest.kt`，把冻结阈值、导出档位/尺寸表、颜色模型与契约快照编码为 14 个断言用例。
- CI：[.github/workflows/photomosaic-ci.yml](../../../.github/workflows/photomosaic-ci.yml)，并在 [scripts/workflow-gate-contract.yml](../../../scripts/workflow-gate-contract.yml) 注册 `changes`（always-on）、`android-build`（gated）；仓库自身的 workflow gate 校验通过。

## 2. 工具链与构建配置

本机依赖位于仓库 gitignored 的 `tmp/android-toolchain/`，不再此记录机器路径。版本均来自实际公开仓库元数据/解析结果，不是凭记忆填写；未新增任何外部服务或网络权限。

| 项目 | 采用值 | 说明 |
| --- | --- | --- |
| Gradle wrapper | 9.9.4，`bin` 发行包，SHA-256 固定 | `distributionSha256Sum=b2e9488498a2495d12f499d55c9a16fc48b1961ef051d384e13276e333de9f9b`，与官方 `.sha256` 及下载 zip 实测一致 |
| Android Gradle Plugin | 9.5.3 | AGP 9 内建 Kotlin，不应用 `org.jetbrains.kotlin.android` |
| Kotlin | 2.5.0（内建） | 根脚本仅声明 application/compose/ksp 三插件；`kotlin-stdlib` 解析为 2.5.0 |
| Compose 编译器插件 | `org.jetbrains.kotlin.plugin.compose` 2.5.0 | 与内建 Kotlin 同版本 |
| KSP | `com.google.devtools.ksp` 2.3.16 | 仅 `ksp(libs.androidx.room.compiler)`；Room 编译器 2.8.5 不进入 APK |
| SDK | `compileSdk = 37` + `compileSdkMinor = 2`，`targetSdk = 37`，`minSdk = 28` | Compose BOM 2026.12.00 需要 ≥37.1；AGP 9 用 `compileSdkMinor` 表达次版本 |
| Build-tools | 固定 `buildToolsVersion = "37.0.0"` | 本机安装并实际用于资源链接/APK 检查 |
| Java/字节码 | Java 17，`jvmTarget = JVM_17`，关闭 core library desugaring | `kotlin { compilerOptions { jvmTarget } }` |
| 发布变体 | `assembleRelease` 未混淆、未签名（本地 unsigned APK） | 不引入 signingConfig 或密钥 |

`app/build.gradle.kts` 要点：`namespace/applicationId = com.faketoys.photomosaic`；versionCode 1/versionName "1.0.0"；`buildFeatures.compose = true`；`packaging.resources.excludes += "/META-INF/{AL2.0,LGPL2.1}"`；`ksp { arg("room.schemaLocation", "$projectDir/schemas") }`。依赖仅使用版本目录白名单：Compose BOM + ui/ui-graphics/foundation/material3/ui-tooling-preview、debug 的 ui-tooling、activity-compose、lifecycle-runtime-compose、lifecycle-viewmodel-compose、core-ktx、Room runtime/ktx + ksp compiler、datastore-preferences、coil-compose、coroutines-android；测试为 junit 4.13.2 + coroutines-test。无 Hilt/KAPT、无 WorkManager、无 desugaring 库、无 instrumentation 依赖。

`gradle/libs.versions.toml` 中 `[libraries]` 位于 `[plugins]` 之前（Gradle 的版本目录格式约束），Room 模块只在 `[libraries]`，未误写入 `plugins`。`gradle.properties` 设置非传递 R 类、AndroidX、官方代码风格及 configuration cache；本机首次构建成功将配置缓存写入 gitignored 工程构建目录，后续最终构建复用/重新存储均通过。

## 3. 骨架行为与所有权边界

- `PhotoMosaicApp`：创建 `AppContainer(this)`，在 `appScope` 启动 `importer.recoverOnStartup()`；`onTrimMemory` 仅把 `level` 转发给 `previewTiles.trim(level)`。无网络、无后台工作、无 WorkManager。
- `AndroidDeviceProfileProvider`：真实读取 `ActivityManager.memoryClass`、`ActivityManager.isLowRamDevice` 与 `Runtime.getRuntime().maxMemory()`（换算为 MiB 的 `maxHeapMiB`）并返回 `DeviceProfile`，均为本地只读平台值，供导出档位策略使用。
- `DefaultImportCoordinator`：状态机占位为 `Idle`；`nextBatchLimit` 为真实实现——API ≥ 33 使用 `MediaStore.getPickImagesMaxLimit()`，否则 100；`remaining <= 0` 返回 0，否则 `max(1, min(remaining, platformMax))`；`clearTerminalState` 仅 `Finished → Idle`；`startImport(...) = false`，其余方法 no-op。真实 Photo Picker/复制/入库留给 t6。
- `DefaultGenerationCoordinator`：占位 `Idle`，`close()` 归 `Idle`；不启动真实渲染，留给 t7。
- `DefaultExportCoordinator`：占位 `Idle` 与相关只读查询；`acknowledgeTerminal()` 对非 `Idle/Running` 归 `Idle`；`startExport(...) = false`；真实导出/通知留给 t7。
- `DefaultPreviewTileProvider`：`version = MutableStateFlow(0)`，`get(...) = null`，`trim/clear` no-op；磁盘 LRU/缩略图生成留给 t7。
- `FileWorkingCopyStore`：`projectDir/fileFor` 提供真实的受限工作副本目录计算与 canonical 路径归属校验；`deletePhoto/deleteProject` 抛 `NotImplementedError`，避免假实现被当成完成。
- `RoomProjectRepository`：读接口返回空流/空列表的只读占位，写操作明确抛 `NotImplementedError`；未声明 `@Database/@Entity/@Dao`，因此当前没有 Room schema/DAO 生成产物。
- `PreferencesSettingsRepository`：`settings` 返回 `flowOf(AppSettings())`，写操作抛 `NotImplementedError`。
- `PhotoMosaicRoot`：仅 `MaterialTheme + Surface + Text("照片马赛克")` 的根占位，供 t8 替换真实界面；`MainActivity` 仅 `setContent { PhotoMosaicRoot(container) }`。

## 4. 实际解析的依赖版本与核验

`./gradlew :app:dependencies --configuration releaseRuntimeClasspath`（成功，exit 0）的顶层实际解析：

| 组件 | 目录声明 | releaseRuntimeClasspath 实际解析 |
| --- | --- | --- |
| Kotlin stdlib | 由内建 Kotlin 引入 | 2.5.0 |
| Compose BOM | 2026.12.00 | 2026.12.00（平台约束） |
| Compose UI / ui-graphics / foundation / tooling-preview | BOM 管理 | 均 1.13.1 |
| Compose Material3 | BOM 管理 | 1.5.0 |
| Activity Compose | 1.13.1 | 1.13.1 |
| Lifecycle runtime-compose / viewmodel-compose | 2.11.1 | 均 2.11.1 |
| Core KTX | 1.20.0 | 1.20.0（manifest 合并来源也显示 `androidx.core:core:1.20.0`） |
| Room runtime / ktx | 2.8.5 | 均 2.8.5（编译期 room-compiler 仅走 `ksp`，不在运行时类路径） |
| DataStore Preferences | 1.3.0 | 1.3.0 |
| Coil3 coil-compose | 3.7.0 | 3.7.0 |
| Kotlin Coroutines Android | 1.11.0 | 1.11.0 |
| JUnit / Coroutines Test | 4.13.2 / 1.11.0 | 测试配置实际解析一致（`debugUnitTestRuntimeClasspath` 报告成功） |

依赖报告原始日志：`tmp/photomosaic-t5-deps.log`、`tmp/photomosaic-t5-deps-test.log`（gitignored）。KSP 任务在编译期实际执行（`:app:kspDebugKotlin`、`:app:kspReleaseKotlin`），但 t5 没有 Room 注解，不能声称已验证 Room 代码生成 schema；这属于 t6，并需用真实 schema 生成再验证。

## 5. 本地验证证据（最终 wrapper 执行）

环境：Git Bash，先 `source tmp/android-toolchain/env.sh`（gitignored；设置本仓库 `tmp/` 下的 JDK/Android SDK/Gradle user home）。在 `photomosaic/` 目录运行：

```bash
./gradlew --no-daemon --console=plain \
  :app:assembleDebug :app:testDebugUnitTest :app:lintDebug :app:assembleRelease
```

结果：**exit 0，BUILD SUCCESSFUL in 24s；101 actionable tasks: 12 executed, 89 up-to-date**，最终日志 `tmp/photomosaic-t5-final.log` 无 warning/deprecation/FAILED 行。产物：

| 产物 | 结果 |
| --- | --- |
| Debug APK | `app/build/outputs/apk/debug/app-debug.apk`，38,127,163 bytes |
| Release APK | `app/build/outputs/apk/release/app-release-unsigned.apk`，28,850,977 bytes（未签名；非上架发布件） |
| 单测 `ContractSnapshotTest` | 7 tests，0 failures，0 errors，0 skipped |
| 单测 `ExportTierPolicyTest` | 7 tests，0 failures，0 errors，0 skipped |
| 合计 | 14 tests 全部通过，无跳过；解析自 `app/build/test-results/testDebugUnitTest/TEST-*.xml` |
| Android Lint（debug） | `app/build/reports/lint-results-debug.txt`：**0 errors, 1 warning**（见 §6） |

说明：当前机器无可用模拟器/仪器测试环境，本次仅验证 JVM 单测、lint 与 debug/release 构建；未安装运行 APK、未做 UI 截图或真实相册导入/导出端到端验证。t6–t8 完成后需重新执行这些验证，最终验收不以此骨架为完成依据。

## 6. 与冻结构建描述的偏差及容器/资源说明

公开签名、常量、路径、权限边界均未改动。以下为构建/清单落地时的必要偏差与注释，均需在最终验收中保留记录：

1. **D1 `android:debuggable` 省略**：任务清单草图写 `android:debuggable="false"`。实测 AGP 9.5.3 的 lintVitalRelease 以 fatal `HardcodedDebugMode` 拒绝硬编码；同时硬编码 false 会让 debug 构建不可调试。最终 `<application>` 省略该属性：合并后的 release manifest 无 `debuggable` 属性（Android 默认 false），debug merged manifest 为 `android:debuggable="true"`（调试构建正常行为）。通过 release merged manifest 与 aapt2 badging/dump 交叉核对。
2. **D2 `compileSdk = 37` + `compileSdkMinor = 2`（即 37.2）**：目标工具链安装平台为 `android-37.2`，Compose BOM 2026.12.00 / 解析出的 Compose 1.13.x 要求 compileSdk ≥ 37.1；AGP 9 用独立 `compileSdkMinor`。这是 SDK 级别偏差，不是改动 targetSdk/minSdk。
3. **D3 `buildToolsVersion = "37.0.0"` 显式固定**：锁定已安装并实测通过的 build-tools 以保证资源链接/APK 检查可复现。任务原始描述未列此字段。
4. **清单/资源小调整（不改变契约属性值）**：`AndroidManifest.xml` 为满足 API 28+ lint 保留契约要求的 `android:hasFragileUserData="false"`，加 `xmlns:tools` 并在 `<application>` 加 `tools:ignore="UnusedAttribute"`（该属性仅 API 29+ 读取，老系统忽略）；自适应图标增加 `<monochrome>` 指向同一矢量前景以消除 `MonochromeLauncherIcon` 警告（minSdk 28 设备忽略）；删除未使用的 `pm_*` 颜色资源，BackgroundPreset 颜色保留在冻结 Kotlin 契约中。
5. **保留的唯一 lint warning**：`ObsoleteSdkInt` — `res/mipmap-anydpi-v26` 的 `-v26` 对 minSdk 28 看起来多余。实测移入 `mipmap-anydpi` 后 AAPT 在 debug 与 release 均报 `resource mipmap/ic_launcher not found`（adaptive-icon 资源必须使用 v26 目录），因此保留 `-v26`，0 errors / 1 warning 为有意取舍，未用基线或禁用 lint 掩盖。

## 7. 合并清单与权限面

检查 `app/build/intermediates/merged_manifest/{debug,release}/.../AndroidManifest.xml`、manifest merger blame 与 aapt2 对 release APK 的 dump：

- 应用声明的 `uses-permission`：源码为零。最终仅合并出 `com.faketoys.photomosaic.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`；blame 指向 `androidx.core:core:1.20.0` 自带清单，`protectionLevel="signature"`，是 AndroidX 内部用于保护动态注册的 non-exported 接收器的自签名权限，不是系统危险/普通权限。
- `aapt2 dump permissions` 仅列出该自签名权限；无 `INTERNET`、`ACCESS_NETWORK_STATE`、`READ_MEDIA_IMAGES`、`READ_EXTERNAL_STORAGE`、`WRITE_EXTERNAL_STORAGE`、`READ_MEDIA_VISUAL_USER_SELECTED`、`POST_NOTIFICATIONS`、位置、相机、唤醒锁等权限；`aapt2 dump badging` 无其他 uses-permission。
- 两变体合并清单的 `<application>` 实测属性：`allowBackup="false"`、`dataExtractionRules="@xml/data_extraction_rules"`、`fullBackupContent="@xml/backup_rules"`、`hasFragileUserData="false"`、`networkSecurityConfig="@xml/network_security_config"`、`requestLegacyExternalStorage="false"`、`usesCleartextTraffic="false"`。`<application android:name>` 为 `PhotoMosaicApp`，activity 为 `MainActivity`；`network_security_config.xml` 禁止明文、`backup_rules.xml` 与 `data_extraction_rules.xml` 排除全部本地数据。
- 依赖合并组件：`androidx.room.MultiInstanceInvalidationService`（exported=false）、`androidx.profileinstaller.ProfileInstallReceiver`（exported=true，但受 `android.permission.DUMP` 权限保护，仅系统 shell 可触发）、`androidx.startup.InitializationProvider`（exported=false，authorities 为应用包名）。未引入 WorkManager/前台服务/其他导出组件。
- Debug/release APK 为本地构建验证产物，位于 gitignored `app/build/`，不应提交。

## 8. CI 与仓库校验

- `.github/workflows/photomosaic-ci.yml` 按仓库现有安全约定固定 action SHA，`permissions: contents: read`，按路径过滤 `android`；`android-build` 在 Ubuntu runner 上用 JDK 17 + 官方 Android SDK 安装 `platforms;android-37.2`、`build-tools;37.0.0`，运行与本地相同的 Gradle 任务；另含单测报告强校验（要求有测试文件、tests>0、failures/errors/skipped 全为 0）与失败上传诊断、`photomosaic CI gate` 汇总。
- 已在本地运行 `py -3 scripts/ci-workflow-gate.py --workflows .github/workflows/photomosaic-ci.yml`（最终版 exit 0，`workflow gate OK: 1 workflow(s) checked`）；全仓 `py -3 scripts/ci-workflow-gate.py` exit 0（`15 workflow(s) checked`）；`--self-test` exit 0（含注入负向用例）。`scripts/workflow-gate-contract.yml` 只追加 photomosaic 条目。
- **[未核实] GitHub 托管 runner 实际执行**：本任务没有推送/触发远端 CI，无法声称 workflow 在 GitHub 上已经跑绿；以上仅证明 YAML 经仓库 gate 校验、同命令在本机工具链成功。若远端 Android SDK 包名/可用性有差异，需由首次 PR CI 实测确认。
- 可执行位注意：本工作树 `core.filemode=false`，`chmod +x photomosaic/gradlew` 后 NTFS 仍显示不可执行，但 Git Bash 直接 `./gradlew` 可运行；`bash ./gradlew` 在此 Windows 环境反而会弄坏 wrapper 的 jar 路径（已实测失败，勿用）。已写入 CI 的 `chmod +x ./gradlew` 使 Linux runner 不依赖提交位；集成者提交时建议 `git add --chmod=+x photomosaic/gradlew`，README 也给出了缺失执行位时的处理。

## 9. 交接

- t6：在 `data/` 内实现 Room 数据库/DAO、DataStore、FileWorkingCopyStore 删除与真实导入协调器（包括 Photo Picker 分批、复制与入库）；届时需实测 schema 目录与 Room 代码生成。占位中的 `NotImplementedError` 与 `startImport(...) = false` 是故意的，避免误把骨架当功能完成。
- t7：在 `render/`、`export/`、`media/` 内替换协调器/预览提供器占位，保持接口与状态流语义；Room/DataStore 写入尚不可用。
- t8：替换 `ui/PhotoMosaicRoot.kt` 内占位组合，自由新增 `ui/` 文件，接入 t6/t7 的状态流；不要改 `AppContainer` 公开 API 或已冻结契约。
- 若需变更冻结契约或版本目录，走契约变更控制，不得由实现者静默改版本。

## 10. t6 数据层与导入实现记录（foundation-engineer）

状态：实现与隔离单测已完成；冻结的 `contract/`、`di/AppContainer.kt`、`platform/AndroidDeviceProfileProvider.kt`
与构建配置未因 t6 改动。真实 worktree 的最终全量验证结果见 §10.7。

### 10.1 交付物

- Room：`data/local/Entities.kt`、`PhotoMosaicDao.kt`、`PhotoMosaicDatabase.kt`，映射与项目摘要
  `data/EntityMappers.kt`；导出的 schema 为
  `app/schemas/com.faketoys.photomosaic.data.local.PhotoMosaicDatabase/1.json`（version 1，
  identityHash `47235ba69093b028e1609fb4f65f5dcd`）。
- 仓库与设置：`data/RoomProjectRepository.kt`（同时实现内部 `ImportStore`）、
  `data/PreferencesSettingsRepository.kt`、`SettingsCodec.kt`、`SettingsDataStore.kt`。
- 私有工作副本：`WorkingCopyPaths.kt`、`FileWorkingCopyStore.kt`、`WorkingCopyReconciler.kt`、
  `Hashing.kt`。
- 导入：`ImportPlanner.kt`、`ImportProcessing.kt`、`ImportStore.kt`、
  `AndroidPhotoWorkCopyWriter.kt`、`DefaultImportCoordinator.kt`。
- 单测：`app/src/test/java/com/faketoys/photomosaic/data/` 下四个测试类。

### 10.2 持久化与设置

- `projects` 表保存 13 列（模式/相框/密度/主图/焦点/间距/背景/种子/时间戳等），`photos` 表保存
  11 列（归属、排序、状态、尺寸、MIME、来源哈希、失败原因、时间戳）；`photos.projectId` 外键指向
  `projects.id`，`ON DELETE CASCADE`。索引为 `index_photos_projectId` 与唯一
  `index_photos_projectId_sourceUriHash`，保证同一项目不会登记重复来源。
- `PhotoMosaicDatabase` 固定 `version = 1`、`exportSchema = true`，不启用 destructive fallback；
  数据库构建交给 Room，不预填数据。Gradle 的 `kspDebugKotlin` 实际生成实现并写出上述 schema。
- 枚举以名称字符串存储；读取到未知值时使用契约默认枚举，不让单条坏数据使整个项目流崩溃。
  未知设置字段在解析时忽略，缺失字段回退默认值；非有限数值/错误范围回退默认值。
- `RoomProjectRepository.updateSettings`、`setMainPhoto`、删除照片/清空照片/删项目都在事务中完成；
  删除照片会同步清理失效的主图引用，只有 READY 照片可成为主图。`observeProjects` 的摘要只把
  READY 计入有效图；MOSAIC 的 cover 仅接受 READY 主图，否则按 `(orderIndex, id)` 取首个 READY；
  WALL 忽略主图按同序取首图；没有 READY 时 cover 为 null。
- `deleteProject` 先删数据库再删项目工作目录，并在 NonCancellable+IO 中清除图片缓存；
  `deleteAllLocalData` 清空数据库、工作副本根、图片缓存、导出临时目录与 DataStore 设置。
- `PreferencesSettingsRepository` 使用 DataStore Preferences + 严格 `SettingsCodec`；写入通过
  `updateData`，损坏条目经捕获后回退默认设置，不把解析异常留给调用方。

### 10.3 私有工作副本与路径安全

- 工作副本根为 `<noBackupFilesDir>/working`，布局 `<root>/<projectId>/<photoId>.jpg`；
  `WorkingCopyPaths` 只接受 `^[0-9a-fA-F-]{1,64}$` 的 ID，拒绝空串、点、路径分隔符、扩展名注入
  及超长 ID，并以 canonical 路径确认仍位于根内。
- `FileWorkingCopyStore` 的最终名来自 UUID/规范 ID；删除只针对最终 `.jpg` 或已知项目目录，
  不跟随符号链接。恢复扫描 `photoIdFromRecoveryName` 只保留 canonical UUID 或 32 位十六进制
  UUID 的 `.jpg`；`.part`、非 UUID、根目录散文件、未知项目目录、嵌套目录均视为可清理孤儿。
- `WorkingCopyReconciler` 是纯文件系统逻辑：已知项目保留集合中列出的 READY/UNAVAILABLE 最终
  文件，空项目目录保留；删除失败返回 false 并保留条目，供下次启动重试；不跟随符号链接。
  任何删除异常都被转为失败返回值，绝不把局部失败报告成全部清理成功。

### 10.4 登记、复制与结果语义

- `ImportPlanner` 是纯函数：对每条 URI 做 UTF-8 的 SHA-256 来源身份；`SourceMimeResolver` 返回
  的 MIME 若明确非 `image/*`（含 SVG/空值之外的非图片）则记为 `UNSUPPORTED_FORMAT` 失败；
  `null` 或合法图片 MIME 放行，具体解码仍由 Android 适配器判断。先过滤非法 MIME，再按已有
  `sourceUriHash` 与批内首次出现去重，再在项目剩余配额内按输入顺序接受，超出部分计入
  `overQuotaCount`（每项目上限 1000，包含主图）。接受项预先分配 UUID、`IMPORTING`、规范化
  顺序号。`nextBatchLimit(remaining)` 在 API 33+ 使用
  `MediaStore.getPickImagesMaxLimit()`、旧系统用 100，返回 `max(1, min(remaining, platformMax))`；
  remaining ≤ 0 返回 0。
- `DefaultImportCoordinator.startImport` 在锁内拒绝空批次/已有 Running，先发布 Running，再在
  应用 scope 启动执行；返回 false 表示未受理，不产生 Finished。`cancelImport` 只标记取消，
  已在处理中的至多 2 个工作项以 NonCancellable 完成；尚未开始的任务留在队列不处理，最终作为
  `cancelledCount`，对应行与文件被清理。`Finished` 由 `clearTerminalState` 单调回到 Idle。
- 每个批次先持久化全部 `IMPORTING` 行再开始复制。`AndroidPhotoWorkCopyWriter` 用
  `ImageDecoder` 取得源尺寸，拒绝超过 `MAX_SOURCE_PIXELS` 的源，按 `WORKING_COPY_MAX_EDGE_PX`
  只在需要时缩小，软件解码到至多一张源位图；有透明通道时再创建一张同尺寸 ARGB_8888 并铺白
  合成，随后 JPEG 质量 `WORKING_COPY_JPEG_QUALITY` 写入 `<target>.part`，成功后原子重命名。
  输出 JPEG 不复用源 EXIF。磁盘余量不足 8 MiB 报 `OUT_OF_SPACE`；读取/权限失败报
  `READ_FAILED`，超像素报 `TOO_LARGE`，显式 MIME/解码不支持报 `UNSUPPORTED_FORMAT`；
  写失败/登记失败报 `WRITE_FAILED`。
- 单张失败时先尽力删除目标与 `.part`，再删除该 `IMPORTING` 行；若行删除也失败，收尾扫描
  再次按本批 photoId 删除残余 `IMPORTING` 行与文件，并把仍无法提交的项留在 `cancelled`，
  不伪装成 ready 或 failed。批次收尾再清理所有仍为 `IMPORTING` 的本批行/文件，最后发布唯一
  `Finished`。
- 不变量：`receivedCount = acceptedCount + duplicateCount + overQuotaCount`；
  `acceptedCount = readyCount + failedCount + cancelledCount`。任何单条失败（包括规划/读库在
  登记完成前的意外异常）都会把尚未分类的 URI 计入 `accepted` 与 `WRITE_FAILED` 后收尾，
  不丢账、不把已返回 false 的 busy 批次计入。
- `retryUnavailable` 只处理该项目中实际存在且状态为 UNAVAILABLE 的记录：仅检查应用私有工作
  副本能否由 `AndroidWorkingCopyInspector` 探测出正的宽高，不读取原始 URI、不重新联网取图；
  条件满足时通过条件 SQL 更新回 READY 并返回是否成功，否则 false。`removePhotos` 只删除请求
  且属于该项目的行，再尽力删对应文件；`removeUnavailable` 只移除 UNAVAILABLE；`clearPhotos`
  清空项目全部照片并清主图。数据库先提交、文件删除失败留给恢复扫描，不反向谎报数据库失败。
- `recoverOnStartup` 先读项目列表；项目列表读取失败则返回。逐项目读行失败时记录标志并继续
  其他项目，只对成功读取到的项目删除 `IMPORTING` 行/文件；第二轮重新计算保留集合，任一
  项目仍读取失败则跳过全局文件系统 reconcile，避免把暂时读不到的行当成孤儿删除。成功时保留
  READY/UNAVAILABLE 副本与空项目目录，清理其余文件。

### 10.5 对既有定位的修正

- 仅 t6 的文件由占位成为真实实现；未修改任何公开契约签名、根 `AppContainer` 绑定或冻结文件。
  导入授权/Photo Picker 启动与 UI 结果展示由 t8 负责，本层只消费已有 URI 读权限；系统选择器
  的具体分批上限 helper 已供调用方使用。
- 测试期发现并修正的测试自身问题：可读短 ID（如 `p1`）不满足真实 `WorkingCopyPaths` 的
  hex/UUID 守卫，因此协调器测试的 fake store 仅镜像真实目录布局但不套路径校验；两个启动恢复
  测试改用 canonical UUID 文件名，以真实验证恢复解析；并列封面测试明确按最小 READY id
  决定；reconciler 测试 fixture 按 `<projectId>/<photoId>.jpg` 布局。没有为迁就测试而放宽
  生产路径校验。

### 10.6 单测覆盖

`ImportPlannerTest`：SHA-256 已知向量、批大小策略与平台上限、非法 MIME/空 MIME/合法 MIME、
批内与跨批去重、配额截断与顺序保持、来源哈希稳定性。

`EntityAndSettingsCodecTest`：Gson 设置默认/严格解析/往返/未知字段与未知枚举回退、实体列往返、
默认项目字段、摘要统计与 cover 选择（MOSAIC 主图优先/失效回退、WALL、并列确定性、无 READY）。

`WorkingCopyReconcilerTest`：路径合法/恶意输入拒绝、恢复文件名解析、保留 READY 与 UNAVAILABLE、
删除 `.part`/孤儿/嵌套目录/未知项目/散文件、删除失败返回 false 并保留供重试、异常转为失败。

`ImportCoordinatorTest`：成功批次的登记/复制/尺寸/文件/结果；重复与配额计数；逐项失败分类与
清理（含部分写入残留）；`markPhotoReady` 返回 false 或抛异常 + 删除行失败；登记插入失败后
继续其他项；启动恢复保留/删除与二次幂等；数据库整体读失败/单项目读失败不误删；至多两个
并发 worker、busy 拒绝、取消只保留在途项；`retryUnavailable` 只提升有可读副本的 UNAVAILABLE；
删除指定/UNAVAILABLE/清空全部的项目作用域与文件清理。

隔离验证（scratch `tmp/t6-sandbox`，仅复制冻结契约、data 实现与 data/contract 单测，不包含
并行中的 UI/render/export）：`./gradlew :app:testDebugUnitTest --offline --console=plain`
**BUILD SUCCESSFUL**，六个测试类共 **53 tests，0 failures，0 errors，0 skipped**。

### 10.7 真实 worktree 验证

2027-01-02，t7/t8 源码收束并释放构建窗口、确认没有残留并行 Java/Gradle 进程后，在真实
`photomosaic/` 目录执行（仅加载仓库内工具链环境，离线）：

```
./gradlew :app:assembleDebug :app:testDebugUnitTest :app:lintDebug --offline --console=plain
```

结果：**exit code 0，BUILD SUCCESSFUL in 45s**。`kspDebugKotlin`、`compileDebugKotlin`、
`compileDebugUnitTestKotlin`、`packageDebug`、`assembleDebug`、`testDebugUnitTest`、
`lintAnalyzeDebug`、`lintReportDebug`、`lintDebug` 均实际执行成功；debug APK 产出
`app-debug.apk`，39,603,918 bytes。

JUnit XML 汇总（9 个测试类）：**97 tests，0 failures，0 errors，0 skipped**。分解：

- t6 数据/导入：`EntityAndSettingsCodecTest` 11、`ImportCoordinatorTest` 14、
  `ImportPlannerTest` 8、`WorkingCopyReconcilerTest` 6（合计 39）。
- 其余并行交付：`ContractSnapshotTest` 7、`ExportTierPolicyTest` 7、
  `DefaultExportCoordinatorTest` 30、`ExportJournalCodecTest` 7、`PreviewMathTest` 7
  （合计 58）。

Lint XML 汇总：**0 errors，32 warnings（均为 warning 级别）**。已修复本轮唯一 Error：
`DefaultImportCoordinator.kt` 原直接调用 `MediaStore.getPickImagesMaxLimit()`，lint 报
`NewApi [Error]`「requires version 2 of the R Extensions SDK」。修复未使用任何 lint 抑制：
新增 API 33 (`TIRAMISU`) 前置检查与 `SdkExtensions.getExtensionVersion(R) >= 2` 运行时检查，
低版本或扩展缺失时直接返回 `FALLBACK_PICKER_BATCH_LIMIT`（100）；仅将真正调用包的
`queryPlatformMaxBatchFromMediaStore()` 标注
`@RequiresExtension(extension = Build.VERSION_CODES.R, version = 2)`，同时仍复用
`ImportPlanner.platformMaxBatch` 对非正值回退 100。修复后 `NewApi` 不再出现。剩余 32 条
warning 为工程其他层及既有资源/风格提示（其中 t6 适配文件有 `UsableSpace` 1 条与 `UseKtx`
3 条，均非功能或兼容性错误，不影响 lint 任务通过）。

未验证边界（如实保留）：本轮只做 JVM 单测、debug 构建与静态 lint，**未在真机/模拟器安装运行**，
未做 1000 张真实媒体导入、进程被杀后的设备恢复、Photo Picker 实际批量上限/扩展版本行为、
Room 设备端迁移或真实内存峰值测量；这些属于 `[DEVICE]` 验收项，不能由本记录替代。真实验证
证明真实源码可编译、97 个 JVM 用例通过且 lint 无 Error；t6 的导入大容量/路径/恢复不变量由
39 个 t6 单测覆盖，设备端仍需后续质量验证。
