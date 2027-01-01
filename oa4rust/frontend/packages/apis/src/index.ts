// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * @oa4rust/apis — 业务 API 层（精选模块）
 *
 * 端点路径以 oa4rust 后端实际注册的 axum 路由为准（各 crate 的 routes.rs /
 * u2_router.rs / lib.rs 中的 .route 注册）：有真实路由的方法已对齐；
 * 后端未实现的遗留表面用 @dead 注释标出（调用将 404）。
 * 注意：桌面端视图实际直接经 @oa4rust/sdk 的 api 调字面路径，本包当前无视图消费方。
 */

import { api, type PagedResponse } from '@oa4rust/sdk'
/** Unified request helper - reduces duplication across all API modules */
export const createRequest = (prefix: string) => (method: string, path: string, body?: unknown) => {
  const url = prefix + path
  const methodUpper = method.toUpperCase()
  const hasBody = body !== null && body !== undefined

  // 可测试的分支：根据 HTTP 方法分发请求
  switch (methodUpper) {
    case 'GET': {
      const getUrl = url
      return api.get(getUrl)
    }
    case 'POST': {
      const postUrl = url
      const postBody = hasBody ? body : undefined
      return api.post(postUrl, postBody)
    }
    case 'PUT': {
      const putUrl = url
      const putBody = hasBody ? body : undefined
      return api.put(putUrl, putBody)
    }
    case 'DELETE': {
      const deleteUrl = url
      return api.delete(deleteUrl)
    }
    default: {
      const defaultUrl = url
      return api.get(defaultUrl)
    }
  }
}
// ─────────────────────────────────────────────────────────────
// 认证模块 (28 routes)
// ─────────────────────────────────────────────────────────────
export const authApi = {
  login: (data: { credential: string; password: string; captchaId?: string; captchaAnswer?: string }) =>
    api.post('/authentication/login', data, { requireAuth: false }),
  logout: () => api.post('/authentication/logout', null, { requireAuth: false, discardResponse: true }),
  who: () => api.get<import('@oa4rust/sdk').OAUser>('/authentication/who', { requireAuth: false }),
  refresh: () => api.post<never>('/authentication/refresh', null, { requireAuth: false, discardResponse: true }),
  captcha: () => api.get<{ image: string; id: string }>('/authentication/captcha', { requireAuth: false }),
  captchaSize: (w: number, h: number) =>
    api.get<{ image: string; id: string }>(`/authentication/captcha/width/${w}/height/${h}`, {
      requireAuth: false,
    }),
  oauthList: () => api.get('/authentication/oauth/list'),
  sso: (data: unknown) => api.post('/authentication/sso', data),
  twoFactor: (data: unknown) => api.post('/authentication/two_factor', data),
  switchUser: (targetUnique: string) =>
    api.post<{ data: import('@oa4rust/sdk').OAUser }>('/authentication/switchuser', { targetUnique }),
  groupList: () => api.get('/authentication/group/list'),
  roleList: () => api.get('/authentication/role/list'),
  unitList: () => api.get('/authentication/unit/list'),
  checkToken: (data: { token: string }) => api.post('/authentication/check/token', data),
  safeLogout: () => api.post('/authentication/safe/logout', null),
  request: createRequest('/authentication'),
}

// ─────────────────────────────────────────────────────────────
// 组织模块 (226 routes)
// ─────────────────────────────────────────────────────────────
export const orgApi = {
  groupList: (flag?: string, count?: number) =>
    api.get(`/organization/assemble/control/group/list/${flag || ''}/next/${count || 20}`),
  groupDetail: (flag: string) => api.get(`/organization/assemble/control/group/${flag}`),
  // 后端实际注册的是 group/list/{flag}/sub|sup/nested（organization_assemble_control
  // src/lib.rs:5516-5518）；旧路径 group/{flag}/... 从未注册，按真实契约纠正。
  groupSub: (flag: string) => api.get(`/organization/assemble/control/group/list/${flag}/sub/nested`),
  groupSup: (flag: string) => api.get(`/organization/assemble/control/group/list/${flag}/sup/nested`),
  // t9 P0#3：后端 u2_router.rs 注册 PUT（POST 仅 mockputtopost 兼容别名），不得改回 POST。
  groupAddMember: (flag: string, data: unknown) =>
    api.put(`/organization/assemble/control/group/${flag}/add/member`, data),
  groupDeleteMember: (flag: string, data: unknown) =>
    api.put(`/organization/assemble/control/group/${flag}/delete/member`, data),

  // 人员
  /**
   * 分页人员列表（后端 POST person/list/filter/{page}/size/{size}；keyword 无后端字段，
   * 保留参数但不下发）。
   *
   * `count` 是后端 `person_list_filter_paging` 的 COUNT(*) 字段，不是 `total`；
   * 这里不要套 `PagedResponse`——那是另一套字段名，读 `total` 会永远 undefined。
   */
  personList: (page: number, size: number, _keyword?: string) =>
    api.post<{ count: number; page: number; size: number; data: import('@oa4rust/sdk').OAUser[] }>(
      `/organization/assemble/control/person/list/filter/${page}/size/${size}`,
      {},
    ),
  personDetail: (id: string) => api.get(`/organization/assemble/control/person/${id}`),
  personCreate: (data: unknown) => api.post('/organization/assemble/control/person', data),
  personUpdate: (id: string, data: unknown) => api.put(`/organization/assemble/control/person/${id}`, data),
  identityDetail: (flag: string) => api.get(`/organization/assemble/control/identity/${flag}`),

  // 搜索
  groupSearch: (keyword: string) => api.get('/organization/assemble/control/group/list/like', { params: { keyword } }),
  // 后端只注册 PUT/POST（u2_router.rs:54，handler 读 JSON body 的 key/name）；
  // GET 会 405，故对齐为 PUT + body。
  personSearch: (keyword: string) => api.put('/organization/assemble/control/person/list/like', { key: keyword }),
  identitySearch: (keyword: string) =>
    api.get('/organization/assemble/control/identity/list/like', { params: { keyword } }),

  // 导出
  // t9 P0#3：后端 lib.rs 只注册 GET（export_export_all），POST 会 405。
  exportAll: () => api.get('/organization/assemble/control/export/export/all'),
  exportResult: (flag: string) => api.get(`/organization/assemble/control/export/result/flag/${flag}`),

  // 授权
  empowerList: (personId: string) => api.get(`/person/empower/list/${personId}`),
  empowerCreate: (data: unknown) => api.post('/person/empower', data),
  empowerUpdate: (id: string, data: unknown) => api.put(`/person/empower/${id}`, data),
  empowerDelete: (id: string) => api.delete(`/person/empower/${id}`),
  empowerEnable: (id: string) => api.post(`/person/empower/${id}/enable`),
  empowerDisable: (id: string) => api.post(`/person/empower/${id}/disable`),
  request: createRequest('/organization/assemble/control'),
}

