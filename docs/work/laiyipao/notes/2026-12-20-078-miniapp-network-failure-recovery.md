# miniapp 网络失败可恢复性审计（t614）

日期：2026-12-20
范围：`laiyipao/miniapp`（不碰 laiyipao/server）
任务：t614，attempt `58de7d79-7241-4811-886c-4f56b4e9d80f`

## 结论

request 层与 401 链路已经稳；逐页盘点后只有一处真缺陷：`rank.vue` 榜单加载失败后
只显示「暂无数据」，既没有重试入口，也和真正的空榜无法区分（列表永久空白）。
已最小修复并补测试。其余失败路径要么已有提示 + 重试，要么是有注释的辅助信息静默。

## 盘点方法与覆盖

- 全量枚举 `api.*` 调用点（页面/store/组件），对每个调用点读它所在函数的 catch/finally。
- 请求层单点：`src/api/client.ts:460-545`（request、20s 超时、401 刷新重试、fail）。
- 分类：主流程加载 / 提交动作 / 辅助加载；主流程再分「有错误态 + 重试」「仅 toast」「静默」。

## request 层（无需改）

- 断网/超时：`uni.request` 的 fail → `ApiError(0, 'network_error', '无法连接服务器：' + errMsg)`；
  20s 超时由 `timeout` 控制。
- 5xx：非 2xx 非 401 → `ApiError`，优先服务端 `error.code/message`。
- 401：先 `refreshAccessToken()`（单飞）后重试一次（幂等键复用）；刷新失败
  `clearTokens()` + `notifyAuthFailure()` + `ApiError(401, 'unauthorized', '登录已过期，请重新进入')`。
- 已有测试直接覆盖 401：`src/api/client.test.ts:127+`（刷新失败通知一次、刷新成功不通知）、
  `src/store/game.test.ts:202+`（`onAuthFailure` → 跳登录页）。本次不重复造同类测试。

## 逐页发现

### 真缺陷（已修）

`src/subPackages/extra/pages/rank/rank.vue`

- 症状：`load()` 的 catch 只 toast 并 `items = []`，模板空态只显示「暂无数据 · 还没有榜单数据」。
  用户断网后再回来没有任何重试入口；且失败与真空榜不可分（误导）。
- 修法：
  - 新增 `loadError` ref；`load()` 开头清空，catch 里记录服务端/网络错误文案并 toast。
  - 空态按 `loadError` 三分支：错误时显示「榜单加载失败：<详情>」+ 说明 + 「重试」按钮
    （`@click`/`@keydown.enter` 都触发 `load()`）；无错误时保持原来的空榜文案与「去冲榜关卡 →」。
- 测试（`rank.test.ts`）：
  1. 原「加载失败 → toast」用例收紧：失败不得出现「暂无数据」，必须出现错误标题与详情。
  2. 新增「失败后点重试 → 重新请求并渲染榜单」：`mockRejectedValueOnce` 后点「重试」，
     断言 `fetchLeaderboard` 共 2 次、渲染 3 行、错误态消失。
- RED（对 HEAD 旧实现）：2 failed，原文
  `AssertionError: expected '…暂无数据…' not to contain '暂无数据'` 与
  `AssertionError: expected undefined to be defined`；修复后 18 passed，连跑 5 次均绿。
- 注入反证：把 `loadError.value = msg` 改成 `loadError.value = ''`，同样 2 条精确变红；
  还原后 SHA256 前后一致：`21BF7991C0F971F1E15EA362C8D1B816E648949DFADAB0AF5DDBA289AA4782A5`。

### 已有错误态 + 重试（不动）

- `src/subPackages/extra/pages/mastery/mastery.vue:42`
- `src/subPackages/extra/pages/shop/shop.vue:148/154`
- `src/pages/battles/battles.vue:44-51`
- `src/pages/bag/bag.vue:358-361`

### 有注释的辅助信息静默（不动，非阻塞）

主内容失败时已有提示；以下辅助块失败只保留默认值/空块，注释写明原因，不阻塞主流程：

- `src/pages/me/me.vue:909/919/1000/1012/1109/1121/1143`（挑战进度、历史、已购等）
- `src/pages/stage/stage.vue:846/881`（星级/下一目标提示）
- `src/subPackages/extra/pages/gems/gems.vue:338`（已拥有宝石，失败时按未拥有显示）
- `src/subPackages/extra/pages/signin/signin.vue:328/341/387`（月历/连签/今日状态）

### 其它

- 全仓库没有全局断网检测（无 `getNetworkType`/`onNetworkStatusChange`）；离线提示来自各 catch。
  这是既有架构选择，本次不引入全局离线层（超出最小修复）。
- 重复点击：写操作多由页面 busy/loading 守卫，服务端侧幂等是最后一道门；本次未发现
  「按钮永久 loading / 状态卡死」型缺陷。

## 门禁（全部通过）

- `npm run type-check` → exit 0
- `npm run type-check:test` → exit 0
- `npx vitest run` → 306 passed | 1 skipped（2722 passed | 2 skipped）
- `npm run build:h5` → exit 0
- `node scripts/check-docs-integrity.mjs` → 58 份 solutions，失效 0，exit 0

## 改动的既有契约

新增「重试」按钮与错误文案后，两处既有契约同步（契约意图不变，只是允许这个新元素）：

- `src/pages/R564.rankKeyboardA11y.contract.test.ts:60`：原「全页 @click 恰好 3 个」
  → 「tab 区 `@click="switchTab(t.key)"` 唯一」+「存在 `@click="load()"`」。
- `src/styles/r4SecondaryPages.contract.test.ts:56` 禁裸「加载失败」→ 文案改为
  `榜单加载失败：<详情>`，满足「失败必须带详情」的原意。

## 未提交

按任务要求未 `git add` / `commit` / `push`。
