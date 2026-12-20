# 2026-12-20 routeAnnouncer 契约断言收口（note 152 M 行，先核实漏判）

> 任务：t863（note 152 M 行，标注"断言少，需先确认是否脚本漏判"）。目标 `apps/desktop/src/utils/routeAnnouncer.contract.test.ts`。范围仅该测试 + 本 note，不改产品代码、不 git 操作。

## 一、漏判核实结论：脚本严重漏判

脚本统计"114 行 / 2 断言 / 0 变异"是**漏判**。实读全文逐条列出全部 expect：

| it | 行 | expect 数 | 形式 |
|---|---|---|---|
| 1 导航后写入 polite live region | 37–47 | 5 | `not.toBeNull` / 3×`getAttribute().toBe` / `textContent.toBe` |
| 2 焦点移到 #main-content 补 tabindex | 49–58 | 2 | `getAttribute.toBe` / `activeElement.toBe` |
| 3 后续导航更新文案 + 无 title 兜底 | 60–68 | 2 | 2×`textContent.toBe` |
| 4 无 main 仅播报不抛错 | 70–76 | 3 | `not.toThrow` / `textContent.toBe` / `activeElement.toBe` |
| 5 main 延迟挂载重试聚焦 | 78–88 | 1 | `activeElement.toBe`（fake timer） |
| 6 dispose 移除 region 且取消重试 | 90–101 | 2 | `region.toBeNull` / `activeElement.not.toBe` |
| 7 main.ts 装配接线 | 103–113 | 5 | 2×`toContain` + 3×`indexOf().toBeGreaterThan` |

**合计 7 it / 20 断言 / 0 变异**。脚本的"2 断言"只数了 it7 的 2 个 `toContain`，漏掉 3 条顺序断言与 it1–it6 的 15 条断言（含 `not` 形式、助手包裹）。

## 二、逐条处置

- **it1–it6（15 条断言）全部保留原样**：均为 `createRouteAnnouncer(document)` 真挂载 DOM、真 fake timer、真 dispose 的行为断言，可证伪，无需改动。
- **it7（5 条源码断言）**：main.ts 是装配入口（import 即启动 app、routes 内联未 export），createApp 挂载范式不适用，保留源码断言但正则化容忍空白/引号，并拆为 2 个独立 it：
  - it7a「main.ts import 并创建实例」：`/from\s+['"]\.\/utils\/routeAnnouncer['"]/`、`/createRouteAnnouncer\s*\(\s*\)/`
  - it7b「afterEach 内先设 title 再 announce」：`/router\s*\.\s*afterEach\s*\(/`、`/document\s*\.\s*title\s*=\s*title\s*\?/`、`/routeAnnouncer\s*\.\s*announce\s*\(\s*to\s*\)/` 三处 `search` 位置比大小。

收口后 8 it（原 7 it 中 it7 拆为 7a/7b 两条）。

## 三、证伪证据

基线 SHA：routeAnnouncer.ts=`CA1D8A5245FD7839099BE25CFF375F494D989BD0ED35627955F113DF864C793E`、main.ts=`1FB64C83C32B49C17E81DD4F6599D488FE78ABADDD22344F65EDD6B318486A91`。

| 注入 | 篡改点 | 精确红 | exit |
|---|---|---|---|
| A | 播报文案 `已切换到：`→`已前往：` | 3 条行为 it（文案断言） | 1 |
| B | `role=status`→`alert` | 1 条（live region 属性 it） | 1 |
| C | 兜底文案 `页面已切换`→`导航完成` | 1 条（兜底文案 it） | 1 |
| D | `tabindex=-1`→`0` | 1 条（焦点 tabindex it） | 1 |
| E | import 路径 `routeAnnouncer`→`otherAnnouncer` | 1 条（it7a 装配 import） | 1 |
| F | 交换 `announce(to)` 与 `document.title` 行序 | 1 条（it7b 装配顺序） | 1 |

各组注入后 routeAnnouncer.ts / main.ts SHA 还原均 `True`。

**格式无关证明**：扰动 main.ts 的引号与空白（`'./utils/routeAnnouncer'`→双引号、`createRouteAnnouncer()`→`createRouteAnnouncer( )`、`router.afterEach(`→`router . afterEach (`、`document.title = title ?`→`document . title = title  ?`、`routeAnnouncer.announce(to)`→`routeAnnouncer . announce ( to )`）后，5 个旧 needle 命中全 `False`，新断言 8/8 绿，SHA 还原一致。

## 四、门禁

- 定向 vitest：`npx vitest run src/utils/routeAnnouncer.contract.test.ts` → 8 passed，exit 0。
- 类型检查：apps/desktop `npx tsc --noEmit` → exit 0。
- docs-integrity：`node scripts/check-docs-integrity.mjs` → 失效 0，exit 0。

## 五、备注

- 本文件 0 变异，无内存变异元测试需删除。
- note 编号 166 被并发占用（`2026-12-20-166-r51-task-detail-behavior.md`），顺延 167。
- 未改产品代码、未碰 .local.keys、未 git 操作。
