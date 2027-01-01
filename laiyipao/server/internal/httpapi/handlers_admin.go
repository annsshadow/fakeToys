// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"bytes"
	"math"
	"net"
	"strconv"
	"strings"
	"time"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/domain"
	"github.com/laiyipao/server/internal/httpapi/httperr"
	"github.com/laiyipao/server/internal/service"
)

// parseAdminPathID 解析管理端路径里的正整数 id，并在收窄成 int 之前做范围校验。
//
// # 为什么只判 id < 1 不够（CodeQL: Incorrect conversion between integer types）
//
// service 层收的是 `int`：32 位平台上它只有 32 位，`int(id)` 对 2^31 会截断成
// 负数或另一个数，可能命中别的记录。即便在 64 位平台上，越界 id 也会以
// 「pgx 无法把 2147483648 编码成 int4」的形式变成 500（兑换码主键是 int4），
// 而它本质上是**输入非法**，应当是 400：
//
//	PUT /api/v1/admin/redeem-codes/2147483648/enabled
//	→ 500 unable to encode 2147483648 into binary format for int4
//
// 上界取 math.MaxInt32 而不是 math.MaxInt：这个上界在 32/64 位平台上都一样，
// 同一份请求因此在任何架构上得到同一个回答（400）。
func parseAdminPathID(raw, what string) (int, error) {
	id, err := strconv.ParseInt(raw, 10, 64)
	if err != nil || id < 1 || id > math.MaxInt32 {
		return 0, httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, what+" ID 非法")
	}
	return int(id), nil
}

// --- 防线（I-5） ---

func (s *Server) listDefenses(c fiber.Ctx) error {
	uid := userIDFrom(c)
	mine, candidates, err := s.Svc.ListDefenses(c.RequestCtx(), uid)
	if err != nil {
		return err
	}
	used, remaining, err := s.Svc.DailyChallengeAttempts(c.RequestCtx(), uid)
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{
		"mine":                     mine,
		"candidates":               candidates,
		"attempt_limit":            service.DefenseAttemptLimit,
		"stolen_limit":             service.DefenseStolenLimit,
		"attempts_used_today":      used,
		"attempts_remaining_today": remaining,
	})
}

func (s *Server) saveDefense(c fiber.Ctx) error {
	var in service.SaveDefenseInput
	if err := c.Bind().Body(&in); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	view, err := s.Svc.SaveDefense(c.RequestCtx(), userIDFrom(c), in)
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"defense": view})
}

// deleteMyDefense 删除当前玩家的防线（2026-10-31 实质优化第 32 轮）。
func (s *Server) deleteMyDefense(c fiber.Ctx) error {
	if err := s.Svc.DeleteMyDefense(c.RequestCtx(), userIDFrom(c)); err != nil {
		return err
	}
	return c.JSON(fiber.Map{"ok": true})
}

func (s *Server) challengeDefense(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "defense id 非法")
	}
	var in service.ChallengeInput
	if err := c.Bind().Body(&in); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	res, err := s.Svc.ChallengeDefense(c.RequestCtx(), userIDFrom(c), id, in)
	if err != nil {
		return err
	}
	return c.JSON(res)
}

// --- 管理端 ---

