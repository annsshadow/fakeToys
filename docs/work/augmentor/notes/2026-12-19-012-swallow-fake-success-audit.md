# augmentor 吞异常 / 假成功审计（t471）

- 日期：2026-12-19
- 任务：t471（承 t450 只读假成功、t445 写路径 RMW、t466 向量索引半读）
- 范围：`augmentor/api/routes/**` 的异常吞噬形态 + `augmentor/web/src` 的静默成功路径

## 1. 判据

一个吞异常点是**合理降级**还是**假成功**，看三件事：
有注释说明为什么可以降级、有日志或响应里的显式信号、前端有明确提示。
三者都没有（尤其是「捕获后返回默认空值、不留错误痕迹」）才是缺陷。

## 2. 后端：`api/routes/**` 的非抛出 except

扫描方法：AST 遍历全部 `ExceptHandler`，去掉函数体里有 `raise` 的（那是正确传播），
再看剩下的 5 处。

| 位置 | 形态 | 判定 |
|---|---|---|
| `augment.py:205` | `except Exception: logger.exception(...)` | **合理**：后台任务里「报告缓存写入失败」，已大声记日志，不影响任务输出 |
| `data.py:357` | `except (ValueError, UnicodeDecodeError): return False` | **合理**：`_table_input_lies` 的契约就是「能解析成 JSON 才算表格输入撒谎」，解析失败返回 False 是语义本身 |
| `data.py:653` | `except (OSError, ValueError): public[name] = Path(raw).name` | **合理**：图表路径不在产物目录下时退回文件名，是兜底展示而不是吞掉失败 |
| `metrics.py:46` | `except Exception: return {}` | **合理（已判）**：`_process_stats` 取不到管道时省略进程指标，但 `/metrics` 正文仍输出 `augmentor_metrics_pipeline_available 0` 这一显式信号，且有既有用例 `test_pipeline_unavailable_reports_zero` 钉住 |
| `status.py:110` | `except Exception as e: logger.warning(...)` + 降级回执 | **合理**：日志 + 响应里明确的降级字段 |

结论：后端**没有**新增需要修的真缺陷。

## 3. 前端：`augmentor/web/src` 的静默路径

扫描方法：括号配对解析所有 `catch {}` 块，再看 `.catch(...)` 链与 `console.*`：
只要块里没有任何用户可见反馈（`message.error/warning`、`notification.error`、`setError`、`alert`、`throw`），
就列为候选。

| 位置 | 形态 | 判定 |
|---|---|---|
| `components/ExportDialog.tsx:85` | `catch { return }` | **合理**：antd 表单校验失败已把字段级错误画在 Form.Item 上（注释说明） |
| `pages/Augmentation.tsx:156` | 轮询刷新失败，注释说明「不影响进度展示」 | **合理**：下一次轮询自会重试 |
| `pages/Augmentation.tsx:167` | 断点 404，注释说明运行中继续等、否则收表 | **合理**：404 在这条链上是预期状态 |
| `pages/Versions.tsx:138` | 辅助信息失败，`setCurrentVersionId(null)` | **合理**：注释说明删除时后端仍会给出「不能删除当前版本」 |
| `components/AugmentForm.tsx:67` | 轮询 `.catch(() => undefined)` | **合理**：轮询失败下一跳重试 |
| `pages/DataManagement.tsx:490` | 配置读取失败 ⇒ 默认「不拦」 | **合理**：注释说明只有明确读到 false 才禁用，后端仍会判 |
| `pages/System.tsx:283` | `setDataFiles([])` + `message.error(...)` | **合理**：有可见提示 |
| **`pages/Settings.tsx:125`** | **`catch { console.error('加载文件列表失败') }`** | **真缺陷**：只往控制台打一句。运营看不到控制台，于是「文件列表加载失败」与「本来就没有可推荐的数据」在界面上无法区分 |

## 4. 真缺陷与修复（Settings 页）

`pages/Settings.tsx` 的 `loadFiles`：

```ts
// 旧
} catch {
  // 只影响「按数据推荐配置」这一张卡：配置表单本身走的是 loadConfig，不受牵连
  console.error('加载文件列表失败')
}
// 新
} catch (err) {
  // 只影响推荐卡（配置表单走 loadConfig）；但不能只 console：运营看不到控制台。
  message.warning(apiErrorDetail(err, '文件列表加载失败，暂无法按数据推荐配置'))
}
```

改动是**行数中性**的（4 行换 4 行），避免让 `web/src/pages/Settings.tsx:<行号>` 类引用漂移。

### RED 原文（旧代码）

```
 ❯ src/pages/Settings.test.tsx (19 tests | 1 failed | 18 skipped) 60741ms
     × 文件列表加载失败：给出可见提示，而不是只往控制台打一句
AssertionError: expected '模型配置默认模型ernie增强配置…' to contain '文件列表加载失败，暂无法按数据推荐配置'
```

### GREEN

```
 ✓ src/pages/Settings.test.tsx (19 tests | 18 skipped) 595ms
     ✓ 文件列表加载失败：给出可见提示，而不是只往控制台打一句 593ms
```

### 注入反证

把 `message.warning(...)` 换回 `console.error(...)`：同一条用例再次红
（`AssertionError: expected ... to contain '文件列表加载失败，暂无法按数据推荐配置'`，1 failed / 18 skipped）。
还原后 `restored_sha256=C308DB53C82DC9D0152FF4DBD57B5312B604320C973C57209DE380B3EE9CE836 matches_original=True`。

## 5. 我自己的一个错误（如实记）

新用例第一版用了 `mockRejectedValue`（非 Once），把「文件列表失败」泄漏给后面的
「推荐失败时专属文案出声」用例，造成一次假红。改成 `mockRejectedValueOnce` 后 19 条全过。

## 6. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cd augmentor && python -m pytest -q` | 0：**10979 passed, 2 skipped**（750 s），覆盖率 **99.34%** ≥ 99% |
| `cd augmentor/web && npx vitest run` | 0：43 files / 529 tests passed |
| `node scripts/check-docs-integrity.mjs` | 0 |

两条 skip 是既有环境/格式限制（config 导出无开关、上传上限缺真实数据集）。

## 7. 未修 / 限制

- `metrics.py` 的降级保留：有显式指标信号与既有测试，加日志属锦上添花，本轮按「不为改而改」不动。
- 静态扫描只看 `except` / `catch` 显式形态；把异常转成 `None` 再继续的写法（如 `x or {}`）不在本轮判据内。
- 未在浏览器里实点页面。
