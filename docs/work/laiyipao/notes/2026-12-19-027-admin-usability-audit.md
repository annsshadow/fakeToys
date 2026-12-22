# 2026-12-19 t424：laiyipao admin 逐页面可用性排查（按钮→调用→后端端点对照）

## 任务与结论

对 laiyipao admin 全部 14 个页面做「用户动作 → 前端 API 调用 → 后端 handler → service/SQL」的端到端可用性对账，只认可实证的 S 级缺口（入口缺失导致走不通、端点存在但前端 0 调用、有按钮无动作、假筛选/假分页、写操作 fail-open）。

**结论：S 级明确缺口 0 条，本轮零代码改动。** 符合契约「宁缺毋滥：若入口已完整，如实写无可执行缺口并停止，不凑数」。库已历经 100+ 轮迭代，所有列表/写操作/鉴权/分页均已闭合。存在 4 个测试失败，均为既有问题（环境性 2 + 断言过时 2），非本任务引入，逐条记录于「未验证项」段，并给出后续建议。

## 取证方法

1. 全目录搜索 `share/resolve` / `createShare` / `shareCode` / 分享按钮等关键词，核对裂变入口链路（t386 服务端 + t387 落地页 + t369/t389 赛季）。
2. 枚举全部 View、前端 API 函数、后端 admin 端点，三方对账「有没有对应端点」。
3. 脚本比对 `api/index.ts` 前端 `URLSearchParams.set` 参数 vs `handlers_admin.go` / `handlers_r20.go` 后端 `c.Query` / query helper 参数，找「假筛选」。
4. 抽查写操作的 readonly 守卫、失败/取消分离、写后重拉、竞态保护；抽查列表分页与导出口径。

## 证据表（入口页 → 用户动作 → 前端 API → 后端端点）

三方对账结果：**前端 61 个 API export function ↔ 后端 routes.go 58 个 admin 端点，全部匹配，零死接口、零前端 0 调用端点。**

| 页面（laiyipao/admin/src/views/） | 用户动作 | 前端 API（api/index.ts） | 后端端点（routes.go / handlers） |
|---|---|---|---|
| DashboardView.vue | 看板加载 | `fetchAdminDashboard` / `fetchAdminReactionDamageImpact` / `fetchAdminBattleEfficiency` | `GET /admin/dashboard` `handlers_admin.go:147-156`；`GET /admin/reaction-damage-impact` `:139-145`；`GET /admin/battle-efficiency` `handlers_r20.go:42-51`（均真调 service） |
| UsersView.vue | 列表/筛选/封禁/解禁/授权 | `fetchAdminUsers` / `banUser` / `unbanUser` / `grantUser` | `GET /admin/users` `handlers_admin.go:352-412`（date_from/to、last_login_from/to、is_guest、suspicious、keyword、limit/cursor 全消费）；对应写端点 |
| BattlesView.vue | 列表/分页 | `fetchAdminBattles` | `GET /admin/battles`（分页控件齐备） |
| ContentView.vue | 兑换码/批量/审计日志/红码 | `redeemCode` / `redeemCodeBatch` / `fetchAdminAuditLogs` / `fetchAdminRedeemUsage` | `handlers_admin.go:1533-1565`（action/admin_id/date/target/username/ipFilter，ip 用 `net.ParseIP` 校验）；兑换写端点 |
| DefensesView.vue | 列表/挑战记录 | `fetchAdminDefenses` / `fetchAdminDefenseChallenges` | `handlers_admin.go:940-999`（owner_id/shielded/keyword；defense_id/challenger_id/date） |
| EconomyView.vue | 订单/商城上下架/排序 | `fetchAdminOrders` / `updateShopItem` / `toggleShopOnSale` | `handlers_admin.go`（订单分页）；商城写端点 |
| EquipmentView.vue | 装备配置 | 对应 API | 对应端点 |
| LevelsView.vue | 关卡配置 | 对应 API | 对应端点 |
| RetentionView.vue | cohort 查询 | `fetchRetention` | `handlers_retention.go:19`（`queryTimeRange(c,"from","to")` 成对解析+拒绝反转） |
| SeasonsView.vue | 赛季列表/启停/改期 | `fetchSeasons` / `updateSeason` | 赛季写端点（t376/t389 落地） |
| SkillsView.vue | 技能配置 | 对应 API | 对应端点 |
| WikiView.vue | 词条管理 | 对应 API | 对应端点 |
| RecomputesView.vue | 重算任务/触发 | `fetchAdminRecomputes` / `triggerRecompute` | 对应端点 |
| LoginView.vue | 登录 | `adminLogin` | `POST /admin/login` |

辅助证据：
- `adminLogout` 在 `layouts/AdminLayout.vue:21,358` 调用；`fetchReactions` 在 `reactions.ts:30,45` 调用——均非死接口。
- 空实现 grep（`TODO` / `FIXME` / `coming soon` / `未实现` / `占位` / `noop`）全空。
- `api/client.ts` 401 集中处理 fail-loud：`handleUnauthorized(:115-126)` 清令牌+改 hash；`confirmTokenValid(:76-90)` 内存缓存验真；`request(:139-205)` 非 2xx 抛 `ApiError`、含 `bad_json` 分支；`requestBlob(:231-259)` 导出走独立路径保持 401 语义。
- 裂变链路：`share.vue`（t387）接 `/share/resolve`；玩家端入口页经 t394「生成分享码→复制/跳转」闭环落地（note 015）；endgame/mail 入口 note 016；可达性 note 017；E2E note 018；sentinel note 023。入口链路完整。