func (s *Server) adminLogin(c fiber.Ctx) error {
	var body struct {
		Username string `json:"username"`
		Password string `json:"password"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	tp, err := s.Svc.AdminLogin(c.RequestCtx(), body.Username, body.Password)
	if err != nil {
		return err
	}
	return c.JSON(service.AdminLoginResp{
		AccessToken: tp.AccessToken,
		ExpiresAt:   tp.ExpiresAt,
		Admin:       tp.Admin,
	})
}

// adminLogout 吊销当前管理员的全部后台会话。
//
// 刻意**不挂** requireWritable：登出是会话生命周期动作，不是数据写，
// readonly 账号同样（也许更应该）能立刻切断自己手上的凭证。
// readonly_guard_test.go 的 AST 守卫把它列为**带注释的豁免**，
// 豁免理由与这条注释是同一份 —— 两侧任何一方改了，另一方的测试会红。
func (s *Server) adminLogout(c fiber.Ctx) error {
	n, err := s.Svc.AdminLogout(c.RequestCtx(), adminIDFrom(c))
	if err != nil {
		return err
	}
	s.Svc.Audit(c.RequestCtx(), adminIDFrom(c), "logout", "", c.IP(),
		fiber.Map{"revoked_sessions": n})
	return c.JSON(fiber.Map{"revoked_sessions": n})
}

func (s *Server) adminMe(c fiber.Ctx) error {
	a, err := s.Svc.AdminMe(c.RequestCtx(), adminIDFrom(c))
	if err != nil {
		return err
	}
	return c.JSON(service.AdminMeResp{Admin: a})
}

// R18 反应伤害贡献聚合（辅助分析；次数权威仍看 dashboard）。
func (s *Server) adminReactionDamageImpact(c fiber.Ctx) error {
	res, err := s.Svc.AdminReactionDamageImpact(c.RequestCtx())
	if err != nil {
		return err
	}
	return c.JSON(res)
}

func (s *Server) adminDashboard(c fiber.Ctx) error {
	d, err := s.Svc.AdminDashboard(c.RequestCtx())
	if err != nil {
		return err
	}
	// 零战报时漏斗是 nil slice → JSON null；生成的 TS 类型声明是非 null
	// 数组，前端看板按 .slice() 消费会整页崩。与其它 admin 列表 handler
	// 一样在响应边界归一（不改聚合口径/业务语义）。
	return c.JSON(service.NormalizeNilSlices(d))
}

func (s *Server) adminLevels(c fiber.Ctx) error {
	// 第 111 轮：筛选参数必须传到 service（修前这里一个都不收，UI 的
	// 章节下拉与关键字搜索发了也白发，永远回全量）。
	chapter, err := queryInt(c, "chapter", 0)
	if err != nil {
		return err
	}
	keyword := c.Query("keyword")
	// ⚠️ 2026-10-21（P3-4）：分页参数。
	// t956：limit 由 service 统一夹取（缺省 50、上限 200），offset 始终生效。
	// 前端需要全量时显式传 limit=200（关卡总数 ~100）。
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	items, total, err := s.Svc.AdminListLevels(c.RequestCtx(), chapter, keyword, limit, offset)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(service.AdminLevelsResp{Items: items, Total: total}))
}

func (s *Server) adminLevelWaves(c fiber.Ctx) error {
	id, err := parseAdminPathID(c.Params("id"), "关卡")
	if err != nil {
		return err
	}
	waves, err := s.Svc.AdminLevelWaves(c.RequestCtx(), id)
	if err != nil {
		return err
	}
	return c.JSON(service.AdminWavesResp{Waves: waves})
}

// adminUpdateLevelWaves 整关替换某关的波次编排。
//
// 与 adminUpdateLevel 同一套 id 校验与审计口径：body 解析失败是 400
// CodeBadJSON，业务校验失败由 service 的 ErrBadInput 统一折成 400。
func (s *Server) adminUpdateLevelWaves(c fiber.Ctx) error {
	id, err := strconv.Atoi(c.Params("id"))
	if err != nil || id < 1 || id > 100 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "level id 非法")
	}
	var req service.AdminUpdateWavesReq
	if err := c.Bind().Body(&req); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	waves, err := s.Svc.AdminUpdateLevelWaves(c.RequestCtx(), id, req.Waves,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(service.AdminWavesResp{Waves: waves})
}

// adminRebuildLevelWaves 用生成器重建单关波次。
//
// id 只校验「是正整数」：关卡不存在由 service 返回 ErrNotFound，
// 统一折成 404（与 GET waves 同口径），而不是在这里报 400 掩盖真实原因。
func (s *Server) adminRebuildLevelWaves(c fiber.Ctx) error {
	id, err := strconv.Atoi(c.Params("id"))
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "level id 非法")
	}
	waves, err := s.Svc.AdminRebuildLevelWaves(c.RequestCtx(), id,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(service.AdminWavesResp{Waves: waves})
}

func (s *Server) adminUpdateLevel(c fiber.Ctx) error {
	id, err := strconv.Atoi(c.Params("id"))
	if err != nil || id < 1 || id > 100 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "level id 非法")
	}
	var patch map[string]any
	if err := c.Bind().Body(&patch); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	lvl, err := s.Svc.AdminUpdateLevel(c.RequestCtx(), id, patch,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(service.AdminLevelResp{Level: lvl})
}

// adminRegenerateLevels 用生成器重建全部关卡。
//
// ⚠️ 2026-10-21（P3-6）：现在需要**显式确认口令**。
//
// 为什么：这是**最重的写操作** —— 一次调用重建全部 100 关，
// 覆盖运营手工调过的所有值（血量/波次/星级门槛/地形…）。
//
// 此前它**无任何服务端护栏**：UI 有 `ElMessageBox.confirm`，
// 但那只是前端的提示 —— 任何人拿一枚管理员令牌直接打这个端点，
// 就能把 100 关全部重置，而且**不可回滚**（没有版本表、没有快照）。
//
// 所以：请求体里必须带 `confirm: "regenerate"`，否则 400。
// 一次手滑（或者一个脚本误调）不该重置整张表。
func (s *Server) adminRegenerateLevels(c fiber.Ctx) error {
	var body struct {
		// Confirm 必须是 "regenerate" —— 显式确认。
		Confirm string `json:"confirm"`
	}
	// 空 body 也允许（老客户端没带这个字段）—— 但那样就必须拒绝。
	// 这里刻意**要求**带：破坏性操作的确认口令不该有「兼容旧客户端」的例外。
	if len(bytes.TrimSpace(c.Body())) > 0 {
		if err := c.Bind().Body(&body); err != nil {
			return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
		}
	}
	if body.Confirm != "regenerate" {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
			"重建全部 100 关需要显式确认：请求体里带 confirm: \"regenerate\"")
	}
	n, err := s.Svc.AdminRegenerateLevels(c.RequestCtx(),
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(service.AdminRegenerateResp{Generated: n})
}

func (s *Server) adminSkills(c fiber.Ctx) error {
	data, err := s.Svc.AdminSkills(c.RequestCtx())
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(data))
}

func (s *Server) adminUpdateSkill(c fiber.Ctx) error {
	id, err := parseAdminPathID(c.Params("id"), "技能")
	if err != nil {
		return err
	}
	var patch map[string]any
	if err := c.Bind().Body(&patch); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	skill, err := s.Svc.AdminUpdateSkill(c.RequestCtx(), id, patch,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	// 第 120 轮：回读行作为响应（后台契约 { skill: AdminSkill }），
	// 不再整个重列 adminSkills（那样 res.skill 恒 undefined，
	// 后台改完技能表行停旧值却弹「已保存」）。
	return c.JSON(service.AdminSkillResp{Skill: skill})
}

func (s *Server) adminEquipment(c fiber.Ctx) error {
	data, err := s.Svc.AdminEquipment(c.RequestCtx())
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(data))
}

// adminReactions 返回反应表（key + 中文名 + 各档数值）。
//
// ## 为什么要单独开一个端点，而不是让后台去拉 /api/v1/config
//
// `ReactionSpec.Name` 的注释本来就写着「反应的中文名，后台系统/运营看板要用」——
// 也就是说**服务端本来就打算把名字下发给运营**。
//
// 而后台的看板（DashboardView）之前是自己硬编码了一张
// `REACTION_LABEL: Record<string,string>`。
// 那张表当前**恰好是全的**（7 个反应常量对 7 个条目），所以看不出问题；
// 但它是**纯重复**：名字的真源在 `domain/elements.go` 的常量旁边，
// 复制一份就多一个「两处可能不同步」的面。
//
// 有人加第 8 个反应而忘了改那张表时，后果不是报错，而是
// 图表上悄悄出现一个英文 key（`REACTION_LABEL[x] || x` 的兜底）。
//
// 为什么不复用 `/api/v1/config`：那个响应实测 **167,124 字节**
// （其中 `levels` 占 74%），而且每次请求都要 `GenerateAllLevels()` 重算 100 关。
// 为了拿 7 个名字去生成 100 关关卡数据，不划算。
//
// 返回**对象**而不是裸数组，理由有两个：
//  1. 符合 admin 其余端点的约定（`{items,total}` / `{equipment,gems,skins}`），
//     以后要加分页或元数据也不必改响应形状；
//  2. 裸数组在多数 HTTP 客户端的解码助手（`map[string]any`）里会直接失败 ——
//     这是实测踩到的，不是理论顾虑。
func (s *Server) adminReactions(c fiber.Ctx) error {
	return c.JSON(service.AdminReactionsResp{Reactions: domain.AllReactionSpecs()})
}

func (s *Server) adminUsers(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	// 注册日期范围（2026-10-31 新一轮第 15 轮）：可选。
	// 2026-11-02 第 10 轮：成对解析并拒绝反转；date_to 日期格式含当天整天。
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	// 游客/账号筛选（2026-11-01 新一轮第 37 轮）：三态。
	var isGuest *bool
	switch c.Query("is_guest", "") {
	case "1", "true":
		v := true
		isGuest = &v
	case "0", "false":
		v := false
		isGuest = &v
	}
	// 最后登录时间范围（2026-11-01 新一轮第 46 轮）：可选。
	lastLoginFrom, lastLoginTo, err := queryTimeRange(c, "last_login_from", "last_login_to")
	if err != nil {
		return err
	}
	// 需核查筛选（2026-11-01 新一轮第 60 轮）：三态。
	// 判据与前端列表的 suspicious 标记一致（power>5000 且最高关<=1）。
	var suspicious *bool
	switch c.Query("suspicious", "") {
	case "1", "true":
		v := true
		suspicious = &v
	case "0", "false":
		v := false
		suspicious = &v
	}
	// R77：keyset 游标（上一页末行 id）。cursor>0 时忽略 offset；
	// 深页从数百 ms 的磁盘排序降到 ~1ms 索引范围扫描（见 service 注释）。
	cursor, err := queryInt(c, "cursor", 0)
	if err != nil {
		return err
	}
	page, err := s.Svc.AdminListUsersPage(c.RequestCtx(), c.Query("keyword", ""), limit, offset, dateFrom, dateTo, isGuest, lastLoginFrom, lastLoginTo, suspicious, int64(cursor))
	if err != nil {
		return err
	}
	items, total := page.Items, page.Total
	// R131 审计 G1：是否还有下一页由**查询实际多返回的那一行**决定，
	// 不能用 `len(items) == limit` 猜 —— 服务端会把 limit 夹到 200，
	// 请求 limit=201/500/0/-1 时那个比较永远为假，next_cursor 恒空，尾部用户翻不到。
	var next int64
	if page.HasMore && len(items) > 0 {
		next = items[len(items)-1].ID
	}
	return c.JSON(service.NormalizeNilSlices(service.AdminUsersResp{Items: items, Total: total, NextCursor: next}))
}

// adminExportUsers 导出用户列表为 CSV（2026-10-30 实质优化第 12 轮）。
//
// 读操作，readonly 角色可访问（导出不改变任何数据）。
// 过滤条件与 `GET /admin/users` 一致（keyword 模糊搜昵称 + 注册日期范围）。
func (s *Server) adminExportUsers(c fiber.Ctx) error {
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	// 最后登录时间范围（2026-11-01 新一轮第 46 轮）：与列表同口径。
	lastLoginFrom, lastLoginTo, err := queryTimeRange(c, "last_login_from", "last_login_to")
	if err != nil {
		return err
	}
	// 游客/账号筛选（2026-11-03 R29）：此前列表有、导出漏，运营筛完游客
	// 再导出会拿到全部账号（口径不一致）。
	var isGuest *bool
	switch c.Query("is_guest", "") {
	case "1", "true":
		v := true
		isGuest = &v
	case "0", "false":
		v := false
		isGuest = &v
	}
	// 需核查筛选（2026-11-01 新一轮第 60 轮）：与列表同口径。
	var suspicious *bool
	switch c.Query("suspicious", "") {
	case "1", "true":
		v := true
		suspicious = &v
	case "0", "false":
		v := false
		suspicious = &v
	}
	data, err := s.Svc.AdminExportUsers(c.RequestCtx(), c.Query("keyword", ""), dateFrom, dateTo, isGuest, lastLoginFrom, lastLoginTo, suspicious)
	if err != nil {
		return err
	}
	c.Set("Content-Type", "text/csv; charset=utf-8")
	c.Set("Content-Disposition", `attachment; filename="users.csv"`)
	return c.Send(data)
}

// adminUserDetail 返回一个玩家的详情（构筑、钱包、最近战报、验真明细）。
//
// ⚠️ 2026-10-21（P5-7）：此前后台**只能看到用户列表的一行**，
// 运营要回答「他最近打了什么 / 钱去哪了 / 构筑是什么」只能去别处拼 URL。
//
// 一个**不能看的玩家详情**比没有这个功能更糟：它让运营以为「没有信息」
// 意味着「没有问题」。
func (s *Server) adminUserDetail(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "user id 非法")
	}
	detail, err := s.Svc.AdminUserDetail(c.RequestCtx(), id)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(detail))
}

// adminExportUserFlows 导出单个用户的钱包流水 CSV（2026-11-01 新一轮第 82 轮）。
// readonly 可访问（读操作）。
func (s *Server) adminExportUserFlows(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "user id 非法")
	}
	data, err := s.Svc.AdminExportUserFlows(c.RequestCtx(), id)
	if err != nil {
		return err
	}
	c.Set("Content-Type", "text/csv; charset=utf-8")
	c.Set("Content-Disposition", `attachment; filename="user_flows.csv"`)
	return c.Send(data)
}

func (s *Server) adminBanUser(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "user id 非法")
	}
	var body struct {
		Reason string `json:"reason"`
	}
	//
	// ⚠️ 第 105 轮：原来这里是 `_ = c.Bind().Body(&body)` —— 解析错误被丢弃。
	//
	// 实测：`POST /admin/users/5/ban` 带一个**截断的** JSON（`{bad`）
	// → 返回 **200**，用户**真的被封禁**，
	// 而且 `ban_reason` 落库成「违反用户协议」—— 一个运营从未提交过的理由。
	//
	// 为什么这条比第 104 轮那两条查询参数更重：
	//
	//  1. **它是破坏性动作。** 前者是返回错数据，这里是改用户状态。
	//     （好在有 unban，但那需要有人意识到出错了。）
	//  2. **审计轨迹被污染。** 事后看 `admin_audit_logs`，
	//     「违反用户协议」看起来像是运营深思熟虑后的判断，
	//     而实际上那只是一个解析失败的默认值。
	//  3. **触发条件极易达到** —— 运营脚本 / 代理截断 / 复制粘贴漏字符，
	//     都会让一个手滑变成一次误封。
	//
	// # 为什么先判 `len(c.Body())`
	//
	// 空 body 是**合法**调用（「就封他，理由按默认的」），
	// 而 `BodyParser` 对空 body 返回 EOF 类错误。
	// 所以「没 body」与「body 坏了」必须分开 ——
	// 这与第 104 轮 `queryInt` 的「键不存在」vs「值为空」同源。
	if len(bytes.TrimSpace(c.Body())) > 0 {
		if err := c.Bind().Body(&body); err != nil {
			return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
		}
	}
	if body.Reason == "" {
		body.Reason = "违反用户协议"
	}
	// R36：审计随封禁事务提交 —— 无审计即不封禁。
	u, err := s.Svc.AdminSetUserStatus(c.RequestCtx(), id, true, body.Reason,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(service.AdminUserResp{User: u})
}

func (s *Server) adminUnbanUser(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "user id 非法")
	}
	u, err := s.Svc.AdminSetUserStatus(c.RequestCtx(), id, false, "",
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(service.AdminUserResp{User: u})
}

func (s *Server) adminGrantUser(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "user id 非法")
	}
	rawBody := c.Body()
	var body struct {
		Currency string `json:"currency"`
		Amount   int64  `json:"amount"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	key, err := idemKey(c)
	if err != nil {
		return err
	}
	// R37：钱包变动与审计同一事务（符号仍由服务层按 R109 口径落进事件名）。
	if key == "" {
		// 无幂等键：现状行为（R86 要求 6，老客户端零影响）。
		wallet, err := s.Svc.AdminGrantCurrency(c.RequestCtx(), id, body.Currency, body.Amount,
			service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
		if err != nil {
			return err
		}
		return c.JSON(service.AdminGrantResp{Wallet: wallet})
	}
	// 幂等键的指纹要把 path 里的目标 userID 也算进去：userID 不在 body 里，
	// 只 hash body 会让「同 key 打不同用户」被当成同一请求而重放旧响应
	// ——目标既没收到币、又返回别人的钱包，审计也不写。
	fingerprint := append([]byte(strconv.FormatInt(id, 10)+"|"), rawBody...)
	bodyBytes, replayed, err := s.Svc.AdminGrantCurrencyIdem(c.RequestCtx(), id, body.Currency, body.Amount,
		key, service.HashRequestBody(fingerprint),
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return sendIdempotent(c, bodyBytes, replayed)
}

// idemKey 读 Idempotency-Key 头并按白名单校验（R86）。
// 无头返回 ""（走现状路径）；有头但非法**拒绝**（400，绝不截断——
// 截断会让两个不同的长 key 静默撞成一个，那比报错糟得多）。
func idemKey(c fiber.Ctx) (string, error) {
	key := strings.TrimSpace(c.Get("Idempotency-Key"))
	if key == "" {
		return "", nil
	}
	if !service.IdemKeyPattern.MatchString(key) {
		return "", httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
			"Idempotency-Key 须为 8~128 位字母数字或 _-.: 字符")
	}
	return key, nil
}

// sendIdempotent 写幂等响应（重放带 X-Idempotent-Replay 便于客户端分辨）。
func sendIdempotent(c fiber.Ctx, body []byte, replayed bool) error {
	if replayed {
		c.Set("X-Idempotent-Replay", "true")
	}
	c.Set("Content-Type", "application/json; charset=utf-8")
	return c.Send(body)
}

// adminResetPlayerPassword 后台重置玩家账号密码（2026-10-30 实质优化第 11 轮）。
//
// 高危写操作：会更新哈希并吊销该账号全部 refresh token（其它设备被登出），
// 审计事件 `reset_password` 必须带上目标 id。
func (s *Server) adminResetPlayerPassword(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "user id 非法")
	}
	var body struct {
		NewPassword string `json:"new_password"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	if err := s.Svc.AdminResetPlayerPassword(c.RequestCtx(), id, body.NewPassword,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()}); err != nil {
		return err
	}
	return c.JSON(fiber.Map{"ok": true})
}

// nextBattlesCursor 决定 /admin/battles 是否返回下一页游标。
//
// 判据必须是「本页已满」且用**生效后**的 limit 比较：服务层会把请求的
// limit 夹到 [1,200]（service.AdminKeysetLimit）。此前这里直接用原始 limit
// （`len(items) == limit`），请求 limit=0/-1/201/500 时该等式永远为假 →
// next_cursor 恒空 → 尾部战报翻不到（R131 G1 在 /admin/users 上修过的同一课）。
func nextBattlesCursor(items []service.AdminBattleView, requestedLimit int) int64 {
	if len(items) == 0 || len(items) != service.AdminKeysetLimit(requestedLimit) {
		return 0
	}
	return items[len(items)-1].ID
}

func (s *Server) adminBattles(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	//
	// ⚠️ 第 104 轮：user_id / level_id 的默认值 0 是「**不过滤**」的哨兵值
	// （`AdminListBattles` 的 `($1 = 0 OR br.user_id = $1)`）。
	// 原来这两行是 `strconv.ParseInt(..., 10, 64)` 并**丢弃错误**，
	// 于是 `?user_id=abc` → 0 → 过滤恒真 → **返回所有用户的战报 + 200**。
	//
	// 运营查疑似作弊玩家时打错 id，看到的是别人的战报，
	// 于是得出「这个人没有异常战报」的结论。
	userID, err := queryInt(c, "user_id", 0)
	if err != nil {
		return err
	}
	levelID, err := queryInt(c, "level_id", 0)
	if err != nil {
		return err
	}
	// 只看验真不匹配的战报。
	//
	// 上一轮把「每用户验真统计」接进了 /admin/users，运营知道**谁**可疑；
	// 这一步是为了能直接回答「**哪一场**对局对不上」——
	// 否则还得手工按 user_id 查战报再交叉比对 replay_verifications。
	onlyMismatched := c.Query("only_mismatched") == "1" || c.Query("only_mismatched") == "true"
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	// 日期范围（2026-10-31 新一轮第 14 轮）：可选，查「今天/某时间段」。
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	// 结果筛选（2026-11-01 新一轮第 44 轮）：win / lose，空串不过滤。
	result := c.Query("result", "")
	// R77：keyset 游标（与 /admin/users 同口径）。
	cursor, err := queryInt(c, "cursor", 0)
	if err != nil {
		return err
	}
	items, total, err := s.Svc.AdminListBattles(c.RequestCtx(), int64(userID), levelID, limit, onlyMismatched, offset, dateFrom, dateTo, result, int64(cursor))
	if err != nil {
		return err
	}
	next := nextBattlesCursor(items, limit)
	return c.JSON(service.NormalizeNilSlices(service.AdminBattlesResp{Items: items, Total: total, NextCursor: next}))
}

// adminExportBattles 导出战报列表为 CSV（2026-10-30 实质优化第 13 轮）。
//
// 读操作，readonly 角色可访问。过滤条件与 `GET /admin/battles` 一致
// （user_id / level_id / only_mismatched / date_from / date_to）。
func (s *Server) adminExportBattles(c fiber.Ctx) error {
	userID, err := queryInt(c, "user_id", 0)
	if err != nil {
		return err
	}
	levelID, err := queryInt(c, "level_id", 0)
	if err != nil {
		return err
	}
	onlyMismatched := c.Query("only_mismatched") == "1" || c.Query("only_mismatched") == "true"
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	data, err := s.Svc.AdminExportBattles(c.RequestCtx(), int64(userID), levelID, onlyMismatched, dateFrom, dateTo, c.Query("result", ""))
	if err != nil {
		return err
	}
	c.Set("Content-Type", "text/csv; charset=utf-8")
	c.Set("Content-Disposition", `attachment; filename="battles.csv"`)
	return c.Send(data)
}

// adminRecomputes 结算重算审计台账（R1）。
//
// 运营要在这里回答的是一个二元问题：**这批不符是引擎漂移还是玩家作弊？**
// 答案不在单行里，在**按关卡聚合**的分布上：
// 集中在少数关卡 → 引擎某段算错（回滚）；均匀在一个号上 → 作弊（封号）。
// 所以本端点与下面那个 /stats 必须成对存在 —— 只有列表的话，
// 运营只能逐行人肉扫，既看不出分布也看不出闸门有没有在拦。
func (s *Server) adminRecomputes(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	userID, err := queryInt(c, "user_id", 0)
	if err != nil {
		return err
	}
	levelID, err := queryInt(c, "level_id", 0)
	if err != nil {
		return err
	}
	onlyMismatch := c.Query("only_mismatch") == "1" || c.Query("only_mismatch") == "true"
	items, total, err := s.Svc.AdminListRecomputes(c.RequestCtx(), service.RecomputeFilter{
		OnlyMismatch: onlyMismatch,
		LevelID:      levelID,
		UserID:       int64(userID),
		Limit:        limit,
		Offset:       offset,
	})
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(service.AdminRecomputesResp{Items: items, Total: total}))
}

// adminExportRecomputes 导出重算台账 CSV（2026-11-01 新一轮第 45 轮）。
//
// 与 adminRecomputes 同筛选（only_mismatch / level_id / user_id）；
// readonly 可访问（读操作，与其它 CSV 导出一致）。
func (s *Server) adminExportRecomputes(c fiber.Ctx) error {
	userID, err := queryInt(c, "user_id", 0)
	if err != nil {
		return err
	}
	levelID, err := queryInt(c, "level_id", 0)
	if err != nil {
		return err
	}
	onlyMismatch := c.Query("only_mismatch") == "1" || c.Query("only_mismatch") == "true"
	data, err := s.Svc.AdminExportRecomputes(c.RequestCtx(), service.RecomputeFilter{
		OnlyMismatch: onlyMismatch,
		LevelID:      levelID,
		UserID:       int64(userID),
	})
	if err != nil {
		return err
	}
	c.Set("Content-Type", "text/csv; charset=utf-8")
	c.Set("Content-Disposition", `attachment; filename="recomputes.csv"`)
	return c.Send(data)
}

// adminRecomputeStats 重算总账 + 按关卡分布 + **闸门当前状态**。
//
// ⚠️ `hours` 是**时间窗**而不是固定范围：熔断看的是 10 分钟窗口，
//
//	而「最近一天有没有一批新出现的集中不符」要看得更远。
//	缺省 24 小时，上限 30 天 —— 再远就要落聚合表了，
//	那不是这张原始台账该承担的事。
func (s *Server) adminRecomputeStats(c fiber.Ctx) error {
	hours, err := queryInt(c, "hours", 24)
	if err != nil {
		return err
	}
	if hours <= 0 {
		hours = 24
	}
	if hours > 24*30 {
		hours = 24 * 30
	}
	sum, err := s.Svc.AdminRecomputeSummary(c.RequestCtx(), time.Now().Add(-time.Duration(hours)*time.Hour), 20)
	if err != nil {
		return err
	}
	return c.JSON(sum)
}

// adminRecomputeMode 读重算闸门的当前状态。
//
// 2026-10-21（P3-3）：此前档位**没有任何 HTTP 端点**可读 ——
// 运营看着「重算审计」页，知道有「档位」这个东西，
// 却既看不到当前是哪个档、也切不了。
//
// `mode` 与 `configured_mode` 的区别很重要：两者不一致 = 被熔断降级了
// （此时 enforce 该拒发的奖励正在**放行**）。
func (s *Server) adminRecomputeMode(c fiber.Ctx) error {
	return c.JSON(s.Svc.RecomputeModeState())
}

// adminSetRecomputeMode 切换重算处置档位。
//
// 这是**破坏性操作**：把 enforce 改成 off，等于关掉了反作弊校验。
// 所以：① 必须带确认口令；② 写进审计日志；③ 非法档位**不静默降级**。
func (s *Server) adminSetRecomputeMode(c fiber.Ctx) error {
	var body struct {
		Mode string `json:"mode"`
		// Confirm 必须是 "confirm" —— 防止误触（一个手滑就把校验关了）。
		Confirm string `json:"confirm"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	if body.Confirm != "confirm" {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
			"切档需要显式确认：请求体里带 confirm: \"confirm\"")
	}
	prev := s.Svc.RecomputeMode()
	if err := s.Svc.SetRecomputeMode(body.Mode); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, err.Error())
	}
	s.Svc.Audit(c.RequestCtx(), adminIDFrom(c), "set_recompute_mode", body.Mode, c.IP(),
		fiber.Map{"from": prev, "to": body.Mode})
	return c.JSON(s.Svc.RecomputeModeState())
}

