# path_lock 跨进程化（t453）

日期：2026-12-19
范围：`augmentor/augmentor/atomic_write.py`（`path_lock`）、新增
`augmentor/tests/integration/test_path_lock_cross_process_t453.py`、
`augmentor/tests/unit/test_export_census_sentinel_l177.py`（语料计数 504 → 505）。

## 问题

`path_lock` 一直只是一把 `threading.RLock`：同一进程内的线程互斥，但
`uvicorn --workers>1` / `gunicorn` 下每个 worker 各有自己的锁，两个 worker 同时
读-改-写同一份数据集仍然会互相覆盖，而且两边都回 `success: true`。这是 L273 那轮
只解决了进程内问题的遗留面。

## 做法与取舍

1. **锁放在哪**：锁文件集中放系统临时目录
   `augmentor-path-locks/<sha256(normcase(abspath(path)))>.lock`，不放数据文件同目录。
   - 理由：同目录 `<path>.lock` 会让只读面凭空产生文件/目录（列一个不存在的备份目录、
     读依赖图都会被写），违反 l249 的 A307 承诺。实测同目录方案让全量 30 条测试变红
     （readonly 面、backup 系列），集中放置后全部转绿。
   - 代价：锁文件与数据文件不在同一目录，但同机所有进程用同一个临时目录，互斥不受影响；
     哈希名也避开 Windows 260 字符路径上限。
2. **平台分支**：POSIX 用 `fcntl.flock(LOCK_EX|LOCK_NB)`（阻塞时按 20ms 轮询），
   Windows 用 `msvcrt.locking(LK_NBLCK, 1)`（字节区间锁，锁前保证文件有 1 字节）。
   两者都随进程退出（含 kill -9）由内核释放，不会留下永久死锁。
3. **可重入**：`_PathLock` 继承 `_thread.RLock` 的真实类型，最外层那次才取文件锁，
   内层只加深深度；否则 flock / msvcrt 会把同进程的第二次加锁当成另一个持有者而自锁死。
4. **必须显式覆盖 `__enter__`**：`_thread.RLock` 的 C 实现 `__enter__` 直接调 C 的
   acquire，绕过 Python 子类覆盖的 `acquire`，文件锁根本不会取（实测两进程都进
   `with path_lock(...)` 却互不排斥）。`__enter__` 改为调 `self.acquire()`。
5. **锁表上限**：保留 `MAX_PATH_LOCKS = 10000` 与 spill 锁；不回收（回收会在
   「取出锁」与「拿到锁」之间开窗，那正是丢更新的一族）。
6. `_release_file_lock` 用 `except/else` 而不是 `finally`，避免解锁失败被关闭失败顶替
   （l281 的 bare-finally 尺子）。

## 测试

新文件 14 条：
- 两进程各 50 轮读-改-写，最终恰好 100 条（旧实现实测红：实得 50 条）；
- 另一进程持锁时 `acquire(timeout=0.3)` 失败、放锁后成功；
- kill 持锁进程后等待者能在超时内取到锁（崩溃释放）；
- 锁文件不进数据目录、数据目录枚举只列真数据文件；
- 同线程嵌套不死锁；1000 次空闲取放锁 < 5s；
- POSIX 分支用假 `fcntl` 覆盖（加/解锁、EAGAIN 视为争用、EINVAL 原样上抛且 RLock 退回、
  解锁失败仍关闭 fd），Windows 分支覆盖 msvcrt 报忙；跨线程争用返回 False；
  未持锁 release 由 RLock 报错；无目录部分的锁文件路径不建目录。

`test_export_census_sentinel_l177.py` 的语料常数 504 → 505（测试面 +1，产品面 137 不动）。

## 验证

- 旧实现反证：换入 HEAD 的 `atomic_write.py` 后两进程测试红「期望 100 条，实得 50 条」；
  还原后 `atomic_write.py` SHA256 与换入前一致（04D575C0…57F957）。
- `python -m pytest -q`（augmentor）：**10977 passed, 2 skipped**，总覆盖率 **99.34%**
  （门禁 ≥99%）；`augmentor/atomic_write.py` 本身 98.02%（余下是平台分支）。
- `node scripts/check-docs-integrity.mjs`：0 失效。
- ruff（只查新增文件）：通过。

## 未做/边界

- Linux 生产路径没有在真正的 Linux 机器上跑过；POSIX 分支在本机用假 `fcntl` 覆盖了
  代码路径，跨进程互斥是在 Windows 的 msvcrt 上实测的。README 的平台口径不变
  （Windows 与 Linux 均支持）。
- 未提交：按任务要求只留工作树改动。
