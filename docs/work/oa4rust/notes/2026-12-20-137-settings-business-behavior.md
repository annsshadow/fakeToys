# Settings 业务视图契约：源码文本断言 → 真挂载行为测试（t797）

- 尝试：attempt 2，`attempt_id = 24b1591c-f99c-4c82-87b3-94ebcdf28ac2`
- 盘点行：note 088 第 148 行 `apps/desktop/src/views/Settings.business.contract.test.ts`（对象 `Settings.vue`，note 134 标「断言数 0 / 合并」）

## 背景：脚本口径漏判的「隐藏源码断言」

note 134/088 把本文件标为「断言数 0」，但逐条读源码发现 **5 个 it 全部是 `readFileSync('./Settings.vue')` + 对 `template` 切片做 `toContain`/`toMatch` 的源码文本断言**（共约 20+ 条）：分组导航文案、四面板、表单控件、业务 class、无端点调试按钮。脚本按 `toContain/toMatch` 的对象名粗计，未识别 `const template = source.slice(...)` 这种切片变量，故漏判为 0。属要求第 2 条「隐藏的源码断言」情形，按行为化收口，不改产品代码。

## 换成什么

同文件改为真挂载 `Settings`（`@vitest-environment jsdom` + `createApp`），mock `@oa4rust/sdk` 传输层与 `../utils/toast`，复用同族先例 `Settings.real-config.test.ts`（t756/note 123）的 harness（flush / mount / tab helper）。5 个行为断言：

1. 默认视图：settings-header/sidebar/main 渲染，四条分组 label 与「基础配置」面板标题出现在真实 DOM。
2. 分组导航：`[role=tablist]` + 4 个 `[role=tab]`，点「安全设置」后 `aria-selected`/`active` 切换、security-panel 出现、basic-panel 消失。
3. 基础/安全面板：真 `form`/`select`/`button[type=submit]`、安全面板 `input[type=number]`。
4. 通知面板：切到通知后 `input[type=checkbox]` 存在，四个面板业务 class 逐个可切换验证。
5. 无端点调试按钮：`.subtitle` 与全文不含 `/api/`，遍历所有 button 无「调试/刷新配置/重新加载」文案，点击不改变 GET 次数。

断言判据只有真实 DOM 与真实请求，不再对源码文本做匹配。全部可由 jsdom 覆盖，无「jsdom 无法断言」项，无内存变异元测试。

## 可证伪

- 注入：`Settings.vue` 分组 label `label: '安全设置'` → `label: '安全配置X'` → ①③④② 共 4 条红（⑤不涉及 label 故绿），`INJECT_VITEST_EXIT=1`；还原后 SHA256 前后均 `FC9792CC6CCA2158B3D7012C7AA7CBC63A03C57B04BBEBBE07FF3EC1A96CF53C`，`SHA_MATCH=True`。
- 格式无关：把旧源码断言锁定的字面量 `activeSection===s.id` 改成带空格 `activeSection === s.id`（纯空白、语义不变）→ 旧源码断言必红，新行为测试 5/5 绿（`FMT_VITEST_EXIT=0`），还原后 SHA 一致。证明新断言咬住行为而非源码文本格式。

## 门禁

- 定向 `npx vitest run src/views/Settings.business.contract.test.ts`（在 `apps/desktop` 下）→ 5 passed。
- `npx tsc --noEmit` → exit 0（本次有代码改动，typecheck 已跑；非「零代码改动」情形）。
- `node scripts/check-docs-integrity.mjs` → exit 0（58 solutions / 失效 0）。
- 未 `git add`/commit/push；未触碰 `.local.keys`。

## 并发说明

工作期间 `Settings.vue` 曾短暂出现另一单（note 136 / t?，saveGuard）的 `// INJECT: guard removed` 反证痕迹；本单全程只改本测试文件与 note，未碰 `Settings.vue`。收尾时该痕迹已由另一单 owner 还原，`Settings.vue` 工作树干净、SHA 与基线一致。

## note 088 对应行更新

note 088 第 148 行标注「已处理（t797，见 note 137）」。