// adminBattleDetail 返回单场战报的**详情**。
//
// # 2026-10-21（P2-1）：此前这里返回的是 `ReplayInfo`（复现信息）
//
// `ReplayInfo` 的形状是 `{battle_id, level_id, seed, level, expected_hash,
// created_at, build, card_picks}` —— 它是给「**重放**」用的，
// 而后台抽屉要展示的是「这一局**发生了什么**」（发射/命中、元素分布、
// 反应分布、地形、种子）。
//
// 两者都没有错，但**用错了地方**：抽屉按 `AdminBattle` 的字段读一份
// `ReplayInfo`，于是 **14/16 个字段恒空** —— 运营点开战报看到一片空白，
// 而列表里的那一行是好的（所以「列表有数据、点开是空的」）。
//
// 现在这个端点返回战报详情本身；重放信息仍由玩家侧
// `GET /api/v1/battle/:id/replay` 与运营的验真流程提供。
func (s *Server) adminBattleDetail(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "battle id 非法")
	}
	// 运营侧**不加**归属过滤 —— 查任意玩家的战报本来就是它的职责
	// （见 service.AdminGetReplay 的注释）。
	detail, err := s.Svc.AdminBattleDetail(c.RequestCtx(), id)
	if err != nil {
		return err
	}
	return c.JSON(service.AdminBattleDetailResp{Battle: detail})
}

