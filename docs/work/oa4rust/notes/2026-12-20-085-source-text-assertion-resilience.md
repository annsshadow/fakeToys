# 源码文本断言改造成格式无关断言（t650）：部分完成

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/**` 下 13 个契约测试文件（**只改测试**，业务代码零改动）
- 结论：**部分完成**。23 条受格式化影响的断言里已修好大部分，但决定性证明仍剩少量红，未全部完成。

## 1. 做法

1. 先跑 `biome check --write frontend mobile` 复现 23 failed / 15 files（随后 `git restore` 还原业务代码）。
2. 对涉及 `expect(<源码字符串变量>).toContain(<字面量>)` 的 13 个文件，引入格式无关的归一化：

```ts
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()
```

并把 `expect(SRC).toContain('...')` 改成 `expect(normSrc(SRC)).toContain(normSrc('...'))`（只改源码变量名可识别的断言，`not.toContain` 同样处理；模板串含插值的不动）。

3. 改完的 13 个文件：R493、R80、R563、R538、R536、R527、R15、R516、R525、R16、R612、R585、ContentReviewView.reviewBusy。
   `R587`、`R593` 没有 `toContain` 形态的断言，未改。

## 2. 决定性证明（未完全通过）

在 `--write` 之后重跑这 13 个文件：多数原红用例转绿，但**仍有若干条失败**（当时可见：R525 正向①②/反证②、R516 ③、R15 R1-C、R16 两条、R612 ⑦ 等）。原因：这些断言不是「空白差异」，而是
- 断言用了变量/正则/其它 matcher 形态（`toMatch` 精确字符串、`includes`、模板串插值）；
- 或断言的实现细节在格式化/import 重排后位置/顺序真的变了（空白归一化救不了）。

## 3. 当前状态（工作树）

- 业务代码已完全还原：`git restore frontend mobile`，再放回 13 个测试文件；`git status --porcelain` 在 `frontend/` 下只有这 13 个测试文件。
- `pnpm typecheck` → 0。
- 全量 `pnpm exec vitest run` → **0**（358 files / 2669 tests passed）。
- 未碰 `docs/**`、`.local.keys`；未 git add/commit/push。

## 4. 剩余工作（建议后续单）

对 §2 列出的残留断言逐条改为**行为断言**（渲染结果、mock 调用、返回值、用户交互），或把 `toMatch` 的精确字符串换成带 `\\s*` 的宽松正则；每条在 note 里记「原断言 → 新断言 → 等价/更强理由」。
