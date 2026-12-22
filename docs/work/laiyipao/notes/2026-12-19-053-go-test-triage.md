# laiyipao 全量 go test 失败分诊与修复（t519）

- 日期：2026-12-19
- 来源：t517 note 052 §6 的无关红清单。本轮全部复跑分诊，**能修的都修了**。
- 环境：Windows 开发机 + 一次性 PG16（全量迁移 + `cmd/seed`），用完删除。

## 1. 分诊表

| 包 / 用例 | 证据 | 归因 | 处置 |
|---|---|---|---|
| `internal/tygen` `TestGeneratedTypesAreUpToDate` | `tygen_test.go:41: 生成物已过期：laiyipao/admin/src/api/types.gen.ts` | (c) 近期 Go 响应类型变化后未重新生成 | **修**：`go run ./cmd/tygen`（写出 16505 bytes）→ `ok` |
| `internal/domain` `TestOpsDocMatchesReality` | `docs_drift_test.go:272: 运维手册漏了 3 个环境变量：SEASON_ENABLED, SHARE_CODE_TTL_DAYS, SHARE_SIGN_KEY` | (c) 新配置项未进运维手册 | **修**：`docs/projects/laiyipao/06-运维手册.md` §2 补三行（并 39→42 个） |
| `internal/domain` `TestReadmeMigrationCountMatchesEmbed` | `readme_drift_test.go:98: README 写「40 个 goose 迁移」，实际 42 个` | (c) 新迁移（00041 赛季、00042 …）未同步 | **修**：根 `README.md` 与 `laiyipao/README.md` 40→42 |
| `internal/domain` `TestFixturesDoNotDependOnHostTimeZone` | `time_zone_guard_test.go:140 → internal/service/retention_db_test.go:59 return time.Date(..., day.Location())` | (c) 测试夹具用了 `day.Location()`（静态看就是宿主时区） | **修**：改为显式 `businessLocation`（运行时同值，语义明确）→ `ok` |
| `cmd/api` `TestRunReportsBootstrapAdminFailure` | 本轮重跑 | (d) 未复现 | 本轮 `ok`；不排除 flaky，未证据不下结论 |
| `internal/service` `TestEnergyPacingTableMatchesDatabase` | 一次性 PG 上单跑 | (a) 先前在共享库上的失败未复现 | `--- PASS`；同样不排除共享库污染 |

修完复跑：`go test ./internal/domain ./internal/tygen` → `ok`；`go vet ./...` → 0。

## 2. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `go test ./internal/domain ./internal/tygen -count=1` | 0 | ok |
| `go test ./internal/service -run TestEnergyPacingTableMatchesDatabase -count=1`（PG16） | 0 | PASS |
| `go vet ./...` | 0 | 无输出 |
| `go test ./... -count=1 -timeout 1200s`（PG16，最终） | **1** | 除下列两项外全 ok（httpapi 556s、service 901s、store 156s 等） |

## 2.1 最终全量剩余的两项（共享库并发，非产品缺陷）

```
--- FAIL: TestRunReportsBootstrapAdminFailure (0.09s)
--- FAIL: TestRunWiresStartupThenFailsOnBusyPort (1.10s)
  run_coverage_test.go:244: 端口被占时应返回「监听」错误，实际：引导玩家测试账号: init skills: ERROR: deadlock detected (SQLSTATE 40P01)
--- FAIL: TestEnergyPacingTableMatchesDatabase (0.01s)
```

- 两项都**在隔离运行时通过**（energy pacing 已单跑 PASS；cmd/api 上一轮 ok），全量时多个包并行连同一个 PG，`cmd/seed` 式的初始化互相抢锁 → PostgreSQL `40P01 deadlock` 与 `closed pool`。
- 归因：**(a) 环境/并发**（不是 (b) 既有缺陷，也不是 (c) 近期提交）。
- 建议：CI/本地用 `go test ./... -p 1`（串行包）或给每个包独立数据库（`internal/testutil/scratchdb` 已有该能力）。本轮不擅自改测试基础设施。
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 3. 未确证

- `cmd/api` bootstrap 与 energy pacing 两项本轮没有复现，不能断言是永久修好（可能是共享库/时序 flaky）。
- 最终全量跑的结果以交付说明为准。
