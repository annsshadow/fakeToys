# 分享卡两个哨兵未登记：HTTP 分类补齐（t411）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 回归：`go test ./internal/httpapi/ -run 'TestEverySentinelErrorIsClassified|TestSentinelRegistryMatchesSource'` 红。
- 根因：`f7e4a6911`（分享卡 + 赛季框架）在 `laiyipao/server/internal/domain/share.go` 新增两个哨兵，但 `internal/httpapi/sentinel_classification_test.go` 的 `sentinelNames` 未登记，且 HTTP 层没有分类分支 → 会落 500 兜底。

## 1. 两个哨兵

| 哨兵 | 声明 | 语义 |
|---|---|---|
| `domain.ErrShareSignKeyMissing` | `laiyipao/server/internal/domain/share.go:21` | 分享签名密钥未配置；`EncodeShareCode` 在 `:52-56` fail-loud，绝不回退弱密钥 |
| `domain.ErrInvalidShareCode` | `laiyipao/server/internal/domain/share.go:25` | 分享码格式错/签名不符/损坏；service 层通常已包成 `ErrBadInput` |

## 2. 改动（file:line）

| 文件 | 改动 |
|---|---|
| `laiyipao/server/internal/httpapi/httperr/httperr.go` | 新增 import `internal/domain`；`classify()` 在 `ErrExportBusy` 分支后新增两条：`ErrShareSignKeyMissing` → **503** `CodeServiceUnavailable`（配置缺失、可重试语义，`logWarnLevel`）；`ErrInvalidShareCode` → **400** `CodeBadInput`（即使包装丢失也不落 500） |
| `laiyipao/server/internal/httpapi/sentinel_classification_test.go` | `general` 名单登记两个哨兵（`:89-90`）；`sentinelNames` 登记两个名字→值（`:205-206`） |
| `laiyipao/server/internal/httpapi/routes_share_e2e_test.go` | `TestE2EShareMissingKeyFailLoud`：缺密钥的生成/解析由期望 **500 internal_error** 改为 **503 service_unavailable**（与上面新分类一致；这是本任务明确要求的契约变更「不要落 500」） |

没有使用 exempt：两个哨兵都可达，且都有明确非 500 映射。

## 3. 反证（字节级还原，SHA256 前后一致）

### 3.1 删掉 sentinelNames 的一个新条目

```
before sha256 05008848ddd1878f2cbc868d5210351eb4f2793fe22563eb83ec11b04379f940
counter-proof-1 exit 1
  --- FAIL: TestEverySentinelErrorIsClassified (0.04s)
  sentinel_classification_test.go:145: 这些哨兵没登记进 sentinelNames，无法分类：
  --- FAIL: TestSentinelRegistryMatchesSource (0.04s)
  sentinel_classification_test.go:319: 源码声明了 24 个哨兵（domain.ErrHPLeftExceedsBase, domain.ErrInvalidField, domain.ErrInvalidHitRate, domain.ErrInvalidShareCode, domain.ErrLev
after sha256 05008848ddd1878f2cbc868d5210351eb4f2793fe22563eb83ec11b04379f940
```

### 3.2 把 503 分支临时改成 500

```
before sha256 0f61de346b312a5605d3c550ea0c6644b0b57900d2a4ecd8e38dee741ba820e7
counter-proof-2 exit 1
  --- FAIL: TestEverySentinelErrorIsClassified (0.04s)
  domain.ErrShareSignKeyMissing（在通用名单里，但 httperr.classify 不认 -> 会返回 500）
after sha256 0f61de346b312a5605d3c550ea0c6644b0b57900d2a4ecd8e38dee741ba820e7
```

## 4. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `go test ./internal/httpapi/ -run 'Sentinel' -count=1` | 0 | ok 0.098s |
| `go test ./internal/httpapi/ -count=1 -timeout 1200s`（一次性 PG16：迁移 + 种子） | 见交付说明 | 后台全量运行 |
| `go vet ./...` | 0 | 无输出 |
| `gofmt -l internal` | 空 | 无未格式化文件 |

## 5. 未验证 / 限制

- 全量 httpapi 包依赖 PostgreSQL（e2e 口径）；本机用一次性 PG16（全量迁移 + `cmd/seed`）跑，容器用完即删。
- 分享卡业务链本身的端到端（生成/落地页兑换）未在浏览器里跑，本任务只补错误分类与登记。
