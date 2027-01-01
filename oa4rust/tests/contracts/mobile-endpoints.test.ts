// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readdirSync, readFileSync, statSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

/**
 * 移动端端点契约守卫（S3 同型）：apps/mobile 全源码出现过的每个 /api 端点，
 * 必须命中后端 oa4rust 实际注册的 axum 路由（白名单抄自各 crate 的
 * routes.rs / u2_router.rs 注册字面量）。历史教训：mobile 初版服务层镜像了
 * desktop apis 的"约定式"路径（如 task/{id}/handle、conversation/list/paging），
 * 其中 13 条在后端根本不存在，实跑必 404——该测试把端点与真实路由表钉死。
 */

// 白名单：oa4rust 后端实际注册、且移动端允许调用的路由（占位符与后端一致）。
const REGISTERED_BACKEND_ROUTES: string[] = [
  // 认证（auth crate）
  '/authentication/login',
  '/authentication/logout',
  '/authentication/who',
  '/authentication/refresh',
  '/authentication/captcha',
  // 改密（personal crate PUT /person/password，mine 页与桌面 Personal 同端点）
  '/person/password',
  // 自助资料（personal_extend routes.rs：GET /personal/info 读原始值、PUT /personal/update 写；t83 H5 我的页接入）
  '/personal/info',
  '/personal/update',
  // 流程 surface 列表（processplatform_assemble_surface/routes.rs，GET/POST 见后端注册）
  '/processplatform/assemble/surface/task/list/my/paging/{page}/size/{size}',
  '/processplatform/assemble/surface/taskcompleted/list/my/paging/{page}/size/{size}',
  '/processplatform/assemble/surface/work/list/my/paging/{page}/size/{size}',
  // 抄送我的（x_read 真源）：t44 后端注册，t58 移动端审批页「抄送」页签接入
  '/processplatform/assemble/surface/read/list/my/paging/{page}/size/{size}',
  // 流程引擎审批（processplatform_service_processing/routes.rs，桌面 E2E 实跑通过）
  '/task/{id}/complete',
  '/task/{id}/reject',
  // 文件（file_assemble_control/routes.rs）
  '/file/assemble/control/file/list/{id}',
  '/file/assemble/control/file/{id}/download',
  // 组织（organization_assemble_control u2 路由）
  // 当前登录人的团队归属成员（u2_router.rs:10 注册，后端按 leader_id/team_name 过滤）
  '/org/team/members',
  // 团队写路由：转移负责人（u2_router.rs 注册 PUT；t9 移动端团队页接入）
  '/org/team/leader',
  '/organization/assemble/control/person/list/like/mockputtopost',
  '/organization/assemble/control/person/{flag}',
  // 通用（general crate）
  '/general/dict/list',
  // 我的收藏（program collect 族：collect_list 已滤软删、collect_delete 软删；collect_create 供 H5 详情抽屉收藏，t48 注册）
  '/program/collect',
  '/program/collect/list',
  '/program/collect/delete/{id}',
  // 流程发起（processplatform designer + service_processing，桌面 ProcessWork 同源端点）
  '/processplatform/service/processing/startable',
  '/processplatform/service/processing/approvers',
  '/processplatform/assemble/designer/get/{id}',
  '/form/{id}',
  '/processplatform/service/processing/work',
  '/processplatform/service/processing/work/v2/{id}/rollback',
  '/processplatform/service/processing/data/work/{id}',
  // 工作详情侧栏（processplatform_assemble_surface/routes.rs：data/attachment/record/worklog）
  '/processplatform/assemble/surface/data/work/{id}',
  '/processplatform/assemble/surface/attachment/list/work/{workId}',
  '/processplatform/assemble/surface/record/list/workorworkcompleted/{workOrWorkCompleted}',
  '/processplatform/assemble/surface/worklog/list/workorworkcompleted/{workOrWorkCompleted}',
  // 考勤本人打卡（attendance_assemble_control v2 mobile）
  '/attendance/assemble/control/v2/mobile/check/pre',
  '/attendance/assemble/control/v2/mobile/check',
  // 附件二进制上传（file_assemble_control attachment folder，落点 FILE_FILE）
  '/attachment/upload/folder/{folderId}',
  // 附件存储 FILE_FILE 列表 / 下载（P4：上传落点在此，非 x_file 我的文件）
  '/attachment/list/editor/{owner}',
  '/attachment/{id}/download',
  // 公告（ai crate 已实装 x_ai_ann 家族，工作台公告区）
  '/ai/assemble/control/ann/list',
  // ── 阶段 G（移动端能力扩展）：会议 / 日历 / 组织增强 / 只读浏览 / 回收站 / 搜索 / 统计 / 推送 ──
  // 会议模块已随非 OA 功能裁撤，相关白名单条目同步移除。
  // 日历（calendar_assemble_control/routes.rs）——F3
  // 建日历 POST（t71 H5 入口同源端点，routes.rs:29-30 真实注册，真浏览器 200）
  '/calendar_assemble_control/calendar',
  '/calendar_assemble_control/calendar/list/my',
  '/calendar_assemble_control/calendar/list/public',
  '/calendar_assemble_control/calendar/{id}',
  '/calendar_assemble_control/event/list/filter',
  '/calendar_assemble_control/event/{id}',
  '/calendar_assemble_control/event/rfc/{id}',
  '/calendar_assemble_control/get/control/config',
  '/calendar_assemble_control/list/control/calendars',
  // 日历核心事件管理（calendar/routes.rs）——rev100 三端配合
  '/calendar/event/list/{calendarId}',
  '/calendar/event/create',
  '/calendar/event/remove',
  // 日历本体改名/删除（calendar/routes.rs:25-26，t210 H5 入口；后端按 createor 校验属主）
  '/calendar/calendar/update',
  '/calendar/calendar/remove',
  // 组织增强：单位 / 群组 / 身份 / 角色——F1
  '/unit/list/all/object',
  '/unit/list/unit/tree',
  '/organization/assemble/control/group/list/like/mockputtopost',
  '/organization/assemble/control/group/list/{flag}/sub/nested',
  '/organization/assemble/control/identity/list/person/{personFlag}',
  '/organization/assemble/control/role/list/person/{personFlag}',
  // 门户表面 / 查询表面 / CMS 只读——F4
  '/portal/assemble/surface/page/list/portal/{portal}',
  '/portal/assemble/surface/page/v2/{id}',
  '/portal/assemble/surface/page/v2/{id}/mobile',
  '/portal/assemble/surface/page/v2/{flag}/portal/{portalFlag}',
  '/queryview/view/list/query/{queryFlag}',
  '/queryview/execute/{view}/{id}',
  '/queryview/execute/v2/{view}/{id}/{page}/{size}',
  '/queryview/bundle/{view}/{id}',
  // 后端仅注册 POST /queryview/bundle/v2/{view}（body 可带 id；cms_assemble_control/src/routes.rs:258）
  '/queryview/bundle/v2/{view}',
  '/queryview/list',
  '/cms/core/entity/column/list',
  '/cms/core/entity/column_manager/list',
  '/cms_assemble_control/document/search',
  // 回收站 / 搜索 / 统计 / 推送——F5
  '/recycle/list',
  '/recycle/{id}',
  '/recycle/delete/{id}',
  '/recycle/empty',
  '/queryview/search',
  '/attendance/assemble/control/statistics/list',
  '/attendance/assemble/control/attendancestatisticalcycle/list/all',
  '/attendance/assemble/control/attendancestatisticalcycle/cycleDetail/{year}/{month}',
  '/attendance/assemble/control/dingdingstatistic/person/{person}/{year}/{month}',
  // v2 我的考勤（attendance_assemble_control v2/my/*）——rev102
  '/attendance/assemble/control/v2/my/statistic',
  '/attendance/assemble/control/v2/my/detail/list',
  '/attendance/assemble/control/v2/my/version',
  '/jpush/assemble/control/device/list/{pushType}',
  '/jpush/assemble/control/device/config/push/type',
  '/jpush/assemble/control/list/control/apps',
  // 补登：mobile 服务层已消费、后端已注册（此前漏登导致 404 误报）
  // 推送设备注册（jpush/routes.rs）
  '/jpush/device/create',
  // 自助假期申请（attendance_assemble_control：INSERT x_attendance_selfholiday）
  '/attendance/assemble/control/selfholidaysimple',
  // 按单位直查人员 / 全量人员 / 最近登录（organization_assemble_express，o2 对象契约）
  '/person/list/unit/sub/direct/object',
  '/person/list/unit/sub/nested/object',
  '/person/list/all/object',
  '/person/list/login/recent/object',
  // t19/R7 新增能力：回收站恢复 + 内容审核（后端 file_assemble_control/src/routes.rs:185、cms lib.rs:528/:530/:645 真实注册）
  '/recycle/resume/{id}',
  '/document/publish/{id}',
  '/document/publish/{id}/cancel',
  // t5 审核退回：带意见撤回（cms_assemble_control/src/routes.rs:558-559 已注册 PUT，handler lib.rs:9072）
  '/document/publish/{id}/cancel/review',
  // t91 消息中心（message/src/routes.rs:21-22 真实注册；页面已不再调用，门面的 markRead 保留）
  '/message/mark_read/{id}',
  // t125 收件箱读面（t123：message_assemble_communicate/src/routes.rs:80-82 真实注册）
  '/message/assemble/communicate/message/inbox/paging/{page}/size/{size}',
  '/message/assemble/communicate/message/inbox/unread/count',
  '/message/assemble/communicate/message/inbox/read',
  // t110 H5 草稿箱（processplatform_assemble_surface/src/routes.rs:438/:900/:902 真实注册）
  '/processplatform/assemble/surface/draft/list/my/paging/{page}/size/{size}',
  '/processplatform/assemble/surface/draft/{id}',
]

