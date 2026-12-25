# t162 统一 .local 占位主机：oa4rust 演练 nginx 配置

- 元数据补录（t267）：任务 t162 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（原台账未给 PASS/FAIL）

## 改动
- `oa4rust/backend/deploy/nginx-auth-routes-rust-drill.conf:7`：`server_name oa.local;` → `server_name example.test;`（1 行）。
- 全局检索（`git grep -n 'oa\.local'`）：改前仅此 1 处，改后 0 处；无其他同值引用或断言。

## 依据
- t157 分类：该 `.local` 是演练配置里的占位 server_name，不是真实服务；统一为 `example.test`。
- 不改其他指令、端口、上游或 `.local.keys` 路径模式。

## 验证
- 引用检查：该文件只被 `docs/projects/oa4rust/05-环境.md:103`（历史归档说明）、`docs/work/cross/ops/2026-11-08-009-realize-runbook.md:238`、`docs/work/cross/ops/2026-12-15-003-deploy-channel-recon.md:53`、`oa4rust/backend/docs/ops/auth-rollback-drill-2026-09-10.md:40` 与同名 manifest 引用；`auth-rollback-drill.sh` / `toggle_module.sh` 不读取 `server_name`，无测试断言该值。
- `nginx -t` 未跑：本机无 nginx 二进制（历史验证在 docker `nginx:1.27-alpine` 内进行，本轮未起容器）。

## 结果
- 单行改动，配置语义不变（server_name 仅用于虚拟主机匹配）。

## 遗留风险
- `oa4rust/backend/docs/ops/auth-rollback-drill-2026-09-10.manifest.sha256:6` 记录的是 2026-09-10 演练时该文件的快照 SHA-256（`1385d668...`）；本次改动后不再匹配。为保留历史证据未重写清单，如需校验现行文件须重新生成清单（未做）。
- nginx 语法未在本机验证。
