# t162 统一 .local 占位主机：laiyipao

- 元数据补录（t267）：任务 t162 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（原台账未给 PASS/FAIL）

## 改动
- `laiyipao/server/internal/httpapi/testreq_host_test.go:23`：`req.Host = "test.local"` → `req.Host = "example.test"`（1 行）。
- 全局检索（`git grep -n 'test\.local'`）：改前仅此 1 处，改后 0 处；无其他同值引用或断言。

## 依据
- t157 分类：该 `.local` 是测试请求的 Host 夹具，不是真实服务；按占位域约定统一为 `example.test`（与 t162 另一处 oa4rust 演练配置一致）。
- 不改 `.local.keys` 路径模式、方法名或其他内容（本文件不涉及）。

## 验证
- `go vet ./internal/httpapi/`（laiyipao/server）→ EXIT 0。
- `go test ./internal/httpapi/ -count=1` → 本机无 PostgreSQL（127.0.0.1:5432 拒连），失败项全部为「建一次性库失败」，无其他类型失败；按任务约定声明跳过，待有库环境复跑。
- 静态依据：`testReq` 只为满足 fasthttp 对 Host 头的必填校验，包内没有任何测试断言 Host 的具体值（全局检索确认）。

## 结果
- 单行改动；行为等价（Host 值只需非空）。

## 遗留风险
- 运行测试未能在本机完成（无 PostgreSQL），只由 `go vet` 与静态检索背书。