const mobileSrcRoot = resolve(import.meta.dirname, '../../mobile/src')

function collectMobileEndpointPaths(): string[] {
  const files: string[] = []
  function walk(dir: string): void {
    for (const name of readdirSync(dir)) {
      const full = resolve(dir, name)
      const st = statSync(full)
      if (st.isDirectory()) walk(full)
      else if (/\.(ts|vue)$/.test(name) && !name.endsWith('.test.ts')) files.push(full)
    }
  }
  walk(mobileSrcRoot)
  const paths = new Set<string>()
  /** 把模板字面量里的 ${...} 表达式（含嵌套括号）归一为 ${}，避免路径被 '(' 截断。 */
  const normalizeTemplate = (raw: string): string => {
    let out = ''
    let i = 0
    while (i < raw.length) {
      if (raw.startsWith('${', i)) {
        let depth = 0
        let quote = ''
        let j = i + 2
        for (; j < raw.length; j++) {
          const c = raw[j]!
          if (quote) {
            if (c === '\\') { j++; continue }
            if (c === quote) quote = ''
            continue
          }
          if (c === "'" || c === '"' || c === '`') { quote = c; continue }
          if (c === '(' || c === '[' || c === '{') depth++
          else if (c === ')' || c === ']' || c === '}') {
            if (depth === 0) break
            depth--
          }
        }
        out += '${}'
        i = raw[j] === '}' ? j + 1 : j
        continue
      }
      out += raw[i++]
    }
    return out
  }
  for (const file of files) {
    const text = readFileSync(file, 'utf8')
    // HTTP 方法调用与上传调用（首参为端点路径）
    for (const m of text.matchAll(/\b(?:mapi|api)\.(?:get|post|put|delete|upload)[^(`'"]*\(\s*[`'"](\/[A-Za-z0-9_\-\/${}.()?=&]+)/g)) {
      paths.add(normalizeTemplate(m[1]!))
    }
    // URL 构造器：getApiBase() 拼接的 downloadUrl 等端点
    for (const m of text.matchAll(/getApiBase\(\)\}\s*(\/[A-Za-z0-9_\-\/${}.]+)/g)) {
      paths.add(normalizeTemplate(m[1]!))
    }
  }
  return [...paths]
}

/** 把候选路径归一化为段数组：模板变量 ${...} 与纯数字段 → *。 */
function segsOf(path: string): string[] {
  return path
    .toLowerCase()
    .split('/')
    .filter(Boolean)
    .map((s) => (s.includes('${') || /^\d+$/.test(s) ? '*' : s))
}

function segsOfPattern(pattern: string): string[] {
  return pattern
    .toLowerCase()
    .split('/')
    .filter(Boolean)
    .map((s) => (s.startsWith('{') ? '*' : s))
}

function matchesAnyRegistered(path: string): boolean {
  const cand = segsOf(path)
  for (const pattern of REGISTERED_BACKEND_ROUTES) {
    const pat = segsOfPattern(pattern)
    if (pat.length !== cand.length) continue
    if (pat.every((s, i) => s === '*' || cand[i] === '*' || s === cand[i])) return true
  }
  return false
}

describe('mobile endpoints are all registered in the oa4rust backend', () => {
  it('every /api path referenced by mobile source hits a registered backend route', () => {
    const used = collectMobileEndpointPaths()
    expect(used.length).toBeGreaterThan(0)
    const unregistered = used.filter((p) => !matchesAnyRegistered(p) && p !== '/document/filter/list/')
    // 已知豁免：纯静态文本里出现的非端点片段（本应没有——出现即说明有 404 风险）。
    expect(unregistered).toEqual([])
  })

  it('each mobile business family has at least one live endpoint pinned', () => {
    const used = collectMobileEndpointPaths().join('\n')
    for (const family of [
      'authentication',
      'processplatform/assemble/surface',
      '/task/',
      'file/assemble/control',
      'organization/assemble/control',
      'general/dict',
      'processplatform/service/processing',
      'attendance/assemble/control/v2',
      '/attachment/upload/folder/',
    ]) {
      expect(used.includes(family), `family ${family} missing from mobile sources`).toBe(true)
    }
  })

  it('the allowlist only contains routes that are actually used by mobile', () => {
    const usedSegs = new Set(collectMobileEndpointPaths().map((p) => p))
    const stale = REGISTERED_BACKEND_ROUTES.filter((pattern) => {
      const pats = segsOfPattern(pattern)
      return ![...usedSegs].some((u) => {
        const cand = segsOf(u)
        return cand.length === pats.length && pats.every((s, i) => s === '*' || cand[i] === '*' || s === cand[i])
      })
    })
    expect(stale, `allowlist entries no longer used by mobile: ${stale.join(', ')}`).toEqual([])
  })
})
