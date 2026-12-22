# t998 时间与时区一致性审计（UTC/本地混用、日期边界、无时区列）

范围：`laiyipao/server`（Go）与 `oa4rust/backend`（Rust）。结论：**1 处真缺陷（已修）**，其余为已钉住的约定、展示层字符串或部署依赖。

## 1. 取证口径

### laiyipao/server
- 业务时区单一来源：`internal/domain/telemetry.go:16`（`BusinessTimeZone = "Asia/Shanghai"`）；`internal/config/config.go:134` 直接引用；`internal/service/service.go:57` 的 `businessLocation` 由 `loadBusinessLocation` 加载（`service.go:81-93`，tzdata 缺失时回退固定 +08:00 并告警）。
- 数据库会话时区：`config.go:212,598`（`DB_TIMEZONE` 默认 `BusinessTimeZone`）；`internal/store/store.go:35-44` 兜底、`:93` 与 `:308` 逐连接设置；`store/timezone_test.go` 钉住默认值。
- 列类型：`migrations/` 42 个 SQL 文件里只有 `TIMESTAMPTZ`（55 次），**没有裸 `TIMESTAMP` 列** → 「无时区列存本地时间」在 laiyipao 不适用。
- 日界用法：`service.go:65-79` 的 `businessDayWindow` / `businessWindowLabels`；`game.go:1671-1679` 的 `periodStart` 先 `In(businessLocation)` 再截断（注释记录 R92 的修复：改前是宿主机 `time.Local`）；`economy.go:480-515` 签到日改由 Go 的 `periodStart` 生成字符串（R89，不再让 PG 会话做 timestamptz→date）。
- SQL 侧日界：`stats.go:161,225,254,261,263,364-371`、`retention.go:54-61`、`telemetry.go:132`、`battle_efficiency.go:146` 均显式 `AT TIME ZONE 'Asia/Shanghai'`，与 Go 侧同一业务日界。
- 赛季 DATE：`season.go:38-58` 的 `seasonDay` 只取 DATE 的 Y/M/D 再以业务时区构造零点；`httpapi/handlers_admin.go:1083-1093` 用 `time.ParseInLocation(..., time.UTC)` 解析管理员输入的 `YYYY-MM-DD`（DATE 值，Y/M/D 不受时区影响），随后按业务日解释 → 一致。

### oa4rust/backend
- 约定（仓内文档）：`docs/plans/f2e-endpoint-tracker.md:83-95`「时区同族扫描」明确 `x_record.create_time` 是 **UTC 裸时间**；日界先换算业务日再转 UTC 比较；已知遗留 `bbs_core_entity` 的 `now_text` 写本地时间。
- 时间来源计数（708 个非 generated 的 .rs）：`Utc::now()` 149、`naive_utc()` 89、`Local::now()` 13、`naive_local()` 4。
- 列类型：大量无时区 `TIMESTAMP`（如 `backend/migrations/020_create_processplatform_tables.sql:12-25` 的 `x_task.start_time/end_time/create_time`，`:62/:88` 的 `completed_time TIMESTAMP DEFAULT CURRENT_TIMESTAMP`），新表也有 `TIMESTAMPTZ`（`036_create_additional_tables.sql:200`）。
- SQL 内的 `NOW()`/`CURRENT_TIMESTAMP`：882 处。它们把 timestamptz 赋给 timestamp 列时会按 **数据库会话时区** 折成墙钟；仓内没有任何设置会话时区的代码。按 UTC 约定，这要求数据库服务器会话为 UTC（部署前提，见 §4）。

## 2. 判定表

