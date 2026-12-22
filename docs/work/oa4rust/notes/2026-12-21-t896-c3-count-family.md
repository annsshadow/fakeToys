# C3 收敛 ["count"] 族 3 处（t896）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 范围：`crates/processplatform_assemble_surface/src/touch.rs`（3 处 handler 替换）+ 本 note。
- DTO 复用：`dto/count_row.rs` 的 `CountRow { count: i64 }`（此前已建，已有契约测试）。

## 1. 取证

touch.rs 三处（:20-25、:40-45、:60-65）逐字相同，都是响应生产者：

```rust
Ok(Json(ActionResult::success(Value::Object(
    serde_json::Map::from_iter([(
        "count".to_string(),
        Value::Number(serde_json::Number::from(count as i64)),
    )]),
))))
```

`count` 来自 `client.execute(UPDATE ...)` 的受影响行数 —— **没有 Row**，所以不调用 `from_row`（`CountRow::from_row` 留给有行来源的调用方）。NULL 语义：受影响行数是整数，不可能为 NULL。

## 2. 替换

```rust
let data = serde_json::to_value(crate::dto::count_row::CountRow { count: count as i64 })
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
Ok(Json(ActionResult::success(data)))
```

响应 JSON 逐键不变（`{"count": <同一个整数>}`）。字面量构造是刻意的：t885 的字面量计键口径让快照里的 count 键保持可见。

## 3. 快照

三份 `--check` 全部 OK 且**零漂移**：surface `handlers=685, serialized_keys=81, unbacked=97`；cms `277/131/238`；mcp `4/12/26`。

## 4. 注入反证（未执行，环境原因）

计划：给 `CountRow::count` 加 `#[serde(rename = "cnt")]` → 其契约测试（键必须恰好是 count）精确红。

实际：容器 `rust:1.100-bookworm` 起不来测试 —— rustup 尝试同步 1.100.1 通道时网络失败：

```
error: could not download file from 'https://static.rust-lang.org/dist/channel-rust-1.100.1.toml.sha256' ...
  tls handshake eof
```

本机 Windows 又因 printpdf 的 GNU ld export ordinal 上限无法链接 surface 测试二进制。注入已按备份还原（SHA256 一致），但**测试没有跑过**，因此不冒充 RED。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| `cargo fmt --check` | 0 |
| `cargo check -p processplatform_assemble_surface --all-targets` | 0（测试目标可编译） |
| 目标 crate 测试（容器） | 未执行（网络不可用，见 §4） |
| 三份 snapshot `--check` | 0 / 0 / 0（零漂移） |
| `node scripts/check-docs-integrity.mjs` | 0 |
