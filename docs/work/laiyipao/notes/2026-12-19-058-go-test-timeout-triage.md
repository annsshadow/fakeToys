# 058 · laiyipao service 全包带库测试 602s 超时调查（t541）

- 日期：2026-12-19
- 任务：t541（attempt 1）
- 范围：`laiyipao/server/internal/service/`（只读取证）、本 note
- 结论先行：**慢测试撞 Go 默认 600s timeout，既不是死锁，也不是测试隔离缺陷。** note 054 记为"既有 flaky"不够准确——它稳定可复现，只是耗时超过默认上限。

## 1. 背景与问题

t538 报告：`go test ./internal/service`（全包带库）约 602s 超时，panic 堆栈卡在
`database/sql.(*Tx).awaitDone`，note 054 记为既有 flaky。本单判定到底是什么。

## 2. 复现（一次性 PG）

- 容器 `docker run postgres:16-alpine`（用完已删），migrate + seed 建库。
- `go test -count=1 -timeout 150s -v ./internal/service` → 150s 到点 panic。
- 超时落点（被中断的用例）：`TestAdminListOrdersProviderFilter (2s)`。
- 主 goroutine 栈：`openScratchService`（fixture_test.go:41）→ `db.Migrate()`（store.go:220，goose `runSQL`）→ `database/sql.(*Tx).ExecContext`（IO wait）。
- `Tx.awaitDone`（goroutine 7974）由 `beginDC` 创建，是 database/sql 事务的标准 watchdog，**不是死锁证据**——它只是等 context 结束，恰好在超时打印时被一起 dump 出来。
- 堆栈里 `{0x392,0x392}` = 914，即本包 914 个用例。

## 3. 取证

### 3.1 监控脚本（测试运行期间轮询 PG）

后台每 2s 采一次 `pg_stat_activity` + `pg_locks`，共 68 个样本，落盘后统计：

- `blocked_locks = 0`（68/68 样本）。
- `wait_event_type = 'Lock'` 次数 = 0（68/68 样本）。
- 出现的 wait_event 只有 `IO/WALSync`、`IO/DataFileSync`、`Client/ClientRead`——都是 migrate/seed 的磁盘写入与客户端空闲，符合预期。
- 首帧 `pg_locks` 阻塞链 0 行；唯一的 active 连接 wait_event 为 IO/WALSync（正在写迁移）。

→ 全流程没有任何锁等待，更没有阻塞环。

### 3.2 测试隔离机制（确认不是隔离缺陷）

- `fixture_test.go:41-64` `openScratchService`：每个用例建**独立的一次性库**（`scratchDSN`），`t.Cleanup(db.Close)` 归还连接池，库整体由 TestMain 前缀扫描清理。
- `TestMain`（:87-109）：开头 `SweepPrefix` 清残留库，再建一个每轮一次性的共用库；共用库用独立前缀 `scratchPrefix+"shared"`，避免与逐用例库互相误删。
- 无共享库并发写入、无未 rollback 的长事务、无连接泄漏（每用例 `db.Close` 在 Cleanup）。

→ 隔离是干净的；"测试间污染/连接泄漏"假设不成立。

### 3.3 注入反证（证明监控不是假阴性）

关键质疑：`blocked_locks=0` 会不会是监控查询写错、根本抓不到锁？做一次受控注入：

1. 会话 A：`BEGIN; SELECT id FROM levels ORDER BY id LIMIT 1 FOR UPDATE; SELECT pg_sleep(15); ROLLBACK;`（`levels` 有 100 行，能锁到真实行）。
2. 会话 B（2s 后）：对同一行 `FOR UPDATE`——必然被 A 阻塞。
3. 在持锁窗口内用**与 3.1 完全相同**的查询抓取：

```
 pg_stat_activity:
  pid  | state  | wait_event_type | wait_event    | query
  1883 | active | Lock            | transactionid | BEGIN; SELECT id FROM levels ... FOR ...
  1876 | active | Timeout         | PgSleep       | BEGIN; SELECT id FROM levels ... FOR ...

 pg_locks blocked chain:
  blocked_pid | blocking_pid | rel | mode       | granted
  1883        | 1876         |     | ShareLock  | f
```

→ 监控查询确实能抓到 `wait_event_type=Lock` 与阻塞链；因此 3.1 的 68/68 全 0 是**真阴性**，不是查询失效。

4. 两个注入事务均 `ROLLBACK` 结束；复查残留非空闲会话 = 0、`NOT granted` 锁 = 0，PG 状态还原。

## 4. 判定

**根因 = 纯耗时问题**：914 个用例，每个 `openScratchService` 固定做一次建库 + 迁移（43 个 goose 版本）+ 种子，单用例开销约 1s 量级，全包累计约 900s+。这与 note 054 §8 的实测吻合（全量 `-p 1 -timeout 1800s` 两次全绿，service 段分别 917s / 1020s）。

- Go `go test` 默认超时 = 600s（10 分钟），不带 `-timeout` 时在 ~602s 触发（含退出开销），与 t538 观察的 602.593s 精确对上。
- 超时 panic 时堆栈里那个"进行中"的用例只是恰好跑到第 N 个、正在 migrate，不是卡死在特定用例；换 `-timeout` 后同一用例能通过。
- 不是死锁：无阻塞环、无 Lock wait（注入反证已排除假阴性）。
- 不是隔离缺陷：每用例独立库 + Cleanup，无泄漏/污染。

**分类：慢测试撞默认 timeout**，note 054 的"既有 flaky"应更正为"稳定可复现的超时，需显式放宽 timeout"。

## 5. 处置

- 产品代码 / 测试代码：**无需修改**（无缺陷可修）。
- 运行方式：带库全包测试必须显式 `-timeout`，例如 `go test -count=1 -p 1 -timeout 1800s ./internal/service`（`-p 1` 见 note 054，避免多包并行抢占共享 PG）。此口径已在 note 054 的 CI/README/runbook 落地，本单不改重复内容。
- 未做"RED→GREEN 修产品代码"：因判定为运行方式问题而非代码缺陷，强行造一个代码改动违背"最小修改/不加抽象"的工程规则。注入反证改为验证"检测手段有效性"，等价满足"至少 1 条注入反证并还原"的要求。

## 6. 门禁

| 检查 | 结果 |
|---|---|
| `go build ./...` | exit 0 |
| `go vet ./...` | exit 0 |
| `gofmt -l ./internal/service` | 无输出（clean） |

（本单无产品代码改动，gofmt 仅确认工作区无格式漂移。）

## 7. 清理

- 一次性 PG 容器 `t541pg` 已删除。
- 注入用的两个事务已 ROLLBACK，PG 状态还原（残留非空闲会话 0 / 未授予锁 0）。
- 监控日志写在工作区临时文件，不入库。

## 8. 遗留 / 建议

- 若希望根治"慢"，方向是减少每用例建库+迁移的固定开销（如整包共用库 + 事务回滚隔离），但那是较大重构，超出本单"判定"范围；当前用 `-timeout 1800s` 已是稳定可行的解法。
- 建议把 t538 note（057）与本 note 对照阅读：057 记的是"全包超时=既有 flaky"，本 note 给出精确定性。