// ─────────────────────────────────────────────────────────────
// 工作流模块 (1600+ routes)
// ─────────────────────────────────────────────────────────────
export const processApi = {
  completedList: (page: number, size: number) =>
    api.get<PagedResponse<unknown>>(
      `/processplatform/assemble/surface/taskcompleted/list/my/paging/${page}/size/${size}`,
    ),
  workDetail: (id: string) => api.get(`/processplatform/assemble/surface/work/${id}`),
  /** 发起流程（真实引擎端点，桌面 E2E 实跑通过）。 */
  workStart: (data: unknown) => api.post('/processplatform/service/processing/work', data),
  /** 待我处理任务（surface x_task）。 */
  taskList: (page: number, size: number) =>
    api.get<PagedResponse<unknown>>(`/processplatform/assemble/surface/task/list/my/paging/${page}/size/${size}`),
  /** 审批通过/驳回（引擎端点；body { data, opinion, action }，后端当前只读路径参数）。 */
  taskHandle: (taskId: string, action: 'approve' | 'reject', data?: Record<string, unknown>) =>
    action === 'reject'
      ? api.post(`/task/${taskId}/reject`, { data: {}, opinion: '', action: 'reject', ...data })
      : api.post(`/task/${taskId}/complete`, { data: {}, opinion: '', action: 'approve', ...data }),
  snapView: (workId: string) => api.get(`/processplatform/assemble/surface/snap/${workId}`),
  readList: (page: number, size: number) =>
    api.get<PagedResponse<unknown>>(`/processplatform/assemble/surface/read/list/my/paging/${page}/size/${size}`),

  // 流程设计器
  /** 设计器全量列表（后端无 designer 分页变体，page/size 忽略）。 */
  processList: (_page?: number, _size?: number) =>
    api.get<PagedResponse<unknown>>('/processplatform/assemble/designer/list/all'),
  request: createRequest('/processplatform/assemble/surface'),
}

// ─────────────────────────────────────────────────────────────
// 门户模块 (125 routes)
// ─────────────────────────────────────────────────────────────
export const portalApi = {
  /** 门户页面列表（后端 GET surface/page/list/portal/{portal}）。 */
  pageList: (appId: string) => api.get(`/portal/assemble/surface/page/list/portal/${appId}`),
  /** 页面详情（后端 GET surface/page/v2/{id}，非 surface/page/{id} 旧路径）。 */
  pageDetail: (pageId: string) => api.get(`/portal/assemble/surface/page/v2/${pageId}`),
  /** 新建页面（后端 POST designer/page/create）。 */
  pageCreate: (data: unknown) => api.post('/portal/assemble/designer/page/create', data),
  /** 保存页面（后端 PUT/POST designer/page/save/{id}）。 */
  pageUpdate: (id: string, data: unknown) => api.put(`/portal/assemble/designer/page/save/${id}`, data),
  /** 删除页面（后端 DELETE/POST designer/page/delete/{id}）。 */
  pageDelete: (id: string) => api.delete(`/portal/assemble/designer/page/delete/${id}`),
  /** @dead 后端 widget 列表族需 portal/flag 参数（widget/portal/{flag}/{portalflag}），无单 page 列表。 */
  widgetList: (pageId: string) => api.get(`/portal/assemble/surface/widget/list/${pageId}`),
  /** @dead 后端无裸 designer/page/list（需 /portal/{portalId} 或 /{category}）。 */
  designerPageList: () => api.get('/portal/assemble/designer/page/list'),
  /** @dead 后端无裸 designer/script/list（需 /manager 或 /portal/{portalId}）。 */
  designerScriptList: () => api.get('/portal/assemble/designer/script/list'),
  request: createRequest('/portal/assemble'),
}

// ─────────────────────────────────────────────────────────────
// 即时通讯 (im 族，端点对齐 oa4rust 已注册路由)
// ─────────────────────────────────────────────────────────────
export const messageApi = {
  /** 我的会话列表（后端 im/conversation/list/my，无分页参数）。 */
  conversationList: (_page?: number, _size?: number) =>
    api.get('/message/assemble/communicate/im/conversation/list/my'),
  /** 消息历史（后端 im/msg/list/{page}/size/{size} 返回全量，按会话过滤需前端处理）。 */
  msgHistory: (_conversationId?: string, page = 1, size = 50) =>
    api.get<PagedResponse<unknown>>(`/message/assemble/communicate/im/msg/list/${page}/size/${size}`),
  /** 发消息（后端 im/msg）。 */
  msgSend: (data: { conversationId: string; content: string; type: string }) =>
    api.post('/message/assemble/communicate/im/msg', {
      conversationId: data.conversationId,
      content: data.content,
      type: data.type,
    }),
  /** 收藏消息列表（后端 im/msg/collection/list/{page}/size/{size}）。 */
  collectionList: (page: number, size: number) =>
    api.get<PagedResponse<unknown>>(`/message/assemble/communicate/im/msg/collection/list/${page}/size/${size}`),
  /** 标记会话已读（后端 im/conversation/{id}/read）。 */
  markRead: (conversationId: string) =>
    api.post(`/message/assemble/communicate/im/conversation/${conversationId}/read`),
  request: createRequest('/message/assemble/communicate'),
}

