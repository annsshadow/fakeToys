# 错误文案映射一致性：后端原因有没有被兜底吞掉（T526）

- 日期：2026-12-19
- 范围：`augmentor/api/**`（错误出口）与 `augmentor/web/src/services/api.ts`（前端收口）。
- 性质：**只读审计 + 注入反证**。没有确证缺口 ⇒ 没改产品代码（唯一产物是本文件）。
- 结论：**没有发现「后端 detail 存在却被兜底文案吞掉」的路径**。

## 1. 取证

### 后端错误出口（augmentor/api）

| 出口 | 位置 | 形状 |
|---|---|---|
| 写操作鉴权 | `deps.py:62` | `HTTPException(401, "缺少或无效的 X-API-Key")` |
| 路径白名单 | `deps.py:325` | `HTTPException(403, "路径超出允许的数据目录范围")` |
| 坏名字 / 空名 | `deps.py:437,441` | 400，固定中文判决 |
| 文件不存在 | `deps.py:472` | `HTTPException(404, "文件不存在")` |
| 统一分档 `to_http_error` | `deps.py:525-597` | 404 `not_found` / 400 JSON 行列号或域原文 / 400 非法组件 / **500 固定文案** |
| 边界分档 `raise_boundary_error` | `deps.py:680-688`、`:995-1003` | 同类 400/404/500 |
| 422 校验 | `main.py:423` | `{"detail": _validation_detail(exc)}`（**中文一句**） |
| 4xx 回执兜底 | `main.py:483` | `{"detail": 可编码的 exc.detail}` |
| 限流 | `middleware/rate_limit.py:198` | `{"detail": "请求过于频繁，请稍后再试"}` |
| 上传尺寸闸 | `middleware/upload_gate.py:144` | `{"detail": "上传声明 N 字节，超过 web.max_upload_bytes=…"}` |
| 写传输闸 | `middleware/write_auth_gate.py:91` | `{"detail": "未设置 AUGMENTOR_API_KEY：写操作只允许从本机…"}` |
| 状态降级 | `routes/status.py:127` | 503 的完整 payload（不是 detail 形态） |

AST 扫过 `api/` 里**全部** `HTTPException(detail=…)` 与 `JSONResponse(content=…)`：`detail` 的生产者只有
字符串字面量 / f-string / `str(exc)` / `_json_decode_detail()` / `INTERNAL_ERROR_DETAIL` / `not_found` /
`INVALID_PATH_NAME_DETAIL`，**没有 dict、没有 list、没有 None 的 detail**。

### 前端收口

- `apiErrorDetail`（`web/src/services/api.ts:265-287`）：
  - `detail` 是字符串 ⇒ 原文返回（空串才回落兜底）；
  - `detail` 是数组 ⇒ 拼每项的 `msg`（FastAPI 默认 422 形状）；
  - 其它 / 无 `response` ⇒ 兜底；
  - `status === 401` ⇒ 在文案后追加「当前标签页没有存 key / 与服务端不一致 → 去哪填」。
- `bulkErrorDetail`（`:322-330`）：超时另给「服务端可能已落盘」专文，其余同上。
- axios 实例只有**请求**拦截器（`api.ts:214`，注入 API key），**没有响应拦截器** ⇒ 后端 body 原样到达。
- 调用点：`web/src` 里 `apiErrorDetail(` / `bulkErrorDetail(` 合计 **112 处**（产品 + 测试）。

## 2. 「码 → 服务端 detail → 前端可见文案」对照

