# t270 httpapi 哨兵登记补齐（TestSentinel 门禁红）

- 日期：2026-12-23
- 范围：`laiyipao/server/internal/httpapi/sentinel_classification_test.go`（未触碰其它目录）

## 1. 改动

- `sentinelNames` 登记补 2 项：`domain.ErrRedeemCodeEmpty`、`domain.ErrRedeemCodeTooLong`（25 → 27）。
- `exempt` 具名豁免这两项并写明理由：它们只由 `domain.NormalizeRedeemCode` 产生，HTTP 出口 `httpapi.normalizeRedeemCode` 已翻成 400 bad_input；后台建码 `AdminCreateRedeemCode` 也包成 `service.ErrBadInput`。不会以原始哨兵到达 `failErr`，因此不放进 `general`（那需要一份永远走不到的 httperr 分类）。
- 未改任何生产代码与哨兵错误语义。

## 2. 依据

- t173 重审发现门禁红：`TestSentinelRegistryMatchesSource` 报「源码声明了 27 个哨兵，sentinelNames 只登记了 25 个」。
- t212 新增兑换码规范化（`domain/redeem_code.go`）时未同步登记，守卫的报错文案本身就要求「新增哨兵时要在这里登记」。

## 3. 验证方式

在 `laiyipao/server` 下：

```powershell
go test ./internal/httpapi/ -run 'TestSentinel|TestEverySentinelErrorIsClassified' -count=1 -v
go vet ./internal/httpapi/
go test ./internal/httpapi/ -count=1
```

修改前复跑记录（失败原文）：

```
--- FAIL: TestSentinelRegistryMatchesSource (0.05s)
    sentinel_classification_test.go:323: 源码声明了 27 个哨兵（… ErrRedeemCodeEmpty, ErrRedeemCodeTooLong …），sentinelNames 只登记了 25 个
FAIL	github.com/laiyipao/server/internal/httpapi
```

## 4. 实际结果

- 修改后：`TestSentinelRegistryMatchesSource` PASS；`TestEverySentinelErrorIsClassified` PASS，日志「扫到 27 个哨兵错误，全部已归类且映射生效」。
- `go vet ./internal/httpapi/`：无输出。
- 全量 `go test ./internal/httpapi/`：见提交前的后台任务输出（无 PostgreSQL 时 DB 用例按既有 skip 机制跳过）。
- 文档计数：仓库内没有记录哨兵数量的文档，无需同步。

## 5. 遗留风险

- `exempt` 依赖「两个哨兵只在规范化入口被消费」这一事实；若未来有代码把原始 `ErrRedeemCodeEmpty/TooLong` 直接返回给 HTTP 层，豁免会掩盖 500。守卫的 `unregistered` 与分类逻辑不会发现这一点，需在新增调用点时人工留意。
- 无。
