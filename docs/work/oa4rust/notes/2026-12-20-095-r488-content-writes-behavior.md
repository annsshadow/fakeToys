# 源码文本断言族：R488 contentWrites（T696）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/R488.contentWrites.contract.test.ts`（只改这一份测试）
- 判据：沿用 note 083 / 091 —— 能行为化的改行为断言；不可行为化的保留并写理由；被覆盖的冗余删除并注明覆盖者。
- 族的选择：note 088 的 P0 表里 R488 未被认领，且不在 AppShell / R300 / JPush / R487 / R495 这些被 captain 点名避开的面里。note 088 该行已标「已处理（t696，见本 note）」。

## 1. 逐条判断

| 原判据 | 分类 | 处置 |
|---|---|---|
| ① 栏目门面三方法真调用（路径/编码/body） | 已是行为 | 保留（真实门面 + SDK 替身，calls 精确相等） |
| ① 顶层键 `columnAdmin: columnAdminService` 的字面量 | 不可行为化 | **保留**：装配对象 `apis` 不对外导出，运行时拿不到它做身份断言（试过，实测 `facade.apis` 为 undefined） |
| ② 文件门面两方法 + `uploadFile` 已删 | 已是行为 | 保留（`svc.uploadFile` 运行时 `toBeUndefined()`） |
| ② 顶层键字面量 / `Object.assign` 次数 | 不可行为化 | **保留**：前者同上；后者是结构计数，运行时看不到调用次数 |
| ③ 栏目视图 15 条源码断言 | 可行为化但**本轮未做** | **保留**并如实记：`ContentChannelsView` 没有挂载 harness（全仓 0 处挂载），本轮新增的是文件视图的挂载面；区块锚点另有 R31 守护，写方法已由 ① 覆盖 |
| ④ 文件视图源码断言 | 混合 | **新增行为用例**（真挂载 `ContentFilesView`）：上传落点随选中目录、根目录不传 `folderId`、删除先弹确认再真发、成功后失效查询；原源码用例保留（仍守门面调用与文案） |
| ⑤ 文件夹重命名/删除门面调用 + 视图入口字面量 | 混合 | 门面调用行为保留；视图入口的对话框行为已由 `R514.fileFolderAdmin.contract.test.ts` 的挂载用例覆盖 ⇒ 字面量部分注明覆盖者、不重复造 |

## 2. 新增行为用例

`R488 文件视图写入口（行为）`：挂载 `ContentFilesView`（jsdom + 按路径回包的 SDK 替身 + vue-query 替身，复用本文件既有 mock 扩展）：

1. 根目录上传 ⇒ `api.upload` 被调用，`FormData.get('folderId')` 为 **null**；
2. 点目录「测试目录」⇒ 页面文案变「「测试目录」」，再上传 ⇒ `folderId == 'dir-1'`；
3. 点文件行「删除」⇒ 先出现确认框，确认前**零** DELETE；点「确认删除」⇒ DELETE `/file/assemble/control/file/file-1` 且 `invalidateQueries(['r8','content'])` 被调用。

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `ContentFilesView` 的
`if (selectedFolderId.value !== '0') formData.append('folderId', …)`
注入成无条件 `formData.append('folderId', …)`：

```
× 上传落点随选中目录、删除二次确认后真发并刷新
AssertionError: 根目录不该传 folderId: expected '0' to be null
```

（同一注入也让 ④ 的源码用例红：`根目录时不应传 folderId …`。）

还原后 `ContentFilesView.vue` SHA256 前后一致：

```
00C462AAE8D87F45F0187CDF3C673337388D5A11C4405785162F0EB8D4B698F5
```

## 4. 格式无关证明（只改空白）

把 `formData.append('folderId', selectedFolderId.value)` 的空格去掉
（`'folderId',selectedFolderId.value`）：

- ④ 的旧源码 needle 红：
  `AssertionError: 未把选中目录传给后端: expected '…' to contain 'formData.append(\'folderId\', selecte…'`
- 行为用例仍绿（整份 **5 passed**，只有源码那一条红）。

随后还原，SHA 回到 `00C462AA…`。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run R488.contentWrites.contract.test.ts` | 0 | 6 passed |
| `npm run typecheck` | 2 | **仅** t695 的在途未跟踪文件 `ApprovalTaskDetail.assign.behavior.test.ts` 两条 TS7006/TS7031；与本族无关 |
| `npx vitest run`（全量） | 0 | 2708 passed |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 未做 / 边界

- `ContentChannelsView` 的行为化挂载（③）留作后续单，理由见上表（无 harness，且锚点/门面另有覆盖）。
- 只改了这一份测试；产品代码零改动（注入后逐字节还原，SHA 复核）。
- 未碰 `.local.keys`，未 git add/commit/push。
