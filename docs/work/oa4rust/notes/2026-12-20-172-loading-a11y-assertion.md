# t864 — loadingA11y 断言收口（note 152 M 行）

- 日期：2026-12-20
- 目标文件：`oa4rust/frontend/apps/desktop/src/utils/loadingA11y.contract.test.ts`（94 行 / 分诊表标「1 断言 / 0 变异」）
- 判据：延续 note 083/084/085/086 的「源码文本断言 → 行为断言」收口口径。

## 一、脚本漏判核实

分诊表标「1 断言 / 0 变异」，实际读全文后为 **6 个 it**：it1-5 全是真渲染行为断言（读 DOM 的 `role` / `textContent` / dispose 还原），it6 是源码接线断言（读 `main.ts`）。文件里**没有**源码文本 needle 断言、**没有**内存变异元测试、`fs.readFileSync` 只用在 it6 一处。分诊脚本的「1 断言」应是只数了 `fs.readFileSync` 命中数或某种启发式，属漏判；以全文为准。

## 二、逐条判断

| it | 原内容 | 判定 | 处理 |
|---|---|---|---|
| 1 | 纯骨架容器补 role=status + 文案 | 真渲染行为断言 | 保留原样 |
| 2 | 已有 role 不重复注入 | 真渲染行为断言 | 保留原样 |
| 3 | 尊重作者显式 role | 真渲染行为断言 | 保留原样 |
| 4 | 有文案无 role 补 role 不重复文案 | 真渲染行为断言 | 保留原样 |
| 5 | dispose 还原属性/文本且不再处理新容器 | 真渲染行为断言 | 保留原样 |
| 6 | 主入口先装增强器再 mount | 源码接线断言，精确 `indexOf('installLoadingA11y()')` / `indexOf("app.mount('#o2-app-root')")` | **保留**（不可行为化，见理由）+ 改容忍空白/引号正则 |

**it6 保留理由（不可行为化）**：被断言的目标是 `main.ts` 入口的「安装顺序」。该文件 import 即启动 app、有副作用，无法在单测里真挂载断言；且「先装后 mount」这一时序在 jsdom 里没有可观测 DOM 差（增强器靠 MutationObserver 观察，mount 之后插入容器也一样会补 role），无法用 DOM/调用覆盖。故保留源码级验证，但把脆弱的精确字符串换成容忍空白/引号的正则，并写明理由。

**内存变异元测试**：本文件原本没有，无需删除。

## 三、改动

仅改 it6（`loadingA11y.contract.test.ts:87-93`）：
- `indexOf('installLoadingA11y()')` → `/installLoadingA11y\s*\(\s*\)/`（`exec().index`）
- `indexOf("app.mount('#o2-app-root')")` → `/app\.\s*mount\s*\(\s*['"]#o2-app-root['"]\s*\)/`
- 三条断言改为带失败消息的 `not.toBeNull()` / `toBeLessThan()`，保持原意（安装存在 + 在 mount 之前）。

it1-5 原样保留（已是真渲染行为断言，无需行为化）。产品源码零改动。

## 四、注入反证

**注入① — 真渲染行为（改 `loadingA11y.ts:34`）**
- `el.setAttribute('role', 'status')` → `el.setAttribute('role', 'presentation')`
- 结果：`3 failed | 3 passed (6)`，it1/4/5 精确红 `AssertionError: expected 'presentation' to be 'status'`；it2/3（尊重已有 role）与 it6（源码级）绿。
- 还原 SHA256：`83B5E12735C44D9AE3265AF974A5F4BF35B13D94CEDA6811870FA0149408A8A9` MATCH=True；git diff 干净。

**注入② — 源码接线正则（改 `main.ts:332`）**
- `app.mount('#o2-app-root')` → `app.mount('#o2-app-root-x')`
- 结果：`1 failed | 5 passed (6)`，仅 it6 红 `AssertionError: 主入口未挂载 #o2-app-root: expected null not to be null`；其余 5 个绿。
- 还原 SHA256：`1FB64C83C32B49C17E81DD4F6599D488FE78ABADDD22344F65EDD6B318486A91` MATCH=True；git diff 干净。

## 五、格式无关证明

对 `main.ts` 做纯格式变异（`installLoadingA11y()` → `installLoadingA11y( )`，`app.mount('#o2-app-root')` → `app. mount ( "#o2-app-root" )`）：
- 旧 needle 命中：`OLD_INSTALL_HITS_MUTATED=false`、`OLD_MOUNT_HITS_MUTATED=false`
- 新正则命中：`NEW_INSTALL_HITS_MUTATED=true`、`NEW_MOUNT_HITS_MUTATED=true`；原文 `NEW_*_HITS_ORIGINAL=true`
- 即：只改空白/引号，旧 needle 必红、新断言仍绿，证明新断言格式无关且未放宽语义。

## 六、门禁

| 命令 | 结果 |
|---|---|
| 定向 `vitest run .../loadingA11y.contract.test.ts` | 6 passed，EXIT=0 |
| `pnpm typecheck` | EXIT=0（含 desktop/locales/core/sdk/ui/apis/mobile 全 Done） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（58 solutions / 失效 0 / tracked 7573 / .tmp 0 / 规模 5 项） |

## 七、结论

分诊表「1 断言 / 0 变异」为脚本漏判，实为 6 个 it；it1-5 已是真渲染行为断言，仅 it6 这一处源码接线断言从精确 `indexOf` 收口为容忍空白正则并写明不可行为化理由。两条注入反证（行为 + 接线）均精确红且 SHA256 还原一致，格式无关证明成立。产品源码零改动。
