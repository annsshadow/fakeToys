# R536.startedWorkStatus：收尾（t748，选中的 note 088 P0 行）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 088 表中 `apps/desktop/src/views/R536.startedWorkStatus.contract.test.ts`（StartedWorkView.vue，P0，可行为化=是，未处理）。
- 结果：该文件原本已有真挂载的行为用例（① 状态列中文/空值、② 催办禁用），本轮收掉其余部分。

## 1. 逐条判断

| it | 断言对象 | 判断 | 处置 |
|---|---|---|---|
| ① 状态列按名取值 | 挂载后 DOM | 已是行为断言 | 保留 |
| ② 已完成行催办 disabled + 可见原因 + 抄送不受影响 | 挂载后 DOM | 已是行为断言 | 保留，并补 **DOM 列序断言**（状态列在发起时间之后、操作之前） |
| ③ 状态列位于两列之间 + `import ... as statusLabel` + 不得第二份字典 | 源码切片 + 静态 import | 列序可行为化；其余不可 | 列序移到 ②；③ 只留静态两条并写理由 |
| ④ `@click="urge(w)"` 逐字 + 禁用走 `:disabled` + 抄送无 disabled | 源码正则 | **冗余**：② 已断言 `disabled` 数组 `[true,false,false,true]` 与抄送全可用 | **删除**，覆盖者 = ② |
| ⑤ taskStatus 字典 | 纯函数 | 行为断言 | 保留 |
| ⑥⑦⑧ 变异反证（改源码字符串再断言守卫抛错） | 元测试 | 可由外部注入替代 | **删除**（连同 noStatusColumn/noDisabled/inferActive/guardEmptyStatusNotInferred），覆盖者 = 外部注入证明 |

## 2. 注入证明（外部，替代 ⑥⑦⑧ 之一）

从 StartedWorkView.vue 的催办按钮去掉 ` :disabled="isWorkCompleted(w)"`：

```
Tests  1 failed | 3 passed (4)      INJECTED=1
还原后 SHA256 一致（restore1=True），复跑 4 passed
```

## 3. 格式无关证明

把 `from '../utils/taskStatus'` 改成双引号（只改引号）：

```
静态断言红（Received: "<template> ..." 不含单引号形式）
行为用例绿 → Tests  1 failed | 3 passed (4)      FORMAT_PROOF=1
还原后 SHA256 一致（restore2=True），复跑 4 passed
```

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R536） | 0（4 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
