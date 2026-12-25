# t170 单场进行中战斗 + 兑换码入口规范化

- 任务：t170（work，captain 指派，attempt c5885986-baeb-46d4-8aab-148a0221bd4f）
- 执行主体：未记录（原台账未署名）。
- 日期：2026-12-23（取自文件名）。
- 父提交：未记录（多提交，见 §7 提交）。
- 判定：未记录（原台账未给 PASS/FAIL）。
- 子项目：laiyipao/server（Go）
- 分支基线：fbf0bb4c9
- 脱敏级别：0 真值（不写数据库地址/账号；本机无 PostgreSQL 实例）

## 1. 缺陷背景（依据：t167 只读审计）

- F1【中】`StartBattle`（`internal/service/game.go`）在事务里先 `INSERT INTO battle_tokens` 再扣体力，
  两处都没有互斥。同一玩家两个并发开局请求 → 体力扣两次、场上两枚未使用凭证。
  `battle_tokens` 上只有普通索引 `(user_id, issued_at DESC)`（`migrations/00004_battle.sql:17`）。
- F3【低】`Redeem` 在库里精确匹配 `code`（`internal/service/economy.go`），入口不 trim、不限长度：
  带首尾空白的有效码被判无效；任意长串直接进 SQL 与日志。

## 2. F1：行锁 + 同事务检查

`StartBattle` 事务开头：

1. `SELECT 1 FROM user_wallets WHERE user_id = $1 FOR UPDATE` 串行化同一玩家的开局；
2. 查 `battle_tokens WHERE user_id = $1 AND used_at IS NULL AND expires_at > now()`，
   命中即 `ErrBadInput: 已有一场进行中的战斗（凭证 %d），请先结算或放弃`。

为什么不用部分唯一索引：`WHERE used_at IS NULL` 无法把 `expires_at > now()` 写进谓词
（`now()` 不是 immutable），过期未使用的旧凭证会永久占位；行锁方案能同时判断过期，
且不需要新迁移。后到的事务拿到锁之后，其下一条语句在 READ COMMITTED 下取新快照，
能看到先到者已提交的凭证。

**注意**：`user_wallets` 没有行的用户也拿不到体力（`grantWallet` 会报「energy 不足」），
所以「锁不到行 = 没有互斥」不会放大成可用的并发洞。

## 3. F3：入口规范化

新增 `internal/httpapi/redeem_code.go`：

- `MaxRedeemCodeLen = 64`（按字符，`utf8.RuneCountInString`）；
- `normalizeRedeemCode(raw)`：`TrimSpace`；空 → 400/bad_input「兑换码不能为空」；
  超长 → 400/bad_input；**不改大小写**（库里的码区分大小写）。
- `redeem` handler 绑定 body 后先规范化，再交给 `Svc.Redeem`。

## 4. 测试

- `internal/service/battle_double_start_test.go`
  - `TestStartBattle_ConcurrentDoubleStartChargesOnce`：`runParallel(2)`；先断言并发窗口真实
    （峰值 >= 2，串行下本用例必然通过），再断言成功 1 次、失败方 `ErrBadInput`、
    体力只扣一次、未使用凭证恰好 1 枚。
  - `TestStartBattleRejectsSecondOpenToken`：第二场被拒；放弃后可再开（新凭证）；
    过期凭证不阻塞。
- `internal/httpapi/redeem_code_test.go`：去空白、不改大小写、空/纯空白/超长被拒、
  恰 64 字符与 64 个汉字可接受。
- `internal/httpapi/routes_e2e_test.go`：空码/超长码 400；带首尾空白的有效码 200；
  原样码重复兑换 403。
- 受 F1 影响的既有用例同步适配（都注明原因，不改变断言意图）：
  `revive_battle_test.go`（2 处）、`dashboard_battle_errors_test.go`、`level_enabled_authority_test.go`。

## 5. 验证

- `gofmt -l`：无输出；`go vet ./internal/service/ ./internal/httpapi/`：无输出。
- `go test ./internal/httpapi/ -run TestNormalizeRedeemCode` → ok（1.669s）。
- DB 用例：本机无 PostgreSQL（127.0.0.1:5432 拒连），`go test ./internal/service/ -run TestStartBattle`
  因建一次性库失败而红 —— 属环境，不是代码；并发/凭证/兑换的集成断言未在本机执行。

## 5.5 结果（t267 补录）

原台账无独立结果节，按 §5 验证归纳（未新增读数）：`gofmt -l` 与 `go vet` 无输出；`go test ./internal/httpapi/ -run TestNormalizeRedeemCode` → ok（1.669s）；DB 集成用例因本机无 PostgreSQL 未执行，属环境（:58-61）。

## 6. 遗留风险

- 集成用例依赖 PostgreSQL，本机未执行；并发断言里的「峰值 >= 2」在 CI 上必须成立，否则用例自曝失去意义。
- 兑换码长度上限 64 是经验值；管理员建码时未同步校验（超长码能入库但玩家兑不了），已在本次范围外。
- 行锁只覆盖开局；结算/放弃与开局之间的竞争由 `used_at IS NULL` 条件更新保证（既有）。

## 7. 提交

- `2bcfdad0a` fix(laiyipao): 同一玩家同一时间只允许一场进行中的战斗
- `415b623a4` test(laiyipao): 并发开局只扣一次与既有开局用例适配
- `c8bed0139` fix(laiyipao): 兑换码入口去空白并拒绝空码/超长码
- `bd405a487` test(laiyipao): 兑换码规范化纯逻辑与 e2e 接线用例
- 本条台账的提交 hash 由 captain 回报（台账不能包含自身 hash）。
