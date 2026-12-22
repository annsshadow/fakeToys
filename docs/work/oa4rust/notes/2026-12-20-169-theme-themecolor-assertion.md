# theme.themeColor 断言收口

- 日期：2026-12-20
- 任务：t866（attempt 2，attempt_id `eeabb9b0-9b81-4ccc-81c8-760fa9c9797d`；attempt 1 `19b98132…` 被改派）
- 目标文件：`oa4rust/frontend/packages/sdk/src/theme.themeColor.contract.test.ts`（175 行 / 5 断言 / 0 内存变异）
- 被测源码：`oa4rust/frontend/packages/sdk/src/theme.ts`、`oa4rust/frontend/apps/desktop/index.html`、`oa4rust/frontend/apps/desktop/manifest.json`

## 一、清单（改前）

| # | 行 | 类型 | 内容 |
| --- | --- | --- | --- |
| ① | 93–95 | 静态文件内容 | index.html 的 theme-color meta 正则 |
| ② | 97–100 | 静态文件数据 | manifest theme_color/background_color |
| ③ | 104–113 | 真行为 | setTheme 亮/暗 → meta 切换 |
| ④ | 115–131 | 真行为 | init 恢复持久化 / 跟随系统 → meta 同步 |
| ⑤ | 133–150 | 真行为 | 跨标签页 storage → meta 跟随 |
| ⑥ | 152–157 | 真行为 | 无 meta 标签不抛错（SSR 安全） |
| ⑦ | 159–174 | theme.ts 源码断言 | 存在共享 `syncBrowserThemeColor`；函数内 querySelector meta；applyTheme 调用它；storage 监听调用它 |

`git ls-files` 确认存在；`git status --porcelain` 对该文件无输出。

## 二、判断表

| # | 判定 | 处理 |
| --- | --- | --- |
| ① | 静态构建期声明，node 单测里没有可驱动的运行时对象（无浏览器安装上下文） | 保留并写理由；regex 放宽为容忍空白 |
| ② | manifest 是静态数据 | 保留并写理由 |
| ③ | 真行为 | 保留 |
| ④ | 真行为 | 保留 |
| ⑤ | 真行为 | 保留 |
| ⑥ | 真行为 | 保留 |
| ⑦ | 内部调用结构，不是产品行为；四个入口的最终效果已由 ③④⑤ 覆盖 | 删除并注明覆盖者 |

结果：6 个 it，0 条源码断言，0 个内存变异。

## 三、测试结果

`npx vitest run src/theme.themeColor.contract.test.ts` → 6 passed。

## 四、注入反证

| 注入 | 结果 | SHA256 还原 |
| --- | --- | --- |
| applyTheme 去掉 `syncBrowserThemeColor` | ③、④ 红 | `1EEAAFFEEEC27323BDB93F8F4E71DB9B4CF4D09B085CF60D26DA36C551886849` 一致 |
| storage 监听去掉同步 | 仅 ⑤ 红 | 同上 |
| `meta?.setAttribute` → `meta.setAttribute` | 仅 ⑥ 红 | 同上 |
| index.html 的 content 改 `#000000` | 仅 ① 红 | `98271053C8519F70BF105CAB6B21178F71E16AFCD38B083E57A927589E5DA319` 一致 |
| manifest theme_color 改 `#000000` | 仅 ② 红 | `05270E25C59079774870595422337515F93FDD761CB2396FB3E552688F261675` 一致 |

## 五、格式无关证明

index.html 写成 `name = "theme-color"   content = "#060913"`（语义不变）：

- 旧 regex 命中 = False。
- 新（空白容忍）regex：6 passed。
- 之后已还原。

## 六、门禁

- 定向 vitest：6 passed。
- sdk 全量：`Test Files 2 failed | 30 passed`、`Tests 3 failed | 156 passed`，失败均在 `dist/` 编译产物（`dist/frameworkAgnostic.contract.test.js` 2 条、`dist/auth.test.js` 1 条），与本次改动文件无关（dist 为构建产物，本单未改）；按任务口径门禁不要求全量，如实记录。
- typecheck：`packages/sdk` `npx tsc --noEmit` → exit 0。
- docs-integrity：`node scripts/check-docs-integrity.mjs` → exit 0（失效 0，tracked 7570）。

## 七、纪律

只改该族测试与本 note；未碰 `.local.keys`；未做任何 git 操作。
