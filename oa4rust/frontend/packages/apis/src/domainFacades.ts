// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 五领域门面（阶段 1）：以 Object.assign 向 apis 追加 workbench/approval 等新键，
 * 只包裹既有 @oa4rust/sdk api 的字面端点，不改请求动词/路径/响应形状，
 * 不动 index.ts 的 62+ 平铺导出与 R313/R315 drift 锚点。
 */
import { api } from '@oa4rust/sdk'
import { apis } from './index'

const SURFACE = '/api/processplatform/assemble/surface'

export const workbenchService = {
  countStarted: () => api.get(`${SURFACE}/work/count/currentperson`),
  countCompleted: () => api.get(`${SURFACE}/work/count/completedperson`),
  // R3 R2-F1：im 作为路径参数走已注册 /api/message/unread/count/{}（后端 fixture L1466 GET）。
  unreadCount: (im = 'im') => api.get(`/api/message/unread/count/${im}`),
  listMyTodos: (page: number, size: number) =>
    api.get(`${SURFACE}/task/list/my/paging/${page}/size/${size}`),
  // R14 P1-02：跨类型聚合待办入口，复用已注册 GET /api/processplatform/assemble/surface/task/list/my/paging/{}/size/{}（fixture L2987），只追加不改既有。
  getMyTodos: (page: number, size: number) =>
    api.get(`${SURFACE}/task/list/my/paging/${page}/size/${size}`),
  // R3 R2-F1：count 作为路径参数走已注册 .../count/{}/desc（后端 fixture L1437 GET）。
  listRecentMessages: (count = 20) =>
    api.get(`/api/message/assemble/communicate/instant/list/currentperson/count/${count}/desc`),
}

export const approvalTaskService = {
  listTodo: () => api.get(`${SURFACE}/task/list/my/paging/1/size/20`),
  // R16/R46 P2-02：已办历史查询，page/size 作路径参数命中 fixture L2997/L3086 已注册 GET。
  // R46：后端共享映射已返回 18 个真实列；门面仍只包裹原端点，不改 URL/动词/响应形状。
  listDone: (page = 0, size = 20) =>
    api.get(`${SURFACE}/taskcompleted/list/my/paging/${page}/size/${size}`),
  // 我发起的 work 列表在 o2server 契约为 POST（与 task/taskcompleted 的 GET 不同）。
  listStarted: () => api.post(`${SURFACE}/work/list/my/paging/1/size/20`),
  // R5 P2-02：详情视图同族方法，全部包裹既有后端注册路由，不改接口形状。
  getTaskDetail: (taskId: string) =>
    api.get(`/api/processplatform/service/processing/task/${encodeURIComponent(taskId)}`),
  listAttachments: (workId: string) =>
    api.get(`${SURFACE}/attachment/list/work/${encodeURIComponent(workId)}`),
  listFlowLog: (workId: string) =>
    api.get(`${SURFACE}/worklog/list/workorworkcompleted/${encodeURIComponent(workId)}`),
  saveFormData: (workId: string, data: unknown) =>
    api.put(`/api/processplatform/service/processing/data/work/${encodeURIComponent(workId)}`, data),
  approveTask: (taskId: string, payload: unknown) =>
    api.post(`/api/task/${encodeURIComponent(taskId)}/complete`, payload),
  rejectTask: (taskId: string, payload: unknown) =>
    api.post(`/api/task/${encodeURIComponent(taskId)}/reject`, payload),
  // R9 P2-03：我发起的审批催办，复用已注册 GET /api/processplatform/service/processing/task/{id}/urge（fixture L3411），只追加不改既有。
  urgeTask: (taskId: string) =>
    api.get(`/api/processplatform/service/processing/task/${encodeURIComponent(taskId)}/urge`),
  // R86 P2-06：催办前按 work id 解析 task id，走已注册 GET .../task/list/work/{work}（work 域同域只读）。
  listTaskByWork: (workId: string) =>
    api.get(`${SURFACE}/task/list/work/${encodeURIComponent(workId)}`),
  // R29 P2-04：抄送我的待阅列表，page/size 作路径参数命中 fixture L2751 已注册 GET。
  listMyReads: (page: number, size: number) =>
    api.get(`${SURFACE}/read/list/my/paging/${page}/size/${size}`),
}

// R6 P3-01：组织与人员领域门面，三条端点均命中 backend-route-methods.fixture 已注册路由与动词。
export const orgPersonService = {
  getDepartmentTree: () => api.get('/api/departments/tree'),
  searchPeople: (body: Record<string, unknown> = {}) => api.post('/api/express/person/list', body),
  // R41b 修复 R41-F1：账号管理走真实 GET /api/users/list（u2_org.rs users_list，fixture GET 已注册）。
  listUsers: () => api.get('/api/users/list'),
  getPersonDetail: (personId: string) =>
    api.post(`/api/person/detail/${encodeURIComponent(personId)}`, {}),
}

// R7 P4-01：内容中心领域门面，两条端点均命中 backend-route-methods.fixture 已注册路由与动词
// （/api/cms/article/list GET L638；/api/cms/article/{} GET L639）。
export const contentCenterService = {
  listDocuments: () => api.get('/api/cms/article/list'),
  getArticleDetail: (articleId: string) =>
    api.get(`/api/cms/article/${encodeURIComponent(articleId)}`),
  // R8 P4-04：文件空间三端点均命中 backend-route-methods.fixture 已注册路由与动词
  // （/api/file/folder/list/top GET L944；/api/file/assemble/control/file/list/{} GET L891；
  //  /api/file/assemble/control/file/upload POST L899）。folderId 走路径参数，不动旧字面契约。
  listFolders: () => api.get('/api/file/folder/list/top'),
  listFiles: (folderId: string) =>
    api.get(`/api/file/assemble/control/file/list/${encodeURIComponent(folderId)}`),
  uploadFile: (formData: FormData) =>
    api.upload('/api/file/assemble/control/file/upload', formData),
  // R15b 修复 R15-F1：内容审核改为 document 维度闭环。列表 POST /api/document/list/document
  // 返回 x_cms_data_document 的 id；审核 PUT /api/document/publish/{id} 或 /cancel 直接改同一
  // document 的 status=published/draft。两处均命中 backend-route-methods.fixture L838/L842/L843。
  listForReview: () => api.post(`/api/document/filter/list/${1}/size/${50}/manager`, {}),
  review: (documentId: string, action: 'approve' | 'reject') =>
    action === 'approve'
      ? api.put(`/api/document/publish/${encodeURIComponent(documentId)}`, {})
      : api.put(`/api/document/publish/${encodeURIComponent(documentId)}/cancel`, {}),
  // R31：内容栏目列表 GET /api/cms/core/entity/column/list（fixture L661、backend lib.rs:890）。
  listColumns: () => api.get('/api/cms/core/entity/column/list'),
}

// R39 P5-01：系统运行概览门面，只包裹已注册 GET 端点（generated_routes.rs:33339 / 6355）。
export const systemAdminService = {
  listApplications: () => api.get('/api/program_center/application/list'),
  listLogs: () => api.get('/api/log/list'),
}

// 只追加新键，既有 apis.auth/process/message 等键恒等不变。
Object.assign(apis, {
  workbench: workbenchService,
  approval: approvalTaskService,
  org: orgPersonService,
  content: contentCenterService,
  systemAdmin: systemAdminService,
})