// ─────────────────────────────────────────────────────────────
// 文件模块 (端点对齐 oa4rust 已注册路由)
// ─────────────────────────────────────────────────────────────
export const fileApi = {
  fileList: (folderId: string, _page?: number, _size?: number) =>
    api.get<PagedResponse<unknown>>(`/file/assemble/control/file/list/${folderId}`),
  /** 目录列表（后端 GET file/core/entity/folder/list/{parentId}）。 */
  fileDelete: (fileId: string) => api.delete(`/file/assemble/control/file/${fileId}`),
  request: createRequest('/file/assemble/control'),
}

// ─────────────────────────────────────────────────────────────
// 通用 API (字典/发票/工时等)
// ─────────────────────────────────────────────────────────────
export const generalApi = {
  dictList: () => api.get('/general/dict/list'),
  dictCreate: (data: unknown) => api.post('/general/dict/create', data),
  dictUpdate: (id: string, data: unknown) => api.post(`/general/dict/update/${id}`, data),
  dictDelete: (id: string) => api.post(`/general/dict/delete/${id}`),
  request: createRequest('/general'),
}

// ─────────────────────────────────────────────────────────────
// 导出所有 API
// ─────────────────────────────────────────────────────────────
export const apis = {
  auth: authApi,
  org: orgApi,
  process: processApi,
  portal: portalApi,
  message: messageApi,
  file: fileApi,
  general: generalApi,
  request: createRequest('/export'),
}

export default apis

// IM API
export const imApi = {
  markRead: (id: string) => api.post(`/message/assemble/communicate/mark_read/${id}`, null),
  request: createRequest('/message/assemble/communicate'),
}

// ─────────────────────────────────────────────────────────────
// 扩展模块 API
// ─────────────────────────────────────────────────────────────

/** 应用信息 */
export const appInfoApi = {
  detail: (id: string) => api.get(`/appinfo/${id}`),
  request: createRequest('/appinfo'),
}

/** 分类信息 */
/** 热帖管理 */
export const hotpicApi = {
  list: () => api.get('/hotpic/core/entity/list'),
  create: (data: unknown) => api.post('/hotpic/core/entity/create', data),
  delete: (id: string) => api.delete(`/hotpic/core/entity/delete/${id}`),
  listByApp: (application: string, infoId: string) => api.get(`/hotpic/core/entity/list/by/${application}/${infoId}`),
  request: createRequest('/hotpic/core/entity'),
}

/** JPush 推送 */
export const jpushApi = {
  deviceList: () => api.get('/jpush/core/entity/device/list'),
  deviceCreate: (data: unknown) => api.post('/jpush/core/entity/device/create', data),
  deviceDelete: (id: string) => api.delete(`/jpush/core/entity/device/${id}`),
  request: createRequest('/jpush/core/entity'),
}

/** 关联处理 */
export const correlationApi = {
  list: () => api.get('/correlation/core/entity/list'),
  create: (data: unknown) => api.post('/correlation/core/entity/create', data),
  delete: (id: string) => api.delete(`/correlation/core/entity/delete/${id}`),
  getStatus: () => api.get('/correlation/core/express/status'),
  sync: () => api.post('/correlation/core/express/sync', null),
  serviceList: (personId: string) => api.get(`/correlation/service/processing/list/${personId}`),
  serviceCreate: (data: unknown) => api.post('/correlation/service/processing/create', data),
  serviceDelete: (id: string) => api.delete(`/correlation/service/processing/delete/${id}`),
  serviceGet: (id: string) => api.get(`/correlation/service/processing/${id}`),
  serviceSave: (id: string, data: unknown) => api.put(`/correlation/service/processing/save/${id}`, data),
  link: (data: unknown) => api.post('/correlation/service/processing/link', data),
  unlink: (sourceType: string, sourceId: string, targetType: string, targetId: string) =>
    api.delete(`/correlation/service/processing/unlink/${sourceType}/${sourceId}/${targetType}/${targetId}`),
  request: createRequest('/correlation/core/entity'),
}

/** 分享管理 */
export const shareApi = {
  list: () => api.get('/share/list'),
  request: createRequest('/share'),
}

/** 缓存管理 */
export const cacheApi = {
  detail: () => api.get('/cache/detail'),
  flushCommonScript: () => api.post('/cache/commonscript/flush', null),
  flushConfig: () => api.post('/cache/config/flush', null),
  request: createRequest('/cache'),
}

/** 系统资源 */
export const sysResourceApi = {
  /** @dead P2 legacy：后端无 /sysresource 路由，前端无消费方；勿用。 */
  list: () => api.get('/sysresource/list'),
  request: createRequest('/sysresource'),
}

/** 日志查看 */
export const logApi = {
  list: () => api.get('/log/list'),
  request: createRequest('/log'),
}

/** 控制台 */
export const consoleApi = {
  /** @dead P2 legacy：后端无 /console 路由，前端无消费方；勿用。 */
  list: () => api.get('/console/list'),
  request: createRequest('/console'),
}

/** 导出 */
export const exportApi = {
  /** @dead P2 legacy：后端无 /export/result/flag 路由；组织导出用 orgApi.exportResult（lib.rs:5502 已注册）。 */
  result: (flag: string) => api.get(`/export/result/flag/${flag}`),
  request: createRequest('/export'),
}

/** 导入 */
export const importApi = {
  /** @dead P2 legacy：后端无 /importmodel/id/{}/execute 路由；导入执行见 queryViewApi.importModelExecute。 */
  execute: (id: string) => api.post(`/importmodel/id/${id}/execute`, null),
  request: createRequest('/import'),
}