// adminVerifyBattle 运营侧发起验真。
//
// ## 补的是哪一段
//
// 验真机制此前**只有玩家入口**。而这产生了一个结构性后果：
// **能采取行动的人（运营），恰恰是唯一不能发起验真的人。**
// 于是「验真一致率」这个数字的分母，永远只由玩家的自愿行为决定。
//
// 现在运营可以拿着重算出来的 hash 发起比对，结果与玩家侧**落在同一张表**，
// 前两轮加的「用户列表 / 战报列表的验真列」才会真的亮起来。
//
// ⚠️ 本端点**不重算**哈希。它比对的是「运营提交的」与「结算时记录的」。
// 一个**原始作弊客户端**可以报一个相同的 hash 让结果「一致」——
// 这个机制防的是「改数据不改凭证」，不是「从一开始就伪造」。
// 详见 `internal/service/verification.go` 的文件头。
func (s *Server) adminVerifyBattle(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "battle id 非法")
	}
	var body struct {
		ReplayHash string `json:"replay_hash"`
	}
	//
	// ⚠️ 第 105 轮：原来也是 `_ = c.Bind().Body(&body)`。
	//
	// 与 `adminBanUser` 不同，**这里当时是安全的** ——
	// 因为紧接着的 `if body.ReplayHash == ""` 把后果挡住了
	// （解析失败 → hash 为空 → 被判 400）。
	//
	// 但那是**运气**：安全来自下游的一个巧合，
	// 而不是来自这里检查了解析错误。
	// 任何人日后放宽那个空值检查（例如为了支持「空 = 跳过」），缺陷立刻回来。
	//
	// 18 个处理器检查 BodyParser 的错误，这两处不检查 ——
	// 现在两处都检查，理由写在各自注释里。
	if len(bytes.TrimSpace(c.Body())) > 0 {
		if err := c.Bind().Body(&body); err != nil {
			return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
		}
	}
	// 空的 actual hash 会被判成「不匹配」，把一条**没验过**的记录
	// 写成「验过且不符」—— 那是凭空制造一条指控。
	// 所以这里直接拒掉，与空白的处理方式保持一致。
	if body.ReplayHash == "" {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "缺少 replay_hash")
	}
	// adminIDFrom 在取不到时返回 0，而 0 不是合法的 admin_users.id
	// （`admin_verifier_id` 是外键）—— 插进去会撞 CHECK 或外键约束。
	// 与其让那条约束报错（500，信息还很难读），不如明确拒绝。
	adminID := adminIDFrom(c)
	if adminID == 0 {
		return httperr.New(fiber.StatusUnauthorized, httperr.CodeUnauthorized, "缺少管理员身份")
	}
	res, err := s.Svc.AdminVerifyReplay(c.RequestCtx(), adminID, id, body.ReplayHash,
		service.AdminAuditCtx{AdminID: adminID, IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(res)
}

func (s *Server) adminDefenses(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	// 防线名/玩家昵称搜索 + owner_id 过滤（2026-10-31 新一轮第 19 轮）。
	ownerID, err := queryInt(c, "owner_id", 0)
	if err != nil {
		return err
	}
	// 护盾状态筛选（2026-11-01 新一轮第 100 轮）：三态。
	var shielded *bool
	switch c.Query("shielded", "") {
	case "1", "true":
		v := true
		shielded = &v
	case "0", "false":
		v := false
		shielded = &v
	}
	items, total, err := s.Svc.AdminListDefenses(c.RequestCtx(), limit, offset, c.Query("keyword", ""), int64(ownerID), shielded)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(service.AdminDefensesResp{Items: items, Total: total}))
}

