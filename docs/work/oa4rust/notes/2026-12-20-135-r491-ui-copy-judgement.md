# R491.uiCopyNoDevJargon：逐条判断（t793）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/R491.uiCopyNoDevJargon.contract.test.ts`（77 行）

## 1. 逐条判断

| 断言 | 行号 | 对象 | 判断 | 处置 |
|---|---|---|---|---|
| ① 每个视图模板文本不得含 HTTP 方法+路径 / 源文件名 / ActionResult / 列名 | :56-63 | 由真实 .vue 提取的**用户可见模板文本**（已剥标签、注释、插值） | 本来就是行为相邻且格式无关（全是 not.toMatch/not.toContain） | 保留 |
| ② ContentReviewView 模板无「落库/入参/服务端未/不伪造」 | :66 | 模板文本 | 同上 | 保留 |
| ② 源码不含「（已落库）」、含「（已提交）」 | :68-69 | 源码里的成功 toast 文案（JS 字符串，不在模板） | jsdom 下只能真实点击才可观测；真挂载需 harness | 保留并写理由（本单未改） |
| ③ 正向：数据源 / 办理结果说明 / 请以审核列表为准 | :73-75 | 原为 `source(...)`（任意源码位置） | **可加强**：这三句都是模板文本 → 改断言 templateText | **已改** |

## 2. ③ 的改法（更强且格式无关）

```
- expect(source('AccountManagementView.vue'), 'R41 要求保留「数据源」').toContain('数据源')
+ expect(templateText('AccountManagementView.vue'), 'R41 要求保留「数据源」').toContain('数据源')
```

理由：`templateText` 剥掉标签/注释/插值后断言**用户可见文本**，脚本或注释里的同名字样不再能骗绿（更强）；同时不受格式化与 import 重排影响。

## 3. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把 AccountManagementView.vue 模板里的「数据源」改成「数据来源X」（随后还原，哈希一致）：

```
× 正向：诚实的缺口说明仍在（数据源字样与办理结果说明不被一起删掉）
Tests  1 failed | 10 passed (11)
AssertionError: R41 要求保留「数据源」: expected ' …' to contain '数据源'
```

## 4. 格式无关证明

- ①/② 全是负向匹配，格式化不影响；
- ③ 改为 templateText 后只依赖文本节点内容（标签与注释已剥）。
（如实说明：未单独造出「旧 needle 红」的变体；`source().toContain('数据源')` 本身对格式化也不敏感，改动的主要收益是「只能来自用户可见文本」。）

## 5. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（11 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
