# 纯本地照片拼贴/马赛克：存储、权限与不出设备架构调研

- 任务：`t2 [research-privacy]`（attempt `d976c818-5200-470d-8ecc-92215bb3297e`）
- 日期：2027-01-02（Asia/Shanghai）
- 状态：调研完成；**只做了文档与源码核验，未构建应用、未跑设备测试**。文中每条“待验证/未核实”均在下文保留。
- 适用：fakeToys 新增 Android 应用（目标 1000 张照片导入、编辑、预览、导出）；供 t4 架构、t5/t6 实现、t9 验收直接使用。
- 本地证据：临时抓取的官方页面与 AOSP 源码在 `tmp/privacy-research/`（gitignored，不提交）；关键文件名在各节注明。

## 0. 结论先行（必须同时成立的约束）

| # | 约束 | 落地要求 | 证据强度 |
|---|---|---|---|
| C1 | 应用进程无权联网 | 最终 **release merged manifest 不含 `android.permission.INTERNET`**（也不含 `ACCESS_NETWORK_STATE`、`CHANGE_NETWORK_STATE`、`ACCESS_WIFI_STATE`、`AD_ID` 等）；禁止 WebView/远程字体/广告/推送/统计/崩溃上报/远程配置 | 已核实官方定义：`INTERNET` “Allows applications to open network sockets.”（[Manifest.permission](https://developer.android.com/reference/android/Manifest.permission#INTERNET)） |
| C2 | 云备份、设备到设备迁移、跨平台迁移都不携带应用私有数据 | `android:allowBackup="false"` + `android:fullBackupContent="@xml/backup_rules"`（Android ≤11）+ `android:dataExtractionRules="@xml/data_extraction_rules"`（Android ≥12，三个 section 全量排除 9 个 domain）+ `android:hasFragileUserData="false"` | 已核实；**只写 `allowBackup=false` 不够**：targetSdk≥31 时 D2D 忽略 `allowBackup` 并忽略旧 `fullBackupContent` 规则（见 §3） |
| C3 | 工作数据只落在应用沙箱的合适目录 | Room → `databases/`；DataStore → `files/datastore/*.preferences_pb`；工作副本/缩略图 → `noBackupFilesDir` 或 `cacheDir`；不写共享存储，除非用户主动导出 | 已核实 DataStore 位置与默认备份行为；Room 为 SQLite 抽象层 |
| C4 | 不靠 1000 个持久 URI 授权撑起项目 | 导入时立即生成应用私有工作副本（或等价复制策略），随后不保留来源 URI 作为项目唯一真相；平台 Photo Picker 单次上限最多 100 且需运行时查询 `MediaStore.getPickImagesMaxLimit()`；SAF 逐 URI 持久授权上限 512，超限静默淘汰最旧 | 已核实官方文档与 AOSP（§4） |
| C5 | 零存储/媒体/位置权限 | 不声明 `READ_MEDIA_IMAGES`、`READ_MEDIA_VIDEO`、`READ_MEDIA_VISUAL_USER_SELECTED`、`READ_EXTERNAL_STORAGE`、`WRITE_EXTERNAL_STORAGE`、`MANAGE_EXTERNAL_STORAGE`、`ACCESS_MEDIA_LOCATION`；选图用系统 Photo Picker / SAF，导出用 `MediaStore`（API 29+ 自有媒体免权限）或 `ACTION_CREATE_DOCUMENT` | Photo Picker/SAF/MediaStore 已核实；Play 限制见 §7 |
| C6 | 零遥测、零崩溃上报、零广告标识 | 依赖中不出现任何分析/崩溃/归因/推送/配置 SDK；release 不带调试依赖；不读取或输出广告 ID、IMEI、MAC 等 | 设计约束 + CI 依赖/清单门禁（§6） |
| C7 | 导出是用户主动的边界穿越 | 仅当用户点“导出/分享”才写 `MediaStore`（`Pictures/...`）或 SAF 文档；写入前 `IS_PENDING=1`，完整写成后置 0，失败删除 pending 行；导出文件重新编码、不继承 EXIF/GPS；导出文件在应用沙箱之外，卸载不删除、可被相册/云同步读取 | MediaStore 官方文档已核实；EXIF 行为属实现验收项（待 t9 验证） |

**一句话架构**：`无 INTERNET 权限（硬边界） + 全量备份/迁移排除 + 应用私有工作副本 + 用户触发的系统选择器/导出`。无 INTERNET 是唯一不可被库绕过的技术边界；备份排除与零遥测是必须用合并清单、资源 XML、依赖图和测试分别证明的三件事。

---

## 1. 范围、方法与证据分级

- **官方文档**（抓取日期 2027-01-02）：Photo Picker、SAF、MediaStore、Auto Backup、`<application>`、DataStore、Room、Network Security Configuration、Manifest.permission、Android 12 行为变更/兼容框架变更、Play Data safety、Play Photo & Video/Restricted Permissions、Play App Signing、Sign your app。页面标注的 Last updated 包括：Photo Picker 2026-12-24、SAF 2026-12-24、Room 2026-12-23、DataStore 2026-12-16、Network Security Configuration 2026-12-09。
- **AOSP 源码**（`android.googlesource.com`，标签 `android-16.0.0_r1`，另对比 `android-10`～`android-15`；以及 `android.googlesource.com/.../refs/heads/main` 的抓取快照）：
  - `frameworks/base/.../server/uri/UriGrantsManagerService.java`（URI 持久授权上限）
  - `frameworks/base/core/java/android/app/backup/BackupAgent.java`、`FullBackup.java`、`BackupUtils.java`（备份规则解析与实际裁剪逻辑）
  - `packages/providers/MediaProvider/apex/framework/java/android/provider/MediaStore.java`（`PICK_IMAGES_MAX_LIMIT`）
- **Maven 元数据**（2027-01-02 查询 Google Maven / Maven Central）与 Coil AAR 清单、Gradle module metadata 解包检查（§6）。
- 标记约定：**【已核实】**=本次抓取官方页面或源码直接读到；**【未核实】**=推断、第三方说法或需要设备/构建实测；**【设计决定】**=本报告给下游的建议，可被架构评审调整但须保留对应验收项。

---

## 2. 权限与“不出设备”硬边界

### 2.1 清单顶层约束（release 合并结果为准）

```xml
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <!-- 不声明任何 <uses-permission>；INTERNET 尤其禁止。
         不使用 READ_MEDIA_*、READ/WRITE_EXTERNAL_STORAGE、MANAGE_EXTERNAL_STORAGE、
         ACCESS_MEDIA_LOCATION、ACCESS_NETWORK_STATE、AD_ID、POST_NOTIFICATIONS、WAKE_LOCK 等。 -->

    <application
        android:allowBackup="false"
        android:fullBackupContent="@xml/backup_rules"
        android:dataExtractionRules="@xml/data_extraction_rules"
        android:hasFragileUserData="false"
        android:networkSecurityConfig="@xml/network_security_config"
        android:usesCleartextTraffic="false"
        android:debuggable="false"
        android:requestLegacyExternalStorage="false"
        android:label="@string/app_name">
        <!-- 唯一 android:exported="true" 的组件：MAIN/LAUNCHER Activity（无 data、无其它 intent-filter）。
             其余 activity/service/receiver/provider 一律 exported="false"；不需要的组件不声明。
             上面未展开 Activity 与其它属性（如 theme/icon），仅为可解析的清单骨架。 -->
    </application>
</manifest>
```

- `android:debuggable="false"`：release 默认即 false；显式写不改变行为，但自动检查必须确认 **release 变体**没有 debug 覆盖（`debuggable=true` 的包会允许 `adb run-as`/调试，且 Android 12 文档称 `adb backup` 对可调试应用可重新开放导出）。【已核实：application 文档 + Android 12 行为变更】
- `android:usesCleartextTraffic`：targetSdk≥28 默认 false；官方 `<application>` 文档同时注明该属性对 **API 38+ 将 deprecated 并被忽略**，必须显式指定 Network Security Configuration（`res/xml/network_security_config.xml` 的 `<base-config cleartextTrafficPermitted="false">`）。我们已没有任何网络权限，这是纵深防御，不是主控制。【已核实】
- `requestLegacyExternalStorage` 不应出现；targetSdk≥30 默认已忽略，本项目不依赖 legacy 存储。
- 自动门禁不能假设“合并清单 = 手写清单”：第三方库可注入 `uses-permission`、`permission`、`service`、`provider`。必须在最终构建产物上检查（§8）。
- **关于 AndroidX 可能注入的自签名权限**：AndroidX Core 较新版本在部分构建中会合并出 `${applicationId}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` 这类 `protectionLevel="signature"` 的应用自签名权限。本次未构建验证具体版本是否注入；门禁规则应为“禁止任何 `android.permission.*` 以及任何第三方普通/危险权限；仅允许经基线明确列出的自签名 `protectionLevel=signature` 权限”，出现即审核，不得笼统放行 `uses-permission`。【未核实具体注入情况】

### 2.2 组件与进程行为

- 不集成 WebView（尤其不加载远程内容）、不带 JS 引擎、不动态加载 DEX/插件、不调用 `Runtime.exec`/Shell；无广告、无统计、无崩溃收集、无推送、无远程配置、无应用内更新（Play Core）/Play 服务登录、无字体下载（用系统字体或打包内字体资源）。
- 不自动拉起浏览器/应用商店/邮件等隐式网络 Intent；唯一对外动作是系统选图/创建文档 UI、导出与用户主动触发的分享 chooser（`Intent.createChooser`）。
- 若提供分享：用 `androidx.core.content.FileProvider`（`exported="false"`、`grantUriPermissions="true"`、仅应用内 `cacheDir` 子目录的 `file_paths.xml`），一次一文件临时授权；这是用户主动分享，接收方如何处理不在本应用控制范围内，隐私说明必须写明。
- 导出/导入只使用系统提供的 URI grant，不申请广泛媒体权限。

### 2.3 依赖的网络能力

- **硬边界**：没有 `INTERNET` 的进程不能打开网络 socket（官方权限定义）。因此即使某个库包含 HTTP 代码（如未被使用的 OkHttp 类），也无法建立连接；但仍禁止引入网络 SDK，因为它们会声明权限或带来遥测，直接破坏 C1/C6。
- **纵深防御**：没有可信 CA、没有网络库、没有 WebView、没有 Play Services 客户端库；`network_security_config.xml` 仅保留：

```xml
<?xml version="1.0" encoding="utf-8"?>
<network-security-config>
    <base-config cleartextTrafficPermitted="false" />
</network-security-config>
```

（官方默认配置在 targetSdk≥28 时本就等价于 `cleartextTrafficPermitted="false"` + 信任系统 CA；此处显式锁定为仅禁明文，不添加自定义 CA/`debug-overrides`。）【已核实文档；配置为设计决定】

---

## 3. 备份、设备迁移与跨平台迁移排除（可验证的 XML）

### 3.1 为什么不能只写 `allowBackup="false"`

1. `<application>` 官方文档：`allowBackup="false"` 会关闭备份/恢复（含云备份、D2D、全系统 `adb` 备份）；但同一文档又警告 targetSdk 31+ 在某些厂商设备上无法禁用 D2D。
2. Android 12 兼容框架变更（官方原文）：
   - `IGNORE_ALLOW_BACKUP_IN_D2D`：targetSdk 31+ 起，D2D 迁移时 **忽略 `android:allowBackup`**；默认启用。
   - `IGNORE_FULL_BACKUP_CONTENT_IN_D2D`：targetSdk 31+ 起，D2D 迁移时 **忽略 `android:fullBackupContent` 中的 include/exclude 规则**；默认启用。
3. Auto Backup 官方：如果 `dataExtractionRules` 缺少某个 mode 的 section（如没有 `<device-transfer>`），该 mode **默认全量启用**（除 `no_backup`/`cache` 目录外）。
4. DataStore 官方（Last updated 2026-12-16）：Preferences/Proto DataStore 文件在 `files/datastore/`，**默认被 Auto Backup 与 D2D 纳入**。
5. Android 12 行为变更：targetSdk 31+ 时 `adb backup` 默认不导出应用数据；但设置 `debuggable=true` 可重新开启。因此发布包必须不可调试。

结论：`allowBackup="false"` + 针对旧系统的 `fullBackupContent` 规则 + 针对 Android 12+ 的 `dataExtractionRules` 三段全排除，**再加上 release 非调试、最终产物验证**，才构成闭环。

### 3.2 `res/xml/backup_rules.xml`（Android 11 及以下；`fullBackupContent` 的合法根元素）

```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- Legacy scheme for Android 11 (API 30) and lower. Keep in sync with data_extraction_rules.xml. -->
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

### 3.3 `res/xml/data_extraction_rules.xml`（Android 12+；根元素 `data-extraction-rules`）

```xml
<?xml version="1.0" encoding="utf-8"?>
<!-- Android 12+ (API 31+) backup and transfer rules. No include rules: everything is denied. -->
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

    <!-- Documented for Android 16 QPR2 (API 36.1) cross-platform transfer, e.g. to iOS.
         Android-only app: exclude everything as well. See caveat below. -->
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

要点与证据（全部来自 Auto Backup 文档与 AOSP `FullBackup.java` / `BackupAgent.java` / `BackupUtils.java`）：

- `dataExtractionRules` 与 `fullBackupContent` 在清单里写 **`@xml/...` 资源引用**（旧版 `fullBackupContent="@xml/backup_rules"`；官方页面正文有省略 `@xml/` 的示例，不可照抄）。DataStore 官方示例也使用 `res/xml/data_extraction_rules.xml` 资源名。
- **必须逐 domain 排除**：AOSP `BackupAgent.fullBackupFileTree()` 对每个 domain 从各自的起始目录（如 `getFilesDir()`、`getDatabasePath()` 的父目录、`getSharedPreferencesPath()` 的父目录）遍历；`manifestExcludesContainFilePath()` 只在“排除路径与当前遍历节点 canonical path **完全相等**”时剪枝。因此只写 `root`（`getDataDir()`）不会阻止从 `file`/`database`/`sharedpref` 起始的遍历；`file` 与 `database` 各自必须显式排除。`external` 对应 `getExternalFilesDir(null)`。`device_*` 对应设备加密（DE）存储上下文。
- 缓存目录 `getCacheDir()`、`getCodeCacheDir()`、`getNoBackupFilesDir()`（及 DE 对应目录）在 AOSP 中被 `getExtraExcludeDirsIfAny()` 永远排除；官方文档也明确 cache / no-backup 永不备份。把工作副本放 `noBackupFilesDir` 是语义正确且双保险的选择（但仍不应依赖它来保护 Room/DataStore）。
- `data-extraction-rules` 各 section 独立；缺省 section 即全开。**不得出现任何 `<include>`**。
- 规则生效时 `path="."` 表示该 domain 根目录整体；官方示例大量使用 `path="."`。
- **文档冲突（必须保留）**：DataStore 官方页面示例把 D2D section 写作 `<device-to-device>`；而 Auto Backup 官方语法、Android 12 变更说明及 AOSP `FullBackup.ConfigSection` 常量为 `CLOUD_BACKUP = "cloud-backup"`、`DEVICE_TRANSFER = "device-transfer"`。本报告采用 **`<device-transfer>`**，并把它列为验收时必须用真实解析器/设备确认的项。按 AOSP 代码，未知 section 名会被忽略，若照抄 DataStore 页面的 `<device-to-device>`，D2D 规则会退化为“该 section 缺失 = 全开”，与 `allowBackup=false` 一起却恰被 `IGNORE_ALLOW_BACKUP_IN_D2D` 绕过 → 可能泄露全部私有数据。**【高优先级风险，t9 必须验证】**
- **跨平台迁移 caveat**：`<cross-platform-transfer platform="ios">` 的语法来自 Auto Backup 文档（Android 16 QPR2/API 36.1 新增，含可选 `<platform-specific-params bundleId=… teamId=… contentVersion=…/>`）。AOSP 抓取到的 `FullBackup.java`（`android-16.0.0_r1` 与 `refs/heads/main` 快照字节相同）只解析 `cloud-backup` 与 `device-transfer`，未包含 cross-platform 分支；可能由 QPR2 的其它分支/模块实现。**本报告未验证该 section 在真实 36.1 设备上的解析行为**。保留它（对老版本是未知顶层标签），并把 `allowBackup="false"` 与“无 iOS 配套应用/无自定义 `BackupAgent`”作为主防线；在 API 36.1+ 设备上做一次 `bmgr`/导出验证或查 `dumpsys` 确认。若验证发现加入该 section 导致 XML 解析异常，则移除并记录依赖 `allowBackup=false`。
- 不实现自定义 `BackupAgent`，不声明 `android:backupAgent`，不开启 `android:fullBackupOnly`。
- `android:hasFragileUserData` 默认 false：卸载时不弹“保留应用数据”；与本地隐私/默认清除一致。

### 3.4 `allowBackup=false` 覆盖不到的东西（必须向用户说清）

- 用户主动导出到相册/共享存储的文件、或分享给其它应用的文件，**不再受本应用沙箱与备份规则保护**；系统相册/Google Photos/OEM 云同步可自行上传，卸载本应用不会删除这些导出件。删除需用户在相册/文件管理器操作。【边界，非缺陷】
- 已完成 root、解锁 bootloader、调试版系统、恶意无障碍服务/录屏、OEM 全盘拷贝工具、取证的已解锁设备：任何应用层设计都无法保证“数据绝不离机”。`allowBackup=false` 不防这些。
- 系统 Photo Picker 自身可能列出云端媒体提供方的照片；用户选中云端条目后由系统 picker/provider 联网取回，不是本应用联网。若要求“连选择器也只能本地”，只能在 UI 说明并提示用户选择设备本地照片；本应用仍不申请网络权限。【已核实 Photo Picker 支持云端媒体源；具体设备是否启用由 GMS/系统决定】

---

## 4. 用户选图、持久授权与 1000 张上限

### 4.1 Photo Picker（首选）

- 平台标准 Photo Picker 在 Android 11+（带 Google System Updates 的机型）；可经 Google Play 服务回移植到 API 19–29 及 Android Go 11/12；不可用时 Jetpack Activity 契约自动回退到 `ACTION_OPEN_DOCUMENT`（API 19+）。**【已核实】**
- 标准（modal）多选：`ActivityResultContracts.PickMultipleVisualMedia(maxItems)` / `PickVisualMediaRequest`；官方要求用 `MediaStore.getPickImagesMaxLimit()` 查询平台上限，**不得硬编码**。AOSP `MediaStore.java`（main）`PICK_IMAGES_MAX_LIMIT = 100`，`getPickImagesMaxLimit()` 返回它。**即平台 picker 单批最多 100 张；1000 张至少 10 批**（或改用嵌入版/SAF，见下）。回退到 `ACTION_OPEN_DOCUMENT` 时上限参数可能被忽略，仍需在导入层自己限流到 1000。**【已核实】**
- 有序选择：`setOrderedSelection(true)`（API 35+/SDK Ext 12+）；预选：API 36+/SDK Ext 15+。若最低 API 低于相应版本需运行时判断；用户重新打开选择器不应假设上次顺序可恢复（以本地项目顺序为准，可用拖拽排序）。【已核实文档；版本兼容为设计注意】
- **位置元数据**：Photo Picker 默认对 EXIF 位置做 redaction；只有显式请求 location metadata access 才例外（文档描述为 API 37.1/SDK Ext 23+ 的显式请求能力）。**本项目绝不请求**；不声明 `ACCESS_MEDIA_LOCATION`。但回退 SAF 返回的是原文件 URI，EXIF 可能仍含 GPS——应用不得解析/记录/导出这些标签。【已核实 redaction 默认；SAF 原始 EXIF 属推论，按最坏情况处理】
- 云端条目：见 §3.4。
- **GMS 回移植模块声明**：官方文档提到回移植需要 `<service android:name="com.google.android.gms.metadata.ModuleDependencies" ...>` 向 Play 服务声明元数据依赖，由 Play 服务下载模块（该流量属于 Play 服务，不是本应用）。为保持“不触发任何联网组件、不依赖 Play 服务”的极简姿态，**【设计决定】不声明该 service**；无平台 picker 的设备由 Jetpack 自动回退 SAF，权限模型同样为零存储权限。注意：Activity 1.13.1 的 `PickVisualMedia` 契约在无 picker 时自动回退，无需自写分支（官方已核实自动回退；具体版本行为 t9 在 API 29/无 GMS 环境验证）。
- **不使用**嵌入版 `photopicker-compose`/`photopicker-views`（要求 Android 14+ SDK Ext 15、需要处理 GMS 模块可用性），除非以后有明确 UX 需求；标准 modal 已满足多选分批。

### 4.2 SAF 与持久 URI 授权

- `ACTION_OPEN_DOCUMENT`（`OpenMultipleDocuments`）不需要存储权限，UA 授予每个 URI 临时读权限；`takePersistableUriPermission()` 可跨重启，但文档明确：文档被移动/删除会失权。`ACTION_OPEN_DOCUMENT_TREE` 授予整个目录（一次 grant），Android 11+ 不允许选择内部存储根目录/可靠 SD 卡根目录；本项目不需要目录树权限，除非做“导入文件夹”备选方案。【已核实官方 SAF 文档】
- **AOSP 持久授权上限（已核实源码）**：`UriGrantsManagerService` 中 `android-10` 的 `MAX_PERSISTED_URI_GRANTS = 128`；`android-11`～`android-16` 均为 `512`。`takePersistableUriPermission()` 末尾调用 `maybePrunePersistedUriGrantsLocked(uid)`：当该 uid 持久授权数 `>= 512` 时按 `PersistedTimeComparator` 排序并 `releasePersistableModes(~0)` 释放最旧授权，不抛错。**因此对 512 张以上照片逐文件持久授权必被静默淘汰；1000 张的 SAF 方案不可行（除非一次目录授权或复制到私有存储）。**
- Photo Picker 官方文档另注明：应用最多可持有 **5,000 个持久媒体授权**，超出后系统移除最旧 grant（“For every additional grant requested beyond 5,000, the system removes the oldest grant on the list.”）。它与 SAF 的 512 是不同文档口径；本次**未在 AOSP 中定位 picker/media grant 的 5000 计数实现**，二者关系标记【未核实】。即便 5000 成立，也不应把“1000 个外部 URI 跨重启存活”当作唯一数据来源：用户删除/移动原图、清除系统授权、换机/重装、迁移到另一存储卷都会使项目失效，且每次启动都要重新校验 1000 个 URI，失败面很大。【设计决定】

### 4.3 推荐导入模型（照片生命周期）

1. 用户点“添加照片”→ 启动系统 picker（每批 `min(getPickImagesMaxLimit(), 剩余配额)`，最多 1000 张总量；分批选择，UI 显示已选/剩余）。每次返回的 URI 只在该次选择会话内临时可读。
2. **选择完成即导入**：对每个 URI 校验 MIME/解码尺寸 → 读取方向/降采样解码 → 在 `noBackupFilesDir/working/<photoId>.<ext>` 写入**应用私有工作副本**（重编码或保留必要像素的工作图）；记录宽高、方向、顺序、校验值、生成时间到 Room。全程不复制原始字节流到公共存储、不写原图 URI 回源文件。
3. 导入结束立即 `releasePersistableUriPermission`（如果曾 take）或从不 take；项目只引用内部工作副本文件名。用户原图完全不被修改（对 picker URI 仅只读打开）。
4. 失败处理：单张失败跳过并汇总“成功 N / 失败 M（不支持格式/已删除/无空间）”；取消或异常退出时清理本次产生的半成品文件与 DB 行；应用启动时清理孤儿 `working/` 文件。
5. 建议只让 1000 张**工作副本**受项目生命周期管理；不要另存全分辨率原图副本（磁盘占用不可控）。工作副本边长/压缩质量由画质与存储预算决定（t4/t7 定，例如以导出最大分辨率为上限；不属于隐私强约束）。

**替代方案（不推荐作为默认）**：不复制，只保存 picker URI + 持久授权。仅当产品明确接受“原图被删除/重装/超授权上限后项目部分失效”并实现逐项失联提示时可选；与“纯本地、高可靠 1000 张”目标冲突。SAF 逐文件方案因 512 上限**直接否决**（除非单次目录树授权后复制或仅记目录 Uri；目录 Uri 仍可被用户撤销/移动）。

### 4.4 导入安全细节

- 解码：使用平台 `ImageDecoder`/`BitmapFactory`（带 `inSampleSize`/target size 限流），设最大像素/内存上限防解压炸弹；只接受 image/*（不把 SVG/动图当普通照片，若接受需单独限制）；只支持解码器能处理且非恶意的文件。
- 不请求 `ACCESS_MEDIA_LOCATION`；不主动读取 GPS EXIF；不把原始文件名（可能含姓名/地点）写进日志；内部文件名用随机 UUID/稳定序号；如 UI 要显示名称可仅在内存/DB 暂存并在导出时忽略。
- 只读打开来源；不需要写回来源 URI 的权限；不申请 `WRITE_EXTERNAL_STORAGE`。

---

## 5. 数据位置、文件与数据库取舍、加密/删除边界

### 5.1 数据分类与落盘位置（官方依据 + 设计决定）

| 数据 | 载体与路径 | 默认备份行为（官方） | 本项目规则 |
|---|---|---|---|
| 项目、照片元数据、拼贴布局/变换参数、导出设置 | Room（SQLite）→ `getDatabasePath(name)`，即 `/data/data/<pkg>/databases/<name>.db`（及 `-wal`/`-shm`/`-journal`） | Auto Backup 默认包含 `database` domain；D2D 默认包含 | `data_extraction_rules`/`backup_rules` 全排除；DB 仅应用沙箱可读。Room 官方称其为 SQLite 抽象层、面向设备内持久化。 |
| 轻量设置（主题、上次导出格式、引导旗标、用户隐私开关） | Preferences DataStore → `files/datastore/<name>.preferences_pb`（官方 DataStore 页明确路径） | **默认被 Auto Backup 和 D2D 纳入**（DataStore 官方页） | 同左全排除；不存任何照片像素、URI、原始文件名等敏感内容 |
| 工作副本（解码/缩放后的照片） | `context.noBackupFilesDir/working/`（设计决定） | 官方：no-backup 目录永不备份；AOSP 也硬排除 | 应用私有；卸载/清除数据自动删除；不参与备份（即使规则写错也受平台兜底） |
| 缩略图缓存 | `context.cacheDir` 子目录（可显式配置 Coil 3 disk cache 到这里；Coil 默认缓存路径**未核实**） | cache 永不备份；系统可在低存储时回收 | 可重建；缓存键不含个人可识别信息（用内部 photoId/哈希）；项目删除或“清理缓存”即删 |
| 临时导出文件 | 优先直接流式写入目标（MediaStore/SAF）；若用 `cacheDir/export-tmp/`，成功后立即删除 | cache 不备份 | 不长期保留完整成品副本 |
| 导出的成品 | 用户选择：MediaStore `Pictures/<AppFolder>/`（API 29+）或 SAF `ACTION_CREATE_DOCUMENT` 任意用户位置 | **应用备份规则不适用**；由系统/相册/用户云同步决定 | 仅用户主动触发；标记为已离开沙箱边界（§5.3） |
| SharedPreferences | — | 默认备份 | **不使用**；统一 DataStore/Room。 |

**为什么不用“全放数据库”或“全放文件”**：

- Room 适合项目/照片顺序/参数的结构化查询、事务与迁移；官方推荐 Room 而非裸 SQLite API。不要把上千张位图作为 BLOB 塞进 Room：会使 DB/WAL 膨胀、事务与备份/清理成本高、缩略图失效难以独立回收；Room 只存元数据与相对文件名。**【设计决定】**
- 工作副本与缩略图是文件系统对象，独立目录、可流式解码、可单独清理/重建；缩略图（可丢弃）与工作副本（项目资产）分开目录、不同清理策略。
- DataStore 适合少量键值/类型化配置；官方定位为异步、一致、事务性 key-value/proto 存储；不用于大列表/像素数据。一次只创建一个实例（官方规则）。【已核实】
- 不存外部绝对路径（Android 10+ 分区存储下 `DATA` 列/文件路径不可靠，官方 MediaStore 指南明确）；只存内部相对文件名/ID。

### 5.2 本地加密与威胁边界（不喊口号）

- **静态加密的现实**：Room/DataStore/工作副本位于应用私有数据目录，由 Android 沙箱（按应用 UID 的 Linux DAC + SELinux + 内核层隔离）保护，并依赖设备启用基于文件的加密（FBE；现代 Android 设备的默认实现）。因此“设备熄屏、未解锁时被物理接触或普通离线读取”由平台加密兜底；设备首次解锁后，凭据加密（CE）存储对本应用进程可见。**本次未单独抓取 FBE 官方文档，以上为平台机制背景，不是本报告独立核实的新结论；[未核实-原文]**。
- **应用层不额外做全库加密的取舍**：不推荐 `androidx.security:security-crypto` 的 `EncryptedSharedPreferences`/`EncryptedFile`（最新 Google Maven 稳定版仅 1.1.0；SharedPreferences 本就不用；若引入需评估其维护状态与过期密钥风险）。若需要更强防线下取证，可评估 SQLCipher 加密 Room DB + 工作副本封装加密，但代价是密钥管理更复杂、性能下降；对“照片本身在设备相册中也存在”的场景边际收益有限，且**无法防御已解锁设备上的 root/恶意软件/无障碍服务读取应用界面**。**【设计决定】** 本项目采用“平台沙箱 + FBE + 不驻留多余副本 + 最短保留期”，把工作副本放 `noBackupFilesDir`，应用退出/删除项目即清理；若后续威胁模型要求“root 设备也不可读”，需单独立项加 SQLCipher/封装加密，不在本轮声称为已实现。
- **不提供**自定义 PIN/应用锁（本需求未提，且 UI 锁不等于加密）；可选在预览/导出界面加 `WindowManager.LayoutParams.FLAG_SECURE` 防截屏与最近任务缩略图——需产品权衡（用户可能想截图），且不防物理拍摄。**【可选，未默认】**
- **明确不在保护范围**：root/解锁 bootloader/自定义 ROM、调试版构建（`debuggable=true` 可通过 `adb run-as` 读私有目录）、开启 USB 调试且已授权的主机、恶意系统应用/无障碍/输入法读屏、设备已解锁时被物理接触、用户主动导出/分享后的副本、云相册自动同步的导出文件、OEM/取证的物理镜像。**不要对用户宣称“任何情况下照片绝不离开设备”**；准确说法是“应用不申请联网权限、不含联网/遥测组件；应用私有数据不参与备份/迁移；只有你点导出/分享时才会写出副本”。
- **EXIF/隐私元数据策略**：输入阶段不读取 GPS/作者等标签；输出阶段由应用重新编码生成新位图（拼贴画布本身也不含源 EXIF），默认不写入任何 EXIF/GPS；若需保留拍摄时间等，仅限无位置字段且须显式设计。验收：对导出文件用 `ExifInterface` 遍历确认无 `TAG_GPS_LATITUDE`/`TAG_GPS_LONGITUDE` 等位置标签（t9）。【设计/验收项，未运行】
- **日志**：release 不记录 URI、路径、文件名、像素、EXIF；移除/禁用 `Log.v/d`（如 `assumeNoSideEffects` 或自定义 lint/构建检查），不知晓日志即无遥测。任何崩溃堆栈仅留系统/开发者选项，不上报。`StrictMode` 仅 debug。
- **输入法/剪贴板**：链接/路径不主动写剪贴板；不读取剪贴板。

### 5.3 删除与数据生命周期

- 删除单个项目：Room 事务删除 project/photo 行并删除对应 `working/` 文件、缩略图缓存；失败时记待清理，下次启动补删。
- “删除所有本地数据”：清空 Room 全部表、DataStore、`working/`、缓存及所有临时文件；可选提示“已导出的相册文件需自行在相册删除”。注意：`adb shell pm clear` 会清除应用数据但**不清除已导出到 MediaStore 的 Pictures 文件**（系统行为，本应用不应自动删除用户相册文件，除非用户在某处明确要求删除本应用导出的文件；v1 不自动删）。
- 卸载：应用私有数据（DB、DataStore、工作副本、缓存）随卸载删除；`hasFragileUserData=false` 不提示保留；导出的文件保留。
- 应用不创建任何全局可读文件（`MODE_WORLD_READABLE` 已废弃且不可用）；不把敏感数据写 external files dir（`external` domain 也已全排除，但不作为存储位置）。

---

## 6. 依赖、遥测与版本审计

### 6.1 允许/禁止的依赖家族（设计规则）

- **禁止**：Firebase（Crashlytics/Analytics/Remote Config/Performance/App Distribution）、Google Analytics、Sentry、Datadog、Crashlytics、Bugsnag、Instabug、Mixpanel、Amplitude、Segment、AppsFlyer、Adjust、Branch、OneSignal、AdMob/AppLovin/Unity Ads/IronSource 等任何广告/归因/推送/崩溃/统计/远程配置 SDK；Google Play services（`com.google.android.gms:*`、`play-services-*`）；OkHttp、Retrofit、Ktor Client、Volley、Cronet、Apollo 等网络客户端；任何 WebView 包装/JS 引擎/下载器（DownloadManager 也不用）；Play Core（应用内更新/评价）。不使用 WorkManager 做本轮任务（会引入多余系统权限/组件与复杂度，且导出应是前台用户可见任务）。**【设计决定；不是对每个库清单的逐一 AOSP 核实】**
- **可接受**：纯本地 AndroidX（Room、DataStore、Activity、Lifecycle、Compose、Navigation、Core、ExifInterface 等）、Kotlin 标准库/协程、Coil 3 本地加载（见下）；每个新增依赖必须通过“无网络 SDK + 合并清单零权限 + 依赖锁定”门禁。
- **Coil 3.7.0 实测元数据**（2027-01-02，Maven Central 发布物解包检查）：
  - `io.coil-kt.coil3:coil-compose:3.7.0` POM 依赖：`coil`、`coil-compose-core`、`kotlin-stdlib`；Android 变体 `coil-compose-android` → `coil-android`（POM 依赖 `coil-core-android`、`kotlin-stdlib`）；**未见 okhttp/ktor 传递依赖**。
  - 网络能力是单独 artifact：`coil-network-okhttp:3.7.0` 依赖 `coil-core`、`coil-network-core`、`com.squareup.okhttp3:okhttp:4.12.1`；`coil-network-ktor3` 同理单独。**禁止加入这两个 artifact**。
  - 解包 `coil-compose-android`、`coil-core-android`、`coil-network-core-android`、`coil-network-okhttp-android` 的 `AndroidManifest.xml`：均为纯 `<manifest><uses-sdk .../></manifest>`，未声明任何权限/组件。
  - 注意：Coil 3.7.0 `coil-core-android` 仍会带上 `okio`、协程等（POM 还列出 `skiko` 等运行时）；这是体积/依赖审计项，不是网络权限。若最终选自研 `ImageDecoder`+`LruCache` 可进一步减依赖；采用 Coil 时必须显式把 `diskCache` 指到 `cacheDir` 下并确认只加载本地 `file://`/应用内文件（不启用网络 fetcher 配置）。**【已核实发布物元数据；实际解析图需 `./gradlew :app:dependencies --configuration releaseRuntimeClasspath` 复核】**

### 6.2 版本基线（仅元数据查询，未在仓库构建验证）

查询时间 2027-01-02；取 Google Maven / Maven Central `maven-metadata.xml` 中最新非 alpha/beta/rc 版本：

| 组件 | 最新稳定版（元数据） | 本项目建议 |
|---|---|---|
| `androidx.room:room-runtime`（及 ktx/compiler） | 2.8.5 | 可用；KSP 编译器仅编译期；加 `room.schemaLocation` 导出 schema 入库以便迁移审查 |
| `androidx.datastore:datastore-preferences` | 1.3.0 | 可用，仅设置 |
| `androidx.activity:activity-compose` / `activity-ktx` | 1.13.1 | 满足 Photo Picker 1.13.0+ 要求，回退逻辑内置 |
| `androidx.compose:compose-bom` | 2026.12.00 | 纯本地 UI；不引入网络/遥测 |
| `androidx.lifecycle:lifecycle-runtime-ktx` / viewmodel | 2.11.1 / 同 BOM 族 | 本地状态 |
| `androidx.navigation:navigation-compose` | 2.10.2 | 可选纯本地导航 |
| `androidx.core:core-ktx` | 1.20.0 | 可接受；合并清单复核是否有自签名 receiver 权限 |
| `androidx.exifinterface:exifinterface` | 1.4.2 | 可选，用于验证导出无 GPS 标签（测试侧）；不主动读取位置 |
| `io.coil-kt.coil3:coil-compose` | 3.7.0 | 仅本地加载；不加 `coil-network-*` |
| `androidx.work:work-runtime-ktx` | 2.12.0 | **不引入**（本轮无需后台调度；也避免审计其清单注入） |
| `androidx.security:security-crypto` | 1.1.0 | **不引入**（见 §5.2） |

门禁要求：使用版本目录固定版本，禁止动态版本 `+`/`SNAPSHOT`；提交 Gradle dependency verification metadata（`gradle/verification-metadata.xml`，`./gradlew --write-verification-metadata sha256 help` 生成）与 wrapper 校验和；`debugImplementation` 放 leakcanary/测试工具，release 依赖图不得出现。（Gradle 通用安全实践，非本次抓取的 Android 官方原文。）

---

## 7. 导出到本地的边界与发布隐私

### 7.1 用户主动导出 == 明确的数据出境闸门

- **默认不写共享存储**：整个编辑/预览/草稿阶段零外部写入。
- **通道 A（API 29+，推荐默认）MediaStore**：`MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)` → `resolver.insert()`，`ContentValues` 含 `DISPLAY_NAME`、`MIME_TYPE`（如 `image/png` 或 `image/jpeg`）、`RELATIVE_PATH = Environment.DIRECTORY_PICTURES + "/<AppFolder>"`、`IS_PENDING=1` → `openFileDescriptor(uri,"w")` 写入 → `update(uri, {IS_PENDING=0})`。官方指南：Android 10+ 访问/修改**本应用拥有的媒体**不需存储权限；用 `IS_PENDING=1` 在写完前只对本应用可见；失败删除 pending 行（`resolver.delete`）。仅支持 API≥29 时零权限；若 minSdk<29 则需 `WRITE_EXTERNAL_STORAGE maxSdkVersion=28/29`（违背零权限）或只用通道 B。**建议 minSdk≥29**，若必须低版本则旧系统只允许 SAF 导出。【已核实 API 29+ 行为】
- **通道 B（全版本，无需权限）SAF `ACTION_CREATE_DOCUMENT`**：`CreateDocument("image/png")`，用户选路径/文件名；用 `contentResolver.openFileDescriptor(uri,"w")` 流式写入；只获得该文件写授权；支持 `image/png`、`image/jpeg`、`application/pdf` 等所需 MIME。不调用 `takePersistableUriPermission`（导出件无需应用持久访问）。用户取消→不落盘。【已核实】
- 覆盖策略：v1 每次导出生成带时间戳/序号的新文件名（避免覆盖用户已有文件）；发布后可考虑 `MediaStore` 更新自有条目，但不得覆盖非本应用拥有的文件。
- 导出过程：应用在内存/临时文件中完成后台编码；若中断/取消：删除 pending 行与临时文件，不留下半张可见图；写成功后才返回“已保存到相册/位置”。可给“分享”入口（用户点击后经 chooser 发出，不自动发）。
- **离开沙箱后的边界**：导出的图片在共享存储，可被其它应用/相册/云同步读取，保留不受本应用备份/删除策略控制；本应用无法撤回或远程删除。隐私说明应写明：“导出/分享后，文件由系统相册和你选择的其它应用管理，可能被其云同步；请自行管理。” 成品默认去掉 EXIF/GPS；不写入源文件名/源路径。

### 7.2 Google Play 合规与签名发布

- **Data safety（已核实官方页面）**：所有应用（含不收集数据的应用）都必须完成 Data safety 表单并提供隐私政策链接；“Collect”指“transmitting data from your app off a user's device”，**包括库/SDK 与 WebView 的传输**；若实际为无收集、无分享，则填“No data collected / No data shared”，但必须与实际构建（依赖、权限、清单）一致，否则 Google 可执法。我们的发布是应用侧零传输；用户主动导出到设备相册不是应用把数据回传给我们或第三方。**若导出到会云同步的相册，那是用户自己的同步服务，不改变本应用“不收集”的定性；但隐私政策应解释该边界。** 本报告不代替法务审核；实际提交以发布时表单为准。
- **Photo and Video Permissions / Restricted Permissions（已核实）**：targetSdk Android 13+ 的应用只有在系统选择器（如 Android Photo Picker）不足以提供核心功能时才可申请 `READ_MEDIA_IMAGES`/`READ_MEDIA_VIDEO`。我们在 picker 上做多选/复制工作副本，属于选择器足够的情形，因此**零媒体权限不仅技术上可行，也是 Play 政策下的正确路线**；不需要提交宽泛照片权限声明。
- **签名**：发布构建用 upload key（RSA≥2048；keystore `.jks/.keystore` + 密码）签名 AAB/APK；Google Play 用 Play App Signing 管理最终 app signing key（可 Google 生成或自带；app signing key 丢失无法重置自管密钥）。keystore 与口令**绝不进仓库/聊天/日志**：只从环境变量或仓库外/被 gitignore 的本机属性读取；CI 用受保护 Secret 注入；仓库 `.gitignore` 覆盖 `*.jks`、`*.keystore`、`*.p12`、`*.pfx`、`*.pem`、`*.key`、`keystore.properties`、`local.properties` 等。debug keystore 只用于开发，绝不发布；`assembleRelease` 无签名配置时不得把 debug 签名包当发布包。【已核实 Play App Signing 与 Sign your app 概念；仓库落地由 t5 做】
- 发布前用 `apksigner verify --verbose --print-certs <release.apk>` 确认签名者非 “Android Debug”；交付 AAB 时确认上传包已签名、`debuggable=false`。可选开源/侧载渠道另需哈希与签名公钥；不引入额外遥测。

---

## 8. 可自动验证检查清单（验收契约）

> 说明：下列命令是给 t5/t6/t9 的实现/验收契约；**本轮未对最终应用执行**（尚无 app 模块）。路径/任务名随 AGP 版本可能略异，以实现时实际任务名为准；行动前先 `source tmp/android-toolchain/env.sh`。任何一项失败都应阻断 release，不要用“这是库自动加的”放行网络/存储权限。

### A. 构建产物硬门禁（release，最高优先级）

| ID | 检查 | 可执行方法（示例） | 通过条件 |
|---|---|---|---|
| A1 | 权限零联网/零存储 | `source tmp/android-toolchain/env.sh; aapt2 dump permissions app/build/outputs/apk/release/app-release.apk`（或 `apkanalyzer manifest permissions`） | 不出现 `android.permission.INTERNET` 及任何 `android.permission.*`；`READ_MEDIA_*`/`READ_EXTERNAL_STORAGE`/`WRITE_EXTERNAL_STORAGE`/`MANAGE_EXTERNAL_STORAGE`/`ACCESS_MEDIA_LOCATION`/`ACCESS_NETWORK_STATE`/`AD_ID` 均不出现；允许列表之外无第三方权限（若存在 AndroidX 自签名 `*.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` 必须在 allowlist 注释来源并人工复核） |
| A2 | 合并清单来源可追 | `./gradlew :app:processReleaseMainManifest`（或 `:app:assembleRelease`）后检查 `app/build/intermediates/merged_manifests/release/**/AndroidManifest.xml`；`grep -n "uses-permission\|permission " ...` | 除 A1 允许项外无 `<uses-permission>`/`<uses-permission-sdk-23>`；任何库注入即红并定位来源区块 |
| A3 | 关键 application 属性 | `aapt2 dump xmltree app-release.apk --file AndroidManifest.xml` 或读取合并清单 | `allowBackup=false`、`fullBackupContent=@xml/backup_rules`、`dataExtractionRules` 非空且指向规则、`hasFragileUserData=false`、`debuggable` 不存在或 false、`usesCleartextTraffic=false`、`networkSecurityConfig` 存在、无 `requestLegacyExternalStorage=true`、无 `backupAgent` |
| A4 | 无调试/测试组件混入 | 同 A3：检查 `debuggable`、`testOnly`、`<instrumentation>`、debug-only 库前缀 | release APK 均不存在 |
| A5 | 组件暴露面最小 | `aapt2 dump xmltree app-release.apk --file AndroidManifest.xml`；`aapt2 dump xmltree ... --file res/xml/...` 若需 | 仅 launcher Activity `exported=true` 且无多余 intent-filter/data；其它 activity/service/receiver/provider `exported=false`（或未导出默认）；无 WebView/广告/推送 service |
| A6 | 签名与发布身份 | `apksigner verify --verbose --print-certs app-release.apk` | 验证通过；证书非 debug；与预期发布签名一致；keystore/口令未入库（另用 `git ls-files` + 秘密扫描） |

### B. 备份/迁移规则（源码与打包资源双重检查）

| ID | 检查 | 可执行方法 | 通过条件 |
|---|---|---|---|
| B1 | `data_extraction_rules.xml` 结构 | 解析 `app/src/main/res/xml/data_extraction_rules.xml`（Python `xml.etree`/测试）并 `aapt2 dump xmltree app-release.apk --file res/xml/data_extraction_rules.xml` | 根为 `data-extraction-rules`；恰好存在 `cloud-backup`、`device-transfer`、`cross-platform-transfer`（platform="ios"）三个 section；**不得使用 `<device-to-device>`**；每段 9 个 `exclude`（root/file/database/sharedpref/external/device_root/device_file/device_database/device_sharedpref，path="."）；全文 0 个 `include` |
| B2 | `backup_rules.xml` 结构 | 解析 `app/src/main/res/xml/backup_rules.xml` + `aapt2 dump xmltree app-release.apk --file res/xml/backup_rules.xml` | 根为 `full-backup-content`；9 个 domain 全覆盖 exclude path="."；0 个 include/requireFlags |
| B3 | 两份规则与 manifest 接线 | A3 + `grep` 清单 | 资源名/属性正确（`@xml/backup_rules`、`@xml/data_extraction_rules`）；修改任一规则必须同时更新另一份与测试（可加单元测试断言两份 domain 集合一致） |
| B4 | 关键位置不发生默认备份逃逸 | 代码审查 + 单测/静态扫描 | 无文件写入 `filesDir` 根、`externalFilesDir`、`getSharedPreferences` 等备份域；仅 DataStore/Room 在 `files`/`databases`（被排除），工作副本只写 `noBackupFilesDir/working/`，缩略图只写 `cacheDir/`；无 `allowBackup=true` 变体或 debug 覆盖 |
| B5 | 设备/模拟器行为（t9，非静态可完全替代） | 在 Android 11/12+ 可备份模拟器上：`adb shell bmgr list transports`；若有可用 transport：`adb shell bmgr backupnow <package>` 后查看 `adb shell dumpsys backup` / logcat 备份日志；另运行 AOSP 备份规则解析单测或仪器测试（`BackupManager` 相关）验证无文件进入备份集；D2D 在可用设备上检查迁移预览/传输日志 | 没有任何应用私有文件（DB、DataStore、工作副本、缓存）进入 cloud/D2D/cross-platform 传输；`allowBackup=false` 生效。**注：仅靠静态检查不能证明厂商 D2D 行为；该条为未执行的手工/CI 设备验收项** |
| B6 | 跨平台规则版本验证（t9） | 在 API 36.1+（如可用）检查 `dumpsys backup`/导出日志或系统解析无异常；若无法取得设备，记录为已知未验证并依赖 `allowBackup=false` | 解析不报错且数据未被导出；若该 section 被证实无效/冲突→移除并更新本报告与测试预期 |

### C. 依赖与遥测（构建图 + 产物）

| ID | 检查 | 可执行方法 | 通过条件 |
|---|---|---|---|
| C1 | release 依赖图无禁入家族 | `./gradlew :app:dependencies --configuration releaseRuntimeClasspath > tmp/.../deps-release.txt`；测试/CI 脚本按 group/artifact 黑名单 grep | 不匹配：`com.google.firebase`、`com.google.android.gms`、`androidx.work`、`okhttp`、`retrofit`、`ktor-client`、`volley`、`cronet`、`sentry`、`datadog`、`mixpanel`、`amplitude`、`segment`、`appsflyer`、`adjust`、`admob`、`play-services`、`conscrypt` 等；不得出现 `io.coil-kt.coil3:coil-network-*` |
| C2 | debug 依赖不泄漏到 release | 同 C1 图 + APK DEX 类名前缀抽查（`dexdump`/`baksmali` 或 `apkanalyzer dex packages`） | 无 `leakcanary`、`robolectric`、junit 等测试库；无已知遥测包前缀 |
| C3 | 依赖完整性/可重复性 | `gradle/verification-metadata.xml` 存在；wrapper `distributionSha256Sum`；版本目录无 `+`/`SNAPSHOT`；`git diff` 如改 lock 必须说明 | 全部外部依赖有校验和；锁定版本 |
| C4 | 版本为已审计最新稳定 | 对照 §6.2；若有变更重新跑 C1 | 与批准清单一致或有评审记录 |
| C5 | 无网络/遥测代码入口（静态） | 对 `app/src/main` 源码 grep：`HttpURLConnection`、`okhttp`、`WebView`、`loadUrl`、`Socket(`、`InetAddress`、`DownloadManager`、`Firebase`、`Sentry`、`Log.d`/`Log.v` 敏感参数；自定义 lint 规则（可选） | 0 命中（或仅测试代码）；release 日志策略验证（`assumeNoSideEffects`/移除调用） |
| C6 | 无动态加载/导出组件 | 同 A5 + grep `DexClassLoader`、`PathClassLoader`、`Runtime.getRuntime().exec`、`System.load` | 0 命中；无额外 native 库 |
| C7 | 构建/发布秘密卫生 | `git ls-files` 不含 keystore/`keystore.properties`/`.env`；秘密扫描仅输出规则与路径不输出值 | 全部通过；签名配置只从环境/未跟踪文件读取 |

### D. 运行时行为与数据生命周期（仪器/手工测试，t9）

| ID | 检查 | 方法 | 通过条件 |
|---|---|---|---|
| D1 | 零权限选图与 1000 张上限 | 模拟器/真机 Android 10/11/13/15/16 代表矩阵：首次打开无权限弹窗；分批选择至 1000 张；运行 `adb shell dumpsys package <pkg> \| grep -i permission` | 系统不弹本应用权限请求；`requested permissions` 为空/仅自签名；1000 张全部进入工作副本或明确报告失败项；第 1001 张被 UI/仓储层拒绝 |
| D2 | 单批上限动态处理 | 单元/仪器测试：mock `getPickImagesMaxLimit()` 返回 100/200；真实 picker 选 >100 校验 | 单批请求数不超过系统返回值；不硬编码 100 |
| D3 | 持久授权不掉入 512/5000 陷阱 | 导入 1000 张后断言项目不依赖来源 Uri 持久授权；可检查 `dumpsys uri_grants`/`dumpsys activity providers`（视系统）该 uid 持久授权数为 0（若从不 take） | 重启/强停后项目仍能打开全部 1000 张预览；删除/移走某张原图不影响已有项目 |
| D4 | 导入取消/异常清理 | 选择 1000 张过程中取消、杀进程、模拟磁盘满/损坏文件 | 无半成品/孤儿工作副本或 DB 行泄漏；已导入项一致可打开；失败项有汇总 |
| D5 | 导出两通道 | API 29+：导出到 MediaStore，写入中 `IS_PENDING=1` 不对外可见；完成后可见；模拟失败确认 pending 行被删。SAF：`ACTION_CREATE_DOCUMENT` 导出到用户指定位置；取消不落盘。低版本/无 picker：确认回退 SAF 正常 | 文件可被相册打开；无存储权限弹窗；无半成品；名称不含源文件名 |
| D6 | 成品无位置隐私 | 用含 GPS EXIF 的测试图导入并导出；以 `ExifInterface`/`exiftool` 检查导出文件；抓应用日志 | 导出无 GPS/作者/源路径等标签；日志无 URI/路径/文件名/EXIF；源图未被修改 |
| D7 | 备份排除设备实测 | 同 B5/B6；另在 `allowBackup=false` 下检查 Android 11 及以下 `adb backup -f <file> <pkg>` 不含应用 | 备份/迁移不含应用数据（厂商差异记录于验收报告） |
| D8 | 删除与卸载 | 删除项目→检查 `app/build` 无关；`adb shell run-as <debuggable=false不可用>` 改用设备文件浏览/仪器测试断言内部目录；清除应用数据/卸载后重装 | 私有目录/DB/缓存清空；导出文件仍在且提示用户自行管理；无残留孤儿 |
| D9 | 云端来源披露 | UI/隐私政策文案审查；picker 可选云端项的设备上确认应用自身仍无网络权限 | 隐私说明明确“选择器可能提供云端照片；由系统服务获取，不由本应用联网”；无隐藏开关 |

---

## 9. 给下游的决策清单（t4/t5/t6/t9）

1. **t4 架构**：采用本报告 C1–C7；`ImportCoordinator`（分批 picker → 私有工作副本 → Room 元数据 → 释放 URI）；`ProjectRepository` 只引用内部文件；`ExportManager` 双通道（默认 MediaStore API29+，可选 SAF）；所有设置进单一小 DataStore。UX 明确“本地处理、无网络、仅主动导出”。
2. **t5 构建/清单**：按 §2、§3 写清单与三份 XML 资源；release 配置签名读取环境/未跟踪文件；加入 §8 A/B/C 静态门禁到可执行测试或脚本；不要引入 WorkManager/GMS/Firebase 等。
3. **t6 存储/导入**：Room schema 仅元数据（项目、照片顺序、内部相对文件名、宽高/方向、编辑参数、导出设置）；工作副本写 `noBackupFilesDir/working/`；缩略图/Coil disk cache 明确放 `cacheDir`；Query `getPickImagesMaxLimit()`；总配额 1000 与失败清理；不持久化来源 URI、不读 GPS EXIF、不打印敏感日志。
4. **t9 质量验证**：至少执行 §8 A1–A6、B1–B3、C1–C6 为自动门禁；B5/B6/D1–D9 为设备/仪器验收并如实报告未覆盖机型与厂商差异。特别把“`<device-transfer>` 而非 `<device-to-device>`”和“allowBackup=false 不挡 D2D”做成可失败测试意图。
5. **文案边界**：对外只能说“无网络权限、无遥测、私有数据不参与备份/迁移；仅用户主动导出/分享时副本离开应用”。不得说“绝对无法泄露/取证绝对读不到”。

---

## 10. 未核实/剩余风险（诚实清单）

- **未构建/未设备验证**：所有 XML 片段与命令为设计与契约；真机/模拟器上的备份、D2D、跨平台迁移、Picker 回退、MediaStore pending 行为均待 t9 实测。
- **跨平台规则 `<cross-platform-transfer>`**：官方文档有语法；本次抓到的 AOSP `FullBackup.java` 快照未见该解析分支；真实 Android 16 QPR2 实现未验证。`allowBackup=false` + 不实现 `BackupAgent` 为主防线。
- **DataStore 官方页 D2D 示例标签 `<device-to-device>` 与 Auto Backup/AOSP 的 `<device-transfer>` 冲突**：若照抄前者可能使 D2D 规则被忽略；已按后者给出并在 B1/B5 设为重点验证。
- **Photo Picker 5000 持久媒体授权**：仅来自官方文档注释；未在 AOSP 定位其计数/淘汰实现，与 SAF 512 的关系未核实。本方案不依赖 1000 个持久授权，故不影响结论。
- **AndroidX 是否注入自签名 `DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`**：未构建确认；门禁需允许“经核实的自签名权限”而非空字符串匹配，同时绝不放行 `android.permission.*`。
- **Coil 3.7.0 默认 disk cache 目录/是否包含 dormant 网络类**：未读源码确认；实施时显式配置为 `cacheDir` 子目录并以 release 依赖图复核没有 `coil-network-*`/okhttp。
- **FBE 细节**：未单独抓取官方 FBE 页面；按平台默认机制描述，不构成本报告独立验证项。
- **Play 政策/Data safety**：页面可能更新；以提交时官方表单与法务审核为准。版本元数据为 2027-01-02 快照，AGP/Kotlin/Compose 编译器兼容性未在本次验证。
- **威胁模型外**：root、调试版、已解锁设备取证、恶意无障碍/录屏、OEM 备份例外、导出后云相册同步、系统 picker 云端媒体，均不能靠本应用单独消除，只能如实披露。

## 附录：本地证据索引（tmp/privacy-research/，不提交）

- 官方页面文本：`photopicker.txt`、`pp-standard.txt`、`pp-filter.txt`、`pp-customize.txt`、`saf.txt`、`mediastore.txt`、`mediastore-ref.txt`、`autobackup.txt`、`appelement.txt`、`bc12.txt`、`compat12.txt`、`beh12.txt`、`datastore.txt`、`room.txt`、`netsec.txt`、`internetperm.txt`、`playds.txt`、`pvpolicy.txt`、`pvsigning.txt`、`appsign.txt`、`targetapi.txt`、`mergemanifest.txt`。
- AOSP：`UriGrantsManagerService.java`、`FullBackup.java`（android-16.0.0_r1）、`FullBackup-main.java`、`BackupAgent.java`、`BackupUtils.java`、MediaStore 来源对比记录；Maven：`maven/*.pom`、`*.module`、Coil AAR 解包检查输出。
- 关键外部链接：[Photo Picker](https://developer.android.com/training/data-storage/shared/photo-picker)、[SAF](https://developer.android.com/training/data-storage/shared/documents-files)、[MediaStore 访问媒体](https://developer.android.com/training/data-storage/shared/media)、[Auto Backup](https://developer.android.com/identity/data/autobackup)、[`<application>`](https://developer.android.com/guide/topics/manifest/application-element)、[Android 12 行为变更](https://developer.android.com/about/versions/12/behavior-changes-12)、[Android 12 兼容框架变更](https://developer.android.com/about/versions/12/reference/compat-framework-changes)、[DataStore](https://developer.android.com/topic/libraries/architecture/datastore)、[Room](https://developer.android.com/training/data-storage/room)、[Network Security Configuration](https://developer.android.com/privacy-and-security/security-config)、[INTERNET 权限](https://developer.android.com/reference/android/Manifest.permission#INTERNET)、[Play Data safety](https://support.google.com/googleplay/android-developer/answer/10787469?hl=en)、[Restricted Permissions](https://support.google.com/googleplay/android-developer/answer/14115180?hl=en)、[Play App Signing](https://support.google.com/googleplay/android-developer/answer/9842756?hl=en)、[Sign your app](https://developer.android.com/studio/publish/app-signing)。