/** 附件 */
export const attachmentApi = {
  list: (id: string) => api.get(`/attachment2/list/${id}`),
  delete: (id: string) => api.delete(`/attachment2/${id}`),
  request: createRequest('/attachment'),
}

/** 匿名访问 */
export const anonymousApi = {
  /** @dead P2 legacy：后端无 /anonymous/surface/appdict 路由，前端无消费方；勿用。 */
  surfaceAppdict: (flag: string) => api.get(`/anonymous/surface/appdict/${flag}`),
  request: createRequest('/anonymous'),
}

/** 数据文档 */
export const dataApi = {
  documentDetail: (id: string, path0?: string) =>
    api.get(path0 ? `/data/document/${id}/${path0}` : `/data/document/${id}`),
  request: createRequest('/data'),
}

/** 更新 apis 对象 */
const additionalApis = {
  appInfo: appInfoApi,
  hotpic: hotpicApi,
  jpush: jpushApi,
  correlation: correlationApi,
  share: shareApi,
  cache: cacheApi,
  sysResource: sysResourceApi,
  log: logApi,
  console: consoleApi,
  exportApi,
  importApi,
  attachment: attachmentApi,
  anonymous: anonymousApi,
  data: dataApi,
}

// Merge into apis export
Object.assign(apis, additionalApis)

// ─────────────────────────────────────────────────────────────
// 工作流深化 (processplatform service/processing)
// ─────────────────────────────────────────────────────────────
export const processServiceApi = {
  applicationDict: (flag: string) => api.get(`/processplatform/service/processing/applicationdict/${flag}`),
  request: createRequest('/processplatform/service/processing'),
}

// ─────────────────────────────────────────────────────────────
// 查询视图 (queryview — 119 routes)
// ─────────────────────────────────────────────────────────────
export const queryViewApi = {
  list: (queryFlag: string) => api.get(`/queryview/list/${queryFlag}`),
  listAll: () => api.get('/queryview/list'),
  execute: (view: string, params?: Record<string, string>) => api.post(`/queryview/execute/${view}`, params ?? {}),
  executeV2: (view: string, params?: unknown) => api.post(`/queryview/execute/v2/${view}`, params),
  bundle: (view: string) => api.get(`/queryview/bundle/${view}`),
  bundleV2: (view: string) => api.post(`/queryview/bundle/v2/${view}`, {}),
  excel: (view: string) => api.get(`/queryview/excel/${view}`),
  flag: (viewFlag: string) => api.get(`/queryview/flag/${viewFlag}`),
  /** R315 F3：后端仅 POST /queryview/importmodel/list/{query}/{flag}（lib.rs:404）。 */
  importModelList: (query: string, flag: string) => api.post(`/queryview/importmodel/list/${query}/${flag}`, {}),
  importModelExecute: (data: unknown) => api.post('/queryview/importmodel/execute', data),
  stat: (params: unknown) => api.post('/queryview/stat', params),
  statement: (params: unknown) => api.post('/queryview/statement', params),
  tableList: (page: number, size: number) => api.post(`/queryview/table/list/paging/${page}/${size}`, {}),
  tableRow: (flag: string, rowId: string) => api.get(`/queryview/table/row/${flag}/${rowId}`),
  viewDetail: (id: string) => api.get(`/queryview/view/${id}`),
  viewList: (page: number, size: number) => api.post(`/queryview/view/list/paging/${page}/${size}`, {}),
  request: createRequest('/queryview'),
}

// ─────────────────────────────────────────────────────────────
// 程序中心 (program_center — 319 routes)
// ─────────────────────────────────────────────────────────────
export const programCenterApi = {
  agentGet: (flag: string) => api.get(`/program/agent/${flag}`),
  request: createRequest('/program'),
}

// ─────────────────────────────────────────────────────────────
// 文档管理 (document)
// ─────────────────────────────────────────────────────────────
export const documentApi = {
  detail: (id: string) => api.get(`/document/${id}`),
  create: (data: unknown) => api.post('/document', data),
  update: (id: string, data: unknown) => api.post(`/document/${id}/update`, data),
  delete: (id: string) => api.delete(`/document/${id}`),
  managerList: (page: number, size: number) => api.post(`/document/filter/list/${page}/size/${size}/manager`, {}),
  control: (id: string) => api.get(`/document/${id}/control`),
  permissionRead: (id: string) => api.get(`/document/${id}/permission/read`),
  view: (id: string) => api.get(`/document/${id}/view`),
  request: createRequest('/document'),
}

// ─────────────────────────────────────────────────────────────
// 日历深化 (calendar_assemble_control)
// ─────────────────────────────────────────────────────────────
export const calendarDeepApi = {
  calendarDetail: (id: string) => api.get(`/calendar_assemble_control/calendar/${id}`),
  calendarCreate: (data: unknown) => api.post('/calendar_assemble_control/calendar', data),
  calendarDelete: (id: string) => api.delete(`/calendar_assemble_control/calendar/${id}`),
  eventCreate: (data: unknown) => api.post('/calendar_assemble_control/event', data),
  rfc: (id: string) => api.get(`/calendar_assemble_control/event/rfc/${id}`),
  messageList: () => api.get('/calendar_assemble_control/message/list'),
  messageCreate: (data: unknown) => api.post('/calendar_assemble_control/message', data),
  request: createRequest('/calendar_assemble_control'),
}

// ─────────────────────────────────────────────────────────────
// 日历核心实体 (calendar core) —— 事件管理 CRUD
// ─────────────────────────────────────────────────────────────
export const calendarCoreApi = {
  calendarDetail: (id: string) => api.get(`/calendar/calendar/${id}`),
  eventList: (calendarId: string) => api.get(`/calendar/event/list/${calendarId}`),
  eventCreate: (data: unknown) => api.post('/calendar/event/create', data),
  eventUpdate: (data: unknown) => api.post('/calendar/event/update', data),
  eventRemove: (id: string) => api.post('/calendar/event/remove', { id }),
}

