# 2026-12-22 t142 秘密 A 批安全占位符化（文档/夹具 IP 与 .local 主机）

- 来源任务：t142（依据 t134 预案 A 批）；执行：sec-doc-audit（attempt e229e047）。
- 原则：只提交占位符/示例值；未触碰任何凭据/令牌行、私钥、部署配置、项目名/.cn 主机、B 批。
- 方法：HEAD 全树按 IP 正则定位；逐文件只替换 IP 字面量（或 `.local` 主机名），其余文本零改动；所有输出打码。
- 映射：同文件内按首次出现顺序映射到 TEST-NET-1 `192.0.2.x`（超过 254 条才用 `198.51.100.x`）；`.local` → `example.test`。

## 替换表（旧值打码；次数）

| 文件 | 旧 → 新 | 次数 |
|---|---|---|
| docs/work/oa4rust/notes/2026-12-20-139-r508-log-empty-columns-behavior.md | `10.*.*.9` → `192.0.2.1` | 1 |
| augmentor/tests/integration/test_request_timeout_knob_l71.py:269 | `10.*.*.1` → `192.0.2.1` | 1 |
| augmentor/tests/unit/test_vuln_audit_l277.py:70,116 | `10.*.*.5` → `192.0.2.1` | 2 |
| oa4rust/mobile/src/services/shape.test.ts:41,180,181 | `o2.local` → `example.test` | 3 |
| laiyipao/admin/tests/ContentView.test.ts:1132,1142,1154,1163 | `10.*.*.1` → `192.0.2.1` | 4 |
| laiyipao/server/internal/httpapi/handlers_admin_e2e_test.go:590 | `10.*.*.1` → `192.0.2.1` | 1 |
| laiyipao/server/internal/httpapi/routes_admin_audit_logs_filter_e2e_test.go | `10.*.*.1/.2/.3/.9` → `192.0.2.1/.2/.3/.4` | 7 |
| laiyipao/server/internal/service/admin_audit_logs_filter_test.go | `10.*.*.1/.2/.3/.10/.9` → `192.0.2.1/.2/.3/.4/.5` | 12 |
| laiyipao/server/internal/service/admin_ban_missing_user_test.go:26 | `10.*.*.7` → `192.0.2.1` | 1 |
| laiyipao/server/internal/service/admin_rebuild_level_waves_test.go | `10.*.*.7` → `192.0.2.1` | 2 |
| laiyipao/server/internal/service/admin_service_test.go | `10.*.*.1` → `192.0.2.1` | 3 |
| laiyipao/server/internal/service/audit_before_after_r75_test.go | `10.*.*.7` → `192.0.2.1` | 7 |
| laiyipao/server/internal/service/audit_honesty_test.go | `10.*.*.1` → `192.0.2.1` | 3 |
| laiyipao/server/internal/service/audit_r74_test.go | `10.*.*.9` → `192.0.2.1` | 2 |
| laiyipao/server/internal/service/error_branches_test.go:268 | `10.*.*.1` → `192.0.2.1` | 1 |

同步断言：`admin_audit_logs_filter_test.go` 的前缀用例由 `10.0.0.` 改为 `192.0.2.`（否则种子换成 TEST-NET 后该断言恒真、失去意义）；同文件注释与错误文案随替换同步。

## 排除项（未改，需负责人/用户决定）

- docs/work/oa4rust/notes/2026-12-22-t102-inbox-cursor-hard-delete.md:14 与 2026-12-22-t96-inbox-cursor-paging.md:24：DATABASE_URL 行含被环境令牌化的疑似凭据值，按「严格排除真实凭据行」不动。
- oa4rust/backend/crates/shared_http/src/netguard.rs：私网网段是 SSRF 守卫自身的测试对象，改值会改变语义 ⇒ 保留。
- oa4rust/backend 其他测试夹具与 oa4rust/mobile/src/services/index.test.ts：A2 按 captain 指令仅覆盖 augmentor/laiyipao。
- bpmn 系列 `.local` 主机（oa4rust/frontend/...）：A3 仅点名 shape.test.ts。
- 项目名主机（docs/work/oa4rust/notes/2026-12-21-t995-bpmn-ui.md）、.cn 主机（docs/work/cross/research/2026-12-14-next-evolution/02-ecosystem-signals.md）、私钥历史、B 批：未动。

## 验证

- augmentor：`python -m pytest tests/unit/test_vuln_audit_l277.py tests/integration/test_request_timeout_knob_l71.py -q --no-cov` → 71 passed（带覆盖率门禁时仅因子集覆盖率 26.6% < 99% 而失败，非用例失败）。
- oa4rust mobile：`pnpm exec vitest run src/services/shape.test.ts` → 15 passed。
- laiyipao admin：`pnpm exec vitest run tests/ContentView.test.ts` → 76 passed。
- laiyipao server：`go vet ./internal/service/ ./internal/httpapi/` 与 `go build ./...` → exit 0；`go test` 需本机 PostgreSQL（127.0.0.1:5432 未运行）⇒ 本环境无法执行，待有库环境复跑。

## 提交分组（git commit --only，避免带入他人未提交改动）

- docs：本台账 + 139 note
- oa4rust：shape.test.ts
- laiyipao：11 个测试文件
- augmentor：2 个测试文件