// adminDefenseChallenges 返回防线挑战记录列表（2026-10-31 新一轮第 30 轮）。
func (s *Server) adminDefenseChallenges(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	defenseID, err := queryInt(c, "defense_id", 0)
	if err != nil {
		return err
	}
	challengerID, err := queryInt(c, "challenger_id", 0)
	if err != nil {
		return err
	}
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	items, total, err := s.Svc.AdminListDefenseChallenges(
		c.RequestCtx(), limit, offset, int64(defenseID), int64(challengerID), dateFrom, dateTo)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(service.AdminDefenseChallengesResp{Items: items, Total: total}))
}

// adminExportDefenseChallenges 导出防线挑战记录 CSV（2026-10-31 新一轮第 32 轮）。
func (s *Server) adminExportDefenseChallenges(c fiber.Ctx) error {
	defenseID, err := queryInt(c, "defense_id", 0)
	if err != nil {
		return err
	}
	challengerID, err := queryInt(c, "challenger_id", 0)
	if err != nil {
		return err
	}
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	data, err := s.Svc.AdminExportDefenseChallenges(
		c.RequestCtx(), int64(defenseID), int64(challengerID), dateFrom, dateTo)
	if err != nil {
		return err
	}
	c.Set("Content-Type", "text/csv; charset=utf-8")
	c.Set("Content-Disposition", `attachment; filename="defense_challenges.csv"`)
	return c.Send(data)
}

