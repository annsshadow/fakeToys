# t231 miniapp 失败/空态死路修复（H1 + M1–M7）

- 元数据补录（t267）：任务 t231 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（:3） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（原台账未给 PASS/FAIL）

- 日期：2026-12-23
- 范围：`laiyipao/miniapp/`
- 依据：t226 审计（1 高 + 7 中），t231 任务合同

## 背景

多个页面把「没拉到」渲染成「没有」：失败态显示空态文案（甚至给出
「今日任务已领完」「服务端配置尚未下发」这类具体但错误的结论），且大
多数没有重试入口，玩家只能离开页面再进来。H1 更严重：反应页在配置/构
筑拉取失败时仍输出「凑不出任何反应链」的结论。

## 改动

- **H1 `src/pages/reactions/reactions.vue`**：配置/构筑拉取失败显示
  `LoadErrorCard` 并可重试，不再输出假结论。`src/store/game.ts` 的
  `loadLoadout` 改为 `Promise<boolean>`（成功或被序号守卫丢弃 → true，
  失败 → false），调用方据此区分。`src/pages/_shared/r14AdviceAction.ts`
  的 `R14ApplyStore.loadLoadout` 放宽为 `Promise<unknown>`（只 await，
  不使用返回值）。
- **M1 `src/pages/stage/stage.vue`**：配置缺失 → 「配置加载失败」卡 +
  `retryConfig()`（真正重拉 `/config`），不再是「本章节还没有关卡」+ 必
  然失败的 CTA；星数拉取失败 → 「星数不可用 · 重试 →」，不再显示 0/总。
- **M2 `src/pages/battle/battle.vue`**：启动失败弹层加「重试」
  （`retryStart()`，`pageUnloaded` 守卫，复用 `setup()`）。
- **M3 `src/pages/bag/bag.vue`**：抽出 `loadMainData()`；主数据拉取失败显
  示错误卡 + 重试，不再显示「还没有可用技能」。
- **M4 `src/subPackages/extra/pages/signin/signin.vue`**：任务拉取失败 →
  「任务加载失败」卡 + 重试；不再显示「暂无任务 / 今日任务已领完」。
- **M5 `src/subPackages/extra/pages/skills/skills.vue`**：空态加「重新加载
  配置 →」，复用幂等 `loadPage()`。
- **M6 `src/pages/equipment/equipment.vue`**：区分「加载失败」与「服务端配
  置尚未下发」，失败时给重试入口。
- **M7 `src/pages/battles/battles.vue`**：效率卡失败态加「重新加载 →」，
  重试前复位 `r20Error`。

## 测试与验证

- 新增/扩展：`reactions.test.ts`（+2）、`stage.test.ts`（M1 describe 2
  条，R54 改为真正 stub `fetchMyStars` 成功）、`battle.test.ts`（M2）、
  `bag.test.ts`（M3）、`signin.test.ts`（M4，扩展原失败用例）、
  `skills.test.ts`（新建）、`equipment_empty_error.test.ts`（新建 2 条）、
  `battles_efficiency_retry.test.ts`（新建）。
- `R566.stageKeyboardA11y.contract.test.ts` 的 `@click` 计数 7 → 8：星数
  重试是第 8 处（role/tabindex/keydown 齐全）。此计数是「新增 @click 必须
  被审阅」的守卫，不是业务断言。
- 每条均先 RED（断言错误态语义而非空态）再 GREEN。
- 结果：
  - 相关的 10 个测试文件：200 通过；
  - `r14AdviceAction`/`degradedViews`：19 通过；
  - 全量 miniapp：320 文件通过、1 文件跳过（i6.e2e 2 条跳过）；
  - `vue-tsc --noEmit` 通过；eslint 0 error（.vue 文件未纳入 ESLint 配置的
    既有告警不算）。

## 结果（t267 补录）

原台账无独立结果节；§ 测试与验证：每条均先 RED（断言错误态语义而非空态）再 GREEN（:48）。

## 风险与遗留

- `bag.vue:88` 槽位徽标 `skillOf(i - 1)!.element` 在 `selected` 含
  `allSkills` 之外的 id 时会渲染崩溃（本次测试曾踩中，并污染同文件后续用
  例）。不在 t231 清单内，未改，建议另立任务。
- skills/equipment 页仍有「r3-empty 与普通 card」两处重复空态，未合并。
