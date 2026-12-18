# 来一炮 · server Go 覆盖率当前读数（2026-12-18 复核）

---

## 为什么写这份

`README.md` 的「Go · laiyipao 语句覆盖 **85.8%**」引的是
`docs/work/laiyipao/notes/2026-11-08-002-coverage-2026-10-28.md`，而那份文件开头
自己写着「**数字保留不改**……**不代表当前读数**」。也就是说 README 把一个
被明确标注为历史锚点的数字当成了现状。本文件记录一次可复现的现量复核，
并给出余量的**语句数**（百分点在小分母下会骗人）。

## 现量

- 口径：`laiyipao/server/scripts/coverage-scope.list`（排除 3 个包：
  `cmd/loadtest`、`cmd/smoke_restore`、`cmd/tygen`，每行带理由）。
- 输入：`laiyipao/server/coverage-go.out`（2026-12-15 全量 `go test ./...`
  的合并 profile，`-covermode=atomic`；该文件被 `.gitignore` 忽略，属本地产物）。
- 命令：

  ```bash
  cd laiyipao/server
  node scripts/coverage-gate.mjs coverage-go.out
  ```

- 输出（原文末行）：

  ```
  [coverage] 合计 85.10%（9974/11721），阈值 85%
  [coverage] PASS
  ```

## 余量（这才是关键）

| 阈值 | 需要的已覆盖语句 | 现状 | 差 |
| :-- | --: | --: | --: |
| 85%（当前） | 9963 | 9974 | **+11 条** |
| 86%（roadmap P1-2 提议） | 10081 | 9974 | **−107 条** |

11721 条语句的分母下，**0.1 个百分点 = 约 12 条语句**。当前门禁只剩 11 条
语句的余量：任何一次删掉十来个已覆盖语句的重构（不改测试）都会让 CI 变红，
而失败信息看起来像「覆盖率回退」，实际是「余量本来就没有」。

## 结论

1. `README.md` 的 85.8% 应改为 85.1%，并注明取自本文件；
2. roadmap 的 P1-2 不能直接「85 → 86」（差 107 条语句，改了当场红），
   必须先补覆盖再棘轮；
3. 真正的风险不是「阈值太低」，而是**余量太薄**：补覆盖到 ≥86% 之后，
   85 → 86 的棘轮才有意义，且补完应顺带把余量留到 ≥1 个百分点（约 117 条）。

## 复现注意

`coverage-go.out` 不入库，换机器要先跑一次全量：

```bash
cd laiyipao/server
export TEST_DATABASE_URL="postgres://postgres@127.0.0.1:5432/laiyipao?sslmode=disable"
go test ./... -timeout 1200s -count=1 -coverprofile=coverage-go.out -covermode=atomic
node scripts/coverage-gate.mjs coverage-go.out
```
