# LoginScreen 登录失败播报：源码正则 → 真挂载行为（t899）

- 任务：t899（attempt 2，attempt_id `c47d04d0-c30e-4c83-9038-30b4f7ea3ab9`）
- 选取：note 152 第 34 行 `packages/ui/src/components/LoginScreen.errorAnnouncement.contract.test.ts`（46 行 / 5 断言 / 0 变异，S 行）。
- 冲突检查（`git status`）：该文件未被修改；工作树仅有 `augmentor/web/vite.config.ts`、`oa4rust/frontend/packages/apis/src/index.ts` 两处他人改动。

## 处置

原文件是 node 环境的源码正则断言（`ERROR_TAG_RE` 取错误 div 起始标签再断言 `role`/`aria-live`/插值）。全部 3 个 it 改为 jsdom 真挂载：

- 挂载 `LoginScreen.vue`（`createApp` + `app.config.warnHandler`），stub 粒子画布的 `getContext('2d')`、`requestAnimationFrame`/`cancelAnimationFrame`；mock `@oa4rust/sdk`、`@oa4rust/sdk/vue`（`useSession().login` 可注入拒绝）与 `vue-router`。
- ① 失败前无 `.error-msg`；提交后动态插入且 `role="alert"`。
- ② 同一容器 `aria-live="assertive"`。
- ③ 容器文本是服务端错误原文（`账号已被锁定，请联系管理员`），证明插值没有被语义属性替换。
- 无源码接线断言需要保留：原 3 条都是模板属性断言，已由 DOM 完全覆盖。

## 注入反证（逐条，整文件跑，均只 1 failed）

| # | 注入 LoginScreen.vue | 结果 |
| --- | --- | --- |
| 1 | 去掉 ` role="alert"` | 仅 ① red |
| 2 | 去掉 ` aria-live="assertive"` | 仅 ② red |
| 3 | `{{ error }}` → `{{ '登录失败' }}` | 仅 ③ red |

每次注入后从备份还原，SHA256 均为 `CFDDA736FCF0E724EB65EBCAFC26D517150DD12EE3DBC92F3355467898EB94B6`（与注入前一致）。

## 格式无关证明

把错误 div 的属性重排为 `class="error-msg" v-if="error" aria-live="assertive" role="alert"`：

- 旧 HEAD 测试（临时副本）：`Tests 3 failed (3)`（`v-if` 在 `class` 前的正则不再命中）。
- 新测试：`Tests 3 passed (3)`。
- `LoginScreen.vue` SHA256 还原一致。

## 门禁（packages/ui 内定向）

- `pnpm exec vitest run src/components/LoginScreen.errorAnnouncement.contract.test.ts`：3 passed。
- `pnpm typecheck`（oa4rust 根，全 workspace）：EXIT=0。
- `node scripts/check-docs-integrity.mjs`：EXIT=0（58 份 solutions，失效 0）。

## 语义

只改该族测试；`LoginScreen.vue` 只在注入/格式证明时临时改动，已全部还原（SHA 一致）。未碰 `.local.keys`，未做 git 操作。
