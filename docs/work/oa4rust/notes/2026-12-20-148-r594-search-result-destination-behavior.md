# R594.searchResultDestination 源码文本断言 → 真挂载行为断言（t822 / note 088 #31）

- 任务：t822（attempt 2 / `09672b63-5dd8-48b4-ada0-e28953e0171a`，attempt 1 被重分配），note 088 分诊表 #31。
- 目标文件：`apps/desktop/src/views/R594.searchResultDestination.contract.test.ts`（原 188 行）。
- 目标源码：`apps/desktop/src/views/SearchApp.vue`（本任务**零改动**，SHA256 前后一致 `A1C7ECEC16E22856ABF0C6DFB56F0DF688D6F8D0792C91D245284A01A67A4EDA`）。
- 范围：只改该族测试 + 本 note；未编辑 note 088/134；未碰 `.local.keys`；未做 git 操作。

## 一、原测试逐条判断（改前，188 行 / 9 it）

分诊表 #31 标注「0 条断言」是误判——断言被 helper（`orgDestination`/`orgGoesToPersonDetail`/`orgEncodesId`/`docAndProcessUnchanged`/`limitNoteHonest`/`limitSuffixRendered`）包裹，自动扫描未识别，实为「源码字符串切片 + includes + 内存变异」守卫体系。

| it | 原形态 | 判定 | 处置 |
| --- | --- | --- | --- |
| ① | `openResultBody()` 切片 + `orgDestination()` 找行 + `includes("router.push('/org/person/'")` | 源码接线断言（可 DOM/路由覆盖） | 删，改真点击组织行断言 router 路径 |
| ② | `docAndProcessUnchanged()` 逐字比对 doc/process 分支源码 | 源码接线断言 | 删，改真点击文档/流程行断言路由 |
| ③ | `limitNoteHonest()` 源码文本 + 正则 + note 文案 | 模板接线 + 文案 | 改真挂载 DOM：role=note + 文案含 20；「对齐后端默认 limit」是源码注释、jsdom 不可断言 → 删除并写理由 |
| ④ | `limitSuffixRendered()` 源码 includes + 计数 5 处「已达上限」 | 源码接线断言 | 改真挂载 DOM：达上限域页签有 `tab-limit-*` 提示 |
| ⑤⑥⑦⑧ | 内存里 `source.replace()` 后断言助手函数判红 | 内存变异元测试 | 删除，由外部注入反证 + 格式无关证明覆盖 |
| ⑨ | 已在 jsdom 真挂载：20 组织 → 提示 + 点击落人员详情 | 真挂载行为，保留原意 | 拆为独立 it（①⑤⑥）并补编码/文档/流程/五域 |

原 `source` = `readFileSync(SearchApp.vue)`、`stripComments`/`openResultBody`/`orgDestination` 等源码抽取工具全部移除；改后测试不再读取产品源码文本。

## 二、重写后断言（7 个 it，全真挂载行为）

- ① 组织结果行点击 → `router.currentRoute.value.fullPath === '/org/person/p-0'`。
- ② 组织 id 含空格 `p 1` → 落 `/org/person/p%201`（真证明 `encodeURIComponent` 生效）。
- ③ 文档结果行 → `/content/detail/doc-1?source=document`。
- ④ 流程结果行 → `/workbench/todo`。
- ⑤ `[data-testid="search-limit-note"]` 的 `role=note` + 文案含「每个来源最多返回前 20 条；结果不全时请细化关键词。」
- ⑥ 组织 20 条达上限 → `tab-limit-org` 含「已达上限」；文档 1 条未达上限 → `tab-limit-doc` 不存在。
- ⑦ 五域全 20 条 → 五个 `tab-limit-*` 全部给出提示。

Mock：`@oa4rust/sdk` 的 `api.post` 返回分组信封；真 Vue + vue-router（memory history，`Blank` 占位路由），`flush()` 驱动异步。每个 it 自挂载、独立信封，行为断言覆盖去向/编码/截断/上限。

## 三、注入反证（改坏行为 → 精确红）

- 变异：SearchApp.vue:160 `router.push('/org/person/' + encodeURIComponent(String(r.id)))` → `router.push('/org/accounts')`。
- 结果：`2 failed | 5 passed`，仅 ①② 红：`AssertionError: expected '/org/accounts' to be '/org/person/p-0'`、`:100 expected '/org/accounts' to be '/org/person/p%201'`。精确红成立。
- 还原 SHA256：`A1C7ECEC...A4EDA` = 基线，MATCH=True。

## 四、格式无关证明（只改空白/引号）

- 变异：`const SEARCH_PER_DOMAIN_LIMIT = 20` → `const SEARCH_PER_DOMAIN_LIMIT=20`（去空格）；`role="note"` → `role='note'`（双改单引号，全局 6 处）。语义不变。
- 旧 needle：`OLD_NEEDLE_CONST_PRESENT=False`、`OLD_NEEDLE_ROLE_PRESENT=False`（必红）。
- 新行为断言：7 passed（仍绿，EXIT=0）。
- 还原 SHA256：`A1C7ECEC...A4EDA` = 基线，MATCH=True。

## 五、门禁

| 命令 | exit |
| --- | --- |
| `cd oa4rust; node_modules\.bin\vitest.cmd run frontend/apps/desktop/src/views/R594.searchResultDestination.contract.test.ts`（7 passed） | 0 |
| `cd oa4rust; pnpm typecheck`（`pnpm --recursive run typecheck`，7/8 workspace 项目含 desktop，全 Done） | 0 |
| `cd 仓库根; node scripts/check-docs-integrity.mjs`（58 solutions/失效 0/tracked 7528/.tmp 0/规模 5 项） | 0 |

全部 EXIT=0。定向测试在格式还原后复跑仍 7 passed、EXIT=0。

## 六、理由备忘

- 「对齐后端 queryview_search 默认 limit」是源码注释（SearchApp.vue:115-116），不渲染到 DOM、jsdom 无法断言；其可验证行为是「单域上限 20」与「达上限提示」，已由 ⑤⑥⑦ 覆盖，故删除该源码文本断言。
- 内存变异元测试（⑤-⑧）只验证「助手函数随字符串变化」，不验证任何用户行为；外部注入反证（第三节）直接改产品源码真实行为、更严格，故删除。