// ─────────────────────────────────────────────────────────────
// 考勤深化
// ─────────────────────────────────────────────────────────────
export const attendanceDeepApi = {
  adminList: () => api.get('/attendance/assemble/control/attendanceadmin/list/all'),
  adminGet: (id: string) => api.get(`/attendance/assemble/control/attendanceadmin/${id}`),
  appealList: () => api.get('/attendance/appeal/list'),
  appealSubmit: (data: unknown) => api.post('/attendance/appeal/submit', data),
  appealArchive: (id: string) => api.post(`/attendance/appeal/archive/${id}`, null),
  detailAnalyse: (startDate: string, endDate: string) =>
    api.get(`/attendance/assemble/control/attendancedetail/analyse/${startDate}/${endDate}`),
  detailArchive: (id: string) => api.post(`/attendance/assemble/control/attendancedetail/archive/${id}`, null),
  detailCheck: (cycleYear: number, cycleMonth: number) =>
    api.get(`/attendance/assemble/control/attendancedetail/checkDetailWithPersonByCycle/${cycleYear}/${cycleMonth}`),
  ruleList: () => api.get('/attendance/rule/list'),
  v2GroupGet: (id: string) => api.get(`/attendance/assemble/control/v2/group/${id}`),
  v2GroupCreate: (data: unknown) => api.post('/attendance/assemble/control/v2/group', data),
  v2GroupDelete: (id: string) => api.get(`/attendance/assemble/control/v2/group/${id}/delete`),
  // v2 班次（x_attendance_v2_shift）：列表 POST paging、按 id 取/删、新建。
  v2ShiftList: (page: number, size: number, name = '') =>
    api.post<PagedResponse<unknown>>(`/attendance/assemble/control/v2/shift/list/${page}/size/${size}`, { name }),
  v2ShiftGet: (id: string) => api.get(`/attendance/assemble/control/v2/shift/${id}`),
  v2ShiftCreate: (data: unknown) => api.post('/attendance/assemble/control/v2/shift/create', data),
  v2ShiftDelete: (id: string) => api.get(`/attendance/assemble/control/v2/shift/delete/${id}`),
  request: createRequest('/attendance'),
}

// ─────────────────────────────────────────────────────────────
// 查询设计器深化
// ─────────────────────────────────────────────────────────────
// ─────────────────────────────────────────────────────────────
// 附件深化
// ─────────────────────────────────────────────────────────────
export const attachmentDeepApi = {
  list: (id: string) => api.get(`/attachment/list/${id}`),
  update: (id: string, data: unknown) => api.put(`/attachment/update/${id}`, data),
  request: createRequest('/attachment'),
}

// ─────────────────────────────────────────────────────────────
// 回收站
// ─────────────────────────────────────────────────────────────
export const recycleApi = {
  list: () => api.get('/recycle/list'),
  // 后端 /recycle/{id} 仅注册 GET；永久删除为 DELETE /recycle/{id}/delete。
  delete: (id: string) => api.delete(`/recycle/${encodeURIComponent(id)}/delete`),
  // 清空只注册 DELETE /recycle/empty。
  empty: () => api.delete('/recycle/empty'),
  resume: (id: string) => api.post(`/recycle/resume/${encodeURIComponent(id)}`, null),
  request: createRequest('/recycle'),
}

// ─────────────────────────────────────────────────────────────
// 服务器管理
// ─────────────────────────────────────────────────────────────
// ─────────────────────────────────────────────────────────────
// 单元管理
// ─────────────────────────────────────────────────────────────
export const unitApi = {
  list: () => api.get('/unit/list'),
  check: (flag: string) => api.get(`/unit/check/${flag}`),
  request: createRequest('/unit'),
}

// ─────────────────────────────────────────────────────────────
// 表单管理
// ─────────────────────────────────────────────────────────────
export const formApi = {
  detail: (id: string) => api.get(`/form/${id}`),
  request: createRequest('/form'),
}

// ─────────────────────────────────────────────────────────────
// 视图管理
// ─────────────────────────────────────────────────────────────
export const viewApi = {
  detail: (id: string) => api.get(`/view/${id}`),
  delete: (id: string) => api.delete(`/view/${id}`),
  request: createRequest('/view'),
}

// ─────────────────────────────────────────────────────────────
// 文件信息
// ─────────────────────────────────────────────────────────────
export const fileInfoApi = {
  list: () => api.get('/fileinfo/list/all'),
  listByDoc: (docId: string) => api.get(`/fileinfo/list/document/${docId}`),
  listFilter: (params: unknown) => api.post('/fileinfo/list/filter', params),
  detail: (id: string) => api.get(`/fileinfo/${id}`),
  download: (id: string) => api.get(`/fileinfo/download/document/${id}`),
  edit: (id: string, docId: string, data: unknown) => api.put(`/fileinfo/edit/${id}/doc/${docId}`, data),
  copy: (docId: string) => api.post(`/fileinfo/copy/to/doc/${docId}`, null),
  replace: (docId: string) => api.post(`/fileinfo/replace/to/doc/${docId}`, null),
  batchDownload: (docId: string, site: string) => api.get(`/fileinfo/batch/download/doc/${docId}/site/${site}`),
  request: createRequest('/fileinfo'),
}

