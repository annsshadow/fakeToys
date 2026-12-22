# miniapp 第五轮：未审页面盘点与 endgame 入口修复（t106）

日期：2026-12-22
任务：t106，attempt `c104f507-d35a-4dca-bf0f-6b567f833351`
范围：仅 `laiyipao/miniapp`

## 去重（先列已覆盖）

按近期 notes 与 git log：

| 任务 | 提交 | 已覆盖 |
| --- | --- | --- |
| t6 | 6c477d9fa | 战报详情加载失败可见 + 一键重试（battles） |
| t16 | bae27ef35 | R570 点击计数基线、公告重试可达性 |
| t44 | e75b8a1ca / 3f07eb750 | 空态契约（只拦裸占位）、专精重铸服务端扣券 |
| t61 | 2815534a7 | 排行榜分差卡名单外不渲染空块 |
| t100 | 8752ecd64 | 登录/引导、商店、背包、结算、资料、邮件/公告/分享六路径 + 购买幂等键 |
| t104 | 287434187 | 分包 chunk 加载失败页内兜底与定向重试 |

另有既有状态/失败审计（t963 四态、t971 重试、t975 钱包、t979 静默 catch）覆盖全页面，
本轮不再重复这些角度，只看交互响应、跳转、表单校验、状态流转、权限、边界。

## 页面盘点（9 主包 + 14 分包）

覆盖判定以页面自己的测试文件为准（目录内聚焦测试也算）：

| 页面 | 已有覆盖 | 本轮结论 |
| --- | --- | --- |
| pages/index | index.test | 已由 t100 覆盖 |
| pages/stage | stage.test + 4 个聚焦 | 扫描无静默 catch；未见新增缺陷 |
| pages/battle | battle.test + 9 个聚焦 | 已由 t6/t16/t100 覆盖 |
| pages/bag | bag.test + 10 个聚焦 | 已由 t100 覆盖 |
| pages/reactions | reactions.test + r19 | 未见新增缺陷 |
| pages/equipment | 3 个聚焦（apply/bonus/fresh load） | 有 loadInflight 与失败 toast；未见新增缺陷 |
| pages/battles | battles.test + 7 个聚焦 | 已由 t6/t8 覆盖 |
| pages/me | me.test + 13 个聚焦 | 已由 t100 覆盖 |
| pages/login | login.test | 已由 t100 覆盖 |
| extra/mail | 3 个聚焦 | 已由 t100/t971 覆盖 |
| extra/rank | rank.test | 已由 t61 覆盖 |
| extra/skins | skins_fresh_load | 未见新增缺陷 |
| extra/verify | verify.test + 3 个聚焦 | 未见新增缺陷 |
| extra/endgame | **无任何测试** | **发现 2 个真实交互缺陷，已修** |
| extra/signin | signin.test + 2 个聚焦 | 未见新增缺陷 |
| extra/mastery | mastery.test + shared_write_guard | 已由 t44 覆盖 |
| extra/shop | shop.test + 5 个聚焦 | 已由 t100/t971/t975 覆盖 |
| extra/announcements | 2 个聚焦 | 已由 t16/t100 覆盖 |
| extra/gems | gems.test + fresh_load | 未见新增缺陷 |
| extra/enemies | 2 个聚焦 | 未见新增缺陷 |
| extra/skills | 4 个聚焦 | 未见新增缺陷 |
| extra/share（旧链接壳） | shareRedirect.test | redirectTo 已有 fail toast，干净 |
| share/share（落地页） | share.test + shareLanding.test | 一次性 handled、错误分支齐全；redirectTo 无 fail 但 chunk 失败由 t104 全局兜底 |

## 发现与修复（endgame）

现象（修复前）：
1. 「前往签到/任务」「打开邮件」连点两次会把同一页面压两层（navigateTo 调两次）；
2. navigateTo 失败（页面栈上限、分包 chunk 下载失败）完全静默，按钮像没反应。

依据：同仓 index.vue 的 `go` 有 t539 注释「分包里，下载失败时要有提示，不能静默无响应」，
battle.vue:1862-1873 已有 600ms `guardedNav` 防连点；endgame 两者都没有，且是全仓唯一零测试页面。

先红后绿（新增 `endgame.test.ts` 5 条）：
- 修复前：3 failed / 2 passed（连点两次断言 1 次实得 2 次；失败无 toast；无防连点窗口）。
- 修复：`navBusy` 600ms 窗口 + `fail` toast「页面加载失败，请检查网络后重试」+ `onUnmounted` 清定时器。
- 修复后：5 passed。

## 命令与实际结果

- `npx vitest run src/subPackages/extra/pages/endgame/endgame.test.ts` → 修复前 3 failed/2 passed；修复后 5 passed
- `npx vitest run` → **315 files passed | 1 skipped；2768 tests passed | 2 skipped**
- `npx vue-tsc --noEmit -p tsconfig.json` → 0
- `npx tsc --noEmit -p tsconfig.vitest.json` → 0
- `npx uni build`（H5）→ DONE Build complete

## 遗留

- 多数页面 `navigateTo` 未带 `fail`（主包/子包目标都有）：chunk 失败已由 t104 全局兜底，
  但页面栈上限等其它失败仍可能静默。批量加 fail 无对应测试，本轮不扩散。
- endgame 的 600ms 是时间启发式，不是服务端确认。
- 无真实浏览器点击流（同 t100/t104 口径；miniapp 无 Playwright 依赖）。

## 追加（t108）：导航守卫改为 complete/fail 复位

背景：t107 复核低危 ①（固定 600ms 窗口不覆盖慢网分包下载）与 ②（卸载清理无测试）。

变更（`endgame.vue`）：
- 去掉固定 600ms 窗口；`navBusy` 改由 `uni.navigateTo` 的 `complete`/`fail` 回调复位。
- `fail` 先给可见 toast（「页面加载失败，请检查网络后重试」）再复位。
- 保留 10s 安全超时：平台永不回调时入口不会永久锁死。
- `onUnmounted` 置 `disposed` 并清安全超时；迟到的 fail/complete 不再弹提示或改动状态。

先红后绿（同一测试文件，现 7 条）：
- 慢网下载未完成 → 连点仍只跳一次；`complete` 后才释放。
- `fail`（不回调 complete）→ 立即释放且只提示一次。
- 平台永不回调 → 10s 安全超时释放。
- 卸载后迟到的 fail/complete → 不弹 toast。
- 修复前 4 failed / 3 passed；修复后 7 passed。既有 5 条语义保留（固定窗口用例由更强的回调/超时用例替代）。

门禁：`npx vitest run` → 2770 passed | 2 skipped；vue-tsc、tsc(vitest) 干净；H5 `uni build` 成功。
