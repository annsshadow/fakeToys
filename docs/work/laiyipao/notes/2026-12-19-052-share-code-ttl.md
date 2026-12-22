# 分享码过期口径：服务端 TTL + 前端过期提示（t517）

- 日期：2026-12-19
- 性质：收尾 attempt 3。实现主体已由本任务早前 attempt 落在工作树，本轮负责**核对、补红、验证**。

## 1. 取证

| 事实 | 位置 |
|---|---|
| 分享码 payload 只有 `level_id / user_id / business_day`，HMAC-SHA256 签名 | `laiyipao/server/internal/domain/share.go:50-53`、`:92-105`、`:112-129` |
| 业务日归一（Asia/Shanghai） | `domain/share.go:58-60`（`TelemetryDay`） |
| 生成/解析业务入口 | `laiyipao/server/internal/service/share.go`（`share.go:93` 返回 `domain.ErrShareCodeExpired`） |
| 前端落地页解析与错误处理 | `laiyipao/miniapp/src/pages/share/share.vue`（过期分支 `:76`）、`shareLanding.ts` |

## 2. 设计（最小改动、旧码兼容）

**复用 payload 里已有的 `business_day` 当时间戳**，不新增字段、不改签名格式：

- `domain.ShareCodeExpired(businessDay, now, ttlDays) (bool, error)`（`domain/share.go:62-86`）：纯函数、时钟注入；以 `now` 的 Asia/Shanghai 业务日与生成业务日的**日历日差**为准，`days >= ttlDays` 即过期（**满 30 天即过期**）。
- TTL：`domain.ShareCodeTTLDefaultDays = 30`；配置 `config.ShareCodeTTLDays`（`config.go:244-246`，环境变量 `SHARE_CODE_TTL_DAYS`，默认 30，`config.go:607-608`），一致性由 `config/share_ttl_test.go` 钉住。
- **旧码口径**：所有历史码都带 `business_day`，因此旧码同样受 TTL 约束（不需要迁移、不需要宽限字段）；`ttlDays <= 0` 关闭过期（兼容档/测试用）。畸形 `business_day` → 返回错误，调用方按无效码处理（fail-loud）。
- 错误出口：`domain.ErrShareCodeExpired`（`share.go:28/33`）→ `httperr` 410 `share_expired`「分享链接已过期」（`httperr.go:184`、`codes.go`），并在哨兵登记表登记（`sentinel_classification_test.go:92/209`）。
- 前端：410/`share_expired` → `share.vue:76` 显示「分享链接已过期」，不跳关；`share.test.ts:120-127` 覆盖。

## 3. 本轮补红：陈旧 e2e 契约

全量带库跑发现 `TestE2EShareOldBusinessDayStillValid` 红 —— 它钉的是旧口径「分享码无 TTL，2020 年的码仍 200」，与 captain 拍板的新口径冲突。已改写为 `TestE2EShareTTLPolicy`：

- 2020-01-01 的合法签名码 → **410 share_expired**；
- 今天业务日的码 → 200 且 `level_id=9`。

实跑（一次性 PG16，全量迁移 + seed）：

```
=== RUN   TestE2EShareTTLPolicy
--- PASS: TestE2EShareTTLPolicy (0.07s)
=== RUN   TestEverySentinelErrorIsClassified
--- PASS: TestEverySentinelErrorIsClassified (0.03s)
=== RUN   TestSentinelRegistryMatchesSource
--- PASS: TestSentinelRegistryMatchesSource (0.03s)
ok  github.com/laiyipao/server/internal/httpapi  0.183s
```

## 4. 注入反证（时钟边界）

把 `domain/share.go` 的 `days >= ttlDays` 改成 `days > ttlDays`（第 30 天不再过期）：

```
before 10E41C63EB259B5F96F50F82759F29A3A357045340C93E702B3B3CB4CB104F8E
--- FAIL: TestShareCodeExpiredBoundary/第30天-满期即过期
    share_expiry_test.go:50: ShareCodeExpired("2026-11-19", 2026-12-19 12:00:00 +0800, 30)=false，期望 true
after  10E41C63EB259B5F96F50F82759F29A3A357045340C93E702B3B3CB4CB104F8E
sha256_equal=True；还原后 ok
```

## 5. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `go test ./internal/domain ./internal/config ./internal/service -run Share` | 0 | 三包 ok |
| `go test ./internal/httpapi -run 'TestE2EShareTTLPolicy|Sentinel'`（一次性 PG16） | 0 | 3 passed |
| miniapp `npm run type-check` | 0 | vue-tsc 通过 |
| miniapp `npm run type-check:test` | 0 | tsc 通过 |
| miniapp `npx vitest run src/pages/share/share.test.ts` | 0 | 12 passed |
| miniapp `npm test`（全量） | 0 | 2682 passed / 2 skipped |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 全量 `go test ./...` 的其它红（与本任务无关，未 bisect）

带库全量跑还有这些失败，名字/领域都不涉及分享码，判断为当前共享工作树里其它在途改动或环境原因，**未逐条排查**：

- `cmd/api`: `TestRunReportsBootstrapAdminFailure`
- `internal/domain`: `TestOpsDocMatchesReality`、`TestReadmeMigrationCountMatchesEmbed`、`TestFixturesDoNotDependOnHostTimeZone`
- `internal/service`: `TestEnergyPacingTableMatchesDatabase`
- `internal/tygen`: `TestGeneratedTypesAreUpToDate`

## 7. 未确证

- 部署后的真机/微信环境验证未做。
- 上面第 6 节的五项未 bisect 到根因。