// ─────────────────────────────────────────────────────────────
// 授权日志 / 推荐 / 评论
// ─────────────────────────────────────────────────────────────
export const commendApi = {
  detail: (id: string) => api.get(`/commend/${id}`),
  request: createRequest('/commend'),
}
export const commentApi = {
  detail: (id: string) => api.get(`/comment/${id}`),
  request: createRequest('/comment'),
}
export const complexApi = {
  topFiles: () => api.get('/complex/top'),
  request: createRequest('/complex'),
}
export const configApi = {
  systemConfig: () => api.get('/config/system'),
  request: createRequest('/config'),
}
export const editorApi = { list: () => api.get('/editor/list') }
export const groupApi = {
  list: (f?: string) => api.get(f ? `/group/${f}` : '/group/list'),
}
export const identityApi = {
  detail: (id: string) => api.get(`/identity/${id}`),
}
export const uuidApi = { random: () => api.get('/uuid/random') }
export const viewCategoryApi = {
  detail: (id: string) => api.get(`/viewcategory/${id}`),
  listByView: (viewId: string) => api.get(`/viewcategory/list/view/${viewId}`),
}
export const viewFieldConfigApi = {
  detail: (id: string) => api.get(`/viewfieldconfig/${id}`),
  listByView: (viewId: string) => api.get(`/viewfieldconfig/list/view/${viewId}`),
}
export const templateFormApi = {
  list: () => api.get('/templateform/list'),
  detail: (id: string) => api.get(`/templateform/${id}`),
}
export const categoryDetailApi = {
  alias: (a: string) => api.get(`/categoryinfo/alias/${a}`),
  bind: (categoryId: string, view: string) => api.post(`/categoryinfo/bind/${categoryId}/view/${view}`, null),
  erase: (id: string) => api.delete(`/categoryinfo/erase/category/${id}`),
  flag: () => api.get('/categoryinfo/flag'),
  detail: (id: string) => api.get(`/categoryinfo/${id}`),
}
export const appConfigApi = { get: (appId: string) => api.get(`/appconfig/${appId}`) }
export const appDictApi = {
  appInfo: (flag: string, appId: string) => api.get(`/surface/appdict/${flag}/appInfo/${appId}`),
}

// ─────────────────────────────────────────────────────────────
// 统一导出包（供视图使用）
// ─────────────────────────────────────────────────────────────
export const oa4rustApis = {
  // 原有
  auth: authApi,
  org: orgApi,
  process: processApi,
  portal: portalApi,
  message: messageApi,
  im: imApi,
  file: fileApi,
  general: generalApi,
  appInfo: appInfoApi,
  hotpic: hotpicApi,
  jpush: jpushApi,
  correlation: correlationApi,
  share: shareApi,
  cache: cacheApi,
  sysResource: sysResourceApi,
  log: logApi,
  console: consoleApi,
  exportApi,
  importApi,
  attachment: attachmentApi,
  anonymous: anonymousApi,
  data: dataApi,
  // 新增
  processService: processServiceApi,
  queryView: queryViewApi,
  programCenter: programCenterApi,
  document: documentApi,
  calendarDeep: calendarDeepApi,
  attendanceDeep: attendanceDeepApi,
  attachmentDeep: attachmentDeepApi,
  recycle: recycleApi,
  unit: unitApi,
  form: formApi,
  view: viewApi,
  fileInfo: fileInfoApi,
  commend: commendApi,
  comment: commentApi,
  complex: complexApi,
  config: configApi,
  editor: editorApi,
  group: groupApi,
  identity: identityApi,
  uuid: uuidApi,
  categoryDetail: categoryDetailApi,
  appConfig: appConfigApi,
  appDict: appDictApi,
  viewCategory: viewCategoryApi,
  viewFieldConfig: viewFieldConfigApi,
  templateForm: templateFormApi,
}

// ─────────────────────────────────────────────────────────────
// 工作流表面 (processplatform_assemble_surface — 963 routes)
// ─────────────────────────────────────────────────────────────
// ─────────────────────────────────────────────────────────────
// 组织控制 (organization_assemble_control — 235 routes)
// ─────────────────────────────────────────────────────────────
export const organizationControlApi = {
  identity: (flag: string) => api.get(`/organization/assemble/control/identity/${flag}`),
  role: (flag: string) => api.get(`/organization/assemble/control/role/${flag}`),
  unit: (flag: string) => api.get(`/organization/assemble/control/unit/${flag}`),
  group: (flag: string) => api.get(`/organization/assemble/control/group/${flag}`),
  person: (flag: string) => api.get(`/organization/assemble/control/person/${flag}`),
  getRoot: () => api.get('/organization/assemble/control/unit/get/root'),
  listTop: () => api.get('/organization/assemble/control/unit/list/top'),
  roleListLike: () => api.get('/organization/assemble/control/role/list/like'),
  groupListLike: () => api.get('/organization/assemble/control/group/list/like'),
  identityListLike: () => api.get('/organization/assemble/control/identity/list/like'),
  create: (type: string, data: unknown) => api.post(`/organization/assemble/control/${type}`, data),
  update: (type: string, flag: string, data: unknown) =>
    api.put(`/organization/assemble/control/${type}/${flag}`, data),
  delete: (type: string, flag: string) => api.delete(`/organization/assemble/control/${type}/${flag}`),
  request: createRequest('/organization/assemble/control'),
}

