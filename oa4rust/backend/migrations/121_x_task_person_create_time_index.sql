-- 121_x_task_person_create_time_index.sql
-- 待办分页主查询的复合索引（只加索引，不改任何查询语义）。
--
-- 查询与调用点：processplatform_assemble_surface/src/task.rs 的
--   task_list_my_paging_page_size_size_core
--   （GET /processplatform/assemble/surface/task/list/my/paging/{page}/size/{size}，前端「待我处理」）
--   WHERE t.deleted_at IS NULL
--     AND t.task_status IN ('active','pending','processing')
--     AND t.person = $3
--   ORDER BY t.create_time DESC LIMIT $1::bigint OFFSET $2::bigint
--
-- 现有 idx_x_task_person(person) 只能做过滤，排序仍要 Sort 节点；本复合索引同时提供顺序。
-- 实测（一次性 PG，20 000 行 / 200 人，EXPLAIN (ANALYZE, BUFFERS, COSTS OFF)）：
--   加索引前：Bitmap Index Scan on idx_x_task_person → Sort (top-N heapsort) → Limit，shared hit=102
--   加索引后：Index Scan using idx_x_task_person_create_time → Limit（无 Sort），shared hit=20 read=2
-- 数据量与单人待办数越大，省掉的排序越明显。
CREATE INDEX IF NOT EXISTS idx_x_task_person_create_time
  ON x_task (person, create_time DESC) WHERE deleted_at IS NULL;
