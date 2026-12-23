# t470：五个图鉴页配置加载失败伪装空表、缺重试入口

## 1. 问题

技能、宝石、装备、敌人、皮肤五个图鉴页深链接/刷新直入时自行拉 `/config`，但失败分支只 `uni.showToast` 后静默 `return`；页面既没有可见失败卡片和页面内重试入口，还继续显示「X表还没加载出来 / X表为空（配置未加载？）」，把网络失败伪装成服务端没有数据。装备页 t231 已有 `configError` 布尔与 `.equip-reload` 重试，但与 t447 `mastery.vue` 的 `LoadErrorCard` 范式不统一，且 `configError` 初值重置放在 `if (!store.config)` 内，重试成功后不会清错。

## 2. 依据

- `laiyipao/miniapp/src/subPackages/extra/pages/mastery/mastery.vue:40-45`、`:200`、`:207`、`:371-379`：t447 已落地的 `loadError` + `LoadErrorCard` 范式（进入清空、catch 写入错误消息、role=alert + 页面内重试）。
- `laiyipao/miniapp/src/components/LoadErrorCard.vue:2-14`：`role="alert"` 错误卡 + `.load-error-retry[role=button][tabindex=0]`，支持 click/Enter/Space。
- 五页 `doLoadPage()` catch 分支与模板空态链：`skills.vue:735-741` / `:148-161` / `:231`；`gems.vue:354-360` / `:61-77` / `:152`；`equipment.vue:613-620` / `:129-143` / `:218`；`enemies.vue:334-340` / `:20-28` / `:160`；`skins.vue:315-321` / `:25-33` / `:130`。
- 硬契约：`laiyipao/miniapp/src/styles/r96EmptyCtaKeyboard.contract.test.ts:22-40` 静态锁定 enemies/skins 真 `.r3-empty-action`（保留未改动）；`r4SecondaryPages.contract.test.ts` 禁止模板出现裸「加载失败」（标题统一用「…加载失败：」）；`r99/r100/R574` 排除项（mastery/shop）未触碰。

## 3. 改动

- 五个 Vue 页统一新增 `const loadError = ref('')`，`doLoadPage()` 进入即清空，catch 写入 `(e as Error)?.message || '配置加载失败，请稍后重试'` 并保留 toast；模板在加载/空态链首位插入 `<LoadErrorCard v-if="loadError" title="X配置加载失败：" :message="loadError" @retry="loadPage()" />`，原首分支转为 `v-else-if`；独立「X表为空（配置未加载？）」行加 `!loadError &&` 守卫。
- `equipment.vue` 将旧 `configError` 布尔统一为 `loadError` 字符串，保留 t231「失败 ≠ 服务端尚未下发、失败可重试」语义，空态仍保留「服务端配置尚未下发」+「去关卡看掉落 →」。
- 测试：五个 `*_fresh_load.test.ts` 各补 t470 RED→GREEN 用例（失败态 `.load-error-card[role=alert]` + 不含「X表为空（配置未加载？）」+ 点击 `.load-error-retry` 重试成功）；同步更新 `skills.test.ts` 与 `equipment_empty_error.test.ts` 的旧空态重试断言。

## 4. 验证

- RED（改前）：五文件 `pnpm vitest run ...` → **5 failed | 6 passed (11)**，5 个 t470 用例均因 `.load-error-card` 不存在失败。
- GREEN（改后）：五文件 + `equipment_empty_error.test.ts` + `r96EmptyCtaKeyboard.contract.test.ts` → **7 文件 / 21 用例通过**。
- 门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过。
- 全量：`pnpm test` → **324 文件通过 | 1 跳过（325）；2893 用例通过 | 2 跳过（2895）**。

## 5. 遗留风险

- 五个页面的 `LoadErrorCard` 依赖通用样式 `card empty-block load-error-card`，H5/小程序端视觉一致性与 t447 mastery 相同，未在真机逐一走查。
- 失败消息直接展示 `(e as Error).message`；服务端异常若含内部细节需由 API 层脱敏（与 t447 一致）。