// adminDeleteDefense 删除玩家防线（2026-10-31 实质优化第 26 轮）。
func (s *Server) adminDeleteDefense(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "防线 ID 非法")
	}
	if err := s.Svc.AdminDeleteDefense(c.RequestCtx(), id,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()}); err != nil {
		return err
	}
	return c.JSON(fiber.Map{"ok": true})
}

func (s *Server) adminEconomy(c fiber.Ctx) error {
	data, err := s.Svc.AdminEconomy(c.RequestCtx())
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(data))
}

// adminSeasons 返回全部赛季（含未启用），供后台启停/改期。
func (s *Server) adminSeasons(c fiber.Ctx) error {
	items, err := s.Svc.AdminSeasons(c.RequestCtx())
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"items": service.NormalizeNilSlices(items)})
}

// adminUpdateSeason 启停/改期。body: {"enabled": bool, "starts_on": "YYYY-MM-DD", "ends_on": "YYYY-MM-DD"}
//
// 省略的字段不改；DATE 语义由 service 按业务时区解释。启用第二个赛季会被
// 唯一部分索引拒绝，service 翻成 400（不静默停用另一个）。
func (s *Server) adminUpdateSeason(c fiber.Ctx) error {
	id, err := strconv.ParseInt(c.Params("id"), 10, 64)
	if err != nil || id < 1 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "season id 非法")
	}
	var patch struct {
		Enabled  *bool   `json:"enabled"`
		StartsOn *string `json:"starts_on"`
		EndsOn   *string `json:"ends_on"`
	}
	if err := c.Bind().Body(&patch); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	parseDay := func(raw *string) (*time.Time, error) {
		if raw == nil || *raw == "" {
			return nil, nil
		}
		d, err := time.ParseInLocation("2006-01-02", *raw, time.UTC)
		if err != nil {
			return nil, httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
				"日期必须是 YYYY-MM-DD")
		}
		return &d, nil
	}
	startsOn, err := parseDay(patch.StartsOn)
	if err != nil {
		return err
	}
	endsOn, err := parseDay(patch.EndsOn)
	if err != nil {
		return err
	}
	item, err := s.Svc.AdminUpdateSeason(c.RequestCtx(), id, patch.Enabled, startsOn, endsOn,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(fiber.Map{"item": item})
}

// adminOrders 返回支付订单列表（2026-10-31 实质优化第 33 轮）。
func (s *Server) adminOrders(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	// 状态 + 日期范围筛选（2026-10-31 新一轮第 16 轮）。
	status := c.Query("status", "")
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	// 渠道筛选（2026-11-01 新一轮第 67 轮）。
	provider := c.Query("provider", "")
	items, total, err := s.Svc.AdminListOrders(c.RequestCtx(), limit, offset, status, dateFrom, dateTo, provider)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(service.AdminOrdersResp{Items: items, Total: total}))
}

// adminExportOrders 导出支付订单 CSV（2026-11-01 新一轮第 40 轮）。
//
// 与 adminOrders 同口径筛选（状态 + 创建日期范围），readonly 可访问
// （导出是只读操作，与其它 CSV 导出一致）。
func (s *Server) adminExportOrders(c fiber.Ctx) error {
	status := c.Query("status", "")
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	data, err := s.Svc.AdminExportOrders(c.RequestCtx(), status, dateFrom, dateTo, c.Query("provider", ""))
	if err != nil {
		return err
	}
	c.Set("Content-Type", "text/csv; charset=utf-8")
	c.Set("Content-Disposition", `attachment; filename="orders.csv"`)
	return c.Send(data)
}

