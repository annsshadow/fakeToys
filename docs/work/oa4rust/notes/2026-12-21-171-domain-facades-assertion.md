# 2026-12-21 domainFacades 契约断言收口（note 152 M 行）

> 任务：t868（note 152 M 行，分诊建议「门面装配，保留写理由」，先核实是否有可行为化项）。目标 `apps/frontend/packages/apis/src/domainFacades.contract.test.ts`（实路径 `oa4rust/frontend/packages/apis/src/domainFacades.contract.test.ts`）。范围仅该测试 + 本 note，不改产品代码、不 git 操作。

## 一、脚本漏判核实

脚本报"89 行 / 10 断言 / 0 变异"是漏判。实读全文逐条列出：

| describe / it | 行 | expect 数 | 性质 |
|---|---|---|---|
| R2 门面 Object.assign 追加 / it1 | 31–40 | 5 | 真 import 模块 + 引用相等 `toBe` |
| R2 工作台/审批门面端点 / it2 | 44–55 | 1 | 真调门面方法 + mock api 记录 calls `toEqual` |
| 同上 / it3 | 57–67 | 1 | 真调门面方法 + 动词/端点 `toEqual` |
| R2 高频领域页视图改调门面 / it4 | 74–80 | 5 | 读 .vue 源码文本：`toContain` 标识 ×2、正则 `not.toMatch` ×1、`not.toContain` 精确串 ×2 |
| 同上 / it5 | 82–88 | 5 | 读 .vue 源码文本：`toContain` 标识 ×2、`not.toContain` 精确串 ×3 |

**合计 5 it / 17 断言 / 0 变异**。脚本"10 断言"漏掉部分断言（含 `not` 形式、mock 调用级断言）。

## 二、逐条判断与处置

- **it1（5 条）真行为断言保留**：真 `import('./domainFacades.ts')` 与 `import('./index.ts')`，断言 `apis.workbench === facades.workbenchService` 等 5 个引用相等，可证伪（装配键改名即红）。
- **it2/it3（各 1 条）真行为断言保留**：真调 `workbenchService` / `approvalTaskService` 方法，mock `api.*` 记录 `{verb,path}`，`toEqual` 精确断言端点+动词顺序，可证伪（端点/动词篡改即红）。
- **it4/it5（各 5 条）门面装配视图源码接线**：分诊建议"保留写理由"成立——视图在 apps/desktop 包，跨包真挂载需 heavy mock（vue-query/ui/router-link），且门面端点/动词契约已由 it2/it3 调用级覆盖；但原 `not.toContain('api.get(...)')` 精确字符串绑死单引号/无空格，格式变体可漏报。处置：保留源码断言，把 7 条脆弱精确串否定断言改为容忍空白/引号的正则（`/api\s*\.\s*get\s*\(\s*['"]\/.../`、`/await\s+api\s*\.\s*post\s*\(\s*['"]\/.../`）；2 条 `toContain('domainFacades'/'workbenchService')` 标识符断言稳定保留。
- 本文件 0 变异，无内存变异元测试需删。

## 三、证伪证据

基线 SHA：domainFacades.ts=`A337BA11D8C554EDEF16C631572951F0048FBD2D9974D5203744001E99D95AAA`、WorkbenchToday.vue=`3D82FDE54A2968BCE683C4593F5FA7319DDD1674EDCD5125EF92E38539CC03AE`、StartedWorkView.vue=`C6E9EB1BDF7AB620C554A2464F7A7C95DAC92BE06EA5E5EAFC03493B105DB591`。

| 注入 | 篡改点 | 精确红 | exit |
|---|---|---|---|
| A | `workbench: workbenchService`→`workbenchX:`（装配键） | it1 | 1 |
| B | `work/count/currentperson`→`otherperson`（端点） | it2 | 1 |
| C | `api.post(...work/list...)`→`api.get`（动词） | it3 | 1 |
| D | WorkbenchToday 加单引号直连端点 | it4 | 1 |
| D2 | WorkbenchToday 加**双引号+空格格式变体**直连端点 | it4 | 1 |
| E2 | StartedWorkView 加直连 POST | it5 | 1 |

各组注入后源文件 SHA 还原均 `True`。D2 是关键：旧精确 needle `api.get('/...')` 在格式变体下命中 0（会漏报），新正则仍精确红——证明正则化确实堵住了漏报。

**格式无关证明**：把合法门面调用扰动格式（`workbenchService.listMyTodos(1,20)`→`workbenchService . listMyTodos ( 1,20 )` 等）后，旧 needle 命中全 `False`（n1/n2/n3），新断言 5/5 绿，SHA 还原一致。

## 四、门禁

- 定向 vitest：`npx vitest run src/domainFacades.contract.test.ts` → 5 passed，exit 0（改写前后均 5 passed）。
- 类型检查：packages/apis `npx tsc --noEmit` → exit 0。
- docs-integrity：`node scripts/check-docs-integrity.mjs` → 失效 0，exit 0。

## 五、备注

- it4/it5 不行为化的理由已写入测试文件注释（跨包真挂载成本 + 门面端点契约已由 it2/it3 调用级覆盖），符合"不可断言保留写理由"。
- note 编号 167/168/170 均被并发占用（167 两份、168 两份、170 一份），171 空闲，故选 171。
- 未改产品代码（注入均为临时篡改并 SHA 还原）、未碰 .local.keys、未 git 操作。
