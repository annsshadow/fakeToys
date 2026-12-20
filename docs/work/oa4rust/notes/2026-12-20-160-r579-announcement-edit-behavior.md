# R579.announcementEdit 断言收口

- 日期：2026-12-20
- 任务：t853（attempt 2，attempt_id `89a16ea1-7e06-424f-aa41-c766275d06ac`）
- 目标文件：`oa4rust/frontend/apps/desktop/src/views/R579.announcementEdit.contract.test.ts`（243 行 / 10 断言 / 1 内存变异）
- 被测源码：`oa4rust/frontend/apps/desktop/src/views/AnnouncementAdmin.vue`

## 一、清单（改前）

| # | 行 | 类型 | 内容 |
| --- | --- | --- | --- |
| ① | 137–146 | 真挂载 | 编辑区预填标题/正文 |
| ② | 148–165 | 真挂载 | update 精确 body、成功提示、关闭、刷新列表 |
| ③ | 167–180 | 真挂载 | 空标题提示且无写请求 |
| ④ | 182–190 | 真挂载 | 发布成功提示 |
| ⑤ | 192–201 | 真挂载 | 删除成功提示 |
| ⑥ | 203–218 | 真挂载 | 保存失败原文、编辑区保持、行数据不变 |
| ⑦ | 220–228 | 源码变异元测试 | update→create 后 `hasUpdateCall` 失守 |
| ⑧ | 230–235 | 源码变异元测试 | 去空标题校验后 `hasEmptyTitleGuard` 失守 |
| ⑨ | 237–242 | 源码变异元测试 | 保存后不刷新后 `reloadsAfterUpdate` 失守 |

辅助源码读取：`:77 viewSource`、`:80-96 hasUpdateCall/hasEmptyTitleGuard/reloadsAfterUpdate`。

`git ls-files` 确认存在；`git status` 对该文件无输出（无同文件冲突）。

## 二、判断表

| # | 判定 | 处理 |
| --- | --- | --- |
| ①–⑥ | 真渲染行为 | 原样保留 |
| ⑦ | 断言的是测试 helper 对源码字符串的匹配，不是产品行为；同风险已由 ② 覆盖（端点若变 create，② 等不到 update 请求） | 删除 |
| ⑧ | 同上；已由 ③ 覆盖（去掉校验后 ③ 等不到「标题不能为空」） | 删除 |
| ⑨ | 同上；已由 ② 覆盖（去掉 `await load()` 后 ② 等不到列表刷新） | 删除 |
| :77/:80-96 | 只被 ⑦⑧⑨ 使用 | 一并删除（含 `readFileSync`/`resolve` import） |

结果：6 个 it，全部真挂载；0 条源码断言；0 个内存变异。

## 三、测试结果

`npx vitest run src/views/R579.announcementEdit.contract.test.ts` → 6 passed。

## 四、外部注入反证（对 AnnouncementAdmin.vue）

| 注入 | 结果 | SHA256 还原 |
| --- | --- | --- |
| update 端点 → create | ②、⑥ 红（两者都依赖 update：② 等请求，⑥ 等后端失败原文）；其余 4 绿 | `E9DC84050BFA3395FB1BCFED60057E328C7258BA23FA9E653FB555966C911D24` 前后一致 |
| 空标题校验文案清空 | 仅 ③ 红 | 同上 |
| 保存后删掉 `await load()` | 仅 ② 红 | 同上 |

## 五、格式无关证明

把 update 调用拆成多行（语义不变）：

- 旧 needle `api.post('/ai/assemble/control/ann/update', { id, title, content: editForm.content.trim() })` 命中数 = 0（`hasUpdateCall` 会红）。
- 新行为测试：6 passed。
- 之后已还原。

## 六、门禁

- 定向 vitest：6 passed。
- typecheck：`apps/desktop` `npx tsc --noEmit` → exit 0。
- docs-integrity：`node scripts/check-docs-integrity.mjs` → exit 0。

## 七、纪律

只改该族测试与本 note；未碰 `.local.keys`；未做任何 git 操作。