| # | 位置 | 来源/写入 | 存储/格式 | 判定 | 理由 |
|---|------|-----------|-----------|------|------|
| 1 | `processplatform_service_processing/src/lib.rs:4182-4185` | Rust `Local::now().naive_local()` | `pp_c_taskcompleted."xcompletedTime"`/`xupdateTime`/`update_time`（TEXT，`032_create_assemble_control_tables.sql:371` 等） | **真错位（已修）** | 同一语义字段在别处写 `NOW()`（`x_workcompleted.completed_time`，lib.rs:2460/4204），本 crate 其余写入是 `naive_utc()`。+08 主机上快 8 小时，TEXT 列按字符串排序会混基。 |
| 2 | `processplatform_service_processing/src/lib.rs:4367-4370` | 同上 | 同上 | **真错位（已修）** | 同上。 |
| 3 | `processplatform_service_processing/src/u2.rs:2674-2677` | 同上 | 同上 | **真错位（已修）** | 同上（`x_task.end_time = NOW()` 在同一事务内，两者口径必须一致）。 |
| 4 | `file/src/lib.rs:406,410,481,485,704,770,907` | `Local::now().to_rfc3339()` | 响应元数据字符串（createTime/updateTime） | 约定不一致（展示层，低危） | 带显式偏移的 RFC3339 是无歧义瞬间；但与其它接口的无偏移裸串格式不统一。改它会变 API 输出格式，不在最小面内。 |
| 5 | `program_center_core_entity/src/handlers/application.rs:162`、`shared_db/src/error.rs:274` | `Local::now().format(...)` | 响应/日志文本 | 非候选 | 只用于展示/日志，不落库、不参与比较。 |
| 6 | `attendance_assemble_control/src/lib.rs:8411-8416` 的 `business_today_from_unix` | unix 秒 + 8h | 业务日字符串 | 约定一致 | 与文档里已修的同族缺陷同一口径（固定 epoch 用例）。 |
| 7 | `calendar_assemble_control/src/lib.rs:56,129-140` | 用户配置 `defaultTimeZone` | 配置 JSON（默认 UTC+8） | 非候选 | 是该模块的显示/解释配置，不与库内时间比较；测试覆盖 UTC+0/UTC+8。 |
| 8 | `organization_assemble_control/src/u2_helpers.rs:47` | `NaiveDate::parse_from_str` | 入参校验 | 非候选 | 只校验 `YYYY-MM-DD` 形状，不涉及瞬间。 |
| 9 | `x_task.start_time/end_time` 等 `NOW()` 写入（882 处） | PG 会话时区 | `TIMESTAMP` | 约定依赖（部署前提） | 若会话为 UTC，则与 UTC 裸时间约定一致；若为本地时区则错位。见 §4。 |
| 10 | laiyipao 的 `AT TIME ZONE 'Asia/Shanghai'` 字面量（stats/retention/telemetry/battle_efficiency） | SQL 常量 | `TIMESTAMPTZ` | 约定依赖 | 与 `DB_TIMEZONE` 可配置项可能分叉：改 `DB_TIMEZONE` 不会改这些字面量。默认值相同，当前一致。 |

## 3. 修复与验证

修复：`processplatform_service_processing/src/lib.rs` 新增 `completed_time_now()`，统一 `Utc::now().naive_utc().format("%Y-%m-%d %H:%M:%S")`；`lib.rs` 两处与 `u2.rs` 一处改为调用它。

测试：`src/completed_time_tests.rs`（`completed_time_uses_utc_wall_clock`）断言返回值落在当前 UTC 墙钟附近。
- 修前（helper 保留原 Local 实现）：**红**，`completed_time 不是 UTC 墙钟：2026-12-21 17:25:26 不在 [2026-12-21 09:25:26.089583500, 2026-12-21 09:25:26.090566100] 内`。
- 修后：**绿**。
- 注入反证：把 helper 改回 `Local::now().naive_local()` → **红**（`17:27:27` vs `[09:27:27...]`）；还原后 `lib.rs` SHA256 `9813B9276F8D9472CDB342886D86CFE278FC4FC5B81DACF7C94AF734D32F6E83`、`u2.rs` `13560DC0F417430AD0CD3A827BB25027EB7E31969F11F272C1AB15ABDFA3A091` 与注入前一致，测试绿。
- 说明：TZ=UTC 的运行环境里该测试对 Local 实现不具判别力（两者相同）；本机 TZ=Asia/Shanghai，红/绿可判。

## 4. 门禁

- `cargo fmt --all -- --check`：EXIT=0。
- `cargo test -p processplatform_service_processing`：287 passed；8 failed；39 ignored。8 个失败均为需要真实数据库的既有用例（`t210_null_row_tests` 6 个、`u2::security_gate_tests` 的 maintenance 2 个），与本次改动无关；新增测试在 287 个通过项内。
- `docs-integrity`（`node scripts/check-docs-integrity.mjs`）：EXIT=0，59 份 solutions，失效 0，tracked 7796。
- 全量 `cargo test --workspace`：本机新 target dir 下 `printpdf` 链接失败（`x86_64-w64-mingw32-gcc`：`export ordinal too large: 78540`），属于工具链/环境限制，与本次改动无关；改用目标 crate 全量测试与 workspace `cargo check` 覆盖。
- `cargo check --workspace --all-targets`：EXIT=0。

## 5. 遗留与建议

1. 部署约束：无时区 `TIMESTAMP` 列 + 882 处 `NOW()` 依赖数据库会话时区为 UTC；建议在连接建立时显式 `SET TIME ZONE 'UTC'`（或在 DSN 里固定），把约定变成配置而非默认值。
2. laiyipao 的 SQL 字面量 `'Asia/Shanghai'` 可考虑改由 `DB_TIMEZONE` 注入，避免与 `DB_TIMEZONE` 分叉。
3. `file` crate 的响应时间字符串建议统一成一种格式（裸 UTC 或带偏移的 RFC3339），属于 API 变更，另行评估。
