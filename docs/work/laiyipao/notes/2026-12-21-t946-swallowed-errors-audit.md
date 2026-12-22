# t946：laiyipao server 吞错误审计（_ = err / 只记日志 / 忽略 unmarshal）

- 日期：2026-12-21
- 范围：`laiyipao/server`（Go 后端）；admin / miniapp 未改动
- 方法：全仓正则 + 行级脚本扫描（只扫生产文件，排除 `_test.go`），再逐点人工判定

## 结论

1. **生产请求路径上真正的吞错误只有 1 处**：`build_parts.go` 的 `skillsRowsToMaps`
   行迭代结束后不查 `rows.Err()`。已修（见「修复」）。
2. 其余位点全部判定为可忽略或非候选：Close/Rollback、`hash.Write`、`reflect.MapRange`、
   类型断言、有意可用性降级、压测/诊断工具等，理由见判定表。
3. 结构性检查结果：生产代码的事务 `Commit` 全部检查错误；goroutine 里的错误全部汇总回
   主协程；生产代码没有 `, _ := strconv.*`；`json.Unmarshal` 的生产位点全部检查错误。

## 判定表

### A. `_ =` 丢弃返回值（生产代码）

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| `internal/service/stats.go:359` `defer func() { _ = tx.Rollback(ctx) }()` | 非候选 | Rollback 在 defer 里没有可用的错误出口，事务主体错误已返回；Go 惯例。 |
| `internal/service/loadout.go:64` `_ = i` | 非候选 | `i` 是循环下标，不是错误（消音写法，可删但不改行为）。 |
| `internal/domain/engine_combat.go:641-642` `_ = resisted` / `_ = spec` | 非候选 | 计算了但未使用的值，不是错误。 |
| `internal/httpapi/metrics_baseline.go:209` `_ = filepath.Walk(...)` | 非候选 | 仅 `metrics_baseline_test.go` 使用的诊断辅助；目录不可读时报告为空，测试断言会红，不会静默通过；回调对读文件错误也返回 nil（best-effort 扫描）。 |
| `internal/domain/hash.go:20`、`internal/domain/replay.go:228/234/239` `_, _ = h.Write(...)` | 非候选 | `hash.Hash.Write` 文档保证永不返回错误。 |
| `internal/domain/damage.go:559` `q, _ := bits.Div64(hi, lo, uc)` | 非候选 | 只要商，余数无意义；除数为 0 时 panic 而不是返回错误。 |
| `internal/httpapi/httperr/httperr.go:104` `reqID, _ := c.Locals("trace_id").(string)` | 非候选 | 类型断言；空值由下一行 `reqID == ""` 兜底成 `-`。 |
| `internal/testutil/scratchdb/scratchdb.go:133/290` `_, _ = p.Exec(DROP DATABASE ...)` | 非候选 | 测试库清理，尽力而为。 |
| `cmd/playertest/main.go:262-267` `if rows.Scan(&id) == nil` 且不查 `rows.Err()` | 非候选（低） | 压测工具，不是用户请求路径；消费端 `main.go:370-373` 已对短 id 列表做防御（`i >= len(ids)`）。 |
| `cmd/smoke_restore/main.go:464` `strconv.Atoi(prefix)` 失败 `continue` | 非候选（低） | 跳过非数字迁移文件名；全坏时 `:470` 会显式报错。 |

### B. `json.Unmarshal`

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| `internal/domain/reaction_timeline.go:48-70` `UnmarshalJSON` | 非候选 | 先按事件数组解，失败再按包装对象解；**两个分支都失败时返回错误**。是有意的双形状兼容，不是吞错。 |
| 其余生产位点（`adminapi.go`、`adminuserdetail.go`、`adminbattledetail.go`、`admin.go`、`economy.go`、`presets.go`、`level_authority.go`、`mail.go`、`build_parts.go`、`gems.go`、`game.go`、`progression.go`、`loadout_attacker.go`、`recompute_engine.go`、`auth.go`、`config.go`、`share.go`） | 非候选 | 每一个都 `if err := json.Unmarshal(...); err != nil { return ... }`。 |
| `adminapi.go:2127/2474` 注释记录的历史 `err == nil` / `_ =` 吞错 | 非候选（已修） | 注释说明此前已改成 fail-loud。 |

### C. 事务 Commit / Rollback

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| `seeder/seed.go:80`、`service/adminuserdetail.go:170`、`service/mail.go:207`、`service/player_account.go:336`、`service/telemetry.go:154` | 非候选 | Commit 错误全部检查并返回。 |
| `store/pool_wrap.go:194` `err := tx.t.Commit(ctx)` | 非候选 | 包装层返回错误给调用方。 |
| 所有 `defer tx.Rollback(...)` | 非候选 | 惯例：提交成功后 Rollback 是空操作，失败时已有主错误。 |

