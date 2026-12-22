# generated-tests 漂移：重生成 tests_generated.rs（T893）

- 日期：2026-12-21
- 来源：t887 lint 链审计缺口①（聚合门禁 `generated-tests` 红）。
- 性质：取证 → 重生成 → 验证。未 git 操作。

## 1. 生成器与用法

- 生成器：`oa4rust/backend/scripts/generate_handler_tests.py`
  - 头注释：为每个 `pub async fn` handler 经 crate router 生成 `oneshot` 测试；读 `routes.rs` 把 handler 映射到 URL。
  - 用法：`python scripts/generate_handler_tests.py --out-dir <目录>`（检查器就是这么调的）。
  - 产物经 `rustfmt --edition 2024`（按 `rust-toolchain.toml` 解析，t234/16ad89de3）。
- 检查器：`oa4rust/backend/scripts/check_generated_tests_up_to_date.py` —— 生成到临时目录，与已提交产物逐字节比对。

## 2. 完整差异（不是只看一处）

把生成器跑到 `D:\tmp\gen_t893`（66 份产物），逐文件与已提交的 `crates/*/src/tests_generated.rs` 比对：

- **只有 1 个 crate 不同**：`processplatform_service_processing`，共 51 行差异。
- 差异只有两种形状（`unified_diff` 全文核对过）：
  1. `test_touch_urge` 由已提交的 `:1469` 附近**整段移到**生成物的 `:4002` 附近（内容逐字相同，只是顺序变了）；
  2. 末尾多一行注释 `// SKIPPED: run_timeout_tick not accessible`。
- 没有任何测试被删、被改内容、或新增测试。

## 3. 漂移来源判定

**不是手工改过 committed 文件，而是「生成器输入/代码变了、产物没重生成」。**

- 已提交 `tests_generated.rs` 最后一次更新：`4d50225b6`（t377/t383/t388 批，含「生成路由/契约夹具同步」）。
- 生成器最后一次更新：`16ad89de3`（t234：edition 2024 等）。
- `touch/urge` 路由现在仍在 `crates/processplatform_service_processing/src/routes.rs:206`，所以 `test_touch_urge` 依然合法；它只是按当前 handler 发现顺序排到了后面。
- `run_timeout_tick` 在生成器的可访问性判定里被跳过（它不在 routes.rs / 未 re-export），因此多出一行 SKIPPED 注释。

committed 文件恰好等于「旧输入 + 旧生成器」的一次输出，没有手写痕迹（否则会看到与生成物不同的自定义测试）。

## 4. 处置

把生成器的输出复制回 `crates/processplatform_service_processing/src/tests_generated.rs`（只改这一份）。

- 生成器不支持手写 include/追加段；committed 与 generated 的差异里也没有任何手写段，因此无需保留手工补充。

## 5. 验证

```
node scripts/check-warnings.mjs --only generated-tests
- oa4rust tests_generated.rs 与生成器逐字一致（O14 门禁） … PASS (13.1s)
1 项检查：1 通过 / 0 失败 / 0 跳过      exit=0
```

`cargo test`（目标 crate，见任务回执）：
`cargo test -p processplatform_service_processing --lib test_touch_urge`。测试池是惰性连接（`shared_testkit/src/testing.rs:49-58`：`pool.get().await` 才建连；本机无 PG 时该测试只做路由存在性探针，404 分支才断言响应体非空）。

结果：`test tests_generated::tests::test_touch_urge ... ok`；**1 passed / 0 failed / 303 filtered out**；
编译 21.68s。本机没有 PG 也能跑：连接池是惰性的，路由存在性探针不会真的取连接。

## 6. 边界

- 只重生成了一份额外产物；未碰 `.local.keys`，未 git add/commit/push。
- 另外两个聚合门禁红项（augmentor-web chunk 告警、oa4rust Biome 本地红）不属于本任务，未动。
