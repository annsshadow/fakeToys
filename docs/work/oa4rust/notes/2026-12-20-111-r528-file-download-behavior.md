# 2026-12-20 R528 文件下载入口测试去文本化（note 111）

## 任务与编号矛盾

任务标题写「R530 ContentFilesView file-link 反证元测试与源码断言清理（P1）」，但：

- note 088 全文无 `R530` 行；编号 `R530` 对应的真实文件 `apps/desktop/src/views/R530.announcementAdmin.contract.test.ts` 已是纯行为断言（7 个 it 全真挂载 DOM/请求断言，无 `readFileSync` 源码断言、无内置 mutate 反证元测试），无可清理内容，任务要求的「删反证元测试 + 注入证明 + 格式无关证明」在该文件上无处可施。
- note 088:101 唯一同时满足任务全部约束的未处理 P1 族是 `apps/desktop/src/views/R528.contentFileDownload.contract.test.ts`（对象 ContentFilesView + 文件下载链接、it④ 内置 mutate 反证元测试、it①②③ 源码断言、P1 未处理）。

**Captain 已确认（消息 228b03b0… 回复）：R530 是编号笔误，按 note 088:101 的真实对象 R528 处理。** 本 note 据 R528 落地。

## 口径与判定

| 原断言 | 判定 | 处理 |
|---|---|---|
| it① 操作列下载按钮在删除左侧且绑定 downloadFile（源码文本） | 可行为化 | 改真挂载后 `.file-row-actions` DOM 按钮顺序断言；「绑定 downloadFile」由 it④ 真点击覆盖 |
| it② 预览抽屉下载按钮复用同一 downloadFile（源码文本） | 可行为化 | 改真挂载后抽屉 DOM 按钮顺序断言；「复用同一函数」由 it⑥ 真点击覆盖 |
| it③ `downloadGuard(VIEW_SRC)` 编码/鉴权/失败提示/不裸跳转 | 已被运行时覆盖 | 删除该文本守卫；编码→it⑤、鉴权→it④、失败提示→it⑦、不裸跳转→it④（fetch 断言请求数=1，裸跳转不发 fetch） |
| it③ 视图不硬编码 `'/oa4rust-api'`、main.ts `api.setBase` 唯一注入点 | 不可行为化 | 保留两条最小源码断言并写明理由：main.ts 不在 mountView 挂载范围，视图硬编码前缀时 it④⑥⑦ 的 URL 值仍相同、行为层无法区分 |
| it④ 内置 mutate 反证元测试（replace 源码字符串断言守卫变红） | 反证元测试 = 文本断言 | 删除；覆盖者 = 外部注入证明（见下） |
| it⑤-⑨ 运行时断言 | 已是行为断言 | 保留，重编号为 ④-⑧ |

结果：8 个 it，全部真挂载 + DOM/请求断言；仅 it③ 保留 2 条不可行为化的架构文本断言并注明理由。

## 注入证明（覆盖被删的 it④ 反证元测试）

一次性 PG 无关，纯前端源码注入，三步均在同一脚本内 `finally` 还原并校验 SHA256：

| 注入 | 期望 | 实测 | 还原 |
|---|---|---|---|
| 去掉 `encodeURIComponent(id)`（改成裸 `id`） | 编码用例精确红 | `⑤ 运行时：文件 id 编码进 URL` FAIL，`1 failed / 7 passed`，EXIT=1 | SHA 一致 |
| `credentials: 'include'` → `'omit'` | 鉴权用例精确红 | `④` 用例 `expected 'omit' to be 'include'` FAIL（断言在测试文件 :163），`1 failed / 7 passed`，EXIT=1 | SHA 一致 |
| 仅改 `@click.stop="downloadFile(f)"` 引号为单引号（纯格式） | 旧 needle 失效、行为断言仍全绿 | 旧 needle `False`，`8 passed (8)`，EXIT=0 | SHA 一致 |

`ContentFilesView.vue` SHA256 前后均 `00C462AAE8D87F45F0187CDF3C673337388D5A11C4405785162F0EB8D4B698F5`，`SHA_MATCH=True`。注入的红是「行为断言抓到真实行为变化」，不是源码文本断言；格式无关证明说明行为断言不依赖源码字面量格式。

## 门禁

| 命令 | 结果 |
|---|---|
| `vitest run .../R528.contentFileDownload.contract.test.ts`（改后） | 8 passed (8)，EXIT=0 |
| `pnpm typecheck`（7 workspace） | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | 失效 0，EXIT=0 |

## 改动文件

- `oa4rust/frontend/apps/desktop/src/views/R528.contentFileDownload.contract.test.ts`（仅此测试文件；产品代码零改动）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（仅 :101 R528 行状态标注）
- 本 note。

未 git add/commit/push，未碰 `.local.keys`。
