# 2026-12-20 R525 视觉节奏契约：源码断言转行为断言（t712）

- 任务：t712（attempt 2，b86abbc2-6793-44f6-9fdd-1b62b51f2cf3）
- 范围：`apps/desktop/src/contracts/R525.desktopVisualRhythm.contract.test.ts` 一个文件 + note。
- 接 note 088 第 27 行这个未处理族（P1，条数 1，对象 `(slice/var)`，部分可行为化）。

## 逐条判定

原文件 9 条断言，按「能否转成可靠的 DOM/请求断言」分两类：

| 原断言 | 判定 | 处理 |
|---|---|---|
| 正向④：收藏链接 title / 文件夹名 title | **可行为化** | 真挂载视图，断言 DOM 里 `a.collect-link[title]` / `span.folder-name[title]` 的值（3 条行为断言：外部 url title、文件夹名 title、缺名回退「未命名目录」） |
| 正向①：卡片 padding 收敛到 `--space-5` | 不可行为化 | 保留源码断言 + 理由 |
| 正向②：表格 th/td 引用令牌 + 1.5 行高 | 不可行为化 | 保留源码断言 + 理由 |
| 正向③：/workbench/today h1 不用 2xl | 不可行为化 | 保留源码断言 + 理由 |
| 反证①：无裸值 padding 12/20/32px | 不可行为化 | 保留源码断言 + 理由 |
| 反证②：表格不用 height 钉行高 | 不可行为化 | 保留源码断言 + 理由 |
| 反证③：`.o2-cell` 省略号规则仍在 | 不可行为化 | 保留源码断言 + 理由 |
| 反证④⑤⑥：内置 mutate 元测试 | 冗余 | 删除，注明覆盖者=外部真实注入证明 |

不可行为化的理由：这 6 条守的是**样式文件文本里的 CSS 令牌**（自定义属性 `--space-5`、`@media` 媒体查询、`scoped` 样式、`!important` 覆盖）。jsdom 不实现 CSS 变量级联、媒体查询、`getComputedStyle` 计算值，元素上的 `padding`/`font-size` 计算值不可观测；硬转 DOM 断言只会得到恒真或恒假的假守卫。它们本质是「构建产物/样式契约」而非运行时行为，保留源码文本断言是正确形态；且原断言已用 `normSrc` 折叠空白，实测只改空白/引号不误红（见格式无关证明）。

## 行为化实现

按 R613/R91 harness 真挂载 `CollectView.vue` 与 `ContentFilesView.vue`：

- mock `domainFacades`（`collectService.list` / `contentCenterService.listFolders/listFiles` 返回注入行数据）、`@oa4rust/sdk`、`@tanstack/vue-query`（`useQuery` 直接跑 `queryFn` 填充 ref）、`@oa4rust/ui`（`DataTable` 用 stub 渲染 `#cell-*` slot，其余子组件 noop）、`router-link`。
- `CollectView` 注入一条外部 url 收藏 → 断言 `a.collect-link` 的 `title`/`href` 均为真实 url。
- `ContentFilesView` 注入目录 `{name:'设计素材库（2026 归档版本）'}` → 断言 `span.folder-name` 的 `title` 与文本均为真实名称；再注入无名字段 → 断言 `title` 回退「未命名目录」。
- 最终 9 条：3 条行为断言 + 6 条 CSS 令牌源码断言。

## 注入反证（真实产品代码，pwsh + .NET UTF8Encoding(false)，try/finally 还原，SHA256 校验）

1. 删除 `ContentFilesView.vue` 的 `:title="String(folder.name ?? ...)"` 绑定 → 行为②③精确红（`AssertionError: expected null to be ...`），其余 7 绿；`ContentFilesView.vue` SHA `00C462AAE8D87F45F0187CDF3C673337388D5A11C4405785162F0EB8D4B698F5` 前后一致。
2. 把 `CollectView.vue` 收藏链接 `:title="String(row.url)"` 改成 `title="wrong"` → 仅行为①红（`expected 'wrong' to be 'https://example.com/report/2026'`），其余 8 绿；`CollectView.vue` SHA `C08157D98F49FE560BF0E3CE6C5A1CA79AFE810122035422D4AADEB5AE2C7A70` 前后一致。

两条注入退出码均为 1（预期红），还原后 SHA_MATCH=True，工作树产品代码零残留。

## 格式无关证明（只改空白 / 引号）

1. `o2-design.css` 卡片规则加多余空格：旧 needle（精确空格的 `CARD_BASE` 断言）由 True→False，CSS①源码断言红、3 条行为断言仍全绿；`o2-design.css` SHA `D78D634530252DA3FE2F37ADE1D36764F632C4BB6BE0DCB872885946CF2FA7B9` 还原一致。证明源码断言对格式敏感而行为断言不敏感。
2. `CollectView.vue` 的 `:title="String(row.url)"` 双引号→单引号（Vue 模板语义不变）：旧 needle True→False，但 9/9 全绿；`CollectView.vue` SHA 还原一致。直接证明被行为化的 title 断言对引号格式无感。

两次格式注入退出码分别为 1（case 1，源码断言如预期红）与 0（case 2，行为断言全绿），均 SHA_MATCH=True。

## 门禁

| 项 | 结果 |
|---|---|
| 定向 `vitest run ...R525...`（基线） | 9/9 passed，exit 0 |
| `pnpm typecheck`（workspace 全量，含 desktop） | 通过 |
| `node scripts/check-docs-integrity.mjs` | 通过 |
| 全量 vitest | 按任务要求未跑（省时间） |

## 工作树

- `R525.desktopVisualRhythm.contract.test.ts`：修改（测试文件）。
- note 088 第 27 行：追加「已处理（t712，见 note 109）」。
- 本 note：新增。
- 产品代码（CollectView.vue / ContentFilesView.vue / o2-design.css）：零改动，注入后 SHA 精确还原。
- 未执行任何 git 操作。
