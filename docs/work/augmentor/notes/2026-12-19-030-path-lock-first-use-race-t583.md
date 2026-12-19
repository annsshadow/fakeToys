# path_lock 首次使用竞态：等待者被 msvcrt 字节锁撞崩（T583）

- 日期：2026-12-19
- 任务：t583（`test_path_lock_cross_process_t453` 全量下偶发失败的真因定位与修复）
- 性质：**产品锁的真缺陷**（不是测试不稳健），修产品并加确定性守卫。
- 改动面：`augmentor/augmentor/atomic_write.py`、`augmentor/tests/integration/test_path_lock_cross_process_t453.py`。

## 1. 取证

t566 的全量 pytest 里捕获到的失败现场（写者子进程 rc=1）：

```
File "<string>", line 8, in <module>
File "...\augmentor\atomic_write.py", line 364, in acquire
    fd = _acquire_file_lock(self._lock_path, blocking, timeout)
File "...\augmentor\atomic_write.py", line 282, in _acquire_file_lock
    fd = _open_lock_file(lock_path)
File "...\augmentor\atomic_write.py", line 237, in _open_lock_file
    _ensure_lock_file_byte(fd)
File "...\augmentor\atomic_write.py", line 202, in _ensure_lock_file_byte
    os.write(fd, b"\0")
PermissionError: [Errno 13] Permission denied
...
assert 1 == 0
```

单跑通过：这个窗口只在「**同一把锁路径第一次被两个进程同时打开**」且落在 Windows 字节区间锁上时才出现。

## 2. 根因

`_ensure_lock_file_byte` 是 check-then-act：

```python
if _IS_WINDOWS and os.fstat(fd).st_size == 0:
    os.write(fd, b"\0")
```

两个进程首次打开同一只空锁文件：

1. 等待者 `fstat` 读到 `size == 0`；
2. 持有者补上第 0 字节，并用 `msvcrt.locking` 锁住它；
3. 等待者执行那一步 `os.write`，撞上**强制字节区间锁** ⇒ `PermissionError`，进程当场崩，而不是排队等锁。

旧注释写着「两个进程同时补写也无害」，实测推翻了它：无害的前提是没人先锁住那一字节。
这不是临时目录、残留文件或 sleep 竞态；测试只是把这个真实窗口暴露出来。

## 3. 修法（最小，产品侧）

写失败时**复查**一次 size：

```python
if _IS_WINDOWS and os.fstat(fd).st_size == 0:
    try:
        os.write(fd, b"\0")
    except PermissionError:
        if os.fstat(fd).st_size == 0:
            raise
```

- 已有字节 ⇒ 说明是「别人补好了并锁住」，本进程继续走后面的 `_try_lock_fd`（会正确返回 False 并等待）；
- 仍为空 ⇒ 是真的权限问题，原样上抛，不吞。

docstring 同步记下这次实测，不留旧断言。

## 4. 可证伪守卫

在既有 `tests/integration/test_path_lock_cross_process_t453.py` 里新增
`test_first_use_byte_race_does_not_crash_the_waiter`（Windows-only，与既有 msvcrt 用例同口径）：

- 等待者线程先打开空锁文件，走到 `os.write` 之前被事件拦住；
- 主线程让持有者补字节并 `_try_lock_fd` 锁住；
- 放行等待者：旧实现必抛 `PermissionError`，新实现正常返回。

RED 原文（旧实现）：

```
AssertionError: 等待者被字节锁撞崩了：PermissionError(13, 'Permission denied')
assert 'exc' not in {'exc': PermissionError(13, 'Permission denied')}
```

GREEN：整份 `test_path_lock_cross_process_t453.py` → **15 passed**。

## 5. 注入反证（还原 SHA 一致）

把 §3 的 `try/except` 注入回裸 `os.write(fd, b"\0")` ⇒ 同一支精确变红（同上原文）。
还原后 `atomic_write.py` SHA256 前后一致：

```
E745F9C46662E7D286711C49B3B66E886BF2720DC6F0B3B93E99E035E2A85491
```

## 6. 门禁

- 全量 `python -m pytest -q` 连跑 **2 次**：
  - 第一次：10985 passed / 2 skipped / **1 failed**（覆盖率 99.33%）
  - 第二次：10985 passed / 2 skipped / **1 failed**（覆盖率 99.33%）
  - 两次的唯一失败都是 `test_api_endpoint_consumption_l224::test_corpus_excludes_test_files`
    ——「被排除的 web 测试替身」计数被并行 web 工作持续推动（本轮实测 52 → 53 → 54 → 55，
    每次都伴随新的 web 测试文件出现在工作树里，最近一次是 t589 的
    `T589.progressError.test.tsx` + `Augmentation.tsx` 改动）。**不是本任务的回归**，
    按纪律不追钉他人在途常数。
  - **`test_path_lock_cross_process_t453` 在这两次全量里都通过**（本任务要修的就是它）。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT=0。

## 7. 未做 / 边界

- 没有用重试、放宽断言或 skip 掩盖；POSIX 分支不受影响（`fcntl` 建议锁不阻塞 `write`），
  新用例按平台 `skipif` 与既有 msvcrt 用例同口径。
- 未碰 `.local.keys`，未 git add/commit/push。
