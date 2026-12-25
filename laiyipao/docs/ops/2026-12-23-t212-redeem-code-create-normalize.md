# t212 F3-1：建码侧兑换码规范化与长度上限

- 元数据补录（t267）：任务 t212 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（§5 结果有数据，无 verdict）

## 1. 任务

t208 低危遗留 F3-1：后台建码不 trim、不限长，建出的码永远兑换不到。

- 范围：`laiyipao/server` 后台建码路径（service `AdminCreateRedeemCode`、handler `adminCreateRedeemCode`）。
- 要求：① 建码与兑换侧同一规范化函数，拒绝空码/超 64 字符/纯空白；
  ② 不合法输入明确 400，不静默截断或改写；③ RED 测试先复现；④ 定向测试 + gofmt/vet，提交限 `laiyipao/`。

## 2. 依据（修前事实）

- 兑换入口 `normalizeRedeemCode`（httpapi/redeem_code.go）去首尾空白后再精确匹配：
  `Redeem` 的 SQL 是 `WHERE code = $1`（service/economy.go:795）。
- 建码侧 handler 只判 `body.Code == ""`，`"   "` 与 65 字符码都能落库；
  `AdminCreateRedeemCode` 原样 INSERT，无长度上限。
- 后果：`"  ABC  "` 落库后玩家无论怎么输入都匹配不到；65 字符码被兑换入口直接 400。
  两种码都永远兑换不到，而运营在列表里看得见它们。

## 3. 改动

- `internal/domain/redeem_code.go`（新）：`MaxRedeemCodeLen=64`、`ErrRedeemCodeEmpty`、
  `ErrRedeemCodeTooLong`、`NormalizeRedeemCode`（去首尾空白；空→错；>64 字符→错；
  大小写与中间空白不动，与既有兑换语义一致，避免把既有码判成不可兑换）。
  规则放 domain：service 与 httpapi 都要用，且 httpapi 依赖 service，不能反向引用。
- `internal/httpapi/redeem_code.go`：`MaxRedeemCodeLen` 改为 `domain.MaxRedeemCodeLen`；
  `normalizeRedeemCode` 委托 domain 规则，只负责翻成 400/bad_input 文案（错误文案不变）。
- `internal/httpapi/handlers_admin.go`：建码 handler 改用同一 `normalizeRedeemCode`，
  拒绝后不再调用 service；奖励为空单独 400。
- `internal/service/adminapi.go`：`AdminCreateRedeemCode` 入口再规范化一次（防御非 HTTP
  调用方），失败包成 `ErrBadInput`（→400）；唯一冲突提示使用规范化后的码。

## 4. 验证

- RED（修前，真实 PG16 + laiyipao_e2e）：
  `落库码 = "  F31-7365500  "，期望 "F31-7365500"`；玩家兑换规范化码 → 400；
  80 字符码 → 200；纯空白码 → 200。
- GREEN（修后）：
  - `go test ./internal/httpapi/ -run 'TestNormalizeRedeemCode|TestRedeemCodeNormalizedAtCreateEndToEnd|TestRedeemCodeExpiresAtEndToEnd'` → PASS。
  - `go test ./internal/service/ -run 'Redeem'` → ok（71s）。
  - `go test ./internal/domain/` → ok（13s）。
  - `go build ./...`、`go vet ./internal/{domain,httpapi,service}/`、`gofmt -l` → 干净。
- 已知的既有失败（与本改动无关，已用 stash 复原验证修前同样失败）：
  `TestE2ERedeemAndDiagnose` 的「重复兑换应 403，实际 429」—— redeem 每 IP 每分钟上限 5，
  该用例在分钟内发了第 6 次兑换请求。

## 5. 结果

建码即规范化：首尾空白去除后落库，与玩家输入一致；纯空白与超长码在源头 400。
已落库的既有不合法码不被改写（本改动不更新 code 列）。

## 6. 提交与遗留

- 源码 / 测试 / 台账分组提交（hash 见任务回报）。
- 遗留：`AdminUpdateRedeemCode` 不修改 code，故「改码」路径无此问题；
  既有库里带空白的历史码仍不可兑换，需要运营人工处理（可后续加一个只读诊断）。