// ─────────────────────────────────────────────────────────────
// 考勤控制 (attendance_assemble_control — 228 routes)
// ─────────────────────────────────────────────────────────────
export const attendanceControlApi = {
  ruleList: () => api.get('/attendance/assemble/control/rule/list'),
  v2Config: () => api.get('/attendance/assemble/control/v2/config'),
  uuid: () => api.get('/attendance/assemble/control/uuid/random'),
  statistic: () => api.post('/attendance/assemble/control/statistic/do', null),
  v2Group: (id: string) => api.get(`/attendance/assemble/control/v2/group/${id}`),
  v2MyVersion: () => api.get('/attendance/assemble/control/v2/my/version'),
  v2MyStatistic: (data: unknown) => api.post('/attendance/assemble/control/v2/my/statistic', data),
  v2MyDetailList: (data: unknown) => api.post('/attendance/assemble/control/v2/my/detail/list', data),
  v2Shift: (id: string) => api.get(`/attendance/assemble/control/v2/shift/${id}`),
  qywxSyncList: () => api.get('/attendance/assemble/control/qywx/sync/list'),
  workplace: (data: unknown) => api.post('/attendance/assemble/control/workplace', data),
  v2Workplace: (data: unknown) => api.post('/attendance/assemble/control/v2/workplace', data),
  admin: (data: unknown) => api.post('/attendance/assemble/control/attendanceadmin', data),
  toggleRule: (id: string) => api.put(`/attendance/assemble/control/rule/${id}/toggle`, null),
  deleteWorkplace: (id: string) => api.delete(`/attendance/assemble/control/workplace/${id}`),
  deleteAdmin: (id: string) => api.delete(`/attendance/assemble/control/attendanceadmin/${id}`),
  deleteDetail: (id: string) => api.delete(`/attendance/assemble/control/attendancedetail/${id}`),
  dingdingSync: () => api.delete('/attendance/assemble/control/dingding/all'),
  qywxSync: () => api.delete('/attendance/assemble/control/qywx/all'),
  attendanceadminX: (id: string) => api.get(`/attendance/assemble/control/attendanceadmin/${id}`),
  attendanceappealInfo: (id: string) => api.get(`/attendance/assemble/control/attendanceappealInfo/${id}`),
  attendancedetailAnalyse: (start: string, end: string) =>
    api.get(`/attendance/assemble/control/attendancedetail/analyse/${start}/${end}`),
  attendancedetailX: (id: string) => api.get(`/attendance/assemble/control/attendancedetail/${id}`),
  attendanceemployeeconfigX: (id: string) => api.get(`/attendance/assemble/control/attendanceemployeeconfig/${id}`),
  attendanceschedulesettingX: (id: string) => api.get(`/attendance/assemble/control/attendanceschedulesetting/${id}`),
  attendanceselfholidayX: (id: string) => api.get(`/attendance/assemble/control/attendanceselfholiday/${id}`),
  attendancesettingX: (id: string) => api.get(`/attendance/assemble/control/attendancesetting/${id}`),
  attendancestatisticalcycleX: (id: string) => api.get(`/attendance/assemble/control/attendancestatisticalcycle/${id}`),
  attendancestatisticrequirelogX: (id: string) =>
    api.get(`/attendance/assemble/control/attendancestatisticrequirelog/${id}`),
  attendanceworkdayconfigX: (id: string) => api.get(`/attendance/assemble/control/attendanceworkdayconfig/${id}`),
  attendanceappealInfoX: (id: string) => api.get(`/attendance/assemble/control/attendanceappealInfo/${id}`),
  attendanceadminListAll: () => api.get('/attendance/assemble/control/attendanceadmin/list/all'),
  attendanceappealInfoWorkflowSync: () =>
    api.post('/attendance/assemble/control/attendanceappealInfo/workflow/sync', null),
  attendancedetailAnalyseId: (id: string) => api.get(`/attendance/assemble/control/attendancedetail/analyse/id/${id}`),
  attendancedetailAnalyseRedo: () => api.post('/attendance/assemble/control/attendancedetail/analyse/redo', null),
  attendancedetailFilterListTopUnit: () => api.get('/attendance/assemble/control/attendancedetail/filter/list/topUnit'),
  attendancedetailFilterListUnit: () => api.get('/attendance/assemble/control/attendancedetail/filter/list/unit'),
  attendancedetailFilterListUser: () => api.get('/attendance/assemble/control/attendancedetail/filter/list/user'),
  attendancedetailListPersonsNonesign: () =>
    api.get('/attendance/assemble/control/attendancedetail/list/persons/nonesign'),
  attendancedetailMobileMy: () => api.get('/attendance/assemble/control/attendancedetail/mobile/my'),
  request: createRequest('/attendance/assemble/control'),
}
// ─────────────────────────────────────────────────────────────
// 工作流表面 (processplatform_assemble_surface — 963 routes)
// ─────────────────────────────────────────────────────────────

// ─────────────────────────────────────────────────────────────
// CMS 内容管理 (cms_assemble_control — 405 routes)
// ─────────────────────────────────────────────────────────────

// ─────────────────────────────────────────────────────────────
// 组织控制 (organization_assemble_control — 235 routes)
// ─────────────────────────────────────────────────────────────

// ─────────────────────────────────────────────────────────────
// 考勤控制 (attendance_assemble_control — 228 routes)
// ─────────────────────────────────────────────────────────────

// ─────────────────────────────────────────────────────────────
// 会议控制 (meeting_assemble_control — 109 routes)
// ─────────────────────────────────────────────────────────────
// ─────────────────────────────────────────────────────────────
// 通用控制 (general_assemble_control — 94 routes)
// ─────────────────────────────────────────────────────────────
export const generalControlApi = {
  status: () => api.get('/general/assemble/control/status'),
  areaList: () => api.get('/general/assemble/control/area/list'),
  area: (id: string) => api.get(`/general/assemble/control/area/${id}`),
  qrCodeList: () => api.get('/general/assemble/control/qrcode/list'),
  qrCode: (id: string) => api.get(`/general/assemble/control/qrcode/${id}`),
  attendScopeList: () => api.get('/general/assemble/control/attendscope/list'),
  office: (data: unknown) => api.post('/general/assemble/control/office', data),
  qrCodeCreate: (data: unknown) => api.post('/general/assemble/control/qrcode', data),
  areaCreate: (data: unknown) => api.post('/general/assemble/control/area/create', data),
  invoiceCreate: (data: unknown) => api.post('/general/assemble/control/invoice/create', data),
  statusUpdate: (data: unknown) => api.put('/general/assemble/control/status/update', data),
  areaUpdate: (id: string, data: unknown) => api.put(`/general/assemble/control/area/update/${id}`, data),
  areaDelete: (id: string) => api.delete(`/general/assemble/control/area/delete/${id}`),
  qrCodeDelete: (id: string) => api.delete(`/general/assemble/control/qrcode/delete/${id}`),
  request: createRequest('/general/assemble/control'),
}

// ─────────────────────────────────────────────────────────────
// 消息通信 (message_assemble_communicate — 78 routes)
// ─────────────────────────────────────────────────────────────
export const messageCommunicateApi = {
  mass: (id: string) => api.get(`/message/assemble/communicate/mass/${id}`),
  wsList: () => api.get('/message/assemble/communicate/ws/list/person'),
  wsCount: () => api.get('/message/assemble/communicate/ws/count/person'),
  receive: (consume: string) => api.get(`/message/assemble/communicate/receive/${consume}`),
  ws: (data: unknown) => api.post('/message/assemble/communicate/ws', data),
  massCreate: (data: unknown) => api.post('/message/assemble/communicate/mass', data),
  send: (data: unknown) => api.post('/message/assemble/communicate/send', data),
  markRead: (id: string) => api.post(`/message/assemble/communicate/mark_read/${id}`, null),
  massDelete: (id: string) => api.delete(`/message/assemble/communicate/mass/${id}`),
  request: createRequest('/message/assemble/communicate'),
}

/**
 * Extra API modules for remaining backend crates
 * Hand-maintained（早期一次性生成，仓库内无生成器）— 修改时同步后端路由
 */

// ─────────────────────────────────────────────────────────────
// query_service (3 unique endpoints)
// ─────────────────────────────────────────────────────────────
export const query_serviceApi = {
  getlist: () => api.get('/query/service/neural/list'),
  postexecute: (body?: unknown) => api.post('/query/service/processing/execute', body),
  postmodelflag: (model_flag: string, body?: unknown) =>
    api.post(`/query/service/neural/generate/${encodeURIComponent(model_flag)}`, body),
  // Generic fallback for 0 remaining paths
  request: createRequest('/'),
}

// ─────────────────────────────────────────────────────────────
// query_service_processing (4 unique endpoints)
// ─────────────────────────────────────────────────────────────
export const query_service_processingApi = {
  getstatus: () => api.get('/query/service/processing/status'),
  postbatch: (body?: unknown) => api.post('/query/service/processing/batch', body),
  postreset: (body?: unknown) => api.post('/query/service/processing/reset', body),
  postprocess: (body?: unknown) => api.post('/query/service/processing/process', body),
  // Generic fallback for 0 remaining paths
  request: createRequest('/'),
}

// ─────────────────────────────────────────────────────────────
// empower (16 unique endpoints)
// ─────────────────────────────────────────────────────────────
export const empowerApi = {
  getid: (id: string) => api.get(`/person/empower/${encodeURIComponent(id)}`),
  getto: () => api.get('/person/empower/list/to'),
  getenable: (id: string) => api.get(`/person/empower/${encodeURIComponent(id)}/enable`),
  getdisable: (id: string) => api.get(`/person/empower/${encodeURIComponent(id)}/disable`),
  getenable_4: () => api.get('/person/empower/list/to/enable'),
  getcurrentperson: () => api.get('/person/empower/list/currentperson'),
  getenable_6: () => api.get('/person/empower/list/currentperson/enable'),
  postempower: (body?: unknown) => api.post('/person/empower', body),
  postmanager: (body?: unknown) => api.post('/person/empower/manager', body),
  postenable: (id: string, body?: unknown) => api.post(`/person/empower/${encodeURIComponent(id)}/enable`, body),
  postdisable: (id: string, body?: unknown) => api.post(`/person/empower/${encodeURIComponent(id)}/disable`, body),
  postsize: (page: string, size: string, body?: unknown) =>
    api.post(`/person/empower/manager/list/paging/${encodeURIComponent(page)}/size/${encodeURIComponent(size)}`, body),
  // Generic fallback for 4 remaining paths
  request: createRequest('/'),
}

// ─────────────────────────────────────────────────────────────
// realtime (3 unique endpoints)
// ─────────────────────────────────────────────────────────────
export const realtimeApi = {
  getrealtime: () => api.get('/ws/realtime'),
  getroomid: (room_id: string) => api.get(`/ws/realtime/room/${encodeURIComponent(room_id)}`),
  getstats: (room_id: string) => api.get(`/ws/realtime/room/${encodeURIComponent(room_id)}/stats`),
  // Generic fallback for 0 remaining paths
  request: createRequest('/'),
}

// ─────────────────────────────────────────────────────────────
// base (9 unique endpoints)
// ─────────────────────────────────────────────────────────────
export const baseApi = {
  getecho: () => api.get('/base/echo'),
  getget: () => api.get('/base/echo/get'),
  getdetail: () => api.get('/base/cache/detail'),
  getinfo: () => api.get('/base/openapi/info'),
  getflush: () => api.get('/base/cache/config/flush'),
  getflush_5: () => api.get('/base/cache/commonscript/flush'),
  getfilePath: (filePath: string) => api.get(`/base/sysresource/filePath/${encodeURIComponent(filePath)}`),
  getclassName: (className: string) => api.get(`/base/fireschedule/classname/${encodeURIComponent(className)}`),
  postcache: (body?: unknown) => api.post('/base/cache', body),
  // Generic fallback for 0 remaining paths
  request: createRequest('/'),
}

// ─────────────────────────────────────────────────────────────
// preview (2 unique endpoints)
// ─────────────────────────────────────────────────────────────
// ─────────────────────────────────────────────────────────────
// signature (3 unique endpoints)
// ─────────────────────────────────────────────────────────────
// ─────────────────────────────────────────────────────────────
// 角色管理 (role — ~9 routes)
// ─────────────────────────────────────────────────────────────
export const roleApi = {
  get: (flag: string) => api.get(`/role/${flag}`),
  create: (data: unknown) => api.post('/role', data),
  update: (flag: string, data: unknown) => api.put(`/role/${flag}`, data),
  delete: (flag: string) => api.delete(`/role/${flag}`),
  listNext: (flag: string, count: number) => api.get(`/role/list/${flag}/next/${count}`),
  listPrev: (flag: string, count: number) => api.get(`/role/list/${flag}/prev/${count}`),
  request: createRequest('/role'),
}
