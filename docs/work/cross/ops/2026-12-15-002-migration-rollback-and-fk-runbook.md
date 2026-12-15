# 迁移回滚运行器、一次性库演练与核心外键（C8）

- 日期：2026-12-15
- 范围：`oa4rust/backend/crates/shared_db/src/migrate.rs`、`oa4rust/backend/src/main.rs`、
  `oa4rust/backend/migrations/`、`oa4rust/backend/scripts/schema_diff.py`（只读复用）
- 相关：`2026-12-15-001-later-feasibility.md`、t5（迁移编号 lint + 校验和漂移 fail-loud）

## 1. 决策

### 1.1 做：`migrate --rollback-to <version> [--apply]`

迁移只增不减，回滚是发布事故时**不恢复整库备份**的唯一退路。命令语义：

- 保留目标版本及其之前的全部迁移，逆序（最新 → 最旧）执行其后的 `*_rollback.sql`；
- 默认 **dry-run**：只打印将执行的清单，不连库改任何东西；`--apply` 才执行；
- 执行前先校验，任何一条不满足就**不执行任何 SQL**：
  - 目标必须已应用（精确文件名，或数字前缀如 `107`；`0` 表示全部回滚）；
  - 每条待回滚版本必须有同号 `*_rollback.sql`，且磁盘上有对应正向文件；
  - `schema_migrations` 不得有重复版本或 `*_rollback.sql` 记录；
- 每条回滚在**独立事务**里执行 SQL 并删除 `schema_migrations` 记录；任一条失败即停：
  当前条回滚、之前的保持已回滚、之后的完全不尝试（**不清库、不自动重放**）；
- 与正向迁移共用同一把 advisory lock，二者不会并发。

同号组（006/007/089 等）解析到组内最后应用的一条：一个编号组要么全保留、要么全回滚。

### 1.2 不做：squash 基线

理由：squash 会把历史迁移压成一条基线，**摧毁回滚链**（旧版本的 `*_rollback.sql`
失去配对的 forward 版本，`--rollback-to` 无法跨越基线），且需要 live 库 dump 和维护
窗口。保留可回滚、可重放的能力是更长期的资产。待未来有维护窗口且确定不再回滚时再议。

## 2. 一次性库演练（2026-12-15，真实执行）

环境：本机 Docker，`postgres:16-alpine`，临时容器，**回环地址 + 占位口令**
（`127.0.0.1:<PORT>`、`POSTGRES_PASSWORD=placeholder`）；演练后销毁容器。

步骤（脱敏模板）：

```bash
docker run -d --name oa-mig-rehearsal \
  -e POSTGRES_PASSWORD=placeholder -e POSTGRES_USER=oa4rust -e POSTGRES_DB=oa4rust \
  -p 127.0.0.1:<PORT>:5432 postgres:16-alpine

# ① 正向到最新 → ② dry-run → ③ 回滚到 107 → ④ 正向重放 → ⑤ schema 对账
DATABASE_URL=postgres://oa4rust:placeholder@127.0.0.1:<PORT>/oa4rust \
  OA_REHEARSAL_KEEP_DB=1 \
  cargo +1.100.1 test -p shared_db migrate::tests::rollback_to_target_then_replay_restores_schema -- --nocapture

PYTHONIOENCODING=utf-8 python scripts/schema_diff.py \
  --docker oa-mig-rehearsal --user oa4rust --db oa_rollback_rehearsal \
  --migrations migrations --versions 111,112
```

目标选 `107`：它只有正向文件（无回滚），保留它之后可回滚 108 及以后**全部**配对版本
（本次为 108–120，共 13 条）。再往前会穿过 15 条历史「仅正向」迁移，配对校验会拒绝
（这是有意的：不允许假装回滚一条不可逆迁移）。

用例断言（`rollback_to_target_then_replay_restores_schema`）：

