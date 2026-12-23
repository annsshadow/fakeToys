# t447：mastery.vue 主数据加载失败误显示配置空态（t438-③）

## 1. 问题

`mastery.vue` 的 `load()`（原 :360-371）在 `fetchMastery` 失败时只弹一次 toast，没有记录失败状态；模板里的空态（:38-43）条件是 `!loading && !families.length`，于是网络错误 / 500 会被渲染成「还没有专精系数据 · 服务端配置尚未下发」，把运行故障伪装成配置问题，而且重试入口只在这个空态里，玩家无法判断该等配置还是该重试。

## 2. 依据

- t438-③：区分 loadFailed 与配置为空，失败用 LoadErrorCard + 重试（同 mail/stage/shop）。
- 既有约定：`shop.vue` 用 `loadError = ref('')`，`load()` 开始时清空、失败时写入错误并 toast，模板 `v-else-if="loadError"` 先于空态渲染 `<LoadErrorCard :title="..." :message="loadError" @retry="load" />`。
- `LoadErrorCard`（t971）自带 `role="alert"` 与可聚焦重试按钮（click / Enter / Space）。

## 3. 改动

- `mastery.vue`：
  - 新增 `const loadError = ref('')`（与 `loading` 相邻）；
  - `load()`：进入时 `loadError.value = ''`，catch 中写入 `loadError.value = (e as Error).message` 并保留原 toast；
  - 模板在 AI 线索块与空态之间插入 `LoadErrorCard v-else-if="!loading && loadError"`（title「专精数据加载失败」，`@retry="load()"`），空态保留给「配置确实为空且加载成功」的场景。
- `mastery.test.ts`：新增「t447：加载失败显示可重试错误卡，不伪装成『服务端配置尚未下发』」：配置无专精系 + `fetchMastery` reject → 断言 toast、`.load-error-card` 存在、含「专精数据加载失败」、不含「服务端配置尚未下发」；随后 mock 成功并点击 `.load-error-retry` → `fetchMastery` 第二次调用且错误卡消失。

## 4. 验证

- RED（改前）：`pnpm -s test src/subPackages/extra/pages/mastery/mastery.test.ts` → **1 failed | 27 passed (28)**，`AssertionError: expected false to be true`（错误卡不存在）。
- GREEN（改后）：同一命令 → **28 passed**；mastery 目录 → **2 文件 / 30 用例通过**。
- 连带契约：`r3SecondaryPages.contract.test.ts` 首跑因注释里的「加载失败」被 BARE_EMPTY_COPY 判据命中而失败；把注释改成「主数据加载失败」（中文主语前置）后 → **17 passed**（判据本身不放宽）。
- 门禁：`pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）通过。
- 全量：`pnpm -s test` → **324 文件通过 | 1 跳过（325）；2886 用例通过 | 2 跳过（2888）**。

## 5. 遗留风险

- 失败时页面上其它区块（专精点卡、重置入口）仍按旧数据渲染；本次只修正「误导性空态」，未做整页失败态。
- 重试成功只刷新 mastery 数据；若配置本身加载失败（families 为空），重试后仍会回到空态文案 —— 配置重试属于全局配置加载，不在本页范围。
- jsdom 验证的是状态机；真机弹层/网络错误文案未复测。
