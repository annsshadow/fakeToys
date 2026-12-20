# R600.desktopPasswordRule 源码文本断言 → 真挂载行为断言（t813 / note 088 #22）

- 任务：t813（attempt 2 / `bacd082a-d285-4aab-a962-3d4302e0cff7`），note 088 分诊表 #22。
- 目标文件：`apps/desktop/src/views/R600.desktopPasswordRule.contract.test.ts`（原 200 行）。
- 目标源码：`apps/desktop/src/views/Personal.vue`（本任务**零改动**，SHA256 前后一致）。
- 范围：只改该族测试 + 本 note；未编辑 note 088/134；未碰 `.local.keys`；未做 git 操作。

## 一、原测试逐条判断（改前）

分诊表 #22 标注「0 条断言」是因自动扫描未识别被 helper 包住的 `source.includes`，实际存在大量源码文本依赖。原 11 个 `it`：

| it | 原形态 | 判定 | 处置 |
| --- | --- | --- | --- |
| ① | `passwordHint()`/`placeholderStatesRule()` = `source.includes(HINT)` | 模板接线文本断言 | 改真挂载 DOM 断言（role/placeholder/text） |
| ② | `hasLocalRule()` = 源码字符串切片 + `indexOf` | 源码接线断言 | 改真挂载行为：非法密码 → 无请求 + 错误可见 |
| ③ | `evaluateRule()` = `new Function` 抽取源码函数体执行 | 源码依赖变体 | 改真挂载填表断言（长度/字母数字/同密码/合法） |
| ④ | `mappingComplete()` + `runOnSuccess()` 抽源码执行 | 源码依赖变体 | 改真挂载 mock `type:error` 响应断言中文化/原文保留 |
| ⑤ | `runOnSuccess()` + `countOf(src, "resp?.type === 'error'")` | 源码依赖变体 | 改真挂载断言无成功 toast、不清表单、错误可见 |
| ⑥⑦⑧ | `evaluateRule()` 边界抽源码执行 | 源码依赖变体 | 改真挂载填表断言（6/64/65/纯字母/纯数字） |
| ⑨⑩⑪ | 内存里 `src.replace()`/`split().join()` 后断言 helper 判红 | 内存变异元测试 | 删除；覆盖者 = 外部注入反证 + 格式无关证明（见下） |

原 `src = readFileSync(Personal.vue)` 与 `functionSource`/`toJs`/`evaluateRule`/`runOnSuccess`/`mappingComplete` 等源码抽取工具全部移除。

## 二、重写后断言（8 个 it，全真挂载行为）

- ① role=note 提示 + placeholder 文本（DOM 断言）。
- ② 本地校验先于请求：纯字母密码 → `H.puts` 为空 + 错误文案。
- ③ 规则同源：长度不足 / 纯字母 / 等于当前密码 / 合法（发请求且 URL 含 `/person/password`）。
- ④ 两条已知英文错误中文化，未登记原文 `old password mismatch` 原样保留。
- ⑤ R328 D1：`HTTP 200 + type:error` → 无成功 toast、表单未清空、错误可见且 error toast 文案透传。
- ⑥ 边界：正好 6 位与 64 位通过（发请求、无错误）。
- ⑦ 边界：65 位被长度规则拒绝。
- ⑧ 边界：纯字母与纯数字都被字母数字规则拒绝。

Mock 面：`@oa4rust/sdk`（api/ApiError/extractErrorMessage）、`@oa4rust/sdk/vue`（useSession）、`@tanstack/vue-query`（useQuery/useMutation/useQueryClient，mutate 真执行两级 onSuccess/onError/onSettled）、`../utils/toast`、`../utils/localPrompt`、`ListLoadError.vue`、`listQuery`。行为断言经 `fillPassword()` + `submitPassword(form.dispatchEvent('submit'))` + `settle()` 驱动真实 Vue 组件。

## 三、注入反证（改坏行为 → 精确红）

- 变异：Personal.vue:257 `if (trimmedOld === trimmedNew) return '新密码不能与当前密码相同'` → `if (false) return ...`。
- 结果：`1 failed | 7 passed`，唯一失败 it③：`AssertionError: expected '' to be '新密码不能与当前密码相同'`（测试 :147）。精确红成立。
- 还原 SHA256：`2640782E2398D7765F7547F16FEB5C862EB81D3F31AA02AF7311B8ED8AE3E886` = 基线，MATCH=True。

## 四、格式无关证明（只改空白/属性顺序）

- 变异：Personal.vue:64 `<p class="form-hint" role="note" ...>` → `<p  role="note" ... class="form-hint" >`（双空格、属性换序、闭合前空格），仅空白与顺序，语义不变。
- 旧 needle（原测试 `HINT` 整串）`OLD_NEEDLE_PRESENT=False`（必红）。
- 新行为断言：8 passed（仍绿，EXIT=0）。
- 还原 SHA256：`2640782E...E886` = 基线，MATCH=True。

## 五、门禁

| 命令 | exit |
| --- | --- |
| `cd oa4rust; node_modules\.bin\vitest.cmd run frontend/apps/desktop/src/views/R600.desktopPasswordRule.contract.test.ts`（8 passed） | 0 |
| `cd oa4rust; pnpm typecheck`（`pnpm --recursive run typecheck`，7/8 workspace 项目含 desktop，全 Done） | 0 |
| `cd 仓库根; node scripts/check-docs-integrity.mjs`（58 solutions/失效 0/tracked 7523/.tmp 0/规模 5 项） | 0 |

全部 EXIT=0。定向测试在格式还原后复跑仍 8 passed、EXIT=0。
