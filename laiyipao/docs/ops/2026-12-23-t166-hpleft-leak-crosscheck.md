# t166 结算 hp_left 与漏怪伤害交叉校验 + 放弃退款真值测试

- 任务：t166（work，captain 指派，attempt 4b493db6-a584-4a93-aeca-72d1779939fb）
- 执行主体：未记录（原台账未署名）。
- 日期：2026-12-23（取自文件名）。
- 父提交：未记录（多提交，见 §6 提交）。
- 判定：未记录（原台账未给 PASS/FAIL）。
- 子项目：laiyipao/server（Go）
- 分支基线：a5f551199
- 脱敏级别：0 真值（不写数据库地址/账号；本机无 PostgreSQL 实例）

## 1. 缺陷背景（依据）

t161 验收卡 ⑤ / t173 复核指出：`ValidateSettle` 从未把 `hp_left` 与漏怪数交叉校验。结算链里两条
血量判据都依赖它：

- 胜利必须 `hp_left > 0`（`domain/battle.go`）；
- 「胜利但全部漏怪」必须被拒（`kills + leaked >= maxKills` 时敌人已全部处理）。

漏怪 L 只却报满血，就能同时骗过这两条。放弃战斗（L-1）的退款真值也有同类问题：
`AbandonBattle` 原按 `gl.EnergyCost` 当前价退，运营改价后会多退或少退。

## 2. 卡面「容差 0 的等式」为何改为保守上界

验收卡要求 `hp_left == 初始血量 - leaked 伤害`，容差 0。调研（`engine_enemy.go` 的 `leakDamageFor`、
`damage.go` 的 `applyArmor`）证明这在 `ValidateSettle` 层不可实现：

- 每只漏怪伤害 = baseHpMax（无攻击力杂兵 ÷ `LeakDamageDivisor`=10；有攻击力远程 × attack ÷
  `LeakAttackerDivisor`=3600），再过护甲减伤（护甲 ∈ [0, 750‰]，来自关卡、局内卡牌与玩家装备）。
- 护甲与攻击力加成依赖玩家的构筑/装备，而结算请求里没有构筑快照 ⇒ 精确等式会误杀真实玩家。

因此 `ValidateSettle` 只校验**上界**：`hp_left <= 初始血量 - leaked × 最小每只伤害`
（该关最弱敌人、护甲拉满）。精确等式由重放比对兜底（`recompute_engine.go` 对 `hp_left` 精确比较，t126）。
复活局的初始血量 = `gl.BaseHP + 额外血量`（`checkGL.BaseHP`，与 `validateHPLeft` 同源）。

## 3. 改动

源码：

- `internal/domain/battle.go`
  - 新 helper `leakDamageNoArmor(baseHP, attack)`、`minLeakDamageFor(gl)`；
  - `ValidateSettle` 在 `validateHPLeft` 之后加「2c)」交叉校验：`leaked > 0` 时
    `hp_left > 初始血量 - leaked×minDmg` → `ErrInvalidField`。未知敌人 ID 时不收紧（不误杀）。

测试：

- 新增 `internal/domain/settle_hpleft_leak_test.go`
  - `TestE5_HPLeftConsistentWithLeaked`：满血+漏怪必须被拒；无护甲底血接受；护甲拉满恰在上界接受；
    复活局合法值接受、满血+漏怪被拒；未漏怪不受影响。
  - `TestLeakDamageMirrorMatchesEngineConstants`：镜像引擎公式（杂兵 100、attack=3600 → 1000、
    负攻击按杂兵），引擎常量漂移时该用例会红。
- 修 4 个数据不自洽的既有 fixture（不是放宽断言）：
  `battle_validate_test.go` 的 `TestKillsPlusLeakedConserved`、`TestLoseFastAllowed`、
  `TestBoundaryExactValuesAccepted`（表加 `hpLeft` 字段），`settle_conservation_test.go` 的
  `TestValidateSettleRejectsWinWithAllEnemiesLeaked`（HPLeft=1，让断言仍打到「胜利不得全部漏怪」）。
- `internal/service/battle_abandon_test.go` 新增 3 个可区分用例：
  - `TestAbandonRefundsActualEnergySpendNotCurrentPrice`：改流水实扣 → 必须按流水退，按现价退会红；
  - `TestAbandonRefundsReviveToken`：开战消耗复活币，放弃退回；
  - `TestAbandonFallsBackToLevelPriceWithoutFlow`：删掉流水的老数据回退现价（不是退 0）。

## 4. 验证

- RED：临时移除 2c 块 → `go test ./internal/domain/ -run TestE5_HPLeftConsistentWithLeaked` FAIL
  （「满载血量却报告漏怪」「复活局满血+漏怪」两个子测红，exit 1）。
- GREEN：恢复后 `go test ./internal/domain/` → `ok ... 16.288s`。
- `go vet ./internal/domain/ ./internal/service/`：无输出。
- `gofmt -l`：无输出。
- 定向：`go test -run 'TestAbandon|TestE5_HPLeft|TestLeakDamageMirror' ./internal/domain/ ./internal/service/`
  → 两个包都 ok；service 包在无 PostgreSQL 时整体 SKIP（不冒充通过）。

## 4.5 结果（t267 补录）

原台账无独立结果节，按 §4 验证归纳（未新增读数）：GREEN 恢复后 `go test ./internal/domain/` → ok（16.288s，:61）。

## 5. 遗留风险

- 上界对「远程怪 + 高攻击力 + 低护甲」仍是保守的（可能放过少量伪造）；精确判据在重放比对。
- 未知敌人 ID（客户端与服务端内容不同步）时不做交叉校验。
- L-1 的 3 个新用例需要 PostgreSQL，本机无实例 ⇒ 只验证了编译与 SKIP，未实际执行。

## 6. 提交

- `9a7cbc100` fix(laiyipao): 结算 hp_left 不得超过漏怪后的可能上界
- `c9a517406` test(laiyipao): hp_left 与漏怪交叉校验、放弃退款真值用例
- 本条台账的提交 hash 由 captain 回报（台账不能包含自身 hash）。
