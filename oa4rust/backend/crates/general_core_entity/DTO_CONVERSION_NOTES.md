# general_core_entity 行映射审计与 DTO 收敛说明（t52）

## 选择理由

backlog（2026-12-16-002 优先队列第 5 位）估本 crate「`{application,id,name}`×5、`{dictId,id,name,value}`×5、`{createTime,creator,id,mimeType,name,size}`×4 三族可无损收敛，中风险，共 14 点」。逐处读源码确认：本 crate **全部映射来自 SeaORM `Model`（非裸 SQL `Row`）**，没有 `from_row`、没有 SELECT 投影列可收窄，也没有 `Row::get` 的 NULL 语义负担。契约因此锁定「serde 键集/JSON 形状 == 旧手写 + 值来源语义（Option→""、f64 NaN→0）」，而非 SELECT 别名/from_row 列。

按「形状稳定 × 复用≥3 × SELECT 精确」口径选出 4 个 DTO 族（实际收敛 17 处，多于 backlog 估计的 14）：

| DTO | 键集 | 处数 | 值来源 / 语义 |
|---|---|---:|---|
| `DictRow` | `{application,id,name}` | 5 | dict list/create/get/update/delete，字符串直取 |
| `DictItemRow` | `{dictId,id,name,value}` | 5 | dict_item list/create/get/update/delete，`dict_id`→`dictId` rename |
| `FileDetailRow` | `{createTime,creator,id,mimeType,name,size}` | 4 | file get/update/delete/download；`creator`/`create_time` Option→""，`size` i64→Number |
| `InvoiceDetailRow` | `{amount,createTime,creator,date,id,number,status}` | 3 | invoice get/update/delete；`amount` f64→Number（NaN→0），Option→"" |

## 已转换（1 模块 / 4 DTO / 17 处）

新建 `src/dto/mod.rs` + `src/dto/row_dto.rs`，`lib.rs` 增 `pub mod dto;` 与 4 个 DTO 的 `use`。逐处把 `Value::Object(Map::from_iter([...]))` 改为 `serde_json::to_value(DTO{...}).expect(...)`，所有值表达式原样保留（含 `unwrap_or_default()` 与 `from_f64(...).unwrap_or_else(...)`），故 JSON 字节等价、形状不变。契约测试三项：① 四族 serde 键集/键序（rename 生效）；② 17 个 handler 全部改用 DTO、无残留手写行映射；③ NULL→"" 与 NaN→0 逐字段语义（含真实 NaN 值验证）。

## 保留手写（逐条理由）

### 1. `{count, data}` ActionResult 包装 ×4

`dict_list`/`dict_item_list`/`file_list`/`invoice_list` 末尾的 `Map::from_iter([("count", Number(len)), ("data", Array(data))])` 是 `ActionResult::success` 的通用列表包装（值类型 `Number`/`Array`，与行 DTO 的字符串/f64 异构），并非行映射；本 crate 4 处形状一致但与任何现有 DTO 语义不同，保留手写。

### 2. `file_list` 行映射 ×1、`invoice_list` 行映射 ×1（复用仅 2）

键集分别为 `{id,mimeType,name,size}` 与 `{amount,date,id,number,status}`，是 FileDetailRow/InvoiceDetailRow 去掉 creator/createTime 的「列表精简形状」。两处各仅出现 1 次（list 族合计 2），若并入 Detail DTO 会向列表响应多输出 `creator`/`createTime` 两个键，**改变响应 JSON 形状**，违反禁止改形状要求；为其单独建 DTO 复用=2<3，按门槛保留手写。

### 3. `file_create` / `invoice_create` 回显 ×2（复用仅 2）

`file_create` 序列化 `{id,name,mimeType,size}`（4 键，无 creator/createTime），`invoice_create` 序列化 `{amount,date,id,number,status}`（5 键，无 creator/createTime），是 insert 后对 payload 的回显，值来自局部变量 `id`/`name`/`payload` 而非完整 Model。与 Detail DTO 键集不同（强归并会改 JSON 形状），各复用 1 次，保留手写。

## 指标

字段清单 `--check` 前后对比见任务报告；本轮改动只替换 JSON 构造方式（`Value::Object(Map::from_iter)` → `serde_json::to_value(DTO)`），不改变任何响应 JSON 形状、键名、键序或字段清单统计口径。
