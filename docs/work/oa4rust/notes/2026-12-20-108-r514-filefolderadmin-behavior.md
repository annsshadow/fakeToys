# R514 文件目录改名/删除：源码断言 → 行为断言（t711）

- 来源：note 088 的 P1 族。任务标题写的是 `R514.processArea`，但仓库中不存在该文件（`git grep processArea` 无命中）；按 note 088 行确认的真实文件是 `oa4rust/frontend/apps/desktop/src/contracts/R514.fileFolderAdmin.contract.test.ts`，真实对象 `ContentFilesView.vue` + `domainFacades.ts`。
- 该文件原本已混合两种风格：①–④ 是源码字符串断言（读 `.vue`/`.ts` 源文本 + 自写守卫 + 变异自证），⑤–⑨ 已是 jsdom 真挂载运行时断言。

## 断言映射（旧 ①–④ → 新行为断言）

| 旧源码断言 | 新行为断言 |
| --- | --- |
| ① 门面 renameFolder/removeFolder 必须是 POST 且路径逐字正确 | ⑤/⑥：真实点击后 `H.calls` 逐字等于 `{ verb: 'post', path: '/file/folder/update', body: { id, name } }` / `{ verb: 'post', path: '/file/folder/remove', body: { id } }`（改成 PUT 或换路径即红） |
| ② 重命名/删除按钮与 folder-link 平级、不嵌套 | 新增「② 目录操作按钮与 folder-link 平级」：挂载后断言 `link.contains(op) === false`，且两个按钮都在同一 `.folder-row` 内（嵌进 folder-link 即红） |
| ③ 删除当前目录后 selectedFolderId 复位根目录 | ⑥：删除当前目录后 `.folder-link.active` 变为「根目录」 |
| ④ 重命名成功后不重置选中 id | ⑤：重命名成功后 `.folder-link.active` 仍是原目录 |

删除的源码 helper：`facadeGuard`、`folderOpsSiblingGuard`、`branchSource`、`deleteResetGuard`、`renameKeepsSelectionGuard`；同时移除 `readFileSync`/`resolve` 导入。⑤–⑨ 原样保留。

## 格式无关证明

只改格式（`class="folder-link"` → 单引号、`selectedFolderId.value = '0'` 的 `=` 两侧加空格、`cancelRename()` → `cancelRename( )`、门面 `api.post(` 后加空格）：
- 旧 ①–④：4 failed；运行时 ⑤–⑨：5 passed。
- 还原后 SHA256：`ContentFilesView.vue` `00C462AAE8D87F45F0187CDF3C673337388D5A11C4405785162F0EB8D4B698F5`、`domainFacades.ts` `A337BA11D8C554EDEF16C631572951F0048FBD2D9974D5203744001E99D95AAA`，与改动前一致。

## 注入证明

删除 `ContentFilesView.vue:164` 的 `if (selectedFolderId.value === folderId) selectedFolderId.value = '0'`：
只有 ⑥ 红：`AssertionError: expected '▤测试目录' to contain '根目录'`（1 failed | 5 passed）。
还原后 SHA256 仍为 `00C462AA…98F5`。

## 门禁

- 定向：`pnpm exec vitest run src/contracts/R514.fileFolderAdmin.contract.test.ts` → 6 passed。
- `pnpm typecheck` → EXIT 0。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/contracts/R514.fileFolderAdmin.contract.test.ts`（删 ①–④ 源码断言，新增 ② DOM 用例）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该族一行）
- 本 note
