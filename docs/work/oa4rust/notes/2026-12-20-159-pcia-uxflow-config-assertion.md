# note 159 — pcIa.uxFlow 装配配置断言收口（note 152 S 行）

- 日期：2026-12-20
- 任务：t851（attempt 2，45c49d3e-2e3c-4978-ada7-6b021344855b）
- 目标文件：`oa4rust/frontend/apps/desktop/src/pcIa.uxFlow.contract.test.ts`（56 行，7 it）
- 编号说明：158 已被并发 teammate 占用（login-screen-animation-resume-t850），用唯一编号+后缀 `159-pcia-uxflow-config-assertion` 规避撞号。

## 1 选取依据

note 152 逐行消化的下一个未处理 S 行。避开在途家族（LoginScreen：passwordA11y/lifecycle/errorAnnouncement/performance 已收口；OrganizationSelector：ariaState/selection 已收口）后，`pcIa.uxFlow.contract.test.ts`（56 行 / 8 断言 / 0 变异）是表格顺序第一个未处理 S 行。git status 确认该文件与 main.ts 无并发改动，ok。

## 2 逐条分诊与处置

| it | 断言性质 | 处置 | 理由 |
| --- | --- | --- | --- |
| TF-NAV-1 | 基于 `pcPrimaryNavGroups`/`PC_DOMAINS` 真实导入常量 | 保留 | 已是数据行为断言（import 真实数据源 + 值比较），非源码文本 |
| TF-NAV-2 | `JSON.stringify(pcPrimaryNavGroups)` 负向 | 保留 | 同上，数据行为断言 |
| TF-NAV-3（前两条）| `pcPrimaryNavGroups.some`/`not.toContain('旧版')` | 保留 | 数据行为断言 |
| TF-NAV-3（token 循环）| `expect(mainTs, token).not.toContain(token)` ×9 | 保留 | 负向源码断言，token 为固定标识串（非排版），不脆弱 |
| TF-NAV-4 | `pcPrimaryNavGroups` 结构断言 | 保留 | 数据行为断言 |
| TF-ROUTE-1 | `expect(mainTs, p).toContain("'" + p + "'")` | 改 | **脆弱精确 needle**：绑死单引号+无空格 |
| URL-ALIAS-1 | `matchAll(/redirect: '...'/g)` + `/\{ path: '...', redirect: '\/admin\/...' \}/g` | 改 | **脆弱精确 needle**：正则仍绑死冒号后空格与单引号，格式扰动即漏匹配（格式无关证明实测暴露） |
| URL-FALLBACK-1 | `toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")` | 改 | **脆弱精确 needle**：绑死单引号+空格+单行 |

本文件**无内存变异元测试**（无 `vi.doMock`/`new Function` 内存改写），故"内存变异元测试删除并注明外部注入覆盖"一条不适用；8 条断言全为配置契约检视，内部无自证循环。

## 3 为什么不用第三范式（createApp 挂载）

note 152 背景列的三种范式里，第三范式（原生 import + createApp 真挂载）适用于**有交互的组件**。本文件断言对象是 `main.ts` —— 路由装配入口：

1. import `main.ts` 即执行 `createApp().mount()` 与全局副作用（SDK/pinia/router/WS 前缀注入等），jsdom 挂载会触发整个应用启动，不是可隔离的组件行为；
2. `routes` 数组内联在 `createRouter({...})` 中，未 export，无法纯 import 数据化；
3. 断言语义是"路由/别名/兜底是否登记在装配源码里"，本质是配置检视，没有运行时可调用的纯函数或可挂载组件。

因此这类"配置是否登记"断言**保留源码文本断言**，但按 t812/t814/t820/t832 既定做法把脆弱精确 needle 改为容忍空白/引号的正则——既不掩盖语义，又对排版不敏感。

## 4 具体改动

新增两个 helper（文件顶部）：
```ts
const asRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
const routeLiteral = (p: string) => new RegExp(`['"]\\s*${asRe(p)}\\s*['"]`)
```
- TF-ROUTE-1：`toContain("'" + p + "'")` → `toMatch(routeLiteral(p))`（容忍单双引号 + 路由串两侧空白；`asRe` 转义防 `:id`/`.` 被当正则元字符）
- URL-ALIAS-1：两条 `matchAll` 正则改为 `['"]` + `\s*` 容忍形式（`/\{\s*path\s*:\s*['"][^'"]*['"]\s*,\s*redirect\s*:\s*['"]\/admin\/[^'"]+['"]\s*\}/g` 与 `/redirect\s*:\s*['"]([^'"]+)['"]/g`）
- URL-FALLBACK-1：`toContain(精确串)` → `toMatch(/\{\s*path\s*:\s*['"]\/:pathMatch\(\.\*\)\*\/?['"]\s*,\s*redirect\s*:\s*['"]\/login['"]\s*\}/)`

## 5 证伪与格式无关证明（均还原 SHA 一致）

基线 `main.ts` SHA256 = `1FB64C83C32B49C17E81DD4F6599D488FE78ABADDD22344F65EDD6B318486A91`。

| 组 | 注入 | 期望 | 实测 |
| --- | --- | --- | --- |
| A | `path: '/content/search'` → `path: '/content/search-x'`（唯一锚点，出现 1 次） | TF-ROUTE-1 红 | 1 failed / 6 passed，FAIL = TF-ROUTE-1 ✓ |
| B | 兜底 `redirect: '/login'` → `'/home'` | URL-FALLBACK-1 + URL-ALIAS-1 红 | 2 failed / 5 passed，FAIL = URL-ALIAS-1 + URL-FALLBACK-1 ✓（兜底目标被篡改同时破坏"仅保留 login 兜底"语义，连带红正确） |

格式无关证明：临时把 `path: '/content/search'` 扰动为 `path :  "/content/search"`（双引号+冒号前后空格）、兜底行扰动为 `{ path : '...' ,  redirect : '/login' }`：
- 旧 needle `"'/content/search'"` 命中 = **False**、旧 needle `"{ path: '/:pathMatch(.*)*', redirect: '/login' }"` 命中 = **False**
- 新断言 **7/7 绿**（exit 0）
- 还原后 SHA 与基线一致

此证明在首版正则（URL-ALIAS-1/URL-FALLBACK-1 未容忍冒号前空格）时实跑出 2 red，暴露了这两条正则仍绑死排版——据此二次修正后复跑全绿。这是本次收口的关键发现：脆弱 needle 不止 `toContain` 形式，`matchAll` 正则内部若写死 `redirect: '` 同样脆弱。

## 6 门禁

| 命令 | 结果 |
| --- | --- |
| `npx vitest run src/pcIa.uxFlow.contract.test.ts`（apps/desktop） | 7 passed，exit 0 |
| `npx tsc --noEmit`（packages/ui） | exit 0 |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

## 7 纪律

只改该族测试（`pcIa.uxFlow.contract.test.ts`）与本 note；注入反证临时改 `main.ts` 后均还原 SHA 一致；未改 note 088/134（captain 统一批量标注）；未碰 `.local.keys`；未 git add/commit/push。
