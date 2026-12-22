# l224 匹配尺子收紧：真实漂移必须红（T607）

- 日期：2026-12-19
- 任务：t607
- 性质：只改判据（`augmentor/tests/unit/test_api_endpoint_consumption_l224.py`），产品代码零改动。
- 背景：t600 已把「前端语料」改成集合判据；本单收另一半 ——「前端调用 ↔ 契约操作」这把匹配尺。

## 1. 匹配逻辑（读源码）

- 调用提取：`CALL = re.compile(r"\bapi\.(get|post|put|delete|patch)\(\s*[`'\"]([^`'\"]*)[`'\"]")`
  直接扫 `web/src/services/api.ts` 的**原文**。
- 路径归一：`normalize` 加 `/api` 前缀、`${...}` → `{}`、拆出 query 键。
- 操作匹配：`match_operation(template, actual)` 逐段比较 —— 段数必须相同；契约段是
  `{param}` 时接受任意非空实段；否则必须逐字相等（前端占位符 `{}` 不会匹配常量段）。
- 方法匹配：`raw_matches` 要求 `om == method`；`bind` 再在命中里取占位符最少的一档；
  `ghosts()` = 绑不到任何操作的调用。

## 2. 四场景逐条验证

| 场景 | 现在会红吗 | 证据 |
|---|---|---|
| a) 前端调用契约里不存在的路径 | **会** | `match_operation('/api/status', '/api/__drifted__') is False`；`bind('GET','/api/__drifted__') == set()` |
| b) 契约删掉一条被调用的操作 | **会** | 用 monkeypatch 把 `operations()` 里的 `('GET','/api/status')` 删掉 ⇒ `ghosts()` 当场点名该调用（不删时它不是幽灵） |
| c) 路径在、方法不同 | **会** | `('GET','/api/status') in operations()`，而 `bind('POST','/api/status') == set()` |
| d) 调用被注释掉 / 只在字符串里出现 | **原本不会** | `CALL` 扫原文：`// api.get(...)` 与 `"api.put(...)"` 都会被当成真调用 ⇒ 尺子往松的方向错 |

## 3. 收紧（只针对 d）

新增（同一文件）：

- `strip_ts_comments(text)`：状态机识别引号后抹掉 `//` 与 `/* */`，**保持长度与偏移不变**；
- `string_spans(text)`：字符串字面量区间；
- `code_call_matches(text)`：在抹过注释的文本上跑 `CALL`，丢弃**起点落在字符串内部**的匹配；
- `extract_calls(text)`：`code_call_matches` 的 `(方法, 原始路径)` 视图。

`call_shapes()` 改用 `extract_calls`；`params_bindings()` 改用 `code_call_matches`（偏移不变，
`params:` 块的归属窗口口径原样）。

## 4. 注入反证（每条收紧一条）

### 4.1 d：把 extract_calls 注入回裸 CALL.findall

```
>       assert extract_calls(text) == [("GET", "/status")]
E       AssertionError: assert [('GET', '/gh...', '/status')] == [('GET', '/status')]
```

### 4.2 c：把 raw_matches 的方法判据注入掉（`om == method and` 删除）

```
>       assert bind("POST", "/api/status") == set()
E       AssertionError: assert {('GET', '/api/status')} == set()
```

还原后文件内容稳定，SHA256 基线（两次往返一致）：

```
9B400C32258B1DC7C614A6919501B0FE83B6FFFF958F430E7A1038E6672CCFBC
```

（第一次记录哈希时是 `apply_patch` 首次重写该文件之前的值；那次重写规范化了行尾，之后
注入/还原的字节级往返都回到上面这个稳定值。）

## 5. 测试与门禁

- 新增 `TestTheMatchingRulerHasTeethForRealDrift` 四支；`test_api_endpoint_consumption_l224.py`
  整份 **39 passed**。
- 全量 `python -m pytest -q` 连跑 **2 次**：
  - run1：**10992 passed / 2 skipped**，覆盖率 **99.33%**，EXIT=0
  - run2：**10992 passed / 2 skipped**，覆盖率 **99.33%**，EXIT=0
- `node scripts/check-docs-integrity.mjs`：失效 0，EXIT=0。

## 6. 未做 / 边界

- 没有改产品代码或后端契约；只收紧尺子并补场景。
- 没有为 a/b/c 另造注入臂：它们原本就会红，新用例把这一点钉住（b 用 monkeypatch 模拟契约删除，
  不改任何文件）。
- 未碰 `.local.keys`，未 git add/commit/push。
