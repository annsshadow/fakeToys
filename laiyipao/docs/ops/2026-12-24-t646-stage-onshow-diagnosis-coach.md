# t646：stage.vue onShow 返回后刷新卡关诊断与个人教练

日期：2026-12-24
任务：t646（t640-1）；attempt `6a24e959-29cd-40ca-9bd6-630ae9f0cc01`
范围：仅 `laiyipao/`

## 1. 背景与问题
`laiyipao/miniapp/src/pages/stage/stage.vue` 的 `onLoad` 会拉 `api.diagnose`（stuck>=2 才显示卡关诊断）与 `api.fetchMyLevelCoach(30)`（R21 个人卡点教练），但 `onShow` 只刷新星级。玩家从战斗页 `backToStage` 经 `navigateBack` 复用选关页实例返回后，刚连续失败达到 stuck>=2 也不会出现诊断卡，教练卡仍是旧读数。

## 2. 根因
诊断/教练加载逻辑只写在 `onLoad` 里，`onShow` 复用实例时不重拉；直接把两段搬入 `onShow` 又会在首屏 `onLoad` 与 `onShow` 同时到达时发双份请求，且 `starsLoaded` 在 `refreshStars()` 首行就同步置位，不能单独充当首屏排除守卫。

## 3. 改动（精确路径）
- `laiyipao/miniapp/src/pages/stage/stage.vue`：
  - 抽 `refreshDiagnosisAndCoach()`：diagnose 非 stuck/异常置 `diagnoseInfo = null`（不阻塞选关）；coach 异常置 `coachResp = null`，沿用原语义。
  - 新增 `let initialLoadDone = false`，`onShow` 在 `starsLoaded.value && initialLoadDone` 下 `void refreshStars()` + `void refreshDiagnosisAndCoach()`；`onLoad` 末尾 `await refreshDiagnosisAndCoach()` 后置 `initialLoadDone = true`，避免首屏双请求。
- `laiyipao/miniapp/src/pages/stage/stage_onshow_diagnosis.test.ts`（新增）：2 条 RED→GREEN 用例——返回时 `triggerUniHook(wrapper.vm,'onShow')` 后断言 `.diag-title` 与 `.r21-coach-window` / `.r21-coach-row` 更新为新读数；首屏 onLoad 与 onShow 同时到达时两 API 各仅 1 次。

## 4. 验证
- RED（未改 `stage.vue`）：`1 failed | 1 passed (2)`，`diagnose expected 2 times but got 1`。
- GREEN：合同两条 verify 命令 exit 0（`eslint src/pages/stage/stage.vue` 0 errors，1 warning: File ignored because no matching configuration was supplied）；`npx vitest run src/pages/stage` 7 文件 / 49 用例通过；`npm run lint`、`npm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）、全量 `pnpm test` **335 文件通过 | 1 跳过（336）；2941 用例通过 | 2 跳过（2943）**。
- 分组提交仅 laiyipao/：`test` / `fix` / `docs` 三笔（哈希见任务报告）。

## 5. 遗留风险
- `initialLoadDone` 在 `onLoad` 正常末尾置位；若 `onLoad` 中途抛错（登录/星级异常），`onShow` 将不刷新诊断/教练，与既有 `onLoad` 失败语义一致，未扩大改动。
- 返回后 `onShow` 的诊断/教练刷新是 fire-and-forget，若两次返回间隔极短可能出现请求重叠（沿用 `refreshStars` 既有模式，当前无请求序号守卫）。
- 验收基于 jsdom 挂载+全量 vitest+静态门禁，未做真机浏览器走查；其它目录并行改动未触碰。