func (s *Server) adminUpdateShop(c fiber.Ctx) error {
	id, err := parseAdminPathID(c.Params("id"), "商品")
	if err != nil {
		return err
	}
	var patch map[string]any
	if err := c.Bind().Body(&patch); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	item, err := s.Svc.AdminUpdateShopItem(c.RequestCtx(), int64(id), patch,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(service.AdminShopItemResp{Item: item})
}

// adminReorderShop 批量重排同一分类内的商城顺序（t68）。
//
// 后台的「上移/下移」此前是两次单条 PUT，第二次失败会留下部分生效的顺序；
// 这里一次事务完成，旧单条端点保持不变。
func (s *Server) adminReorderShop(c fiber.Ctx) error {
	var body struct {
		IDs []int64 `json:"ids"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	out, err := s.Svc.AdminReorderShopItems(c.RequestCtx(), body.IDs,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(out)
}

func (s *Server) adminAnnouncements(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	// 发布状态 + 创建日期筛选（2026-10-31 新一轮第 21 轮）。
	var published *bool
	switch c.Query("published", "") {
	case "1", "true":
		v := true
		published = &v
	case "0", "false":
		v := false
		published = &v
	}
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	items, total, err := s.Svc.AdminListAnnouncements(c.RequestCtx(), limit, offset, published, dateFrom, dateTo)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(service.AdminAnnouncementsResp{Items: items, Total: total}))
}

// adminExportAnnouncements 导出公告 CSV（2026-10-31 实质优化第 38 轮；
// 2026-11-03 R30 起与列表同口径：published + 创建日期）。
func (s *Server) adminExportAnnouncements(c fiber.Ctx) error {
	var published *bool
	switch c.Query("published", "") {
	case "1", "true":
		v := true
		published = &v
	case "0", "false":
		v := false
		published = &v
	}
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	data, err := s.Svc.AdminExportAnnouncements(c.RequestCtx(), published, dateFrom, dateTo)
	if err != nil {
		return err
	}
	c.Set("Content-Type", "text/csv; charset=utf-8")
	c.Set("Content-Disposition", `attachment; filename="announcements.csv"`)
	return c.Send(data)
}

func (s *Server) adminCreateAnnouncement(c fiber.Ctx) error {
	rawBody := c.Body()
	var body struct {
		Title     string `json:"title"`
		Body      string `json:"body"`
		Published bool   `json:"published"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	if body.Title == "" || body.Body == "" {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "标题与正文不能为空")
	}
	key, err := idemKey(c)
	if err != nil {
		return err
	}
	if key == "" {
		item, err := s.Svc.AdminCreateAnnouncement(c.RequestCtx(), body.Title, body.Body, body.Published,
			service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
		if err != nil {
			return err
		}
		return c.JSON(service.AdminAnnouncementResp{Item: item})
	}
	bodyBytes, replayed, err := s.Svc.AdminCreateAnnouncementIdem(c.RequestCtx(),
		body.Title, body.Body, body.Published, key, service.HashRequestBody(rawBody),
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return sendIdempotent(c, bodyBytes, replayed)
}

// adminUpdateAnnouncement 更新公告（2026-10-31 实质优化第 23 轮）。
func (s *Server) adminUpdateAnnouncement(c fiber.Ctx) error {
	id, err := parseAdminPathID(c.Params("id"), "公告")
	if err != nil {
		return err
	}
	var body struct {
		Title     string `json:"title"`
		Body      string `json:"body"`
		Published bool   `json:"published"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	item, err := s.Svc.AdminUpdateAnnouncement(c.RequestCtx(), id, body.Title, body.Body, body.Published,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(service.AdminAnnouncementResp{Item: item})
}

// adminDeleteAnnouncement 删除公告（2026-10-31 实质优化第 23 轮）。
func (s *Server) adminDeleteAnnouncement(c fiber.Ctx) error {
	id, err := parseAdminPathID(c.Params("id"), "公告")
	if err != nil {
		return err
	}
	if err := s.Svc.AdminDeleteAnnouncement(c.RequestCtx(), id,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()}); err != nil {
		return err
	}
	return c.JSON(fiber.Map{"ok": true})
}

func (s *Server) adminRedeemCodes(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	// 码搜索 + 启用状态 + 过期筛选（2026-10-31 新一轮第 20 轮）。
	var enabled *bool
	switch c.Query("enabled", "") {
	case "1", "true":
		v := true
		enabled = &v
	case "0", "false":
		v := false
		enabled = &v
	}
	var expired *bool
	switch c.Query("expired", "") {
	case "1", "true":
		v := true
		expired = &v
	case "0", "false":
		v := false
		expired = &v
	}
	items, total, err := s.Svc.AdminListRedeemCodes(c.RequestCtx(), limit, offset, c.Query("keyword", ""), enabled, expired)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(service.AdminRedeemCodesResp{Items: items, Total: total}))
}

// adminRedeemUsages 返回兑换码使用记录列表（2026-10-31 新一轮第 17 轮）。
func (s *Server) adminRedeemUsages(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 50)
	if err != nil {
		return err
	}
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	// 按码搜索 / 用户过滤（2026-10-31 新一轮第 23 轮）。
	userID, err := queryInt(c, "user_id", 0)
	if err != nil {
		return err
	}
	items, total, err := s.Svc.AdminListRedeemUsages(c.RequestCtx(), limit, offset, c.Query("code_keyword", ""), int64(userID))
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(service.AdminRedeemUsagesResp{Items: items, Total: total}))
}

// adminExportRedeemUsages 导出兑换码使用记录 CSV（2026-10-31 新一轮第 34 轮）。
func (s *Server) adminExportRedeemUsages(c fiber.Ctx) error {
	userID, err := queryInt(c, "user_id", 0)
	if err != nil {
		return err
	}
	data, err := s.Svc.AdminExportRedeemUsages(c.RequestCtx(), c.Query("code_keyword", ""), int64(userID))
	if err != nil {
		return err
	}
	c.Set("Content-Type", "text/csv; charset=utf-8")
	c.Set("Content-Disposition", `attachment; filename="redeem_usages.csv"`)
	return c.Send(data)
}

// adminExportRedeemCodes 导出兑换码 CSV（2026-10-31 实质优化第 37 轮；
// 2026-11-03 R30 起与列表同口径：keyword / enabled / expired）。
func (s *Server) adminExportRedeemCodes(c fiber.Ctx) error {
	var enabled *bool
	switch c.Query("enabled", "") {
	case "1", "true":
		v := true
		enabled = &v
	case "0", "false":
		v := false
		enabled = &v
	}
	var expired *bool
	switch c.Query("expired", "") {
	case "1", "true":
		v := true
		expired = &v
	case "0", "false":
		v := false
		expired = &v
	}
	data, err := s.Svc.AdminExportRedeemCodes(c.RequestCtx(), c.Query("keyword", ""), enabled, expired)
	if err != nil {
		return err
	}
	c.Set("Content-Type", "text/csv; charset=utf-8")
	c.Set("Content-Disposition", `attachment; filename="redeem_codes.csv"`)
	return c.Send(data)
}

func (s *Server) adminCreateRedeemCode(c fiber.Ctx) error {
	var body struct {
		Code      string         `json:"code"`
		Reward    map[string]int `json:"reward"`
		MaxUses   int            `json:"max_uses"`
		ExpiresAt string         `json:"expires_at"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	// F3-1（t212）：与兑换侧同一个规范化函数（去首尾空白、拒空、拒超长）。
	// 修前这里只判空串："   " 与 65 字符码都能建出来，而兑换入口永远兑不到。
	code, err := normalizeRedeemCode(body.Code)
	if err != nil {
		return err
	}
	if len(body.Reward) == 0 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "奖励不能为空")
	}
	if body.MaxUses <= 0 {
		body.MaxUses = 1
	}
	var expiresAt *time.Time
	if s := strings.TrimSpace(body.ExpiresAt); s != "" {
		//
		// ⚠️ 第 110 轮：handler 此前解析了 ExpiresAt 却从不传给 service，
		// UI 有「过期时间」输入框、运营设的值被**静默丢弃**，兑换码永久有效。
		// 解析必须带时区（RFC3339 或显式偏移），不接受裸本地时间——
		// 兑换判定的 `expires_at > now()` 是 UTC 语义，裸本地时间会让
		// 「过期」在部署机时区漂移 8 小时。
		parsed, err := time.Parse(time.RFC3339, s)
		if err != nil {
			return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
				"expires_at 必须是 RFC3339 格式（如 2026-12-31T23:59:59Z），不能是裸本地时间")
		}
		expiresAt = &parsed
	}
	// R34：审计随业务事务提交（不再在提交后补一条 autocommit）。
	item, err := s.Svc.AdminCreateRedeemCode(c.RequestCtx(), code, body.Reward, body.MaxUses, expiresAt,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(service.AdminRedeemCodeResp{Item: item})
}

// adminCreateRedeemCodesBatch 批量生成兑换码（2026-11-01 新一轮第 57 轮）。
//
// 一次生成 count 个随机码（服务端 crypto/rand 生成，避免可预测）。
func (s *Server) adminCreateRedeemCodesBatch(c fiber.Ctx) error {
	rawBody := c.Body()
	var body struct {
		Count     int            `json:"count"`
		Reward    map[string]int `json:"reward"`
		MaxUses   int            `json:"max_uses"`
		ExpiresAt string         `json:"expires_at"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	if body.Count <= 0 || body.Count > 100 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "count 必须在 1..100")
	}
	if len(body.Reward) == 0 {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "奖励不能为空")
	}
	if body.MaxUses <= 0 {
		body.MaxUses = 1
	}
	var expiresAt *time.Time
	if s := strings.TrimSpace(body.ExpiresAt); s != "" {
		parsed, err := time.Parse(time.RFC3339, s)
		if err != nil {
			return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
				"expires_at 必须是 RFC3339 格式（如 2026-12-31T23:59:59Z），不能是裸本地时间")
		}
		expiresAt = &parsed
	}
	key, err := idemKey(c)
	if err != nil {
		return err
	}
	if key == "" {
		// R34：整批码与审计同一事务 —— 审计失败则一个码都不落库。
		items, err := s.Svc.AdminCreateRedeemCodes(c.RequestCtx(), body.Count, body.Reward, body.MaxUses, expiresAt,
			service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
		if err != nil {
			return err
		}
		return c.JSON(fiber.Map{"items": items})
	}
	bodyBytes, replayed, err := s.Svc.AdminCreateRedeemCodesIdem(c.RequestCtx(),
		body.Count, body.Reward, body.MaxUses, expiresAt,
		key, service.HashRequestBody(rawBody),
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return sendIdempotent(c, bodyBytes, replayed)
}

// adminSetRedeemCodeEnabled 启用/禁用兑换码（2026-10-31 实质优化第 24 轮）。
func (s *Server) adminSetRedeemCodeEnabled(c fiber.Ctx) error {
	id, err := parseAdminPathID(c.Params("id"), "兑换码")
	if err != nil {
		return err
	}
	var body struct {
		Enabled bool `json:"enabled"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	item, err := s.Svc.AdminSetRedeemCodeEnabled(c.RequestCtx(), id, body.Enabled,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(service.AdminRedeemCodeResp{Item: item})
}

// adminUpdateRedeemCode 更新兑换码（2026-10-31 实质优化第 25 轮）。
func (s *Server) adminUpdateRedeemCode(c fiber.Ctx) error {
	id, err := parseAdminPathID(c.Params("id"), "兑换码")
	if err != nil {
		return err
	}
	var body struct {
		Reward    map[string]int `json:"reward"`
		MaxUses   int            `json:"max_uses"`
		ExpiresAt string         `json:"expires_at"`
	}
	if err := c.Bind().Body(&body); err != nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadJSON, "请求体不是合法 JSON")
	}
	var expiresAt *time.Time
	if s := strings.TrimSpace(body.ExpiresAt); s != "" {
		// 与创建同口径：RFC3339，不接受裸本地时间。
		parsed, err := time.Parse(time.RFC3339, s)
		if err != nil {
			return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput,
				"expires_at 必须是 RFC3339 格式（如 2026-12-31T23:59:59Z）")
		}
		expiresAt = &parsed
	}
	item, err := s.Svc.AdminUpdateRedeemCode(c.RequestCtx(), id, body.Reward, body.MaxUses, expiresAt,
		service.AdminAuditCtx{AdminID: adminIDFrom(c), IP: c.IP()})
	if err != nil {
		return err
	}
	return c.JSON(service.AdminRedeemCodeResp{Item: item})
}

func (s *Server) adminAuditLogs(c fiber.Ctx) error {
	limit, err := queryInt(c, "limit", 100)
	if err != nil {
		return err
	}
	offset, err := queryOffset(c)
	if err != nil {
		return err
	}
	// 操作类型 / 管理员 / 日期范围筛选（2026-10-31 新一轮第 18 轮）。
	// R74：新增 target 对象过滤（「这个兑换码被谁动过」）。
	action := c.Query("action", "")
	adminID, err := queryInt(c, "admin_id", 0)
	if err != nil {
		return err
	}
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	// t27：IP 过滤。空 = 不过滤；非空必须是合法 IPv4/IPv6，
	// 否则拼错的地址会得到一个「合法但为空」的结果页（与 keyword 拼错同族缺陷）。
	ipFilter := strings.TrimSpace(c.Query("ip", ""))
	if ipFilter != "" && net.ParseIP(ipFilter) == nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "ip 必须是合法的 IPv4/IPv6 地址")
	}
	items, total, err := s.Svc.AdminListAuditLogs(c.RequestCtx(), limit, offset, action, int64(adminID), dateFrom, dateTo,
		c.Query("target", ""), c.Query("username", ""), ipFilter)
	if err != nil {
		return err
	}
	return c.JSON(service.NormalizeNilSlices(service.AdminAuditLogsResp{Items: items, Total: total}))
}