| HTTP / 档 | 服务端 detail | `apiErrorDetail` 可见文案 | 判定 |
|---|---|---|---|
| 400 域判决 | `str(exc)`（如「分割比例之和必须为 1.0，当前为 …」） | 原文 | ✅ |
| 400 坏 JSON | `数据文件不是合法 JSON（第 N 行第 M 列）` | 原文 | ✅ |
| 400 坏名字 | `路径包含非法组件` / `INVALID_PATH_NAME_DETAIL` / `<label> 不能为空` | 原文 | ✅ |
| 401 缺 key | `缺少或无效的 X-API-Key` | 原文 + 前端追加指路 | ✅（追加不改原意） |
| 403 白名单 | `路径超出允许的数据目录范围` | 原文 | ✅ |
| 403 写传输闸 | `未设置 AUGMENTOR_API_KEY：写操作只允许从本机…` | 原文 | ✅ |
| 404 | `文件不存在` / 固定 `not_found` | 原文 | ✅ |
| 413 | `上传声明 N 字节，超过 web.max_upload_bytes=…` | 原文 | ✅ |
| 422 | 自定义中文一句（`main.py:423`） | 原文 | ✅ |
| 422（框架默认形状，若出现） | `[{loc,msg,…}]` | `msg` 拼接 | ✅ |
| 429 | `请求过于频繁，请稍后再试` | 原文 | ✅ |
| 500 | `服务器内部错误，详情见服务端日志`（固定） | 原文 | ✅（内部原因刻意不回显，见 §4） |
| 503 | 完整降级 payload | 不走本函数（`getServiceStatus` 自己处理） | ✅ |

## 3. 注入反证（无产品改动，证明守卫有牙）

把 `apiErrorDetail` 的字符串分支注入成数字分支（`typeof detail === 'string'` → `'number'`，类型上仍合法）：

```
npx vitest run src/services/api.test.ts
→ Failed Tests 5
FAIL src/services/api.test.ts > 写操作鉴权（L233） > 401 的提示指到那张卡，并把两种成因一起说清
AssertionError: expected '删除失败——当前标签页里没有存 key，或存的那一份与服务端不一致：到「配…'
  to be '缺少或无效的 X-API-Key——当前标签页里没有存 key，或存的那一…'
```

即：一旦不再读字符串 detail，后端那句 `缺少或无效的 X-API-Key` 立刻被兜底 `删除失败` 吞掉——现有守卫当场红。

还原后 `web/src/services/api.ts` SHA256 与改前一致（`git status` 也显示无改动）：

```
785282A671D9D102BE454A017CC523635EF661924C6F576AB81182A60BF10957
```

## 4. 有意保留的兜底（不修，理由）

1. **无 `response`（网络断开 / 超时 / 取消）**：axios 的 message 是英文 boilerplate（`Network Error`、
   `timeout of Nms exceeded`），中文兜底更有用；超时另由 `bulkErrorDetail` 说清「服务端可能已落盘」。
2. **`checkedData` / `checkedResponse` 的契约错误**：它们抛普通 `Error`，按设计落到调用方传的
   「响应格式异常」类兜底（`api.ts:345-347` 明文写了这个取舍）。这是有意行为，不是本轮缺口。
3. **空串 detail**：后端用空串表达「没有更多可说」，兜底更有信息量。
4. **非字符串 detail**：当前**没有生产者**；若未来出现，正确修法是在 `apiErrorDetail` 加映射，
   而不是让每个页面各自解析。
5. **500 的固定文案**：后端有意不回显内部异常原文（A155①：部署路径/内部措辞不外泄），
   真正原因在服务端日志里。这是「有意保留的兜底」而不是吞掉。

## 5. 既有守卫（已覆盖，不重复造）

`web/src/services/api.test.ts:697-744` 已逐档钉住 `apiErrorDetail`：字符串 detail、数组 `msg`、
空串、对象、数字、`undefined`、字符串入参、HTML 502 响应；`:870+` 是 `bulkErrorDetail` 的超时专文。
401 的指路文案在 `:146-153`。

## 6. 门禁

| 命令（`augmentor/web`） | 结果 |
|---|---|
| `npx tsc --noEmit` | EXIT=0 |
| `npx vitest run`（全量） | EXIT=0（545 passed） |
| `npx eslint src/services/api.ts` | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

## 7. 边界与未做

- 没有改任何产品代码或测试；没有新增映射（没有确证缺口）。
- 没有改 `checkedData` 的契约错误文案策略（有意保留，见 §4）。
- 未碰 `.local.keys`，未 git add/commit/push。
