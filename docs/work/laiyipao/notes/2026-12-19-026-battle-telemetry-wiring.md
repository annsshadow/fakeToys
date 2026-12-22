# 2026-12-19 t421：miniapp 战斗埋点接线（battle_start / battle_end / battle_abandon）

## 任务与结论

服务端 `/events/batch` 白名单已含 `battle_start` / `battle_end` / `battle_abandon`，但 miniapp 战斗页 `battle.vue` 全文 0 调用——白名单事件形同虚设，漏斗（`TelemetryFunnelFirstLevel="1"`、`TelemetryFunnelWinResult="win"`）拿不到数据。本任务做最小接线，只改 `laiyipao/miniapp/`。

**结论**：接线完成，4 条可证伪组件测试全绿，RED→GREEN 实证通过，四门禁退出码 0。停止条件（服务端会拒 / props 口径不匹配）均不成立。

## 取证（file:line）

- 客户端 `src/utils/telemetry.ts`：10 白名单事件；`ALLOWED_PROPS`：
  - `battle_start` = `{level_id, token_id, seed_prefix, build_hash}`
  - `battle_end` = `{token_id, level_id, result, duration_ms, reactions_used}`
  - `battle_abandon` = `{token_id, reason}`
  - `track(name, props)` 入队；`sanitizeProps`(:90-102) 按白名单 + `DENIED_KEY_FRAGMENTS`（含 `token`, :50-63）裁剪 + 值长 ≤64 + 仅标量。
  - **关键**：客户端无 `token_id` 豁免——传 `token_id` 会被 `token` 禁用词剥掉，故接线**只用 `level_id` / `result` / `reason`**。
- 服务端 `internal/domain/telemetry.go`：`TelemetryEvents` 白名单含三条 battle 事件(:66-70)；`telemetryDeniedExempt={token_id:true}`(:100) 精确豁免；漏斗常量 `TelemetryFunnelFirstLevel="1"` / `TelemetryFunnelWinResult="win"` / `TelemetryFunnelEntryPage="stage"`(:35-39)。`SanitizeTelemetryProps`(:118-147) 只保留白名单键 + 非禁用词 + ≤64 字节。接收入口 `service/telemetry.go:52` 只校验事件名白名单 / event_id 非空 / 去重——**battle 事件不会被拒**。
- 接线前 `track` 调用仅 3 处（endgame.vue:27 `page_view`、mail.vue:46 `signin`、mail.vue:61 `page_view`）；battle.vue 无。

## 口径（接线位置与 props）

改动文件：`src/pages/battle/battle.vue`（+4 行有效代码 + 注释）、新增 `src/test/battle_telemetry_feature.test.ts`。

| 事件 | 触发点 | props | 口径理由 |
|---|---|---|---|
| `battle_start` | setup() 开局拿到 token 后（:1429） | `{level_id: String(levelId.value)}` | 仅新开局（`if (!bt)`）上报；恢复快照路径此前已上报过，不重复。`token_id` 会被客户端禁用词剥掉，不传。 |
| `battle_end` | settle() 成功分支清快照后（:1613） | `{level_id, result: res.win ? 'win':'lose'}` | `result` 用服务端权威 `res.win`，对齐漏斗常量 `win`。 |
| `battle_end` | settle() catch 兜底分支（:1647） | `{level_id, result: eng.phase === 'won' ? 'win':'lose'}` | 结算失败也记一次结束，用引擎终局相位，口径与兜底战报一致。 |
| `battle_abandon` | abandon() 成功后清快照后（:1788） | `{reason: 'user'}` | 提前退出用独立事件承载 outcome，**不复用 `battle_end`**，避免污染结算漏斗。 |

`battle.vue` 无 `import { track } from '@/utils/telemetry'` → 已补（:513）。`src/utils/share.ts` 不依赖 telemetry，mock 安全。

## 测试策略（可证伪）

新增 `src/test/battle_telemetry_feature.test.ts`：复用 `battle.test.ts` 同款 mock 边界（engine/replay/canvas/sfx/api），用 **`vi.hoisted` 的 track spy**（跨 `vi.resetModules()` 重新加载 battle.vue 仍是同一实例）捕获 `@/utils/telemetry.track`。4 条用例：

1. 开局成功 → `battle_start` 1 次，props 严格等于 `{level_id:'3'}`。
2. 结算成功 → `battle_end` 1 次，`{level_id:'3', result:'win'}`；且一局只有一次 `battle_start`。
3. 服务端判负（`win:false`）→ `battle_end` result=`lose`。
4. 放弃成功 → `battle_abandon` 1 次 `{reason:'user'}`，且 0 次 `battle_end`。

### RED → GREEN 原文

GREEN（恢复实现后）：
```
 ✓ src/test/battle_telemetry_feature.test.ts (4 tests) 153ms
 Test Files  1 passed (1)
      Tests  4 passed (4)
```

RED（临时注释掉 4 处 `track(...)` 调用后，同文件）：
```
 ❯ src/test/battle_telemetry_feature.test.ts (4 tests | 4 failed)
     × 开局成功触发 battle_start 一次，props 只含 level_id
     × 结算成功触发 battle_end 一次，result 用服务端权威 win
     × 服务端判负触发 battle_end result=lose
     × 放弃成功触发 battle_abandon 一次，不触发 battle_end
AssertionError: expected [] to have a length of 1 but got +0
 Test Files  1 failed (1)
      Tests  4 failed (4)
```
RED 验证后已从备份恢复 `battle.vue`，4 处 track 调用均就位（L1429/L1613/L1647/L1788）。

## 门禁（退出码）

| 命令 | 结果 | 退出码 |
|---|---|---|
| `npx vitest run src/test/battle_telemetry_feature.test.ts --config vitest.config.ts` | 4 passed | 0 |
| `npx vitest run src/pages/battle/battle.test.ts --config vitest.config.ts`（回归） | 66 passed | 0 |
| `npm run type-check`（vue-tsc --noEmit） | 无输出 | 0 |
| `npm run type-check:test`（tsc --noEmit -p tsconfig.vitest.json） | 无输出 | 0 |

stderr 中的 `[来一炮] build.attacker 缺失…本地占位属性` 是测试夹具 `startBattleResp.build` 未带 attacker 字段的既有告警，非本改动引入，不影响断言。

## 未验证 / 边界

- 未跑 miniapp 全量 `npm test`（本任务只需定向 + 相关回归；battle.test.ts 66 条已全绿）。
- 未做真机/浏览器端到端埋点上报（客户端 `track` 已 mock，真实 `/events/batch` 落库由服务端 t405 e2e 覆盖）。
- `battle_start` 的 `level_id` 用 `String(levelId.value)`；`onLoad({level:'3'})` 时 levelId 解析为数字 3 → `'3'`，与漏斗常量 `TelemetryFunnelFirstLevel="1"` 口径一致（不同关卡上报各自关卡号）。

未 git add / commit / push；未碰服务端与 `.local.keys`；未动其它子项目。
