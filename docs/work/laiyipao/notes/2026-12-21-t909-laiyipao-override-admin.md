# laiyipao R9 override 后台交互：取证与对齐表（t909）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 结论：**只完成取证**，最小闭环**未实施**（本轮上下文不够）。零代码改动。

## 1. 取证（file:line）

### 玩家侧读取
- `laiyipao/server/internal/service/level_authority.go:59-60`
  `SELECT id, chapter, name, seed, base_hp, wave_count, difficulty, energy_cost, star_targets, terrain_config, is_boss, enabled, updated_at`
- 扫描与反序列化：`:75-84`（`star_targets`、`terrain_config` 走 json.Unmarshal）。
- 合并：`levelgen.go` 的 override 合并（recon 已定位 :437-45x），`wave_count` 只是表头（`level_authority.go:272-280`：真正刷多少怪由 `level_waves` 决定）。

### 后台读取（admin API）
- 列表：`laiyipao/server/internal/service/adminapi.go:82-83`（同一批字段）→ 扫描 `:149-191`。
- 单关：`adminapi.go:242-243` → 扫描 `:258-286`。

### 后台写入
- `adminapi.go:463` 与 `:533`：`UPDATE levels SET wave_count = $2, updated_at = now() WHERE id = $1`（波次抽屉，在事务里同步波数）。
- 其它 override 字段（`base_hp`、`difficulty`、`energy_cost`、`star_targets`、`terrain_config`）在这一轮 grep 里**没有** admin 写入口。

### 后台前端
- `laiyipao/admin/src/views/LevelsView.vue`（本轮未逐段读完，故不下结论）。

## 2. 对齐表

| 字段 | 玩家读 | 后台读 | 后台写 | 后台可见 | 状态 |
|---|---|---|---|---|---|
| base_hp | ✅ :59-60 | ✅ :82-83 / :242-243 | ❌ | ✅ | **缺口：可见不可改** |
| wave_count | ✅ | ✅ | ✅ :463/:533（波次抽屉同步） | ✅ | 闭环 |
| difficulty | ✅ | ✅ | ❌ | ✅ | **缺口** |
| energy_cost | ✅ | ✅ | ❌ | ✅ | **缺口** |
| star_targets | ✅ | ✅ | ❌ | ✅ | **缺口** |
| terrain_config | ✅ | ✅ | ❌ | ✅ | **缺口** |

> 注：更可能的「能存不能改」在 LevelsView 表单里，但本轮没读完，不下结论。

## 3. 最短闭环建议（未实施）

优先级：先修「后台可改但不生效」再修「可读不可改」。当前取证显示的是后者，最短链是其中一个字段（建议 `difficulty` 或 `energy_cost`，纯整数、无 jsonb 校验分支）：

1. 后端：`adminapi.go` 加 `PUT /admin/levels/:id`（或复用现有更新入口）只接受白名单字段，事务内 `UPDATE levels SET difficulty=$2, updated_at=now()`；
2. 前端：`LevelsView.vue` 表单加对应输入并调用该端点；
3. 测试：服务测试「admin 改 difficulty → `LoadGameLevels` 读到新值」（先红后绿）+ 注入反证（去掉 UPDATE 的 difficulty → 红，SHA 还原一致）。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| `go test ./...`（server）、`go vet`、`gofmt`、admin type-check、miniapp 测试 | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |
