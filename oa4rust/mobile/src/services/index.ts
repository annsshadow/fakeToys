// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 移动端业务 API 层（精选子集）。
 *
 * 所有端点均对齐 oa4rust 后端已注册的 axum 路由（各 crate 的 routes.rs /
 * u2_router.rs / lib.rs 中的 .route 注册），与桌面端 E2E 实跑通过的流程端点一致
 * （/task/{id}/complete|reject、processplatform service/processing、
 * message im 族），确保移动端每个按钮打到真实存在的后端能力，而不是 404 的
 * "约定式"路径。类型（OAUser）复用 @oa4rust/sdk 的既有契约。
 */

import type { ApiResponse, OAUser } from '@oa4rust/core'
import { getApiBase, mapi } from './http'

/**
 * 后端分页信封在分页列表端点附带顶层 count（本页条数；
 * 见 shared::response::ActionResult::legacy_success）。sdk 的 ApiResponse
 * 未声明该字段，这里做最小扩展供列表页读取。
 */
export type EnvelopeList<T> = ApiResponse<T[]> & { count?: number; size?: number }

function list<T>(p: Promise<ApiResponse<T[]>>): Promise<EnvelopeList<T>> {
  return p as Promise<EnvelopeList<T>>
}

// ─────────────────────────────────────────────────────────────
// 认证（移动端登录/会话）
// ─────────────────────────────────────────────────────────────
export const authApi = {
  // 不丢弃响应：登录失败是 HTTP 200 + ActionResult 错误信封（type:'error'+message），
  // 由 http.ts parseEnvelope 拦截抛出，store 才能提示真实原因。
  login: (data: { credential: string; password: string; captchaId?: string; captchaAnswer?: string }) =>
    mapi.post<never>('/authentication/login', data, { requireAuth: false }),
  logout: () => mapi.post<never>('/authentication/logout', null, { requireAuth: false, discardResponse: true }),
  who: () => mapi.get<OAUser>('/authentication/who', { requireAuth: false }),
  refresh: () => mapi.post<never>('/authentication/refresh', null, { requireAuth: false, discardResponse: true }),
  captcha: () => mapi.get<{ image: string; id: string }>('/authentication/captcha', { requireAuth: false }),
  // PUT /person/password（修改密码 API 契约，desktop Personal.vue 同端点）
  changePassword: (data: { oldPassword: string; newPassword: string }) => mapi.put<never>('/person/password', data),
  // GET /personal/info：个人资料原始值（personal_extend routes.rs:34 → personal::get_info）
  info: () => mapi.get<{ name?: string; mobile?: string; email?: string; icon?: string }>('/personal/info'),
  // PUT /personal/update：省略字段保留原值、空串才是清空（personal.rs update_info），调用方只传脏字段
  updateProfile: (data: { name?: string; mobile?: string; email?: string }) =>
    mapi.put<never>('/personal/update', data),
}

// ─────────────────────────────────────────────────────────────
// 流程（待办 / 已办 / 我发起的 + 审批）
//
// 列表读 surface 新栈 x_task / x_taskcompleted / x_work（与桌面 ProcessWork.vue 一致）；
// 审批走 service/processing 引擎的 /task/{id}/complete|reject
// （桌面 E2E workflow-runtime 实跑通过的真实流程端点）。
// ─────────────────────────────────────────────────────────────
export interface ProcessTaskRow {
  id: string
  work?: string
  title?: string
  processName?: string
  taskStatus?: string
  createTime?: string
  [key: string]: unknown
}
export interface ProcessWorkRow {
  id: string
  title?: string
  processName?: string
  applicationName?: string
  workStatus?: string
  createTime?: string
  [key: string]: unknown
}

export interface TaskActionPayload {
  data?: Record<string, unknown>
  opinion?: string
  action: 'approve' | 'reject'
}

export const processApi = {
  /** 待我处理（x_task，task_status active/pending/processing）。 */
  pendingList: (page: number, size: number) =>
    list(mapi.get<ProcessTaskRow[]>(`/processplatform/assemble/surface/task/list/my/paging/${page}/size/${size}`)),
  /** 我已办（x_taskcompleted）。 */
  completedList: (page: number, size: number) =>
    list(
      mapi.get<ProcessTaskRow[]>(
        `/processplatform/assemble/surface/taskcompleted/list/my/paging/${page}/size/${size}`,
      ),
    ),
  /** 我发起的（x_work）。GET 为规范读形状（t282），POST 兼容保留。 */
  startedList: (page: number, size: number) =>
    list(
      mapi.get<ProcessWorkRow[]>(`/processplatform/assemble/surface/work/list/my/paging/${page}/size/${size}`),
    ),
  /**
   * 抄送我的（x_read 真源，按登录人过滤）。信封 legacy_success：
   * data 是当前页数组，count 只是当前页行数（t52 教训），不是总数；是否到底看 rows.length。
   */
  readList: (page: number, size: number) =>
    list(mapi.get<ProcessTaskRow[]>(`/processplatform/assemble/surface/read/list/my/paging/${page}/size/${size}`)),
  /** 审批通过：任务置 completed，自动认领下一活动或收尾工作。后端仅读 opinion。 */
  completeTask: (taskId: string, payload?: Omit<TaskActionPayload, 'action'>) =>
    mapi.post<never>(
      `/task/${taskId}/complete`,
      { opinion: payload?.opinion ?? '' },
      {
        discardResponse: true,
      },
    ),
  /** 驳回：任务回退并记录处理意见。后端仅读 opinion。 */
  rejectTask: (taskId: string, payload?: Omit<TaskActionPayload, 'action'>) =>
    mapi.post<never>(
      `/task/${taskId}/reject`,
      { opinion: payload?.opinion ?? '' },
      {
        discardResponse: true,
      },
    ),
  /**
   * 退回（当前办理人）：PUT /processplatform/service/processing/work/v2/{workId}/rollback
   * （routes.rs 注册，u2::work_v2_id_rollback），body { reason }。后端有状态机守卫与
   * 归属门，恢复到上一节点重新审批并保留原意见；与桌面端 ApprovalTaskDetail 同一端点。
   */
  rollbackTask: (workId: string, reason: string) =>
    mapi.put<never>(
      `/processplatform/service/processing/work/v2/${encodeURIComponent(workId)}/rollback`,
      { reason },
      {
        discardResponse: true,
      },
    ),
  /** 可发起的流程清单：发起专用端点返回全部启用流程（不受 designer/list/all 默认 20 项限制）。 */
  startableProcesses: () =>
    list(mapi.get<Record<string, unknown>[]>('/processplatform/service/processing/startable')),
  /** 可选审批人（通用申请等流程必填）。 */
  approvers: (name = '') =>
    list(
      mapi.get<Record<string, unknown>[]>('/processplatform/service/processing/approvers', {
        params: name.trim() ? { name: name.trim() } : undefined,
      }),
    ),
  /** 流程定义（用于取绑定表单 flag）。 */
  getProcess: (processId: string) =>
    mapi.get<Record<string, unknown>>(`/processplatform/assemble/designer/get/${processId}`),
  /** 表单定义（moduleList JSON；移动端做简版渲染）。 */
  getForm: (formFlag: string) => mapi.get<Record<string, unknown>>(`/form/${formFlag}`),
  /** 发起：创建工作实例，返回 work id（与桌面 submitStart 一致）。 */
  /** idempotencyKey（t31）：客户端稳定键，服务端按 (creator, key) 去重，失败重试复用同键只建一单。 */
  /** #677：通用申请等需指定审批人的流程，随建单请求传入 approver。 */
  startWork: (
    processId: string,
    title: string,
    idempotencyKey?: string,
    options?: { approver?: string; formData?: Record<string, unknown> },
  ) =>
    mapi.post<{ id?: string }>('/processplatform/service/processing/work', {
      process: processId,
      title,
      ...(idempotencyKey ? { idempotencyKey } : {}),
      ...(options?.approver ? { approver: options.approver } : {}),
      ...(options?.formData ? { formData: options.formData } : {}),
    }),
  /** 填报：把表单数据写回工作实例（仅当流程绑定了表单时调用）。 */
  saveWorkData: (workId: string, values: Record<string, unknown>) =>
    mapi.put<never>(`/processplatform/service/processing/data/work/${workId}`, values, { discardResponse: true }),
  /** 工作详情：表单数据（x_data，按 work id）。 */
  workData: (workId: string) =>
    mapi.get<Record<string, unknown>>(`/processplatform/assemble/surface/data/work/${workId}`),
  /** 工作详情：附件清单（PP_C_ATTACHMENT，按 work id）。 */
  attachments: (workId: string) =>
    list(mapi.get<Record<string, unknown>[]>(`/processplatform/assemble/surface/attachment/list/work/${workId}`)),
  /** 工作详情：流转记录（PP_C_RECORD，按 workOrWorkCompleted）。 */
  records: (workId: string) =>
    list(
      mapi.get<Record<string, unknown>[]>(
        `/processplatform/assemble/surface/record/list/workorworkcompleted/${workId}`,
      ),
    ),
  /** 工作详情：工作日志（PP_C_WORKLOG，按 workOrWorkCompleted）。 */
  worklogs: (workId: string) =>
    list(
      mapi.get<Record<string, unknown>[]>(
        `/processplatform/assemble/surface/worklog/list/workorworkcompleted/${workId}`,
      ),
    ),
}

// ─────────────────────────────────────────────────────────────
// ─────────────────────────────────────────────────────────────
// ─────────────────────────────────────────────────────────────
// 文件 / 文档
// ─────────────────────────────────────────────────────────────
export interface FileRow {
  id: string
  name?: string
  path?: string
  size?: number
  creator?: string
  createTime?: string
  [key: string]: unknown
}

export const fileApi = {
  /** folderId 对应 x_file.folder_id（移动端以当前用户 unique 作为"我的文件"目录）。 */
  fileList: (folderId: string) => list(mapi.get<FileRow[]>(`/file/assemble/control/file/list/${folderId}`)),
  /** 真实下载路由；拼 apiBase 以支持原生 App / 小程序绝对地址场景。 */
  fileDownloadUrl: (fileId: string) => `${getApiBase()}/file/assemble/control/file/${fileId}/download`,
  /**
   * 二进制上传：multipart（file 字段 + 可选 name）写入附件存储 FILE_FILE。
   * filePath 为本端临时文件路径（uni.chooseImage/chooseMessageFile 返回值）。
   * 落点是附件存储（FILE_FILE），而非「我的文件」x_file 列表。
   */
  upload: (folderId: string, filePath: string, fileName: string) =>
    mapi.upload<Record<string, unknown>>(`/attachment/upload/folder/${folderId}`, filePath, {
      name: 'file',
      formData: { name: fileName },
    }),
  /** 附件存储 FILE_FILE：当前用户的附件清单（上传落点即在此列出，而非 x_file）。 */
  attachmentList: (owner: string) => list(mapi.get<FileRow[]>(`/attachment/list/editor/${owner}`)),
  /** 附件存储 FILE_FILE 下载（拼 apiBase 支持原生 App / 小程序绝对地址）。 */
  attachmentDownloadUrl: (attId: string) => `${getApiBase()}/attachment/${attId}/download`,
}

// ─────────────────────────────────────────────────────────────
// 考勤（移动端本人打卡）
// ─────────────────────────────────────────────────────────────
export interface AttendancePreCheck {
  date?: string
  group?: { id?: string; groupName?: string; checkType?: string; workPlaceIdList?: string } | null
  canCheckIn?: boolean
  records?: Array<{
    id?: string
    checkInType?: string
    checkInResult?: string
    sourceType?: string
    createTime?: string
  }>
}

export const attendanceApi = {
  /** 今日状态：命中考勤组 + 今日已有打卡记录。 */
  preCheck: () => mapi.get<AttendancePreCheck>('/attendance/assemble/control/v2/mobile/check/pre'),
  /** 打卡：checkInType 取 'checkIn'（上班）/ 'checkOut'（下班）；重复打卡返回 duplicated=true。 */
  check: (checkInType: 'checkIn' | 'checkOut') =>
    mapi.post<{ id?: string; duplicated?: boolean }>('/attendance/assemble/control/v2/mobile/check', {
      checkInType,
      sourceType: '移动端',
    }),
  /** 出勤统计（按日聚合，工作台今日概览用）。 */
  statistics: () =>
    list(
      mapi.get<Array<{ date?: string; records?: number; status?: string }>>(
        '/attendance/assemble/control/statistics/list',
      ),
    ),
  /** v2 我的月度统计（本人，body 可传 year/month，缺省当前月）。 */
  myStatistic: (payload: Record<string, unknown> = {}) =>
    mapi.post<Record<string, unknown>>('/attendance/assemble/control/v2/my/statistic', payload),
  /** v2 我的考勤明细（本人，body 可传 date）。 */
  myDetailList: (payload: Record<string, unknown> = {}) =>
    list(mapi.post<Array<Record<string, unknown>>>('/attendance/assemble/control/v2/my/detail/list', payload)),
  /** v2 考勤模块版本（用于客户端能力判定）。 */
  myVersion: () => mapi.get<{ version?: string }>('/attendance/assemble/control/v2/my/version'),
  /**
   * 外勤打卡（POST /attendance/assemble/control/v2/mobile/check/%20from/out，
   * o2 原契约路径字面含空格，后端同 handler 兼容 %20 编码形态；sourceType 记为「外部设备」）。
   */
  checkFromOut: (checkInType: 'checkIn' | 'checkOut') =>
    mapi.post<{ id?: string; duplicated?: boolean; fromOut?: boolean }>(
      '/attendance/assemble/control/v2/mobile/check/%20from/out',
      { checkInType, sourceType: '外部设备' },
    ),
  /** 自助假期申请（POST selfholidaysimple，INSERT x_attendance_selfholiday，person 取会话）。 */
  selfHolidayApply: (payload: { holidayDate: string; reason?: string }) =>
    mapi.post<Record<string, unknown>>('/attendance/assemble/control/selfholidaysimple', payload),
}

// ─────────────────────────────────────────────────────────────
// 组织（通讯录）
// ─────────────────────────────────────────────────────────────
export interface PersonRow {
  id?: string
  unique?: string
  flag?: string
  name?: string
  mobile?: string
  email?: string
  [key: string]: unknown
}
/** 团队写路由（POST/DELETE /org/team/members、PUT /org/team/leader）的成功信封字段。 */
export interface TeamWriteResult {
  leaderId?: string
  added?: number
  skipped?: number
  removed?: number
  previousLeaderId?: string
  moved?: number
  [key: string]: unknown
}

/** 团队写路由的 personList 归一：单个 flag 与数组都接受，去掉空值（后端要求非空字符串数组）。 */
function teamFlags(personList: string | string[] | undefined): string[] {
  const raw = Array.isArray(personList) ? personList : personList === undefined ? [] : [personList]
  return raw.filter((flag): flag is string => typeof flag === 'string' && flag.trim() !== '')
}

export interface UnitRow {
  id?: string
  name?: string
  parentId?: string
  level?: number
  [key: string]: unknown
}
export interface NamedRow {
  id?: string
  name?: string
  [key: string]: unknown
}

export const orgApi = {
  /** 全员 / 按姓名模糊搜索（POST mockputtopost 别名，body.key 为空返回全员）。 */
  personSearch: (key?: string) =>
    list(mapi.post<PersonRow[]>('/organization/assemble/control/person/list/like/mockputtopost', { key })),
  /** 人员详情。 */
  personDetail: (flag: string) => mapi.get<PersonRow>(`/organization/assemble/control/person/${flag}`),
  /** 单位清单（对象数组 id/name/parentId/level；/unit/list/all 只回裸 id 字符串，无法渲染名称）。 */
  unitList: () => list(mapi.get<UnitRow[]>('/unit/list/all/object')),
  /** 单位树（后端此路由仅注册 POST）。 */
  unitTree: () => list(mapi.post<UnitRow[]>('/unit/list/unit/tree', {})),
  /** 群组清单（走 o2 mockputtopost 别名 GET；直连 /group/list/like 需要 JSON body，GET 会 415）。 */
  groupList: () => list(mapi.get<NamedRow[]>('/organization/assemble/control/group/list/like/mockputtopost')),
  /** 某群组的下级（嵌套）。 */
  groupSubNested: (flag: string) =>
    list(mapi.get<NamedRow[]>(`/organization/assemble/control/group/list/${flag}/sub/nested`)),
  /** 某人的身份清单。 */
  personIdentities: (personFlag: string) =>
    list(mapi.get<NamedRow[]>(`/organization/assemble/control/identity/list/person/${personFlag}`)),
  /** 某人的角色清单。 */
  personRoles: (personFlag: string) =>
    list(mapi.get<NamedRow[]>(`/organization/assemble/control/role/list/person/${personFlag}`)),
  /** 按单位直查人员（POST /person/list/unit/sub/direct/object，o2 对象查询契约）。 */
  personByUnitDirect: (unitList: string[]) =>
    list(mapi.post<PersonRow[]>('/person/list/unit/sub/direct/object', { unitList })),
  /** 按单位嵌套查人员（含下级单位）。 */
  personByUnitNested: (unitList: string[]) =>
    list(mapi.post<PersonRow[]>('/person/list/unit/sub/nested/object', { unitList })),
  /** 团队归属成员：后端 GET /org/team/members 按当前会话 person_unique 的 leader_id/team_name 过滤，无归属返回空数组。 */
  teamMembers: async () => {
    const res = await mapi.get<{ members?: PersonRow[] }>('/org/team/members')
    return { ...res, data: Array.isArray((res as any)?.data?.members) ? (res as any).data.members : [] }
  },
  /** 团队加成员（POST /org/team/members；personList 为人员 id/name，teamName 仅显示名）。 */
  teamAddMembers: (personList: string | string[], opts?: { teamName?: string; leaderId?: string }) =>
    mapi.post<TeamWriteResult>('/org/team/members', {
      personList: teamFlags(personList),
      ...(typeof opts?.teamName === 'string' && opts.teamName ? { teamName: opts.teamName } : {}),
      ...(typeof opts?.leaderId === 'string' && opts.leaderId ? { leaderId: opts.leaderId } : {}),
    }),
  /** 团队移出成员（DELETE /org/team/members，body.personList 必填；DELETE 也支持 JSON 体）。 */
  teamRemoveMembers: (personList: string | string[], opts?: { leaderId?: string }) =>
    mapi.deleteWithBody<TeamWriteResult>('/org/team/members', {
      personList: teamFlags(personList),
      ...(typeof opts?.leaderId === 'string' && opts.leaderId ? { leaderId: opts.leaderId } : {}),
    }),
  /** 转移团队负责人（PUT /org/team/leader，newLeaderId 必填）。 */
  teamSetLeader: (newLeaderId: string, opts?: { teamName?: string; leaderId?: string }) =>
    mapi.put<TeamWriteResult>('/org/team/leader', {
      newLeaderId,
      ...(typeof opts?.teamName === 'string' && opts.teamName ? { teamName: opts.teamName } : {}),
      ...(typeof opts?.leaderId === 'string' && opts.leaderId ? { leaderId: opts.leaderId } : {}),
    }),
  /** 全量人员（o2 全量对象查询）。 */
  personAll: () => list(mapi.get<PersonRow[]>('/person/list/all/object')),
  /** 最近登录人员（活跃度）。 */
  personLoginRecent: () => list(mapi.post<PersonRow[]>('/person/list/login/recent/object', {})),
}

// ─────────────────────────────────────────────────────────────
// 公告（x_ai_ann，ai crate 已注册实装路由）
// ─────────────────────────────────────────────────────────────
export interface AnnRow {
  id?: string
  title?: string
  content?: string
  category?: string
  status?: string
  creator?: string
  createTime?: string
  [key: string]: unknown
}

export const annApi = {
  /** 公告列表（create_time 倒序，后端实表 x_ai_ann）。 */
  list: () => list(mapi.get<AnnRow[]>('/ai/assemble/control/ann/list')),
}

// ─────────────────────────────────────────────────────────────
// 日历（阶段 G / F3：我的日历 + 日程事件）
// ─────────────────────────────────────────────────────────────
export interface CalendarRow {
  id: string
  name?: string
  type?: string
  [key: string]: unknown
}
export interface CalendarEventRow {
  id: string
  title?: string
  startTime?: string
  endTime?: string
  calendarId?: string
  [key: string]: unknown
}

/** #586：与桌面 calendarService.listEvents 同口径的区间/续页查询参数。 */
export interface CalendarEventListQuery {
  startTime?: string
  endTime?: string
  page?: number
  size?: number
}

function calendarEventListQuery(query?: CalendarEventListQuery): string {
  if (!query) return ''
  const params = new URLSearchParams()
  if (query.startTime) params.set('start_time', query.startTime)
  if (query.endTime) params.set('end_time', query.endTime)
  if (query.page !== undefined) params.set('page', String(query.page))
  if (query.size !== undefined) params.set('size', String(query.size))
  const qs = params.toString()
  return qs ? `?${qs}` : ''
}

export const calendarApi = {
  /** 我的日历。 */
  myCalendars: () => list(mapi.get<CalendarRow[]>('/calendar_assemble_control/calendar/list/my')),
  /** 新建个人日历（core calendar entity/create，body: name/type；后端 type 必填）。 */
  // 与 myCalendars 的 list/my 同源（均写/读 cal_calendar），避免 core entity 写 x_cal_calendar 双表漂移
  // #579：与桌面默认对齐，显式写入非空 target/color，避免后端按非可空 String 读取时 panic。
  create: (name: string, options?: { target?: string; color?: string }) =>
    mapi.post<CalendarRow>('/calendar_assemble_control/calendar', {
      name,
      type: 'person',
      target: options?.target ?? '',
      color: options?.color ?? '#1462be',
    }),
  /** 公开日历。 */
  publicCalendars: () => list(mapi.get<CalendarRow[]>('/calendar_assemble_control/calendar/list/public')),
  calendarDetail: (id: string) => mapi.get<CalendarRow>(`/calendar_assemble_control/calendar/${id}`),
  /** 事件列表（filter，body 传时间范围；后端此路由仅注册 PUT）。 */
  eventsFilter: (payload: Record<string, unknown>) =>
    list(mapi.put<CalendarEventRow[]>('/calendar_assemble_control/event/list/filter', payload)),
  eventDetail: (id: string) => mapi.get<CalendarEventRow>(`/calendar_assemble_control/event/${id}`),
  /** iCalendar(RFC5545) 内容。 */
  eventRfc: (id: string) => mapi.get<{ rfc?: string }>(`/calendar_assemble_control/event/rfc/${id}`),
  /** 日历控制配置。 */
  controlConfig: () => mapi.get<Record<string, unknown>>('/calendar_assemble_control/get/control/config'),
  /** 我可见的日历清单（控制面）。 */
  controlCalendars: () => list(mapi.get<CalendarRow[]>('/calendar_assemble_control/list/control/calendars')),
  /** 按日历取事件（core calendar 事件族；#586 支持区间/续页透传）。 */
  coreEventList: (calendarId: string, query?: CalendarEventListQuery) =>
    list(mapi.get<CalendarEventRow[]>(`/calendar/event/list/${calendarId}${calendarEventListQuery(query)}`)),
  /** 新建事件（core calendar，body: calendarId/title/startTime/endTime/location）。 */
  coreEventCreate: (payload: Record<string, unknown>) =>
    mapi.post<CalendarEventRow>('/calendar/event/create', payload),
  /** 删除事件（core calendar，body: id）。 */
  coreEventRemove: (id: string) => mapi.post<CalendarEventRow>('/calendar/event/remove', { id }),
  // 与 myCalendars 的 list/my 同源（CAL_CALENDAR）：改名/删除都走 calendar crate 的 update/remove，
  // 不绕 calendar_assemble_control 控制面（该处 update 是 405、ismanager 是 404）。
  /** 改名个人日历（body: id/name；后端按 createor 校验属主）。 */
  rename: (calendarId: string, name: string) => mapi.post<CalendarRow>('/calendar/calendar/update', { id: calendarId, name }),
  /** 删除个人日历（body: id；后端把 status 置 CLOSED）。 */
  remove: (calendarId: string) => mapi.post<CalendarRow>('/calendar/calendar/remove', { id: calendarId }),
}

// ─────────────────────────────────────────────────────────────
// 门户表面 / 查询表面 / 内容 CMS（阶段 G / F4：只读浏览）
// ─────────────────────────────────────────────────────────────
export const portalApi = {
  /** 门户页面清单。 */
  pageList: (portal: string) =>
    list(mapi.get<Record<string, unknown>[]>(`/portal/assemble/surface/page/list/portal/${portal}`)),
  pageDetail: (id: string) => mapi.get<Record<string, unknown>>(`/portal/assemble/surface/page/v2/${id}`),
  /** 移动端页面视图（含移动布局）。 */
  pageMobile: (id: string) => mapi.get<Record<string, unknown>>(`/portal/assemble/surface/page/v2/${id}/mobile`),
  pageByFlag: (flag: string, portalFlag: string) =>
    mapi.get<Record<string, unknown>>(`/portal/assemble/surface/page/v2/${flag}/portal/${portalFlag}`),
}

export const queryviewApi = {
  /** 视图清单（按查询 flag 过滤；'all' 表示不限）。 */
  viewList: (queryFlag: string) =>
    list(mapi.get<Record<string, unknown>[]>(`/queryview/view/list/query/${queryFlag}`)),
  /** 执行视图（handler 只读 id，view 段为语义占位）。 */
  execute: (view: string, id: string) => mapi.get<Record<string, unknown>>(`/queryview/execute/${view}/${id}`),
  /** 分页执行。 */
  executeV2: (view: string, id: string, page: number, size: number) =>
    mapi.get<Record<string, unknown>>(`/queryview/execute/v2/${view}/${id}/${page}/${size}`),
  /** 视图 + 数据一次性返回。 */
  bundle: (view: string, id: string) => mapi.get<Record<string, unknown>>(`/queryview/bundle/${view}/${id}`),
  /** 后端仅注册 POST /queryview/bundle/v2/{view}（body 可带 id），与桌面 queryViewApi 同形。 */
  bundleV2: (view: string, id?: string) =>
    mapi.post<Record<string, unknown>>(`/queryview/bundle/v2/${view}`, id ? { id } : {}),
  /** 查询清单。 */
  list: () => list(mapi.get<Record<string, unknown>[]>('/queryview/list')),
}

export const cmsApi = {
  /** CMS 栏目清单。 */
  columnList: () => list(mapi.get<Record<string, unknown>[]>('/cms/core/entity/column/list')),
  /** 栏目管理清单（含未发布）。 */
  columnManagerList: () => list(mapi.get<Record<string, unknown>[]>('/cms/core/entity/column_manager/list')),
  /** 文档全文检索（后端 GET，条件走 query：q 关键字 + limit）。 */
  documentSearch: (q: string, limit = 20) =>
    list(
      mapi.get<Record<string, unknown>[]>('/cms_assemble_control/document/search', {
        params: { q, limit: String(limit) },
      }),
    ),
}

// ─────────────────────────────────────────────────────────────
// 回收站 / 搜索 / 统计（阶段 G / F5）
// ─────────────────────────────────────────────────────────────
export const recycleApi = {
  list: () => list(mapi.get<Record<string, unknown>[]>('/recycle/list')),
  detail: (id: string) => mapi.get<Record<string, unknown>>(`/recycle/${id}`),
  remove: (id: string) => mapi.delete<Record<string, unknown>>(`/recycle/delete/${id}`),
  /** 恢复回收站条目（POST /recycle/resume/{id}，file_assemble_control::recycle_id_resume）。 */
  resume: (id: string) => mapi.post<Record<string, unknown>>(`/recycle/resume/${id}`),
  /** 清空回收站（后端此路由仅注册 DELETE）。 */
  empty: () => mapi.delete<never>('/recycle/empty', { discardResponse: true }),
}

export const searchApi = {
  /** 全局检索（queryview，后端仅注册 POST，读取键为 key）。 */
  global: (keyword: string) => list(mapi.post<Record<string, unknown>[]>('/queryview/search', { key: keyword })),
}

export const statisticsApi = {
  /** 考勤统计周期清单。 */
  attendanceCycles: () =>
    list(mapi.get<Record<string, unknown>[]>('/attendance/assemble/control/attendancestatisticalcycle/list/all')),
  /** 某月统计明细。 */
  attendanceCycleDetail: (year: number, month: number) =>
    mapi.get<Record<string, unknown>>(
      `/attendance/assemble/control/attendancestatisticalcycle/cycleDetail/${year}/${month}`,
    ),
  /** 个人月度统计（dingdingstatistic_person 读端点；原错指 require_admin 触发端点，普通用户必 403）。 */
  attendancePersonMonth: (person: string, year: number, month: number) =>
    list(
      mapi.get<Record<string, unknown>[]>(
        `/attendance/assemble/control/dingdingstatistic/person/${person}/${year}/${month}`,
      ),
    ),
}

// ─────────────────────────────────────────────────────────────
// 推送设备（阶段 G / F5：设备注册状态只读；十类功能8：注册写面）
// ─────────────────────────────────────────────────────────────
export const pushApi = {
  /** 某推送类型下的设备清单。 */
  deviceList: (pushType: string) =>
    list(mapi.get<Record<string, unknown>[]>(`/jpush/assemble/control/device/list/${pushType}`)),
  /** 推送类型配置。 */
  pushTypeConfig: () => mapi.get<Record<string, unknown>>('/jpush/assemble/control/device/config/push/type'),
  /** 推送应用清单。 */
  apps: () => list(mapi.get<Record<string, unknown>[]>('/jpush/assemble/control/list/control/apps')),
  /** 注册推送设备（POST /jpush/device/create，x_jpush_device INSERT）。 */
  deviceCreate: (payload: { userId: string; platform: string; token: string }) =>
    mapi.post<Record<string, unknown>>('/jpush/device/create', payload),
}

/** 本地持久化客户端标识（H5 无厂商推送通道时作为注册 token；首次生成后落 storage）。 */
export function clientDeviceToken(): string {
  const KEY = 'oa4rust_device_token'
  let token = ''
  try {
    token = (uni.getStorageSync(KEY) as string) || ''
  } catch {
    token = ''
  }
  if (!token) {
    token = `h5-${generateRandomSuffix()}`
    try {
      uni.setStorageSync(KEY, token)
    } catch {
      // storage 不可用时降级为会话内临时标识
    }
  }
  return token
}

/**
 * 生成设备标识随机后缀。
 * 安全审计（2026-10）：设备推送 token 属可被重放的凭据，须用密码学安全随机数
 * （Web Crypto `getRandomValues`，H5 环境可用）；原生/小程序目标无 Web Crypto 时
 * 降级 `Math.random`+时间戳（非安全关键路径，仅作注册标识）。
 */
function generateRandomSuffix(): string {
  const g = globalThis as unknown as { crypto?: { getRandomValues?: (a: Uint8Array) => void } }
  if (g.crypto?.getRandomValues) {
    const buf = new Uint8Array(16)
    g.crypto.getRandomValues(buf)
    return Array.from(buf, (b) => b.toString(16).padStart(2, '0')).join('')
  }
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`
}

// ─────────────────────────────────────────────────────────────
// 通用（字典）
// ─────────────────────────────────────────────────────────────
export const generalApi = {
  dictList: () => mapi.get('/general/dict/list'),
}

// ─────────────────────────────────────────────────────────────
// 收藏（program collect 族；轮89 后列表已滤软删）
// ─────────────────────────────────────────────────────────────
export const collectApi = {
  /** 收藏列表（返回全员，客户端按 personId 过滤，与桌面 CollectApp 同口径）。 */
  list: () => list(mapi.get<Record<string, unknown>[]>('/program/collect/list')),
  /** 删除收藏（collect_delete，crud 软删）。 */
  remove: (id: string) => mapi.delete<never>(`/program/collect/delete/${id}`, { discardResponse: true }),
  /**
   * 新建收藏（collect_create）：同 person 同 url 的未删行幂等复用，
   * data.created 区分新建（true）与已存在（false）；title/url 不合法时 400 中文原因由 http 层原样抛出。
   */
  create: (payload: { title: string; url: string }) =>
    mapi.post<{ created?: boolean; id?: string } & Record<string, unknown>>('/program/collect', payload),
}

// ─────────────────────────────────────────────────────────────
// 消息中心（message / message_assemble_communicate；t91 H5）
// ─────────────────────────────────────────────────────────────
/** 当前登录人的即时消息行（后端已按会话人过滤）。 */
export interface MessageRow {
  id?: string
  conversationId?: string
  consume?: string
  content?: string
  sender?: string
  type?: string
  createTime?: string
  /** 收件箱逐条已读态：由后端按 per-person 水位 last_read_time 算出。 */
  isRead?: boolean
  [key: string]: unknown
}

/**
 * 消息中心门面（t125：接 t123 的收件箱读面）。
 * - 收件箱 = 「我是会话成员的消息」：后端按 x_message_conversation_member 收窄、admin 不特赦；
 *   已读态是 per-person 水位（x_message_conversation_ext.last_read_time），不是全局 consumed 列。
 * - 本模块不依赖 store/session（session 反向依赖本模块，静态引入会成环）：身份来自后端会话。
 * - unreadCount 的可选 consume 参数仅为兼容旧调用形态而保留，传入时忽略（禁止写死消费组）。
 */
export const messageApi = {
  unreadCount: (_consume?: string) =>
    mapi.get<{ count?: number; person?: string }>('/message/assemble/communicate/message/inbox/unread/count'),
  listMine: (count = 20, page = 1) =>
    mapi.get<MessageRow[]>(`/message/assemble/communicate/message/inbox/paging/${page}/size/${count}`),
  /** t96：游标续页（cursor = 上一页末行 id），新消息插入顶部时不跳条；保留 listMine 兼容旧调用。 */
  listMineByCursor: (count = 20, cursor?: string) =>
    mapi.get<MessageRow[]>(
      `/message/assemble/communicate/message/inbox/paging/1/size/${count}` +
        (cursor ? `?cursor=${encodeURIComponent(cursor)}` : ''),
    ),
  markConversationRead: (conversationId: string) =>
    mapi.post<{ updated?: number; person?: string }>(
      '/message/assemble/communicate/message/inbox/read',
      { conversationId },
    ),
  /** 历史端点：按消息 id 标记；收件箱已改按会话水位，页面不再调用它。 */
  markRead: (id: string) => mapi.post<never>(`/message/mark_read/${encodeURIComponent(id)}`, {}),
}

// ─────────────────────────────────────────────────────────────
// 草稿箱（PP_C_DRAFT；t110 H5）
// ─────────────────────────────────────────────────────────────
/** 草稿行：后端只投影 id/createTime/updateTime，详情另有 data（xdata JSON 投影）。 */
export interface DraftRow {
  id?: string
  title?: string
  processName?: string
  createTime?: string
  updateTime?: string
  data?: Record<string, unknown>
  [key: string]: unknown
}

/**
 * 草稿箱门面（与桌面 draftService 同端点）。
 * listMine 为 GET .../draft/list/my/paging/{page}/size/{size}（POST 兼容保留）：后端按会话人过滤，
 * legacy_success 的 count 是总数（不是页长），page 从 1 开始（page_window 语义）。
 * get 返回 { id, createTime, updateTime, data }，data 供后续「继续编辑」回填。
 */
export const draftApi = {
  listMine: (page: number, size: number) =>
    list(
      mapi.get<DraftRow[]>(`/processplatform/assemble/surface/draft/list/my/paging/${page}/size/${size}`),
    ),
  get: (id: string) =>
    mapi.get<Record<string, unknown>>(`/processplatform/assemble/surface/draft/${encodeURIComponent(id)}`),
  remove: (id: string) =>
    mapi.delete<never>(`/processplatform/assemble/surface/draft/${encodeURIComponent(id)}`, { discardResponse: true }),
}

/**
 * 内容审核门面（与桌面端 ContentReviewView 同口径）：
 * 列表 POST /document/filter/list/{page}/size/{size}/manager；
 * 通过 PUT /document/publish/{id}；退回 PUT /document/publish/{id}/cancel。
 * 退回意见非空时改走 PUT /document/publish/{id}/cancel/review：后端先把 opinion
 * 写入 x_cms_review_audit 再撤回（document_u2_publish_cancel_review），避免意见被丢弃。
 */
export const contentCenter = {
  // #641：按服务端分页/筛选参数请求，不再固定首屏 1/50。
  listForReview: (params?: { page?: number; size?: number; keyword?: string; type?: string }) => {
    const page = params?.page ?? 1
    const size = params?.size ?? 50
    const body: Record<string, unknown> = {}
    if (params?.keyword) body.keyword = params.keyword
    if (params?.type) body.type = params.type
    return list(mapi.post<Record<string, unknown>[]>("/document/filter/list/" + page + "/size/" + size + "/manager", body))
  },
  approve: (id: string) =>
    mapi.put<Record<string, unknown>>(`/document/publish/${id}`, {}),
  reject: (id: string, opinion?: string) => {
    const reason = opinion?.trim()
    return reason
      ? mapi.put<Record<string, unknown>>(`/document/publish/${id}/cancel/review`, { opinion: reason })
      : mapi.put<Record<string, unknown>>(`/document/publish/${id}/cancel`, {})
  },
}

export const apis = {
  auth: authApi,
  process: processApi,
  file: fileApi,
  attendance: attendanceApi,
  org: orgApi,
  ann: annApi,
  general: generalApi,
  calendar: calendarApi,
  portal: portalApi,
  queryview: queryviewApi,
  cms: cmsApi,
  recycle: recycleApi,
  search: searchApi,
  statistics: statisticsApi,
  push: pushApi,
  collect: collectApi,
  message: messageApi,
  draft: draftApi,
  contentCenter,
}

export default apis
