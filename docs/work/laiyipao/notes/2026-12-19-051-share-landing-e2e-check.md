# 2026-12-19 051 · 分享落地页端到端核对 + 畸形 level_id 缺口修复（t515）

## 目标与来源
承接 t386（服务端分享码生成/解析）+ t387（落地页）+ t394（结算页生成入口）。本单做端到端核对并补缺口：先取证链路现状，再补有效码展示/畸形码/接口失败三类用例（旧实现缺失必须红），发现断裂则最小修复 + 注入反证。真机微信分享不做，只测可测部分。范围 `laiyipao/miniapp`。

## 端到端取证表（file:line，先读后判）
| 环节 | 位置 | 现状 |
|---|---|---|
| 生成分享码 | `battle.vue:488` `<ShareChallengeCard v-if="!settleFailed" :level-id="levelId" />`；`ShareChallengeCard.vue:56-75 generate()` | 结算成功才给入口，调 `api.fetchShareCard(levelId)` → `extractShareCode` 校验形状 → 展示码+复制 |
| 生成端点 | `api/client.ts:1271-1273 fetchShareCard` → `GET /share/card/:levelID` | 挂 requireUser，服务端 `domain/share.go:54-66 EncodeShareCode` 用 HMAC 签名 |
| 复制链接 | `ShareChallengeCard.vue:78-85 copy()` → `uni.setClipboardData(buildShareInviteUrl(code))` | 纯站内路径 `shareInvite.ts:42-44` = `/pages/share/share?share_code=<encodeURIComponent(code)>`，无微信 SDK/奖励文案 |
| 落地页注册 | `pages.json:133 "path":"pages/share/share"` | 已注册，链接可达 |
| 落地页解析 | `share.vue:34-42 onLoad` → `parseShareLanding(query)`（`shareLanding.ts:29-41`） | 缺码→「无分享码」；畸形码形状→「无效分享码」；合法→取 code（形状口径与服务端 `splitShareCode` 一致） |
| 解析端点 | `share.vue:56` → `api/client.ts:1260-1262 resolveShareCard` → `POST /share/resolve {code}` | 挂 requireUser；未登录先 `store.login()`（`:46-53`） |
| 成功落点 | `share.vue:58-59` | 旧实现无条件 `tip='已定位关卡：…'` + `redirectTo(/pages/stage/stage?level=card.level_id)` |
| 失败反馈 | `share.vue:60-70` | 400（无效/篡改码）→「无效分享码」；其它（网络/5xx）→「网络异常，请稍后重试」；均 toast+不跳转 |
| 重复消费守卫 | `share.vue:28,35-36 handled` | 同页重复 onLoad 只解析一次 |

**判定**：整体链路（生成→复制→落地解析→跳关→失败反馈）已完整接通，三类既有测试（有效码展示/畸形码/接口失败）已由 `share.test.ts` 6 条 + 纯函数测试覆盖全绿（基线 18 passed）。端到端核对发现一处**真实数据完整性缺口**：接口 200 但 `level_id` 畸形时会跳坏关。

## 缺口与修复（本轮唯一改动）
- **缺口**：`share.vue:59` 无条件信 `card.level_id`，接口返回 200 但 `level_id` 为 `0 / 负数 / undefined / 字符串 / 小数` 时 `redirectTo` 到 `?level=undefined` 等坏关卡。这不是 400/网络（catch 分支管不到），是「接口成功但数据畸形」，现有测试未覆盖。属实证缺口，非臆测。
- **修复**（`share.vue:57-66`，最小）：`const raw = card?.level_id; const levelId = typeof raw === 'number' ? raw : NaN; if (!Number.isInteger(levelId) || levelId <= 0) { tip='分享码对应的关卡无效'; toast; return }`；通过后才用 `levelId` 展示与跳转。严格 number 类型（`'7'` 字符串拒绝，防 `Number()` 误放行）；不猜默认关卡、不碰 400/网络文案分支、不碰分享合规红线。

## RED → GREEN → 注入反证（还原 SHA 一致）
新增 5 条可证伪测试（`share.test.ts`，参数化 `badLevel ∈ [0,-3,undefined,'7',1.5]`）：断言「接口返回非法 level_id → 不 redirectTo + toast 含『关卡』可读提示」。
- **RED**（旧实现无条件跳转）：`5 failed | 6 skipped`，`RED_EXIT=1`；失败点 `expected "vi.fn()" to not be called at all, but actually been called 1 times`（redirectTo 被调用）。
- 中途修正：`Number('7')` 会把字符串转 7 误放行（1 failed），收紧为 `typeof raw === 'number'` 后全绿——这是口径收紧，非放宽断言。
- **GREEN**：`5 passed | 6 skipped`，`GREEN_EXIT=0`；分享全套 4 文件 23 passed（原 18 + 新 5），`SHARE_ALL_EXIT=0`。
- **注入反证**：临时移除 `level_id` 校验（恢复无条件跳转）→ 5 条全红，`COUNTER_EXIT=1`；还原后 SHA256 与 GREEN 基线逐字一致：
  - `share.vue = D44F520D4004B00F9F00AF2CD04637E2721084681BC12A25D06CB1810B6C8EFF`
  - `share.test.ts = B2AD975EEE9B74D1722B9CBBC7327D53ECB6DE68367003CEAF8B77058E057D8A`

## 门禁（全部 EXIT=0）
| 命令 | 结果 |
|---|---|
| `npm run type-check` | `TYPECHECK_EXIT=0` |
| `npm run type-check:test` | `TYPECHECK_TEST_EXIT=0` |
| `npx vitest run src/pages/share/share.test.ts -t '非法 level_id'`（定向） | 5 passed（RED 时 5 failed）；`GREEN_EXIT=0` |
| `npx vitest run src/pages/share/{share,shareLanding,shareInvite,ShareChallengeCard}.test.ts`（定向） | 23 passed；`SHARE_ALL_EXIT=0` |
| `npm test`（全量） | 300 passed \| 1 skipped files；2681 passed \| 2 skipped tests；`FULLTEST_EXIT=0` |
| `node scripts/check-docs-integrity.mjs` | 失效 0；.tmp-* 0；规模指标 5 项；`DOCS_EXIT=0` |

全量 2681 比 t513 的 2676 多 5 条，正是本次新增的 5 条非法 level_id 用例。

## 改动文件
- `laiyipao/miniapp/src/pages/share/share.vue`：成功分支加 level_id 正整数校验（畸形→可读提示不跳坏关）。
- `laiyipao/miniapp/src/pages/share/share.test.ts`：新增 5 条参数化非法 level_id 用例。

## 未确证项（不猜改）
- 真机微信分享/卡片参数/开放平台能力未做（任务明确排除）；本单只测站内可测部分（生成→复制→解析→跳过）。
- 「过期码」在服务端 `domain/share.go` 无 TTL 概念（只校验签名+形状，payload 带 business_day 但不判过期），落地页无过期失败分支可测；若要加过期口径需改服务端，超出本任务 miniapp 范围。
- 未覆盖 `resolveShareCard` 返回的 `title`/`difficulty`/`cover` 畸形（只用于展示，`title || levelId` 有兜底，不影响跳转正确性），非本次缺口。
- 服务端理论保证 level_id 合法；本修复是数据完整性防御（代理层/未来服务端 bug 场景），非已观测线上故障。
