# 契约测试过时断言修复：R515 / R516 / R488 / R496（t397）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 起因：captain 全量 vitest 9 红定位，其中两组属本任务。**全部是契约测试未随已提交的产品变更同步，不是产品 bug。**
- 边界：只改这四个测试文件。

## 1. 改动

| 文件:行 | 改动 | 依据 |
|---|---|---|
| `R515.collectPage.contract.test.ts:64` | `systemAdmin` 移出聚合 key 循环，并加 `expect(assignBlock,'systemAdmin').not.toContain('systemAdmin: systemAdminService')`；其它 key/断言强度不变 | t384 已删除 `systemAdminService`（t392 对 R46/R47/R91 同型修复） |
| `R516.draftBox.contract.test.ts:116` | 同上（该循环还有 `collect`，保留） | 同上 |
| `R488.contentWrites.contract.test.ts:45-58` | 删掉 `svc.uploadFile(form)` 与期望里的 upload 行、`FormData`；改为显式 `expect(svc.uploadFile).toBeUndefined()`；标题改为「两方法」（上传已删） | `deadWrappersRemoved.contract.test.ts:42` 已断言 `fileAdminService.uploadFile` 为 undefined；文件视图的上传路径由本文件第 4 条用例覆盖 |
| `R496.rawKeyTitles.contract.test.ts:33-37` | 预置 key 改为 `['r16','approval','done',1,20]`（`ApprovalDoneView.vue:103-106`：`page=ref(1)`、`pageSize=ref(20)`、key 含两者），并把预置数据统一为 `{ rows, total }`（`:107-114` 的 queryFn 返回该形状） | t391 改了 queryKey 与返回形状 |

> 备注：R496 只改 key 还不够——done 分支原来预置的是裸数组，而视图读 `query.data.value?.rows`（`ApprovalDoneView.vue:118`），所以一并同步了数据形状。

## 2. RED → GREEN 原文

RED（改动前，四文件一起跑）：

```
 ❯ R488.contentWrites.contract.test.ts (5 tests | 1 failed)
 ❯ R516.draftBox.contract.test.ts      (10 tests | 1 failed)
 ❯ R515.collectPage.contract.test.ts   (8 tests | 1 failed)
 ❯ R496.rawKeyTitles.contract.test.ts   (4 tests | 2 failed)
 Test Files  4 failed (4)
      Tests  5 failed | 22 passed (27)
 RED_EXIT=1

 FAIL  R488... > 2 文件空间门面三方法命中已注册路由，上传走 multipart
 TypeError: svc.uploadFile is not a function
 FAIL  R496... > ②done 页：三类机器键渲染后主标题不含原始键
 AssertionError: expected [] to have a length of 3 but got +0
 AssertionError: systemAdmin: expected 'Object.assign(apis, {\n  workbench: w…' to contain 'systemAdmin: '
```

GREEN（改动后）：

```
 Test Files  4 passed (4)
      Tests  27 passed (27)
 GREEN_EXIT=0
```

## 3. 门禁退出码

| 命令 | 退出码 |
|---|---|
| `pnpm exec vitest run <四文件>` | 0（27 passed） |
| `pnpm exec vitest run packages/apis/src` | 0（见交付说明） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 4. 未做

- 没有改产品代码、sdk/core、`.local.keys`，没有 git 操作。
- 全量 vitest 的其它红（captain 说的另外几组）不属本任务，未触碰。
