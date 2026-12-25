# t140 完成/归档/退回/数据面并发原子性修复

- 元数据补录（t267）：任务 t140 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（2 个分组提交见 §改动） ｜ 判定 未记录（原台账未给 PASS/FAIL）

## 背景与结论
- 五项真实并发缺陷，均可用多连接事务稳定复现：① `task_complete` 与 `work_complete`
  锁序相反导致 PostgreSQL 40P01 死锁（对外 500）；② 归档时「未完成任务」查询不加锁，
  同一任务被写两条已办投影；③ `task_reject` 退回上一任务 `LIMIT 1` 无 `ORDER BY`，
  退回对象不确定；④ 数据面单键写入先查后改无行锁，并发下 lost update；
  ⑤ 数据面整体创建先查后插，同键并发撞唯一键 23505 → 500。
- 修复原则：统一锁序、把检查与写入放进同一事务/行锁或单语句，把数据库错误收敛为
  既有业务错误语义，不新增 API 形状。

## 改动（2 个分组提交）
- `5d6df2958` fix(oa4rust): t140 完成/归档/退回/数据面并发原子性修复
  - `oa4rust/backend/crates/processplatform_service_processing/src/lib.rs:4330`：
    `task_complete` 先无锁读 `x_task.work`（不可变），`SELECT ... FOR UPDATE` 锁
    `x_work` 后再锁 `x_task`，与 `work_complete`（先 work 后 task）统一为 work→task。
  - `lib.rs:4186`：`work_complete` 取未完成任务改为 `... FOR UPDATE`，与随后
    逐条投影、批量置完成处于同一事务行锁下。
  - `lib.rs:4551`：`task_reject` 退回目标改为
    `ORDER BY end_time DESC NULLS LAST, id DESC LIMIT 1 FOR UPDATE`。
  - `oa4rust/backend/crates/processplatform_service_processing/src/u2.rs:525`：
    `data_set_key` 改为事务内 `SELECT ... FOR UPDATE` 取 present，检查、
    `jsonb_set` 更新与回读同事务提交（原先 `data_row_exists` + 无锁 present 查询）。
  - `u2.rs:476`：`data_create_whole` 的裸 INSERT 改为
    `ON CONFLICT (scope, bundle) DO NOTHING`，0 行受影响时返回既有
    «data already exist» 业务错误，不再把 23505 抛成 500。
  - `oa4rust/backend/crates/processplatform_service_processing/src/t140_concurrency_tests.rs`：
    新增 5 例真库并发回归（见下）。

## 依据
- ① 旧路径：`task_complete` 首句锁 `x_task`，终点分支才 `UPDATE x_work`；
  `work_complete` 首句锁 `x_work`，随后批量锁 `x_task`。两者并发必然成环。
- ② 旧路径：`work_complete` 的 pending 查询在 `task_complete` 已插入投影但未提交时
  仍能看到该任务（MVCC），再插一行；`pp_c_taskcompleted` 唯一索引全部非唯一，
  幂等完全依赖调用方（投影 helper 文档已声明）。
- ③ 同一 `activity_token` 可有多条已完成任务（退回重办），无排序时取堆序第一条。
- ④ 旧路径：present 检查在事务外，另一事务提交后 UPDATE 按 EvalPlanQual 在新行上
  执行 `jsonb_set`，覆盖对方刚写入的键。
- ⑤ 旧路径：预检与 INSERT 之间窗口内另一事务插入同键，唯一键冲突未被捕获。

## 验证（真库 `oa4rust-t8-pg`，`DATABASE_URL` 指向该库）
- RED（保留测试、回退上述源码改动后运行）：
  `cargo test -p processplatform_service_processing --lib t140_ -- --test-threads=1`
  → 5 failed：① `InternalWithSource ... 40P01 deadlock detected ... while updating
  tuple ... in relation "x_work"`；② 投影计数 left 2 / right 1；③ 最近完成任务仍
  `completed`（退回了更早那条）；④ 返回 `success` 且值被覆盖为并发方的值；
  ⑤ `23505 duplicate key value violates unique constraint "x_data_pkey"` → 500。
- GREEN（同一命令）：5 passed。
- 相关回归：`--lib work_complete` 3 passed；`--lib task_complete` 4 passed；
  `--lib data_work` 11 passed；`--lib task_reject` 3 passed 1 ignored（该 ignored
  用例要求外部 PostgreSQL，属既有标记）；`--test taskcompleted_sync` 1 passed。
- `cargo fmt -p processplatform_service_processing -- --check` 通过；
  `cargo clippy -p processplatform_service_processing --all-targets` 退出码 0。

## 结果（t267 补录）

原台账无独立结果节，按「验证」节归纳（未新增读数）：GREEN 5 passed；`work_complete` 3、`task_complete` 4、`data_work` 11、`task_reject` 3 passed（1 ignored 需外部 PostgreSQL）、`taskcompleted_sync` 1 passed。

## 遗留风险
- `task_reject` 仍是 task→task 锁序（锁当前任务再锁上一任务），与
  `task_complete`（work→task→下一任务）在极端交错下仍可能成环；不在 t140 五项内，
  建议后续统一为 work→task→task。
- `data_update_whole` 仍是先查后改：并发删除时可能返回成功但未更新；不在 ⑤ 的
  唯一键冲突范围内。
- 并发用例依赖真实 PostgreSQL；无库环境按 `is_db_available()` 跳过，跳过不等于通过。
- 纯后端并发修复，无 UI 交互变化，未做浏览器验收。