## 缺口判定

**S 级 0 条。** 逐条排查的疑似项与排除依据：

| 疑似项 | 判定 | 依据 |
|---|---|---|
| 假筛选：`from`/`to`/`username` 前端 set 但后端似未读 | 排除 | `from`/`to` 由 `handlers_retention.go:19` 的 `queryTimeRange` 读；`username` 在 `handlers_admin.go:1560` 内联传给 service。前端 32 参数与后端全量闭合。 |
| 假分页：列表只取第一页 | 排除 | 6 个列表视图（Battles/Content/Defenses/Economy/Recomputes/Users）全部有分页控件；redeem usages 弹窗 `ContentView.vue:153-175,1221-1228`、审计日志 `:266`、挑战记录 `DefensesView.vue:82`、订单 `EconomyView.vue:189` 均分页。 |
| 导出截断：导出只导当前页 | 排除 | `AdminExportUsers` handler `:418-456` 不传 limit；`service.AdminExportUsers(stats.go:673-727)` SQL 为 `ORDER BY u.id DESC LIMIT 100001`——这是防 OOM 安全上限（导入侧兜底），非分页截断 bug，且 UTF-8 BOM + 全筛选参数均在。 |
| 写操作 fail-open / 乐观更新无回滚 | 排除 | `UsersView` 的 `onBan(:287-307)`/`onUnban(:316-334)`/`onGrant` 用 `Object.assign(u,res.user)` 成功才局部更新，取消与失败分开（`isCancel`）；`EconomyView.moveShopItem(:359-372)` 交换 sort_order——`shop_items.sort_order` 无 UNIQUE 约束（`00006_economy.sql:62`），不会 23505；`toggleOnSale(:382-401)` 有守卫+二次确认。 |
| 竞态：重复提交 | 排除 | `ContentView.submitCode(:598-635)`/`submitCodeBatch(:648-678)` 有 `isReadonly` + `codeSaving`/`batchLoading` 竞态守卫，batchCount 限 1..100；全库写操作普遍 fail-closed + 写后 `load()` + 竞态 seq 保护。 |
| 时区挪日：`SeasonsView` 日期显示 | 排除 | `dayText(:47-49)` 只截 RFC3339 前 10 位，避免 `new Date` 时区换算挪日。 |
| 命令面板导航源不一致 | 非 S 级（测试断言过时，见下） | 功能正常（12 项均可用）；失败的是测试计数断言，非页面不可用。 |

## 门禁（退出码如实记录）

| 命令 | 退出码 | 说明 |
|---|---|---|
| `npm run type-check`（vue-tsc --noEmit） | 0 | 无输出 |
| `npm test -- --run`（vitest 全量） | 1 | 92 files / 1031 tests：1027 passed / 4 failed（见下） |
| `node scripts/check-docs-integrity.mjs` | 0 | 63 份 solutions 全有 module，失效 0，`.tmp-*` 0，规模指标 5 项通过 |

## 未验证项 / 如实记录

`npm test -- --run` 的 4 个失败（TEST_EXIT=1）**均非本任务引入**（本任务零代码改动），逐条定位：

1. `tests/WikiEnemyMechanics.test.ts:188`「审计脚本 bash -n 语法检查通过」与 `:330`「审计脚本自身纳入扫描且实跑 BAD_COUNT=0」——环境性失败，本机 WSL 无 `/bin/bash`：`execvpe(/bin/bash) failed: No such file or directory`。
2. `tests/AdminLayout.commandPalette.test.ts:111,141`（断言 `toHaveLength(11)`）——**既有断言过时**：t376 把侧栏菜单从 11 项扩到 12 项（新增 SeasonsView），测试仍断言 11。单独重跑确认 `expected [ '数据看板', '留存 cohort', '关卡配置', …(9) ] to have a length of 11 but got 12`。命令面板功能本身正常（12 项均可跳转），属测试维护问题，非页面可用性 bug。

两项都不属于本任务「逐页面可用性排查（按钮→调用→后端端点对照）」的 S 级缺口范畴，按契约「宁缺毋滥、不扩大 scope」未顺手改动。

## 改动文件

无代码改动（S 级缺口 0）。本 note 为唯一产出。未执行 `git add` / `commit` / `push`；未触碰服务端与 `.local.keys` 真值。

## 后续建议（供 captain 决策，非本任务范围）

- 单独开一个小任务把 `AdminLayout.commandPalette.test.ts:114,141` 的 `11` 更新为 `12`，并同步测试名 `11 项一一对应`（t376 遗留）。
- WikiEnemyMechanics 的 bash 依赖测试建议在无 bash 环境跳过或改用 Node 语法校验，避免 CI 环境差异。
