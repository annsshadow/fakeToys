# PhotoMosaic（照片马赛克）

Pure-local Android client for building photo mosaics and photo walls from up to 1000 photos.
This directory is the standalone `photomosaic` Gradle project inside the fakeToys repository.

## Current status

The project started as the t5 compilable foundation skeleton and is now being completed by parallel
t6 (data/import), t7 (render/export) and t8 (Compose UI) work. This branch is **not yet product
accepted**; final verification and independent review belong to t9/t10.

The frozen foundation provides:

- the frozen v1.0 public contract in `app/src/main/java/com/faketoys/photomosaic/contract/`;
- the real `AppContainer` wiring and `AndroidDeviceProfileProvider`;
- the real `ExportTierPolicy` and contract tests;
- the launcher entry point (`ui/PhotoMosaicRoot.kt` is replaced by t8's Compose UI);
- named, compile-ready entry points for t6 (data/import), t7 (render/export/preview/tiles) and t8 (UI).

The t6 data layer now contains the real Room database/DAO, DataStore settings, private working-copy
storage and bounded-import coordinator described below. Render/export and UI status should be read
from their own modules and verification evidence; a compiling tree is not a substitute for device
acceptance.

Authoritative documents (owned by t4, not by this module):

- [Engineering contract](../docs/work/photomosaic/engineering-contract.md)
- [Acceptance criteria](../docs/work/photomosaic/acceptance-criteria.md)
- [Implementation notes: observed toolchain, resolved versions, deviations](../docs/work/photomosaic/implementation-notes.md)

## Toolchain

Versions are pinned in [`gradle/libs.versions.toml`](gradle/libs.versions.toml) and the Gradle wrapper.

| Component | Version |
| --- | --- |
| Gradle wrapper | 9.9.4 (distribution SHA-256 pinned in `gradle-wrapper.properties`) |
| Android Gradle Plugin | 9.5.3 |
| Kotlin | 2.5.0 (built into AGP; the Compose compiler plugin is applied, `kotlin-android` is not) |
| KSP | 2.3.16 |
| Compose BOM | 2026.12.00 |
| Room / DataStore / Coil 3 | 2.8.5 / 1.3.0 / 3.7.0 |
| Coroutines / JUnit 4 | 1.11.0 / 4.13.2 |
| compileSdk | 37.2 (`compileSdk = 37`, `compileSdkMinor = 2`) |
| minSdk / targetSdk | 28 / 37 |
| Java / Kotlin bytecode target | 17 |

Requirements to build:

- A JDK 17 or newer on `JAVA_HOME` or `PATH` (the local verification run used Temurin 25.0.5 with
  bytecode target 17 — no toolchain download is configured, so the build does not need foojay).
- Android SDK platform `android-37.2` and build-tools `37.0.0` installed. Set `ANDROID_HOME` (or
  `sdk.dir` in a local, gitignored `local.properties`).
- Maven access to `google()` and `mavenCentral()` on the first build, or a warm Gradle cache.

On this repository's development machine the JDK, Gradle and SDK above live in the gitignored
`tmp/android-toolchain/`; `source ../tmp/android-toolchain/env.sh` (from this directory) puts them on
`PATH`. That script is local tooling and is never committed; nothing in the project depends on its
path.

There is deliberately no `.env`, signing config, SDK path or machine path in this project. Gradle
user home, Android SDK, caches and signing secrets stay outside the repository.

## Build, test and lint

From `photomosaic/` (Git Bash / Linux / macOS):

```bash
./gradlew :app:assembleDebug :app:testDebugUnitTest :app:lintDebug
```

Without the wrapper you can use a local Gradle 9.9.4 with the same arguments, e.g.
`gradle --no-daemon :app:assembleDebug :app:testDebugUnitTest :app:lintDebug`.
On Linux/macOS, if the checkout did not preserve the executable bit, run `chmod +x gradlew`
once first (CI does this). On Windows Git Bash invoke `./gradlew` directly; `bash ./gradlew`
there can mangle the wrapper's Windows path.

Other useful tasks:

```bash
./gradlew :app:assembleRelease          # unsigned, unminified local release APK
./gradlew :app:testDebugUnitTest        # JVM unit tests (0 failed / 0 skipped is the gate)
./gradlew :app:lintDebug                # lint report: app/build/reports/lint-results-debug.html
```

Outputs:

- Debug APK: `app/build/outputs/apk/debug/app-debug.apk`
- Release APK (local only): `app/build/outputs/apk/release/app-release-unsigned.apk`
- Unit test report: `app/build/reports/tests/testDebugUnitTest/index.html`
- Unit test XML: `app/build/test-results/testDebugUnitTest/TEST-*.xml`
- Lint report: `app/build/reports/lint-results-debug.html` / `.xml` / `.txt`

### Release notes

The release build type is `isMinifyEnabled = false` with no signing configuration, so it produces an
**unsigned** APK. This is a local verification artifact, not a publishable build. A distribution
pipeline must inject its own upload key from CI secrets; never add a keystore, `keystore.properties`
or passwords to this repository. ProGuard/R8 is intentionally off for the MVP; `app/proguard-rules.pro`
is only the opt-in extension point.

## Repository layout

```text
photomosaic/
├── settings.gradle.kts, build.gradle.kts, gradle.properties
├── gradlew, gradlew.bat, gradle/wrapper/…       Gradle 9.9.4 wrapper, checksum pinned
├── gradle/libs.versions.toml                    frozen dependency catalog
├── README.md
└── app/
    ├── build.gradle.kts, proguard-rules.pro
    └── src/
        ├── main/
        │   ├── AndroidManifest.xml              zero permissions, backup/cleartext off
        │   ├── res/xml/                         backup, data-extraction and network rules
        │   ├── res/values/, res/drawable/, res/mipmap-anydpi-v26/   minimal launcher resources
        │   └── java/com/faketoys/photomosaic/
        │       ├── PhotoMosaicApp.kt, MainActivity.kt
        │       ├── di/AppContainer.kt           frozen manual DI wiring
        │       ├── platform/                    real device memory profile
        │       ├── contract/                    frozen public API + ExportTierPolicy
        │       ├── data/                        t6: Room, DataStore, working copies, import (implemented)
        │       ├── render/                      t7: layout planning/matching/generation
        │       ├── media/                       t7: tile cache/loading
        │       ├── export/                      t7: export render/encode/save/journal
        │       └── ui/                          t8: Compose screens/theme/view models
        └── test/java/com/faketoys/photomosaic/
            ├── contract/                        t5 contract tests
            └── data/                            t6 planner, Room mapping, recovery and coordinator tests
```

### Ownership boundaries

| Area | Owner | Notes for this skeleton |
| --- | --- | --- |
| `contract/`, `di/AppContainer.kt`, `platform/AndroidDeviceProfileProvider.kt`, `ui/PhotoMosaicRoot.kt`, build files | t5 | Frozen public signatures; do not edit silently. |
| `data/` Room/DataStore/working-copy implementations and import coordinator | t6 | Keep the public constructor signatures and behavior documented in the implementation notes. |
| `render/`, `media/`, `export/` placeholders and engine implementations | t7 | `engine/` must stay free of `android.*` / `androidx.*` imports. |
| `ui/` beyond the root placeholder | t8 | `PhotoMosaicRoot(container: AppContainer)` stays the entry point. |
| Independent verification | t9 | Do not treat the placeholder build as product acceptance. |

`AppContainer` is constructed once in `PhotoMosaicApp.onCreate()`. It creates an application-scoped
`CoroutineScope(SupervisorJob() + Dispatchers.Default)` and passes it to the stateful collaborators.
Placeholder constructors must accept those parameters even though they do not use them yet.

## Dependencies

The allowed dependency set is the contract §2.2 whitelist, materialised one-to-one in
`gradle/libs.versions.toml`. All implementation/ksp/debug/test entries are declared; nothing
speculative is added. Versions are exact — no dynamic `+`, no `SNAPSHOT`, no release candidates.

- `[libraries]` must stay **before** `[plugins]` in the TOML (Gradle 9.9.4 requirement).
- Plugins are `com.android.application`, `org.jetbrains.kotlin.plugin.compose`, and
  `com.google.devtools.ksp`. AGP 9 supplies Kotlin itself, so `org.jetbrains.kotlin.android` must not
  be added and Kotlin options go in the top-level `kotlin { compilerOptions { … } }` block.
- Explicitly excluded: `androidx.work`, `coil-network-*`, OkHttp, Retrofit, Ktor client, Volley,
  Cronet, Firebase, GMS/Play Services, telemetry SDKs, AdMob, Conscrypt, security-crypto,
  ExifInterface, Navigation, and any JVM test library on the release classpath.
- Adding or upgrading a dependency is a contract change; update the contract and record the
  resolved version and source evidence in the implementation notes.

Room's KSP schema location is `app/schemas`; the exported version-1 schema is committed at
`app/schemas/com.faketoys.photomosaic.data.local.PhotoMosaicDatabase/1.json` for migration review.

## Data layer and import (t6)

- **Persistence:** Room entities/DAO with foreign-key cascade, exported schema and an explicit
  migration policy; `RoomProjectRepository` exposes project summaries and settings, while
  `PreferencesSettingsRepository` persists `AppSettings` through DataStore.
- **Private working copies:** imports decode into the app's no-backup directory as
  `<projectId>/<photoId>.jpg` (plus a `.part` staging name while writing). Originals are only read
  through the system picker; they are never edited or deleted.
- **Bounded import:** the coordinator accepts URI batches, rejects overlaps and concurrent starts,
  hashes URI identities, enforces the 1000-photo project quota, registers `IMPORTING` rows first and
  copies with at most two workers. It reports `received = accepted + duplicate + overQuota` and
  `accepted = ready + failed + cancelled`; failure reasons are classified per item.
- **Honest recovery:** cancellation keeps only already-started copies, removes queued rows/files and
  counts them as cancelled. Startup recovery deletes stale `IMPORTING` rows/orphans while retaining
  `READY` and `UNAVAILABLE` copies, and refuses filesystem reconciliation when the database cannot
  be read.
- **Tests:** `ImportPlannerTest` (hashing, MIME, quota/order), `EntityAndSettingsCodecTest` (Room
  mapping/settings/summary), `WorkingCopyReconcilerTest` (path safety and orphan cleanup) and
  `ImportCoordinatorTest` (success, failures, cancellation, concurrency, retry, removal, recovery).
  Run `./gradlew :app:testDebugUnitTest --offline` from this directory. Detailed design and
  evidence are recorded in the implementation notes linked above.

## Privacy and data boundaries

- The manifest declares **no `<uses-permission>`**. There is no network, media, storage, location,
  notification, wake-lock or foreground-service permission, and `usesCleartextTraffic="false"` with
  a network-security config that forbids cleartext.
- `android:allowBackup="false"`, `android:fullBackupContent="@xml/backup_rules"`,
  `android:dataExtractionRules="@xml/data_extraction_rules"`: every domain is excluded from cloud
  backup, device-to-device transfer and cross-platform transfer.
- Working copies belong under `<noBackupFilesDir>/working/<projectId>/<photoId>.jpg`; the original
  user photo is never modified or deleted by this app. `FileWorkingCopyStore` already derives and
  canonical-checks that path; it writes nothing in the skeleton.
- An output copy is written only by an explicit export action, through MediaStore (API 29+) or SAF.
  The skeleton contains no export writer.
- Debug and release are not debuggable in production: release defaults to non-debuggable because
  `android:debuggable` is omitted. Debug builds get the normal debug default.

The source picker may show cloud-backed items supplied by the system picker; the app itself has no
network capability. Photos originating from cloud sources may be temporarily unavailable offline
until the system provides them. Export does not force gallery cloud sync.

## Known deviations from the frozen build description

All are recorded with evidence in the implementation notes; public signatures, constants, paths
and security attributes are unchanged.

1. **debuggable omitted**: the contract sketch lists `android:debuggable="false"`, but lint's fatal
   `HardcodedDebugMode` check rejects it and it would also make debug builds non-debuggable. Release
   defaults to false (verified in the merged release manifest).
2. **compileSdk 37.2**: the installed platform is `android-37.2` and Compose BOM 2026.12.00 needs at
   least 37.1, so the build uses `compileSdk = 37` plus `compileSdkMinor = 2`.
3. **build-tools 37.0.0 pinned**: `buildToolsVersion = "37.0.0"` pins the installed, validated
   build-tools revision for reproducible resource compilation and APK inspection.

## CI

## 2027-01-02 体验与画质升级

马赛克引擎从单一整图平均色升级为 3×3 空间感知 Lab 匹配 + 逐格仿射色彩迁移，网格最高 40×40；编辑器的缩放控件上移到画布内悬浮胶囊，底部调整为可展开的大控件面板；导出支持 JPG/PNG、2K–12K 设备安全档位与 JPEG 质量 92/97/100。详见 [升级报告](../docs/work/photomosaic/2027-01-02-ux-upgrade-report.md)。

If present, the module workflow is [`.github/workflows/photomosaic-ci.yml`](../.github/workflows/photomosaic-ci.yml)
and is registered in `scripts/workflow-gate-contract.yml`. It runs only the same deterministic JVM
gates as local development; device/performance acceptance remains t9 work.
