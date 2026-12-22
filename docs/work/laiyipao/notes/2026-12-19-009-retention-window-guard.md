# 留存接口窗口守卫：跨度上限 + from/to 校验

- 日期：2026-12-18（工作树取证时间）
- 任务：t374（round3 清单第 8 项，取证由 t372 完成）
- 范围：`laiyipao/server/internal/service/retention.go`、`laiyipao/server/internal/httpapi/handlers_retention.go`（未改）、
  带库测试两份、本文件
- 编号说明：原为 008（与 `2026-12-19-008-season-framework-design.md` 同号），依 captain 指示改为 009；
  同目录的 009 现与 `2026-12-19-009-fuzz-targets.md` 同号（该号并非空闲，已在回报里指出），靠文件名区分。
  若后续统一重编，按创建时间顺延即可。

## 1. 复核取证（先确认缺口存在）

读了 `retention.go` 的 `AdminRetentionCohorts`、`handlers_retention.go` 的 `adminRetention` 与
`middleware.go` 的 `queryTimeRange`：

- `queryTimeRange`（handler 层）：**已经**有「两端都给了且 from 不早于 to → ErrBadInput」的校验，
  但它是 handler 层，且只在**两端都显式给**时生效。
- `AdminRetentionCohorts`（service 层）：**没有任何校验**，直接把 from/to 归一日后发给 SQL。
  因此 `from=2000-01-01`（to 省略 → 默认今天+1）会对表达式索引做 9000+ 天的范围扫描，
  且绕过 handler 的其它调用方完全不受保护。
- 结论：**跨度上限缺口确实存在**；「from>to」在 handler 已有，但 service 层没有。

因此本轮把校验放进 service（单一收口），handler 不动（默认值语义保持原样）。

## 2. 改动

`internal/service/retention.go`：

- 新增 `const MaxRetentionWindowDays = 366`。
  **依据**：留存看板按「年」对账已经够用（366 覆盖闰年），默认只看最近 14 个业务日；
  更大的窗口只会让索引范围扫描无界增长，对看板没有额外价值。
- `AdminRetentionCohorts` 开头：
  - `from` 不早于 `to` → `ErrBadInput`，消息 `留存窗口无效：from=... 必须早于 to=...`；
  - 跨度超过上限 → `ErrBadInput`，消息 `留存窗口过大：<n> 天超过上限 366 天（from=... to=...）`；
  - 跨度用 `AddDate(0,0,1)` 逐日计数（不依赖时区有无夏令时）。
- `ErrBadInput` 经 `httperr` 映射为 **400 `bad_input`**（`httperr/codes.go:92`、`error_entry_test.go:335`）。
- 默认窗口（无 from/to）仍由 handler 取「最近 14 个业务日」，响应形状（JSON 数组）与数值口径不变。

## 3. 测试

新增（带库）：

- `internal/service/retention_db_test.go`
  - `TestAdminRetentionCohortsRejectsInvertedWindow`：from == to → `ErrBadInput` 且含「留存窗口无效」；
  - `TestAdminRetentionCohortsRejectsOversizedWindow`：367 天 → `ErrBadInput` 且含「367 天超过上限 366 天」；
  - `TestAdminRetentionCohortsAcceptsMaxWindow`：恰好 366 天 → 允许（边界不误杀）。
  - 既有的正常窗口用例（`...DedupAndBusinessDay`）继续钉住 D1/D7 数值口径。
- `internal/httpapi/handlers_retention_test.go`（新）
  - `TestAdminRetentionWindowGuard`：`?from=2000-01-01&to=2001-01-01` 与 `?from=2026-01-02&to=2026-01-01`
    都返回 400 且 `error.code == bad_input`；无参数时 200 且正文是 JSON 数组（形状不变）。

## 4. 验证命令与结果

一次性 PG（`postgres:16-alpine`，migrate + seed）后：

```
$ cd laiyipao/server && gofmt -l internal/service/retention.go internal/service/retention_db_test.go internal/httpapi/handlers_retention.go internal/httpapi/handlers_retention_test.go
（无输出）

$ go build ./...            # exit 0
$ go vet ./internal/service/ ./internal/httpapi/   # exit 0

$ TEST_DATABASE_URL=postgres://oa4rust:password@localhost:55459/oa4rust go test ./internal/service -run Retention -count=1
ok  github.com/laiyipao/server/internal/service  19.279s

$ TEST_DATABASE_URL=... go test ./internal/httpapi -run Retention -count=1
ok  github.com/laiyipao/server/internal/httpapi  2.834s
```

### 注入反证（Red → Green）

把 `if spanDays > MaxRetentionWindowDays {` 临时改成 `if false && spanDays > MaxRetentionWindowDays {`：

```
--- FAIL: TestAdminRetentionCohortsRejectsOversizedWindow (3.25s)
    retention_db_test.go:146: 超窗口应返回 ErrBadInput，实际 <nil>
FAIL
```

恢复后：`ok github.com/laiyipao/server/internal/service 19.279s`。

测试容器已删除。

## 5. 未做 / 限制

- 未改 admin 前端（t371 在改）。
- 未改 `handlers_retention.go`：service 层收口后 handler 不需要重复校验；默认窗口逻辑保持原样。
- `event_cohorts` 物化仍不在本轮（round3 第 8 项的后续部分）。
