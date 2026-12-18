# 赛季管理后台页（GET/PUT /admin/seasons 的前端闭环）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 任务：t376（admin 第 4 轮）
- 前置：赛季后端由 `2026-12-19-010-season-framework-backend.md` 落地，端点已就绪但后台无入口；本轮补上前端闭环。

## 1. 改动文件

| 文件 | 内容 |
|---|---|
| `laiyipao/admin/src/views/SeasonsView.vue`（新） | 赛季列表 + 启停（Popconfirm 二次确认）+ 改期；readonly 隐藏整列；三态加载 |
| `laiyipao/admin/src/api/index.ts` | 手写 `SeasonView` / `AdminSeasonsResp` / `AdminSeasonUpdateResp` / `SeasonPatch` + `fetchSeasons()` / `updateSeason()` |
| `laiyipao/admin/src/router/index.ts` | `/admin/seasons` 路由（meta.title=赛季管理），注释 11→12 |
| `laiyipao/admin/src/components/AdminLayout.vue` | 侧栏「商业化与运营」组加「赛季管理」（Calendar 图标） |
| `laiyipao/admin/tests/AdminLayout.test.ts` | 侧栏入口数 11→12、图标数 13→14、顺序数组加「赛季管理」 |
| `laiyipao/admin/tests/src/views/SeasonsView.test.ts`（新） | 6 条可证伪测试（请求体 / 400 / readonly / 日期截断 / 空态错误态） |

## 2. 口径与决策

- **日期截断**：server `starts_on`/`ends_on` 是 `time.Time` 经 JSON 序列化的 RFC3339 串（`2026-01-01T00:00:00Z`），语义是 Asia/Shanghai 业务日（DATE）。页面只取前 10 位显示与回传，**不经过本地时区**——否则 UTC 浏览器会把业务日挪到前一天。改期提交也只发 `YYYY-MM-DD`，由 server 按业务时区解释。
- **启停**：`PUT /admin/seasons/:id` 提交 `{enabled: !row.enabled}`。Popconfirm 二次确认（与 010 note 的单一启用赛季约束呼应），确认后提交；取消不提交。
- **改期**：提交 `{starts_on, ends_on}`（YYYY-MM-DD），空值拦截。省略字段不改的语义由 server 保证。
- **400 不误标成功**：启用第二个赛季会被唯一部分索引拒绝、server 翻 400。写路径统一 catch 后弹可读错误（`操作失败：${msg}`），**绝不**弹成功；成功才重拉整页（不 Object.assign 本地行）。
- **readonly**：操作列 `v-if="!isReadonly"` 整列不渲染；方法内再做一次 `isReadonly` 守卫（纵深防御，即便直接调 vm 方法也不提交）。
- **手写 API 类型（有记录的偏离）**：文件顶部约定「响应类型全部来自 ./types.gen.ts」，但 `Season` 未注册进 server `apitypes.AdminRegistry`，而本任务 in-scope 不含 `server/`。手改生成物会让 server 的 `TestGeneratedTypesAreUpToDate` 变红。故沿用本文件 `ReconcileReport` 先例在 `api/index.ts` 手写；待 server 注册 Season 后由 `cmd/tygen` 接管。

## 3. 测试口径（可证伪）

放 `tests/src/views/SeasonsView.test.ts` 而非 `tests/SeasonsView.test.ts`：verify 命令 `npx vitest run src/views/SeasonsView` 按路径子串过滤，只有测试文件路径同时含 `src/views/SeasonsView` 才会被收集（include 仍是 `tests/**/*.test.ts`）。

6 条断言钉住：
1. 启停：Popconfirm emit confirm → `updateSeason(1, {enabled:true})` + 成功提示 + 重拉（fetch 调用 2 次）。
2. 改期：`saveDates` → `updateSeason(1, {starts_on:'2026-01-01', ends_on:'2026-01-31'})`，无多余字段。
3. 日期截断：渲染含 `2026-01-01`/`2026-01-31`，不含 `T00:00:00Z`。
4. 400 冲突：reject 后不弹成功、只弹含「已存在另一个启用赛季」的错误。
5. readonly：操作列/按钮/Popconfirm 均不渲染，直接调写方法也不提交。
6. 加载失败：错误条常驻可重试，重试成功后错误消失；空数据给可读空态。

启停通过 `pop.vm.$emit('confirm')` 触发（绕过 jsdom 里 el-popconfirm teleport 浮层的渲染），会有 `Invalid event arguments: event validation failed for event "confirm"` 的 Vue warn——是测试直接 emit 的噪音，不影响断言，6 条均通过。

## 4. 命令与结果

```
$ cd D:/WORKSPACE/fakeToys/laiyipao/admin && npx vue-tsc --noEmit
(no output)                                             # exit 0

$ cd D:/WORKSPACE/fakeToys/laiyipao/admin && npx vitest run src/views/SeasonsView
 Test Files  1 passed (1)
      Tests  6 passed (6)                               # exit 0

$ cd D:/WORKSPACE/fakeToys && node scripts/check-docs-integrity.mjs
docs-integrity: 63 份 solutions…失效 0；tracked 6901 个文件、.tmp-* 临时产物 0；规模指标校验 5 项   # exit 0
```

## 5. 遗留 / 交接

- `Season` 类型目前手写；待 server 把它注册进 `apitypes.AdminRegistry` 后，用 `cmd/tygen` 重生 `types.gen.ts` 并删掉 `api/index.ts` 里的手写块。
- 赛季框架的 server 契约（单一启用赛季、窗口 CHECK、readonly 403）见 010 note；本页只做呈现与提交，不改 server 口径。
- 未 commit / push（按任务要求）。