1. dry-run 的计划长度 = 待回滚数、逆序、库版本数不变；
2. 未应用目标（`000_not_applied.sql`）必须报 `not applied` 且库不变；
3. `--apply` 后 `rolled_back == planned`，版本数 = 目标序号 + 1；
4. 重放集合 = 被回滚集合，最终版本集合与最初一致；
5. **schema 全量指纹**（列/索引/约束/视图/序列，逐行排序比较）与最初完全一致。

结果：通过（13 条回滚 + 13 条重放，指纹逐行一致）。
`schema_diff.py`：`缺失（block）: 0`，exit 0；1 条登记的类型标签分叉
`auth_person_identity.person_id: declared=TEXT actual=character varying`（已知、无行为影响）。

### 2.1 演练抓到的问题（已修）

111 的 rollback 无条件 `DROP COLUMN person_id`，但该列由 019 建表（`person_unique`）
+ 043 改名而来，是主键 `(person_id, identity_id)` 的成员；111 的正向只是
`ADD COLUMN IF NOT EXISTS`（对已有列是 no-op）。回滚再重放后，该列变成可空 `TEXT`，
主键与索引永久丢失。修复：从 111 的 rollback 中删除该 DROP（回滚文件不参与校验和，
改动安全），并写明理由。修复后演练通过。

## 3. 核心外键（120_add_core_foreign_keys.sql）

只加 3 条，迁移内**先查孤儿、有孤儿就 `RAISE EXCEPTION`**（点名关系、数量、样例 id），
孤儿为 0 才 `ADD CONSTRAINT`：

| 关系 | 删除行为 |
| --- | --- |
| `auth_person_role.person_id → auth_person.id` | `ON DELETE CASCADE`（纯关联行，与 009 口径一致） |
| `x_bbs_user_info.person → auth_person.id` | `NO ACTION`（业务资料，不允许静默带走） |
| `x_bbs_reply.subject_id → x_bbs_topic.id` | `NO ACTION`（业务内容） |

孤儿查询（全量迁移后的库）：三条全部为 **0**（`auth_person_role` 有 1 行真实数据）。
加约束后的负向对照（事务内故意造孤儿）：

```text
UPDATE auth_person_role SET person_id='ghost-person' ...
  ERROR: violates foreign key constraint "fk_auth_person_role_person"
INSERT INTO x_bbs_user_info (id, person) VALUES ('ghost-info','ghost-person');
  ERROR: violates foreign key constraint "fk_x_bbs_user_info_person"
INSERT INTO x_bbs_reply (...) VALUES ('ghost-reply','ghost-topic', ...);
  ERROR: violates foreign key constraint "fk_x_bbs_reply_topic"
```

fail-loud 预检查演示：事务内删掉约束、插入 1 条孤儿后执行迁移里的检查块 →
`ERROR: refusing FK auth_person_role.person_id -> auth_person.id: 1 orphan row(s), sample: ghost-person`；
`ROLLBACK` 后孤儿数回到 0。**没有删任何数据。**

## 4. 恢复步骤（发布事故时怎么用）

1. **先备份/快照**：回滚里的 `DROP COLUMN` 会丢数据，`--rollback-to` 不是恢复备份的替代品；
2. 在候选库上 dry-run：`oa4rust --rollback-to <目标版本>`，核对清单与目标；
3. 维护窗口内停写（或只读），执行 `--apply`；
4. 若目标是回到旧代码：部署旧版本；若只是重置迁移状态：再正向重放
   `oa4rust --migrate-only`；
5. 对账：`schema_diff.py`（111/112）+ 业务冒烟；失败时**不要清库**，
   从备份恢复或按错误里的迁移名正向修复。

## 5. 已知边界

- 回滚 SQL 不校验 checksum（只有正向文件有记录），改动 rollback 文件不会被漂移检测发现；
- 107 之前有 15 条仅正向迁移，回滚无法穿过它们；新增迁移必须成对提供 rollback；
- 回滚可能丢数据（DROP/ALTER），必须备份 + dry-run + 维护窗口；
- 外键只覆盖 3 条核心关系，不是全库约束治理。
