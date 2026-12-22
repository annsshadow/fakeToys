# 源码文本断言族第十批：R119 fileUpdateTime + R21 contentDetail

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/contracts/R119.fileUpdateTime.contract.test.ts`、
  `oa4rust/frontend/apps/desktop/src/views/R21.contentDetail.contract.test.ts`（**只改测试**）
- 判据：沿用 note 083 / 091 的分类 —— 能行为化的改行为断言；不能行为化的（后端源码 / 文件存在 /
  fixture 自证 / 风格守卫）保留并写理由；被其它断言覆盖的冗余删除并注明。

## 1. R119 fileUpdateTime 逐条判断（原 6 条判据）

| 原判据 | 分类 | 处置与理由 |
|---|---|---|
| DDL `x_file` 有 `update_time`/`create_time` 真列 | 不能行为化 | **保留**：这是后端 SQL 迁移源码，前端 vitest 里没有可执行的数据库面。 |
| `list_files` SELECT 含 `update_time`、序列化输出 `updateTime`、`createTime`/`folderId` 映射未丢 | 不能行为化 | **保留**：Rust handler 源码；前端无法执行。判据用 `compact()` 折叠空白，本身格式无关。 |
| 前端渲染 UPDATE_TIME 真值（旧法：正则取 `fileTimeText` 函数体再 `new Function`） | 可行为化 | **改行为**：`mountView()` 真挂载 `ContentFilesView.vue`，断言 `updateTime` 渲成分钟级、`uploadTime` 兼容、缺字段「—」、点行真的打开预览抽屉。 |
| 双向反证 CAS1–CAS3（后端 SELECT/序列化/键名的字符串变异） | 不能行为化 | **保留**：与上一行同属 Rust 源码面。 |
| 双向反证 CAS4（前端表达式变异） | 冗余 | **删除**：已由挂载行为断言覆盖（§2.1 的改坏注入实测红）。 |
| 模板含「更新时间」、两个 testid、`templateSha` 是 64 位十六进制 | 混合 | 「更新时间」与 testid → **改行为**（挂载断言）；`templateSha` 只断言哈希函数能算出 64 位十六进制 = fixture 自证、无产品性质 ⇒ **删除**。 |
| 路由 `GET /file/assemble/control/file/list/{id}` 注册 | 不能行为化 | **保留**：Rust 路由表源码。 |

## 2. R21 contentDetail 逐条判断（原 8 条）

| 原判据 | 分类 | 处置与理由 |
|---|---|---|
| 三分区锚点存在且顺序正确（读 `.vue` 文本 indexOf） | 可行为化 | **改行为**：挂载后取 `[role="region"]` 的 `aria-label` 序列，断言前三个是「文档概要 / 正文/数据 / 操作」且根 testid 在。 |
| 文档概要按名字段（`detail.title` 等字样） | 可行为化 | **改行为**：渲染出的标题/栏目/编辑人/更新时间真值都出现在 DOM；「禁 split/parts」是否定性判据 ⇒ 保留源码风格守卫。 |
| R93 详情字段族（另一视图源码 + 后端 `cms_core_entity`） | 不能行为化 | **保留**：后端 Rust 源码与另一视图源码。 |
| 正文/数据分区渲染正文字段 | 可行为化 | **改行为**：挂载后按 `aria-label` 取该分区，断言正文真值在。 |
| 操作分区四态（`role=alert`/重试/`role=status`/空态/禁造假成功） | 可行为化 | **改行为**：两支持载 —— 失败（alert 含后端原文 + 重试）与空态（status + 诚实占位 + 无「成功」字样）。 |
| id 域一致（`contentCenterService`/`useRoute()`/精确 computed 正则/禁 api 字面） | 混合 | **改行为**：挂载后断言实际请求是 `GET /cms/article/a-1`（路由 id 直达门面）；门面路径断言保留；「不得直连 api 字面量」是否定性判据 ⇒ 保留风格守卫。 |
| `main.ts` 路由真改 component、redirect 数量 | 不能行为化 | **保留**：应用装配源码；挂整个 app 成本高且与本视图判据无关。 |
| 文件存在性 `has()`、`toContain('useRoute()')`、`toContain('contentCenterService')`、精确 `articleId` 正则 | 冗余 / fixture 自证 | **删除**：挂载成功即证明文件存在与这些符号被用，精确正则已由「请求 /cms/article/a-1」行为断言覆盖。 |

## 3. 注入反证（改坏行为，不是格式）

| 族 | 注入 | 实测原文 |
|---|---|---|
| R119 | `ContentFilesView.fileTimeText` 去掉 `row.updateTime ??` | `AssertionError: updateTime 须渲成分钟级: expected 'a.json——下载删除' to contain '2026-12-03 09:20'` → 用例红；还原后 SHA256 `00C462AAE8D87F45F0187CDF3C673337388D5A11C4405785162F0EB8D4B698F5` 与改前一致 |
| R21 | `ContentDetailView` 的 `articleId` 改成常量 `'wrong-id'` | id 域行为用例红（实际请求不再是 `/cms/article/a-1`）；还原后 SHA256 `479BD5385C52A18C8392DA5F045CE7C570570D368BE6F7B71780376DBA3D9B4C` 与改前一致 |

## 4. 格式无关证明（只改空白/引号）

把 `ContentFilesView.vue` 两个 `data-testid` 属性从双引号改成单引号：

- 旧 needle `data-testid="content-file-row"` 命中 **0**（源码文本断言必红）；
- 挂载行为用例 **5 passed**（DOM 属性值不受源码引号风格影响）。

随后还原文件，SHA256 回到 `00C462AA…`。

## 5. 门禁（exit code）

| 命令（`oa4rust/` 下） | 结果 |
|---|---|
| `npx vitest run <R119 + R21>` | EXIT=0：2 files / **13 passed** |
| `npx vitest run --exclude "**/CollectView.behavior.contract.test.ts"` | EXIT=0：**363 files / 2688 passed** |
| `npx vitest run`（全量） | EXIT=1，**仅** `CollectView.behavior.contract.test.ts` 一个 suite 失败：该文件是别人在途的未跟踪文件，当前有 PARSE_ERROR（`Expected '}' but found 'EOF'`，:113）。与本轮改动无关。 |
| `npm run typecheck` | EXIT=2，唯一错误：`src/views/CollectView.behavior.contract.test.ts(114,1): error TS1005: '}' expected.`（同一只在途文件） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

## 6. 限制

- 只改了两份测试文件；产品代码零改动（注入实验后逐字节还原，SHA 已复核）。
- 后端源码类断言无法在前端 vitest 里行为化，保留是判据边界而不是偷懒；它们的空白不敏感已由 `compact()` 保证。
- 未碰 `.local.keys`，未 git add/commit/push。