// adminExportAuditLogs 导出审计日志为 CSV（2026-10-30 实质优化第 15 轮）。
//
// 读操作，readonly 角色可访问。合规归档需要全量快照。
// 过滤条件与列表一致（action / admin_id / date_from / date_to；R74 补 target）。
func (s *Server) adminExportAuditLogs(c fiber.Ctx) error {
	action := c.Query("action", "")
	adminID, err := queryInt(c, "admin_id", 0)
	if err != nil {
		return err
	}
	dateFrom, dateTo, err := queryTimeRange(c, "date_from", "date_to")
	if err != nil {
		return err
	}
	ipFilter := strings.TrimSpace(c.Query("ip", ""))
	if ipFilter != "" && net.ParseIP(ipFilter) == nil {
		return httperr.New(fiber.StatusBadRequest, httperr.CodeBadInput, "ip 必须是合法的 IPv4/IPv6 地址")
	}
	data, err := s.Svc.AdminExportAuditLogs(c.RequestCtx(), action, int64(adminID), dateFrom, dateTo,
		c.Query("target", ""), c.Query("username", ""), ipFilter)
	if err != nil {
		return err
	}
	c.Set("Content-Type", "text/csv; charset=utf-8")
	c.Set("Content-Disposition", `attachment; filename="audit_logs.csv"`)
	return c.Send(data)
}

// adminReconcile 一致性对账（R78，只读；readonly 可读）。
//
// 不写审计：它是纯读（与看板/列表同族），审计守卫只覆盖写路由。
func (s *Server) adminReconcile(c fiber.Ctx) error {
	rep, err := s.Svc.AdminReconcile(c.RequestCtx())
	if err != nil {
		return err
	}
	return c.JSON(rep)
}
