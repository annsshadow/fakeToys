# t873 — R15.contentReview 契约断言收口

- 日期：2026-12-21
- 任务号：t873（note 152 L 行）
- 范围：仅 `oa4rust/frontend/apps/desktop/src/views/R15.contentReview.contract.test.ts` + 本 note；不碰产品代码、`.local.keys`，不 git 操作。

## 结论

对 `R15.contentReview.contract.test.ts`（基线 235 行 / SHA `9B061DD4…B30A893`）做断言收口：**模板/门面接线断言改为容忍空白与引号的正则**；**可由真调用参数（calls/putBodies）覆盖的门面源码断言删除并注明覆盖者**；**真渲染行为、不可行为化的视图结构/文案断言保留并写明理由**。实测**无内存变异元测试**（脚本报"1 处"系误判，见下）。改动后 vitest 12 passed，注入反证 5 组全部精确红/格式无关得证，SHA 全部还原一致。

## 口径（逐条判断）

- 全文实读：**105 个 expect / 12 个 it**（任务描述的"89 断言"是脚本口径差异，非实际）。
- **无内存变异元测试**：无 `vi.doMock` / `vi.resetModules` / `spyOn`；L104 的 `as any` 是类型断言，L12 `normSrc` 的 `.replace` 是 t650 空白归一化，均非内存变异。脚本误判在 note 记录。
- 真行为 it6（L102-137）**保留**：唯一 import 门面真调、断言 calls/putBodies 的 it，是接线可证伪的核心，不动其调用方式，只删其中可由 calls 覆盖的源码镜像断言。
- it1/it4/it5/it7/it8/it10/it12 视图结构/文案/状态/错误分支断言**保留**：真挂载需 heavy mock（vue-query + @oa4rust/ui + router），属"不可行为化"，保留并注明理由。
- it9（main.ts 路由注册）**保留**：路由注册属跨文件接线，无法从本视图 DOM 覆盖。

### 改动明细

1. **门面接线正则化（容忍空白/引号）**：
   - L52 `contentCenterService\s*\.\s*(?:listForReview|listDocuments)\s*\(`
   - L53/L64 `contentCenterService\s*\.\s*review\s*\(`
   - L54 `not.toMatch(/api\s*\.\s*(?:get|post|put|delete)\s*\(/)`（原 `normSrc` 单引号精确 needle，漏报双引号/空格变体）
   - L213 `contentCenterService\s*\.\s*review\s*\(\s*id\s*,\s*action(?:\s*,\s*comment)?\s*\)`
2. **旧端点清零正则化**：L121-122 由 `not.toContain(normSrc('/cms/view/publish/'))` 改 `not.toMatch(/['"`]\/cms\/view\/publish\//)`（单引号 needle 漏报双引号变体）。
3. **删除可由 calls/putBodies 覆盖的源码镜像断言**：it6 内 L123-126/L128（待审列表端点、approve PUT、reject cancel、PUT 动词存在、意见审计端点），覆盖者是同 it 的 `calls` 与 `putBodies` 真调用断言；保留 L127 语义映射断言。

## 注入反证

目标文件基线 SHA：domainFacades.ts、ContentReviewView.vue 注入前后 SHA 均还原一致（FAC_SHA=True / VW_SHA_RESTORED=True）。

| 组 | 注入 | 预期 | 实测 |
|---|---|---|---|
| A | domainFacades `/document/filter/list/`→`/document/flter/list/` | 精红 it6 calls | exit 1，it6 `expected [post,…] to deeply equal` |
| B | `{ opinion }`→`{ note: opinion }` | 精红 it6 putBodies | exit 1，it6 `expected [note:…] to deeply equal [opinion:…]` |
| E | 注入 `api.get("/cms/view/publish/x")` 双引号变体 | 精红 it6 calls + 旧 needle 漏报 | exit 1 精红 it6；旧 needle(单引号 norms)命中 False、新正则命中 1 |
| C | 视图 `contentCenterService.listForReview()` 加空格 | 旧 needle 命中 0、新正则命中 1、测试仍绿 | oldHit=0 newHit=1，exit 0 / 12 passed |
| F | 视图 `contentCenterService.review(id, action, comment)` 加空格 | 同上 | oldHit=0 newHit=1，exit 0 / 12 passed |
| D | 视图注入 `api . get ('/evil')` 格式变体 | 旧 needle 命中 0、新正则命中 1、精红 it2 | oldHit=0 newHit=1，exit 1，it2「不得直连 api 字面端点」红 |

A/B/E 证明真行为断言可证伪；C/F 证明正则格式无关（合法格式变体不误伤）；D/E 证明新正则堵住旧 needle 漏报的格式变体。

## 门禁

- 定向 `npx vitest run src/views/R15.contentReview.contract.test.ts`：12 passed / 1 file，exit 0。
- `npm run typecheck`（项目脚本 `tsc --noEmit`）：exit 0。（注：直接 `vue-tsc -p tsconfig.json` 会触发既有 `TS5101 baseUrl deprecated`，非本改动，项目标准脚本已规避。）
- `node scripts/check-docs-integrity.mjs`：58 solutions / 失效 0 / 临时产物 0 / 规模指标 5 项通过，exit 0。

## 环境

apps/desktop 目录下执行前端门禁（vite.config.ts 在此，从 frontend 根跑会报缺 `@vitejs/plugin-vue`）。改动后测试文件 SHA `B92BE496…57EDC0BE2DFA60D15`。未编辑 note 88/134（captain 统一批量标注）、未 git 操作、未碰 `.local.keys`。
