# 2026-12-19 014 — laiyipao 玩家端 miniapp 接入赛季信息与赛季任务（t389）

## 背景与缺口

服务端 t369 已完成赛季框架后端：迁移 `00041`、`/config` 下发 `SeasonInfo`（进版本哈希）、
`GET /tasks?scope=season`；后台 t376 已做 `SeasonsView.vue` 管理界面。
但玩家端 miniapp 此前对 season **零接入**（全目录搜 `season` 仅 `labels.test.ts` 一处命中）——
后台配了赛季，玩家既看不到、也领不到赛季任务，是真实闭环缺口。

本轮补齐玩家侧最后一环，**不改服务端**、不碰真值文件、无微信 SDK/诱导文案/分享奖励。

## 取证结论（改前先读）

| 契约 | 位置 | 形状/口径 |
|---|---|---|
| `/config` 赛季字段 | `server/internal/service/service.go:1631-1645` | `season *SeasonInfo json:"season,omitempty"`；`SeasonInfo = {code, name, starts_on, ends_on, enabled}`；`starts_on`/`ends_on` 是 Asia/Shanghai 业务日 `YYYY-MM-DD`，窗口 `[starts_on 00:00, ends_on+1 00:00)`；剩余时间不下发 |
| `/tasks` scope 参数 | `server/internal/httpapi/routes.go:1347-1359` | 默认 `daily`，`?scope=season` 合法（`ValidTaskScope` 含 season）；响应 `{scope, items}`，items 为 `TaskView` |
| `TaskView` | `server/internal/service/game.go:1039-1051` | `{id, code, name, scope, target, metric, progress, reward, claimed, done}` |
| 客户端 config 调用 | `miniapp/src/api/client.ts:759-790` `fetchConfigIfVersion` | `ConfigFetchResult` 带 `config: GameConfig`；`GameConfig` 此前无 `season` 字段 |
| 客户端任务调用 | `miniapp/src/api/client.ts:1120-1122` | `fetchTasks(scope='daily')` → `request('/tasks?scope=' + scope)`，任意 scope 已透传，无需改 URL 逻辑 |
| 任务页信息架构 | `miniapp/src/pages/signin/signin.vue` | 任务面板已有三周期 tab（SCOPES: daily/weekly/achievement）+ 任务行 + 领取按钮，是承接赛季任务的最佳位置 |
| 赛季数据来源 | `miniapp/src/store/game.ts:437-463` `loadConfig` | `config` 是 store ref；`loadConfig()` 开头 `if (config.value) return`，测试注入 config 后不会被覆盖 |

### 关键约束

- **SCOPES 必须恰好 3 项**：`task_scope_entry.test.ts:72,122` 把客户端 SCOPES 与服务端 seed 的
  scope 集合钉死为 `{daily, weekly, achievement}`；服务端 `task_scope_test.go:81` 明确
  「season 任务由后台/运营创建，seeder 不种」。因此赛季入口**不能**塞进 SCOPES，
  否则破坏集合一致性守卫，且会给无赛季用户多出一个永远空的 tab。
- **双闸默认关时玩家端必须与改动前完全一致**：`/config` 的 `season` 是 `omitempty`，
  无启用赛季/双闸关时字段整个省略 → 前端 `season` 为 null → 赛季 UI 整块不渲染。

## 实现

1. `api/client.ts`：导出 `SeasonInfo` 接口（snake_case 与服务端 json tag 逐字一致），
   `GameConfig` 加 `season?: SeasonInfo`。**不改** `fetchTasks`（scope 已透传）。
2. `pages/signin/signin.vue`：
   - `const season = computed<api.SeasonInfo | null>(() => store.config?.season ?? null)`；
   - 赛季信息横幅 `v-if="season"`：渲染赛季名 + `starts_on 至 ends_on` 时间窗 + 启用态，数据全部来自 `/config`；
   - 独立赛季 tab `v-if="season"`（**不在 SCOPES 内**），`switchScope('season')` →
     复用现有 `load()` 与同一套任务行/领取按钮，从 `/tasks?scope=season` 取数；
   - `ScopeKey` 类型扩为 `SCOPES keys | 'season'`，保留测试钉死的
     `const scope = ref<ScopeKey>('daily')` 原样。
3. `api/client.test.ts`：加一条 `fetchTasks('season')` → `/tasks?scope=season` 的 URL 断言。
4. `R572.signinKeyboardA11y.contract.test.ts`（契约演进）：赛季 tab 是第 6 类合规伪按钮
   （带齐 role/tabindex/aria-label/keydown），把 `@click=` 总数守卫由 7 更新为 8，
   并新增第 10 条断言把赛季 tab 的 a11y 纳入契约覆盖 —— 契约变强而非变弱。

## 可证伪性实证（变异 RED → GREEN）

新测试 `pages/signin/signin_season_entry.test.ts` 共 5 条：
- 有 SeasonInfo → 渲染赛季名 + 时间窗（断言 name/starts_on/ends_on/进行中）；
- 无赛季 → 横幅与 tab 均不渲染、页面主体正常、`fetchTasks` 仍是 `daily`；
- 点赛季 tab → 真实发出 `fetchTasks('season')`，且复用任务行渲染「金币 999 / 领取」；
- 源码守卫：横幅与 tab 必须 `v-if="season"`；season 取 `store.config?.season`、时间窗取 `season.starts_on/ends_on`；SCOPES 仍恰好三项。

**变异实证**：临时移除横幅的 `v-if="season"`（注入「恒渲染赛季」）后运行该测试：

```
Test Files  1 failed (1)
     Tests  2 failed | 3 passed (5)
→ 用例「无赛季时不渲染且不报错」红：TypeError: Cannot read properties of null (reading 'name')
→ 用例「赛季 UI 受条件守卫」红：赛季横幅必须 v-if="season"
```

即「无论有无赛季都渲染」的实现会精确变红，证明测试绑定真实业务逻辑而非摆设。
恢复 `v-if="season"` 后 5 条全绿。

## 门禁输出（全部 EXIT=0）

```
cd laiyipao/miniapp && npm run type-check        → vue-tsc --noEmit 无输出，EXIT=0
cd laiyipao/miniapp && npx vitest run \
  src/pages/signin/signin_season_entry.test.ts \
  src/pages/signin/signin.test.ts \
  src/pages/signin/task_scope_entry.test.ts \
  src/api/client.test.ts                          → 4 files, 116 tests passed, EXIT=0
cd laiyipao/miniapp && npm test（全量回归）        → 292 passed | 1 skipped files,
                                                     2599 passed | 2 skipped tests, EXIT=0
node scripts/check-docs-integrity.mjs（仓库根）    → 63 solutions、失效 0、.tmp-* 0、规模指标 5 项，EXIT=0
```

## 变更文件（in-scope）

- `laiyipao/miniapp/src/api/client.ts`
- `laiyipao/miniapp/src/api/client.test.ts`
- `laiyipao/miniapp/src/pages/signin/signin.vue`
- `laiyipao/miniapp/src/pages/signin/signin_season_entry.test.ts`（新增）
- `laiyipao/miniapp/src/pages/R572.signinKeyboardA11y.contract.test.ts`（契约演进：@click 7→8 + 新增赛季 tab a11y 断言）

未 git add / commit / push。