### D. goroutine 内错误

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| `httpapi/routes.go:574/578` | 非候选 | `errProf` / `errAcct` 在 `wg.Wait()` 后返回。 |
| `service/service.go:1444` | 非候选 | `tokErr` 汇总后处理。 |
| `service/game.go:650/656` | 非候选 | `werr` / `berr` 在 `:666/:669` 返回。 |
| `service/stats.go:397` | 非候选 | `errs[]` 逐条检查后返回。 |
| `service/adminuserdetail.go:199` | 非候选 | `errs[9]` 汇总后返回。 |
| `httpapi/middleware.go:402` panic recover | 非候选 | 记录堆栈并返回 500。 |

### E. `strconv.Atoi` / `ParseInt`

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| 生产代码 | 非候选 | 全仓没有 `, _ := strconv.*`（只有测试与注释）。 |

### F. rows 迭代（脚本扫描 `for X.Next()` 是否在同一函数内查 `X.Err()`）

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| `internal/service/build_parts.go:205` `skillsRowsToMaps` | **候选 → 已修** | 连接中途断开时 `Next()` 静默返回 false，会把半份构筑当成功返回；该函数注释已写明后果（回放哈希漂移把诚实玩家误判成作弊）。 |
| `cmd/playertest/main.go:262` | 非候选（低） | 压测工具，同 A 段。 |
| `internal/service/normalize.go:103/143` `iter.Next()` | 非候选 | `reflect.MapRange`，不是数据库行。 |
| 其余全部行迭代 | 非候选 | 要么 `return ..., rows.Err()` 收尾，要么循环后显式检查 `rows.Err()`。 |

### G. `err == nil` 反向分支 / `err != nil → continue`

| 位点 | 判定 | 理由 |
| --- | --- | --- |
| `service/service.go:508` | 非候选 | `:525` 已区分 `pgx.ErrNoRows`（走建号）与其他错误（返回）。 |
| `service/service.go:815` | 非候选 | 唯一键撞车重试；非 23505 立即返回，5 次后显式报错。 |
| `service/level_authority.go:353/373` | 非候选 | 有注释的可用性降级（读库失败退回生成器，避免 500）。 |
| `httpapi/httperr/classify.go:43`、`httperr.go:98` | 非候选 | nil 检查。 |
| `service/telemetry.go:58` `json.Marshal` 失败 `continue` | 非候选（低） | 遥测尽力而为；props 已过 `SanitizeTelemetryProps` 消毒，Marshal 失败基本只可能是 NaN 等。 |
| `cmd/smoke_restore/main.go:464` | 非候选（低） | 同 A 段。 |

### H. 其它检查

| 检查项 | 结果 |
| --- | --- |
| `.Encode(` | 生产仅 `url.Values.Encode()`（无 JSON 编码错误面）。 |
| `io.ReadAll` | 生产仅 `economy.go:48`（微信 code2session），错误已检查。 |
| `recover()` | 只有 middleware 的 panic 处理。 |
| 空 `if err != nil {}` 体 | 全仓无。 |
| `bufio.Scanner` 循环 | 无。 |
| `time.Parse` / `os.*` 写操作忽略错误 | 无。 |

## 修复

`internal/service/build_parts.go` `skillsRowsToMaps`，循环后补：

```go
if err := rows.Err(); err != nil {
    return nil, nil, nil, fmt.Errorf("iterate skills rows: %w", err)
}
```

最小面：只补检查，不放宽也不改变正常路径；错误保留 `%w` 便于 `errors.Is`。

## 测试与反证

- 新增 `internal/service/build_parts_test.go` 的 `TestSkillsRowsToMapsRowsErrPropagates`：
  复用已有的 `threeElementRows` 正常行，只把 `Err()` 覆盖成注入错误。
- **先红**：加检查前运行 → FAIL（`行迭代错误必须上抛 ... <nil>`），证明测试能失败。
- **后绿**：加检查后 `TestSkillsRowsToMaps*` 三个测试全 PASS。
- **注入反证**：仅移除该三行检查 → 该测试精确红；还原后
  `build_parts.go` SHA256 = `705DC6BC6B9CDC333F9BAE9A0801E5BE366E279A8B4FC5BC4D09D9260D2B9DCA`
  与注入前一致。

## 门禁

- `gofmt -l .`：无输出。
- `go vet ./...`：0。
- 全量 `go test ./... -p 1 -timeout 30m`（TEST_DATABASE_URL 指向 127.0.0.1 测试库）：exit 0
  （`internal/httpapi` 544.891s、`internal/service` 920.891s、`internal/domain` 9.716s）。
- admin：未改动；`npm run type-check`（vue-tsc）exit 0；定向 vitest
  `tests/api-index.test.ts` + `tests/adminListInvariants.contract.test.ts`：45 项全过。
- `node scripts/check-docs-integrity.mjs`：失效 0（tracked 7703，.tmp-* 0，规模指标 5 项）。
