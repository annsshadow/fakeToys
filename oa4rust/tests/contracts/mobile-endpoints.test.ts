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
  // 流程 surface 列表（processplatform_assemble_surface/routes.rs，GET/POST 见后端注册）
  '/processplatform/assemble/surface/task/list/my/paging/{page}/size/{size}',
  '/processplatform/assemble/surface/taskcompleted/list/my/paging/{page}/size/{size}',
  '/processplatform/assemble/surface/work/list/my/paging/{page}/size/{size}',
  // 流程引擎审批（processplatform_service_processing/routes.rs，桌面 E2E 实跑通过）
  '/task/{id}/complete',
  '/task/{id}/reject',
  // IM 会话（message_assemble_communicate/routes.rs）
  '/message/assemble/communicate/im/conversation/list/my',
  '/message/assemble/communicate/im/msg/list/{page}/size/{size}',
  '/message/assemble/communicate/im/msg',
  '/message/assemble/communicate/im/conversation/{id}/read',
  // 文件（file_assemble_control/routes.rs）
  '/file/assemble/control/file/list/{id}',
  '/file/assemble/control/file/{id}/download',
  // 组织（organization_assemble_control u2 路由）
  '/organization/assemble/control/person/list/like/mockputtopost',
  '/organization/assemble/control/person/{flag}',
  // 通用（general crate）
  '/general/dict/list',
  // 论坛（bbs_assemble_control/routes.rs，o2 移动契约）
  '/bbs/assemble/control/mobile/view/all',
  // 论坛主题详情/回帖/发帖（bbs_assemble_control/routes.rs + lib.rs 既有业务路由）
  '/bbs/assemble/control/subject/view/{id}',
  '/bbs/assemble/control/reply/list/sub/{id}',
  '/bbs/assemble/control/reply/create',
  '/bbs/assemble/control/topic/create',
  '/bbs/assemble/control/forum/view/all',
  // 我的收藏（program collect 族：collect_list 已滤软删、collect_delete 软删）
  '/program/collect/list',
  '/program/collect/delete/{id}',
  // IM 发起单聊（message_assemble_communicate，创建 single 会话）
  '/message/assemble/communicate/im/conversation',
  // 流程发起（processplatform designer + service_processing，桌面 ProcessWork 同源端点）
  '/processplatform/assemble/designer/list/{category}',
  '/processplatform/assemble/designer/get/{id}',
  '/form/{id}',
  '/processplatform/service/processing/work',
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
  // 会议（meeting_assemble_control/routes.rs）——F2
  '/meeting/assemble/control/meeting/list/apply/{page}/size/{size}',
  '/meeting/assemble/control/meeting/list/invited/wait',
  '/meeting/assemble/control/meeting/list/wait/confirm',
  '/meeting/assemble/control/meeting/list/coming/day/{count}',
  '/meeting/assemble/control/meeting/{id}',
  '/meeting/assemble/control/meeting/{id}/accept',
  '/meeting/assemble/control/meeting/{id}/reject',
  '/meeting/assemble/control/meeting/{id}/confirm/allow',
  '/meeting/assemble/control/meeting/{id}/confirm/deny',
  '/meeting/assemble/control/meeting/{id}/checkin',
  '/meeting/assemble/control/meeting/{id}/checkin/code',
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
  // 组织增强：单位 / 群组 / 身份 / 角色——F1
  '/unit/list/all',
  '/unit/list/unit/tree',
  '/organization/assemble/control/group/list/like',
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
  '/queryview/bundle/v2/{view}/{id}',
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
  '/bbs/assemble/control/subject/search/list/page/{page}/count/{count}',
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
  '/document/filter/list/{page}/size/{size}/manager',
  '/document/publish/{id}',
  '/document/publish/{id}/cancel',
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
  for (const file of files) {
    const text = readFileSync(file, 'utf8')
    // HTTP 方法调用与上传调用（首参为端点路径）
    for (const m of text.matchAll(/\b(?:mapi|api)\.(?:get|post|put|delete|upload)[^(`'"]*\(\s*[`'"](\/[A-Za-z0-9_\-\/${}.]+)/g)) {
      paths.add(m[1]!)
    }
    // URL 构造器：getApiBase() 拼接的 downloadUrl 等端点
    for (const m of text.matchAll(/getApiBase\(\)\}\s*(\/[A-Za-z0-9_\-\/${}.]+)/g)) {
      paths.add(m[1]!)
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
    const unregistered = used.filter((p) => !matchesAnyRegistered(p))
    // 已知豁免：纯静态文本里出现的非端点片段（本应没有——出现即说明有 404 风险）。
    expect(unregistered).toEqual([])
  })

  it('each mobile business family has at least one live endpoint pinned', () => {
    const used = collectMobileEndpointPaths().join('\n')
    for (const family of [
      'authentication',
      'processplatform/assemble/surface',
      '/task/',
      'message/assemble/communicate/im',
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
