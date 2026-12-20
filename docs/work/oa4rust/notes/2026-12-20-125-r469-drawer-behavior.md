# R469 抽屉/折叠态：JS 一半转 jsdom 行为断言（T763）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/packages/ui/src/components/R469.reflow.contract.test.ts`（只改这一份测试）
- 依据：t760 可行性审计（`docs/work/oa4rust/audits/2026-12-20-001-…`）推荐第一步。
- 判据：沿用 note 083/091。

## 1. 取证：哪几条是 JS、哪几条是 CSS

| 原断言 | 性质 | 处置 |
|---|---|---|
| ① 根容器绑定 `'drawer-open': mobileDrawerOpen`、存在 `const mobileDrawerOpen = ref(false)` | **JS 抽屉态** | **改行为**（挂载后点开关、断言 `drawer-open` 类） |
| ② `toggleSidebar` 移动端切抽屉并提前 return、桌面端切折叠 | **JS 分支** | **改行为**（320px vs 1280px 两档） |
| ③ 移动端 `.sidebar` 基线 `translateX(-100%)`、仅 drawer-open 滑出 | CSS 媒体查询 | 保留源码判据 |
| ④ 移动端 `.topbar/.content` `margin-left: 0` | CSS | 保留源码判据 |
| ⑤ R293 过时偏移已移除 | CSS | 保留源码判据 |

## 2. 新行为断言

真挂载 `AppShell`（jsdom + 真 vue-router + pinia，与 `AppShell.aiShell.behavior.test.ts` 同 harness）：

- 视口 320（`window.innerWidth` + `resize` 事件，仓库既有 Viewport 做法就是直接改 `innerWidth`）：根有 `mobile`、抽屉默认关；
- 点 `[aria-label="切换侧边栏"]`：`drawer-open` 出现；再点：消失；
- 视口 1280：`mobile` 消失；点同一开关：`collapsed` 出现且 `drawer-open` 不出现。

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `toggleSidebar` 移动分支的 `mobileDrawerOpen.value = !mobileDrawerOpen.value` 注入成 `= false`：

```
× 挂载行为：移动端开关切 drawer-open，桌面端切 collapsed
AssertionError: 移动端点击没打开抽屉: expected false to be true
```

还原后 `AppShell.vue` SHA256 前后一致：

```
AAF9910A231E70671D0DFB0FD60B66CCF3387688431EB01754EAD1CCEE6B66C6
```

（过程如实记：`apply_patch` 两次把相邻行的缩进改了，已用按字节的脚本改回并复核 SHA。）

## 4. 格式无关证明（做不到，如实写明）

旧 needle 是 `/'drawer-open'\s*:\s*mobileDrawerOpen/`，本身用 `\s*` 容忍空白；
唯一可动的引号是 class 对象里的内层引号，改成双引号会与属性外层引号冲突、模板解析失败
（实测 `Tests no tests`、收集错误）。因此无法在「保持合法模板」的前提下制造「旧 needle 红、行为断言绿」，
按任务要求如实记录，不伪造。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/packages/ui/src/components/R469.reflow.contract.test.ts` | 0 | 4 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 边界

- 只改这份测试；`AppShell.vue` 零改动（注入实验后 SHA 复核一致）。
- 未碰 `.local.keys`，未 git add/commit/push。
