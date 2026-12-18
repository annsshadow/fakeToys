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

## 2026-12-18 更新：阈值已提到 86（t300）

上面「现量 85.10%」与「不能直接提阈值」是更早一次的读数，已被本节取代（保留作历史）。
本次是在一次性 PG 16 容器上重新迁移 + 种子后的**当次全量重测**，不引用任何旧数字：

```
cd laiyipao/server
go test ./... -count=1 -timeout 1200s -coverprofile=coverage-go.out -covermode=count
node scripts/coverage-gate.mjs coverage-go.out

[coverage] 合计 86.75%（10581/12197），阈值 85%
[coverage] PASS
```

- `coverage-gate.mjs` 的 `THRESHOLD` 已从 85 提到 **86**；同一份 profile 改后再跑仍 PASS：
  `[coverage] 合计 86.75%（10581/12197），阈值 86%`。
- 余量：**0.75 个百分点 ≈ 91 条语句**（12197 × 86% = 10489.4 → 需 10490 条，现有 10581 条）。
  高于「至少 0.5pt」的下限，但低于早先设想的 1pt；下次大重构仍要留意。
- `coverage-gate.test.mjs` 的 F 节边界随阈值平移：恰好 86.0%（172/200）放行、
  85.5%（171/200）拦下，并新增 85.99%（8599/10000）拦下（整数比较，不四舍五入）。
- 注：本文 :29 的旧读数来自 2026-12-15 的 profile（分母 11721）；本次分母 12197，是代码增长后的当次口径。
