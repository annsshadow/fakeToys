// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 五领域门面（阶段 1）：以 Object.assign 向 apis 追加 workbench/approval 等新键，
 * 只包裹既有 @oa4rust/sdk api 的字面端点，不改请求动词/路径/响应形状，
 * 不动 index.ts 的 62+ 平铺导出与 R313/R315 drift 锚点。
 *
 * S0：所有门面方法统一经 guardEnvelope 拦截 type=error 响应信封——
 * 后端 2xx + error 信封不再被当成功数据渲染；成功信封原样透传，C1 双信封链不变。
 */
import { api, ApiError, extractErrorMessage } from '@oa4rust/sdk'
import { apis } from './index'

/**
 * 门面统一错误信封拦截：type=error 时抛 ApiError（携带真实 message 与原始 payload），
 * 使 mutation 进入 catch / query 进入 error 分支；成功响应原样返回。
 */
function guardEnvelope<T>(promise: Promise<T>): Promise<T> {
  return promise.then((response) => {
    if (response && typeof response === 'object' && (response as { type?: unknown }).type === 'error') {
      throw new ApiError(extractErrorMessage(response) || '请求失败', 0, response)
    }
    return response
  })
}

/** 与 guardEnvelope 同语义，供需先解包再过滤的门面方法显式拦截 type=error 信封。 */
function requireSuccessList<T>(response: T): T {
  if (response && typeof response === 'object' && (response as { type?: unknown }).type === 'error') {
    throw new ApiError(extractErrorMessage(response) || '请求失败', 0, response)
  }
  return response
}

/**
 * x_task 运行表任务排序：输入已由 approvalTaskService.listTaskByWork 从按 work 精确查询的
 * GET /processplatform/service/processing/get/{id} 取回（x_task 真源、无 LIMIT、带归属门），
 * 此处只按 work 复核，再优先 active/processing 任务，最后按 start_time 最新排序。
 * 返回兼容形状（原样任务行，至少含 id），催办视图消费 tasks[0].id 不变。
 */
function pickUrgeTask(rows: unknown, _workId: string): unknown[] {
  // 输入由 getProcess(workId) 按 work 精确查询返回，后端 tasks 映射不含 work 字段，
  // 此处不得再按 row.work 过滤（会全空导致催办失效）。仅做防御性对象过滤与排序。
  const list = Array.isArray(rows) ? rows : ((rows as { data?: unknown })?.data ?? [])
  const array = Array.isArray(list) ? list : ((list as { data?: unknown })?.data ?? [])
  if (!Array.isArray(array)) return []
  return array
    .filter((row) => !!row && typeof row === 'object')
    .sort((a, b) => {
      const ra = a as Record<string, unknown>,
        rb = b as Record<string, unknown>
      const rank = (r: Record<string, unknown>) => {
        const s = String(r.taskStatus ?? r.task_status ?? '').toLowerCase()
        return s === 'active' || s === 'processing' ? 1 : 0
      }
      const diff = rank(rb) - rank(ra)
      if (diff !== 0) return diff
      const ta = String(ra.startTime ?? ra.start_time ?? ''),
        tb = String(rb.startTime ?? rb.start_time ?? '')
      return tb.localeCompare(ta)
    })
}

const SURFACE = '/processplatform/assemble/surface'

// t124：收件箱已读按会话维度（POST inbox/read { conversationId }）。
function markConversationReadRequest(conversationId: string) {
  return guardEnvelope(api.post('/message/assemble/communicate/message/inbox/read', { conversationId }))
}

export const workbenchService = {
  // t124：收件箱未读由后端按会话人统计；consume 形参仅为兼容旧调用保留（R27 锁签名），传值时忽略。
  // t392：t384 误删了这个仍在使用的包装（WorkbenchToday.vue / MessageCenterView.vue 真调用），
  // 后端 /message/assemble/communicate/message/inbox/unread/count 是活端点，此处按原文恢复。
  unreadCount: (consume?: string) => {
    void consume
    return guardEnvelope(api.get('/message/assemble/communicate/message/inbox/unread/count'))
  },
  listMyTodos: (page: number, size: number) =>
    guardEnvelope(api.get(`${SURFACE}/task/list/my/paging/${page}/size/${size}`)),
  // R14 P1-02：跨类型聚合待办入口，复用已注册 GET /processplatform/assemble/surface/task/list/my/paging/{}/size/{}（fixture L2987），只追加不改既有。
  getMyTodos: (page: number, size: number) =>
    guardEnvelope(api.get(`${SURFACE}/task/list/my/paging/${page}/size/${size}`)),
  // t124：收件箱列表；门面入参是条数，后端为 {page}/size/{size}，故 page 固定 1、count 作 size。
  listRecentMessages: (count = 20) =>
    guardEnvelope(api.get(`/message/assemble/communicate/message/inbox/paging/1/size/${count}`)),
  // t124：收件箱按会话已读（POST inbox/read { conversationId }）；形参名 id 为兼容 R27 门面签名契约保留，
  // 语义是该行的 conversationId。
  markMessageRead: (id: string) => markConversationReadRequest(id),
  markConversationRead: (conversationId: string) => markConversationReadRequest(conversationId),
  // 站内通知（x_message_instant）：审批自动化/ connector 的真实投递目标。
  listNotice: (page = 1, size = 20) =>
    guardEnvelope(api.get(`/message/assemble/communicate/instant/notice/paging/${page}/size/${size}`)),
  noticeUnreadCount: () => guardEnvelope(api.get('/message/assemble/communicate/instant/notice/unread/count')),
  readNotice: (id?: string) =>
    guardEnvelope(api.post('/message/assemble/communicate/instant/notice/read', id ? { id } : {})),
}

export const approvalTaskService = {
  listTodo: (page = 1, size = 20) => guardEnvelope(api.get(`${SURFACE}/task/list/my/paging/${page}/size/${size}`)),
  // R16/R46 P2-02：已办历史查询，page/size 作路径参数命中 fixture L2997/L3086 已注册 GET。
  // R46：后端共享映射已返回 18 个真实列；门面仍只包裹原端点，不改接口形状。
  listDone: (page = 0, size = 20) =>
    guardEnvelope(api.get(`${SURFACE}/taskcompleted/list/my/paging/${page}/size/${size}`)),
  // 我发起的 work 列表在后端契约为 POST（与 task/taskcompleted 的 GET 不同）。
  listStarted: (page = 1, size = 20) => guardEnvelope(api.get(`${SURFACE}/work/list/my/paging/${page}/size/${size}`)),
  // R5 P2-02：详情视图同族方法，全部包裹既有后端注册路由，不改接口形状。
  getTaskDetail: (taskId: string) =>
    guardEnvelope(api.get(`/processplatform/service/processing/task/${encodeURIComponent(taskId)}`)),
  listAttachments: (workId: string) =>
    guardEnvelope(api.get(`${SURFACE}/attachment/list/work/${encodeURIComponent(workId)}`)),
  listFlowLog: (workId: string) =>
    guardEnvelope(api.get(`${SURFACE}/worklog/list/workorworkcompleted/${encodeURIComponent(workId)}`)),
  saveFormData: (workId: string, data: unknown) =>
    guardEnvelope(api.put(`/processplatform/service/processing/data/work/${encodeURIComponent(workId)}`, data)),
  approveTask: (taskId: string, payload: unknown) =>
    guardEnvelope(api.post(`/task/${encodeURIComponent(taskId)}/complete`, payload)),
  rejectTask: (taskId: string, payload: unknown) =>
    guardEnvelope(api.post(`/task/${encodeURIComponent(taskId)}/reject`, payload)),
  // t1000：审批自动化规则管理（后端 admin 出口 approval_automation.rs，t984/t986）。
  // query 值统一序列化成字符串：api 的 params 只接受 Record<string, string>。
  // 列表 GET 注册在后端复数路径 /automation/rules（routes.rs:67、backend-route-methods.fixture L2459）；
  // create/update/delete 走单数 /automation/rule[/{id}]，勿统一。
  listAutomationRules: (params: AutomationRuleListParams = {}) =>
    guardEnvelope(
      api.get('/processplatform/service/processing/automation/rules', {
        params: Object.fromEntries(
          Object.entries(params)
            .filter(([, v]) => v !== undefined)
            .map(([k, v]) => [k, String(v)]),
        ),
      }),
    ),
  createAutomationRule: (body: AutomationRuleCreate) =>
    guardEnvelope(api.post('/processplatform/service/processing/automation/rule', body)),
  updateAutomationRule: (id: number, body: { enabled: boolean }) =>
    guardEnvelope(
      api.put(
        `/processplatform/service/processing/automation/rule/${encodeURIComponent(String(id))}`,
        body,
      ),
    ),
  deleteAutomationRule: (id: number) =>
    guardEnvelope(
      api.delete(
        `/processplatform/service/processing/automation/rule/${encodeURIComponent(String(id))}`,
      ),
    ),
  // t21：全局 kill switch（持久化到库，admin 门）。POST 单数 /automation/enabled（routes.rs:68）。
  setAutomationEnabled: (enabled: boolean) =>
    guardEnvelope(api.post('/processplatform/service/processing/automation/enabled', { enabled })),
  // t418：转办给指定人员。后端真实实现（POST /task/{id}/transfer/{person}，
  // 会话门 + 归属门 + 状态守卫 active/pending/processing + x_record transfer）。
  transferTask: (taskId: string, person: string) =>
    guardEnvelope(api.post(`/task/${encodeURIComponent(taskId)}/transfer/${encodeURIComponent(person)}`, null)),
  // R9 P2-03：我发起的审批催办，复用已注册 GET /processplatform/service/processing/task/{id}/urge（fixture L3411），只追加不改既有。
  urgeTask: (taskId: string) =>
    guardEnvelope(api.get(`/processplatform/service/processing/task/${encodeURIComponent(taskId)}/urge`)),
  // 撤回（我发起）：POST /work/v3/retract，body { retractTaskList }。
  // 后端 u2::work_u2_v3_retract（work.rs:1751）是唯一有真实逻辑的动作：会话门 +
  // 任务存在/同 job 校验 + 已办持有校验（IDOR）+ 事务删除。v2 的
  // retract/rollback/terminate/terminate/manage 四个 handler 是空壳（只 SELECT、
  // 无权限门、无状态变更），故意不包装。只追加，不改既有方法。
  retractTasks: (taskIds: string[]) =>
    guardEnvelope(api.post(`${SURFACE}/work/v3/retract`, { retractTaskList: taskIds })),
  // t415 终止（我发起）：POST /work/{id}/terminate（processplatform_service_processing routes.rs:52 →
  // work_v2_id_terminate：会话门 + u4_require_actor(creator) + work_actions 状态机 + 同事务写
  // x_work.work_status=terminated 与 x_record）。surface 的 POST /work/v2/{id}/terminate 是空壳，故意不用。
  terminateWork: (workId: string) =>
    guardEnvelope(api.post(`/work/${encodeURIComponent(workId)}/terminate`)),
  // t474 退回（当前办理人）：PUT /work/v2/{id}/rollback，body {reason}。后端有状态机守卫 +
  // 归属门，恢复到上一节点重新审批并追加 x_record(return)（历史意见保留）。
  rollbackTask: (workId: string, reason: string) =>
    guardEnvelope(api.put(`/processplatform/service/processing/work/v2/${encodeURIComponent(workId)}/rollback`, { reason })),
  // F-P2-1：改用按 work 精确查询的 GET /processing/get/{id}（x_task 真源、无 LIMIT、带归属门），
  // 避免全局 task/list LIMIT 200 截断早期 work 的任务；tasks[] 新含 taskStatus 支撑 active/processing 优先。
  getProcess: (id: string) =>
    guardEnvelope(api.get(`/processplatform/service/processing/get/${encodeURIComponent(id)}`)),
  listTaskByWork: async (workId: string) => {
    const response = await approvalTaskService.getProcess(workId)
    const data = (response as { data?: unknown })?.data ?? response
    const envelope = requireSuccessList(data as { type?: unknown })
    const process = (envelope as { data?: unknown })?.data ?? envelope
    const tasks = (process as { tasks?: unknown })?.tasks ?? (Array.isArray(process) ? process : [])
    return pickUrgeTask(tasks, workId)
  },
  // R29 P2-04：抄送我的待阅列表，page/size 作路径参数命中 fixture L2751 已注册 GET。
  listMyReads: (page: number, size: number) =>
    guardEnvelope(api.get(`${SURFACE}/read/list/my/paging/${page}/size/${size}`)),
  // t76：抄送写端。POST /processplatform/service/processing/read/work/{workId}（routes.rs:157 →
  // u2::read_create_with_work）：后端按 work 发起人校归属（非发起人 403），body { personList }，
  // 返回 { value, createdList, existList }。只新增，不改 listMyReads 与其它既有方法。
  addCcPersons: (workId: string, personList: string[]) =>
    guardEnvelope(
      api.post(`/processplatform/service/processing/read/work/${encodeURIComponent(workId)}`, { personList }),
    ),
  // t79：抄送标记已读。PUT /processplatform/service/processing/read/{id}/processing（routes.rs:160 →
  // u2::read_processing）：事务内把 x_read 行迁到 x_readcompleted 并软删源行，返回 { id, readCompletedId, value }。
  // 只新增，不改 listMyReads 与其它既有方法。
  markCcRead: (id: string) =>
    guardEnvelope(api.put(`/processplatform/service/processing/read/${encodeURIComponent(id)}/processing`)),
  // t81：抄送已办列表。GET /processplatform/assemble/surface/readcompleted/list/my/paging/{page}/size/{size}
  // （routes.rs:980 → readcompleted_list_my_paging_page_size_size；t80 已改读真源 x_readcompleted 并按会话人过滤）。
  listMyReadCompleted: (page: number, size: number) =>
    guardEnvelope(api.get(`${SURFACE}/readcompleted/list/my/paging/${page}/size/${size}`)),
  // t81：抄送已办总数。GET /processplatform/assemble/surface/readcompleted/list/count/application
  // （routes.rs:972 → readcompleted_list_count_application，legacy_success(data=[], count, size=0)：数字在信封 count 字段，不在 data）。
  countMyReadCompleted: () => guardEnvelope(api.get(`${SURFACE}/readcompleted/list/count/application`)),
}

// R6 P3-01：组织与人员领域门面，三条端点均命中 backend-route-methods.fixture 已注册路由与动词。
export const orgPersonService = {
  listLoginAccounts: () => guardEnvelope(api.get('/person/list/-/next/100')),
  // 服务端 keyset 分页的后续页：{flag} 是上一页末行的 unique_id，{count} 由后端夹到 1..100。
  // 只追加不改既有 listLoginAccounts（它被通讯录 / 账号管理 / 我的团队共用，契约已钉死）。
  listLoginAccountsAfter: (flag: string, count = 100) =>
    guardEnvelope(api.get(`/person/list/${encodeURIComponent(flag)}/next/${count}`)),
  listTeamAttendanceExceptions: () =>
    guardEnvelope(api.get('/attendance/assemble/control/attendancedetail/filter/list')),
  // t184：登录账号域（auth_person）。账号管理页只读写这里，锁定/重置密码才对真实登录生效。
  // 列表是 unique_id 游标分页（flag '-' 表示从头），一次取 100 行供前端分页；行含服务端 locked 真值。
  resetPersonPassword: (personId: string) =>
    guardEnvelope(api.get(`/organization/assemble/control/person/${encodeURIComponent(personId)}/reset/password`)),
  // t43：我的团队出勤异常摘要。GET /attendance/assemble/control/attendancedetail/filter/list
  //（考勤明细过滤列表，返回 count + data 行；行含 date/personId/status，status=normal 为正常）。
  // 只新增方法，不改上面任何既有端点。
  getDepartmentTree: () => guardEnvelope(api.get('/departments/tree')),
  // BUG-D：按部门/姓名查人必须走支持 unitId/name 的权威分页端点；/express/person/list 只认 ids/identities。
  searchPeople: (body: Record<string, unknown> = {}, page = 1, size = 20) =>
    guardEnvelope(api.post(`/organization/assemble/control/person/list/filter/${page}/size/${size}`, body)),
  // R41b 修复 R41-F1：账号管理走真实 GET /users/list（u2_org.rs users_list，fixture GET 已注册）。
  listUsers: () => guardEnvelope(api.get('/users/list')),
  getPersonDetail: (personId: string) => guardEnvelope(api.post(`/person/detail/${encodeURIComponent(personId)}`, {})),
  // 团队归属权威端点：后端按会话 person_unique 的 leader_id/team_name 过滤，无归属返回空数组，绝不回退全量名册。
  teamMembers: () => guardEnvelope(api.get('/org/team/members')),
  // t2 团队写路由（u2_router.rs：GET/POST/DELETE /org/team/members、PUT /org/team/leader）。
  // body：personList（必填，x_org_person.id 或可解析的人员标识）、teamName（仅显示名）、leaderId（管理员指定团队）。
  // DELETE 需要 JSON body；SDK 的 delete 选项类型未声明 body，但 request() 会对非 GET 方法序列化 options.body。
  addTeamMembers: (personList: string[], extra: { teamName?: string; leaderId?: string } = {}) =>
    guardEnvelope(api.post('/org/team/members', { personList, ...extra })),
  removeTeamMembers: (personList: string[], extra: { teamName?: string; leaderId?: string } = {}) =>
    guardEnvelope(
      api.delete('/org/team/members', { body: { personList, ...extra } } as unknown as Parameters<
        typeof api.delete
      >[1]),
    ),
  setTeamLeader: (newLeaderId: string, extra: { leaderId?: string; teamName?: string } = {}) =>
    guardEnvelope(api.put('/org/team/leader', { newLeaderId, ...extra })),
  // R484：管理员新增人员（u2_person::person_create，POST /organization/assemble/control/person）。
  createPerson: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/organization/assemble/control/person', body)),
  // t3 组织管理写操作：全部命中 organization/assemble/control/** 已注册路由（u2_router.rs）。
  // 部门：POST /unit 新增（parentId 为空=顶级）、PUT /unit/{id} 重命名、DELETE /unit/{id} 删除。
  createUnit: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/organization/assemble/control/unit', body)),
  updateUnit: (unitId: string, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.put(`/organization/assemble/control/unit/${encodeURIComponent(unitId)}`, body)),
  deleteUnit: (unitId: string) =>
    guardEnvelope(api.delete(`/organization/assemble/control/unit/${encodeURIComponent(unitId)}`)),
  // 人员：PUT /person/{id} 编辑、DELETE /person/{id} 删除、锁定/解锁、重置密码。
  updatePerson: (personId: string, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.put(`/organization/assemble/control/person/${encodeURIComponent(personId)}`, body)),
  deletePerson: (personId: string) =>
    guardEnvelope(api.delete(`/organization/assemble/control/person/${encodeURIComponent(personId)}`)),
  lockPerson: (personId: string, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post(`/organization/assemble/control/person/lock/${encodeURIComponent(personId)}`, body)),
  unlockPerson: (personId: string) =>
    guardEnvelope(api.get(`/organization/assemble/control/person/unlock/${encodeURIComponent(personId)}`)),
  updateLoginAccount: (flag: string, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.put(`/person/${encodeURIComponent(flag)}`, body)),
  setLoginAccountLocked: (flag: string, locked: boolean) =>
    guardEnvelope(api.put(`/person/${encodeURIComponent(flag)}`, { locked })),
  resetLoginAccountPassword: (flag: string, password: string) =>
    guardEnvelope(api.put(`/person/${encodeURIComponent(flag)}/password`, { password })),
  // t192：单个登录账号（auth_person）真值，含服务端 locked；flag 可为 id / unique_id / name。
  getLoginAccount: (flag: string) => guardEnvelope(api.get(`/person/${encodeURIComponent(flag)}`)),
}

// R7 P4-01：内容中心领域门面，两条端点均命中 backend-route-methods.fixture 已注册路由与动词
// （/cms/article/list GET L638；/cms/article/{} GET L639）。
export const contentCenterService = {
  listDocuments: () => guardEnvelope(api.get('/cms/article/list')),
  getArticleDetail: (articleId: string) => guardEnvelope(api.get(`/cms/article/${encodeURIComponent(articleId)}`)),
  // t13/R485：审核轨迹读端。GET /document/{id}/review/audit（cms routes.rs:565）返回
  // legacy_success 信封（data 为审计数组、count 总数、size 页大小）；只由 document
  // 域详情页消费，article 域没有审计表不调用。分页参数缺省时走后端默认（20/页）。
  getReviewAudit: (documentId: string, params?: { page?: number; size?: number }) => {
    const search = new URLSearchParams()
    if (params?.page != null) search.set('page', String(params.page))
    if (params?.size != null) search.set('size', String(params.size))
    const suffix = search.toString() ? `?${search.toString()}` : ''
    return guardEnvelope(api.get(`/document/${encodeURIComponent(documentId)}/review/audit${suffix}`))
  },
  // R8 P4-04：文件空间三端点均命中 backend-route-methods.fixture 已注册路由与动词
  // （/file/folder/list/top GET L944；/file/assemble/control/file/list/{} GET L891；
  //  /file/assemble/control/file/upload POST L899）。folderId 走路径参数，不动旧字面契约。
  listFolders: () => guardEnvelope(api.get('/file/folder/list/top')),
  listFiles: (folderId: string) =>
    guardEnvelope(api.get(`/file/assemble/control/file/list/${encodeURIComponent(folderId)}`)),
  uploadFile: (formData: FormData) => guardEnvelope(api.upload('/file/assemble/control/file/upload', formData)),
  // R15b 修复 R15-F1：内容审核改为 document 维度闭环。列表 POST /document/list/document
  // 返回 x_cms_data_document 的 id；审核 PUT /document/publish/{id} 或 /cancel 直接改同一
  // document 的 status=published/draft。两处均命中 backend-route-methods.fixture L838/L842/L843。
  // t1148：审核列表支持服务端分页与 type/keyword 过滤；无参调用保持默认 1/50 与空 body。
  listForReview: (query: { page?: number; size?: number; keyword?: string; type?: string } = {}) => {
    const page = query.page != null && Number.isFinite(query.page) && query.page > 0 ? Math.floor(query.page) : 1
    const size = query.size != null && Number.isFinite(query.size) && query.size > 0 ? Math.floor(query.size) : 50
    const body: Record<string, unknown> = {}
    if (query.keyword) body.keyword = query.keyword
    if (query.type) body.type = query.type
    return guardEnvelope(api.post(`/document/filter/list/${page}/size/${size}/manager`, body))
  },
  // 审核意见落库：有 opinion 时走后端既有 /review 端点（body { opinion } 写 x_cms_review_audit），
  // 无 opinion 时保留旧路径向后兼容；动词、其余路径与响应形状不变。
  review: (documentId: string, action: 'approve' | 'reject', opinion?: string) =>
    guardEnvelope(
      action === 'approve'
        ? opinion
          ? api.put(`/document/publish/${encodeURIComponent(documentId)}/review`, { opinion })
          : api.put(`/document/publish/${encodeURIComponent(documentId)}`, {})
        : opinion
          ? api.put(`/document/publish/${encodeURIComponent(documentId)}/cancel/review`, { opinion })
          : api.put(`/document/publish/${encodeURIComponent(documentId)}/cancel`, {}),
    ),
  // R31：内容栏目列表 GET /cms/core/entity/column/list（fixture L661、backend lib.rs:890）。
  listColumns: () => guardEnvelope(api.get('/cms/core/entity/column/list')),
  // t152：文档编辑器的栏目下拉选项。与 listColumns 同一读端，但独立成方法：
  // listColumns 被 R31 契约锁定，其字面量一字节不改。
  listColumnOptions: () => guardEnvelope(api.get('/cms/core/entity/column/list')),
  // t23/R486：文档域读写门面（cms routes.rs:549-553、563、573）。只追加，不改上面
  // 被 R31/R21/R15/R80 锁定的既有方法；article 域端点不再扩展。
  // t22/R486：当前会话人可见的文档真分页列表。GET /document/list/mine?page=&size=&keyword=&status=
  // 返回 legacy_success 信封（data 数组 + count 独立 COUNT(*) 总数 + size）；keyword 为 title ILIKE、
  // status 为空或 all 不过滤，均由后端处理，前端不做本地过滤。
  listMyDocuments: (query: { page?: number; size?: number; keyword?: string; status?: string } = {}) => {
    const search = new URLSearchParams()
    if (query.page != null) search.set('page', String(query.page))
    if (query.size != null) search.set('size', String(query.size))
    if (query.keyword) search.set('keyword', query.keyword)
    if (query.status) search.set('status', query.status)
    const suffix = search.toString() ? `?${search.toString()}` : ''
    return guardEnvelope(api.get(`/document/list/mine${suffix}`))
  },
  getDocumentDetail: (documentId: string) => guardEnvelope(api.get(`/document/${encodeURIComponent(documentId)}`)),
  createDocument: (body: Record<string, unknown> = {}) => guardEnvelope(api.post('/document', body)),
  updateDocument: (documentId: string, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post(`/document/${encodeURIComponent(documentId)}/update`, body)),
  publishDocument: (documentId: string) =>
    guardEnvelope(api.put(`/document/publish/${encodeURIComponent(documentId)}`, {})),
  cancelPublishDocument: (documentId: string) =>
    guardEnvelope(api.put(`/document/publish/${encodeURIComponent(documentId)}/cancel`, {})),
  deleteDocument: (documentId: string) => guardEnvelope(api.delete(`/document/${encodeURIComponent(documentId)}`)),
}

// R39 P5-01：系统运行概览门面，只包裹已注册 GET 端点（generated_routes.rs:33339 / 6355）。
// t24/A4：发起流程门面。端点与移动端同源（mobile/src/services/index.ts:74-142），
// 全部命中 backend-route-methods.fixture 已注册路由：
//  · GET /processplatform/assemble/designer/list/{category}（fixture L1542）可发起流程清单；
//    category 缺省 'all'，后端按路径参数匹配，'all' 只是取值而非独立注册路由。
//  · GET /processplatform/assemble/designer/get/{id}（L1541）流程定义（含绑定表单 flag）。
//  · GET /form/{id}（L807）表单定义（moduleList）。
//  · POST /processplatform/service/processing/work（L2563）创建工作，body { process, title }。
//  · PUT /processplatform/service/processing/data/work/{id}（L2455）回填表单数据。
export const processStartService = {
  startableProcesses: () => guardEnvelope(api.get('/processplatform/service/processing/startable')),
  designerProcesses: (category = 'all') =>
    guardEnvelope(api.get(`/processplatform/assemble/designer/list/${encodeURIComponent(category)}`)),
  approvers: (name: string) => guardEnvelope(api.get('/processplatform/service/processing/approvers', { params: { name } })),
  getProcessDefinition: (processId: string) =>
    guardEnvelope(api.get(`/processplatform/assemble/designer/get/${encodeURIComponent(processId)}`)),
  getFormDefinition: (formFlag: string) => guardEnvelope(api.get(`/form/${encodeURIComponent(formFlag)}`)),
  startWork: (processId: string, title: string, request: { approver: string; formData: Record<string, unknown>; idempotencyKey: string }) =>
    guardEnvelope(api.post('/processplatform/service/processing/work', { process: processId, title, ...request })),
  saveWorkData: (workId: string, data: Record<string, unknown>) =>
    guardEnvelope(api.put(`/processplatform/service/processing/data/work/${encodeURIComponent(workId)}`, data)),
}

// t24/B1：栏目维护写门面（cms_core_entity/src/lib.rs:907-926 注册；软删由后端处理）。
export const columnAdminService = {
  createColumn: (body: Record<string, unknown>) => guardEnvelope(api.post('/cms/core/entity/column/create', body)),
  updateColumn: (columnId: string, body: Record<string, unknown>) =>
    guardEnvelope(api.put(`/cms/core/entity/column/save/${encodeURIComponent(columnId)}`, body)),
  deleteColumn: (columnId: string) =>
    guardEnvelope(api.delete(`/cms/core/entity/column/delete/${encodeURIComponent(columnId)}`)),
}

// t24/B3：文件空间写门面（file/src/routes.rs:18-23；file_assemble_control/src/routes.rs:120/286）。
export const fileAdminService = {
  createFolder: (body: { name: string; superior?: string }) => guardEnvelope(api.post('/file/folder/create', body)),
  deleteFile: (fileId: string) =>
    guardEnvelope(api.delete(`/file/assemble/control/file/${encodeURIComponent(fileId)}`)),
  // t93：目录改名/删除（file/src/routes.rs:22-23 已注册，均为 POST；folder_remove 为软删）。
  renameFolder: (body: { id: string; name: string }) => guardEnvelope(api.post('/file/folder/update', body)),
  removeFolder: (folderId: string) => guardEnvelope(api.post('/file/folder/remove', { id: folderId })),
}

// t97：草稿门面（processplatform_assemble_surface/src/routes.rs:1334/902/438/900）。
// save 为 PUT /draft，body {title, process, processName, data}（后端仅要求 title 或 process 非空，返回 {id}）；
// listMine 为 GET .../draft/list/my/paging/{page}/size/{size}（legacy_success：data 行 + count 总数）；
// get 返回 {id, createTime, updateTime, data}；remove 为 DELETE .../draft/{id}。
export const draftService = {
  save: (title: string, process: string, processName: string, data: Record<string, unknown>) =>
    guardEnvelope(api.put(`${SURFACE}/draft`, { title, process, processName, data })),
  listMine: (page: number, size: number) =>
    guardEnvelope(api.get(`${SURFACE}/draft/list/my/paging/${page}/size/${size}`)),
  get: (id: string) => guardEnvelope(api.get(`${SURFACE}/draft/${encodeURIComponent(id)}`)),
  remove: (id: string) => guardEnvelope(api.delete(`${SURFACE}/draft/${encodeURIComponent(id)}`)),
}

// t94：个人收藏门面（program_center_core_entity/src/handlers/collect.rs:29-35 注册）。
// list 无服务端分页，返回 legacy_success 信封（data 数组 + count）；
// create 同 person+url 幂等（created:false 表示已存在）；remove 为软删除。
export const collectService = {
  list: () => guardEnvelope(api.get('/program/collect/list')),
  create: (body: { title: string; url: string }) => guardEnvelope(api.post('/program/collect', body)),
  remove: (id: string) => guardEnvelope(api.delete(`/program/collect/delete/${encodeURIComponent(id)}`)),
}

// 回收站真源（file_assemble_control/src/routes.rs:249-253）：
// 列表 GET /recycle/list，恢复 POST /recycle/resume/{id}，永久删除 DELETE /recycle/{id}/delete，
// 清空 DELETE /recycle/empty。统一经 guardEnvelope 拦截 HTTP200 + type:error 假成功。
export const recycleService = {
  list: () => guardEnvelope(api.get('/recycle/list')),
  resume: (id: string) => guardEnvelope(api.post(`/recycle/resume/${encodeURIComponent(id)}`, null)),
  permanentDelete: (id: string) => guardEnvelope(api.delete(`/recycle/${encodeURIComponent(id)}/delete`)),
  empty: () => guardEnvelope(api.delete('/recycle/empty')),
}

// #586：GET /calendar/event/list/{calendarId} 的可选时间区间与续页参数。
// 门面使用 camelCase 入参，后端 EventListQuery 反序列化 snake_case 键名。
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

// 日历域门面：日历与事件统一走 legacy Pool 轨（/calendar/calendar/*、/calendar/event/*），
// 月度网格与日程管理消费同一事实源；统一经 guardEnvelope 拦截 type=error 假成功。
export const calendarService = {
  listMyCalendars: () => guardEnvelope(api.get('/calendar/calendar/list/my')),
  listPublicCalendars: () => guardEnvelope(api.get('/calendar/calendar/list/public')),
  getCalendar: (id: string) => guardEnvelope(api.get(`/calendar/calendar/${encodeURIComponent(id)}`)),
  createCalendar: (body: { name: string; type?: string; color?: string }) =>
    guardEnvelope(api.post('/calendar/calendar/create', body)),
  updateCalendar: (id: string, name: string) =>
    guardEnvelope(api.post('/calendar/calendar/update', { id, name })),
  removeCalendar: (id: string) => guardEnvelope(api.post('/calendar/calendar/remove', { id })),
  listEvents: (calendarId: string, query?: CalendarEventListQuery) =>
    guardEnvelope(api.get(`/calendar/event/list/${encodeURIComponent(calendarId)}${calendarEventListQuery(query)}`)),
  createEvent: (body: Record<string, unknown>) => guardEnvelope(api.post('/calendar/event/create', body)),
  updateEvent: (id: string, status: string) => guardEnvelope(api.post('/calendar/event/update', { id, status })),
  removeEvent: (id: string) => guardEnvelope(api.post('/calendar/event/remove', { id })),
  getFollow: (id: string) =>
    guardEnvelope(api.get(`/calendar_assemble_control/calendar/follow/${encodeURIComponent(id)}`)),
  getManagerStatus: (id: string) =>
    guardEnvelope(api.get(`/calendar_assemble_control/calendar/ismanager/calendar/${encodeURIComponent(id)}`)),
  listManagers: (id: string) =>
    guardEnvelope(api.get(`/calendar_assemble_control/calendar/manager/list/with/person/${encodeURIComponent(id)}`)),
  listMessages: () => guardEnvelope(api.get('/calendar_assemble_control/message/list')),
  createMessage: (body: { calendarId: string; title: string; body: string }) =>
    guardEnvelope(api.post('/calendar_assemble_control/message', body)),
}

// 公告域门面（x_ai_ann）：桌面公告管理与 H5 首页公告区同表同读端。
export const announcementService = {
  list: () => guardEnvelope(api.get('/ai/assemble/control/ann/list')),
  create: (body: { title: string; content: string }) =>
    guardEnvelope(api.post('/ai/assemble/control/ann/create', body)),
  update: (body: { id: string; title: string; content: string }) =>
    guardEnvelope(api.post('/ai/assemble/control/ann/update', body)),
  remove: (id: string) =>
    guardEnvelope(api.post(`/ai/assemble/control/ann/delete/${encodeURIComponent(id)}`)),
}

// 系统配置与个人设置门面：统一拦截 type=error 信封，避免 HTTP200 + error 被当成功。
export const settingsService = {
  getSystemConfig: () => guardEnvelope(api.get('/config/system')),
  saveSystemConfig: (configs: Array<{ name: string; value: string; category: string }>) =>
    guardEnvelope(api.post('/config', { configs })),
}

export const personalService = {
  listSignatures: () => guardEnvelope(api.get('/person/signature/list')),
  saveSignature: (body: { signature: string; mimeType: string }) =>
    guardEnvelope(api.post('/person/signature/save', body)),
  getInfo: () => guardEnvelope(api.get('/personal/info')),
  updateInfo: (patch: Record<string, string>) => guardEnvelope(api.put('/personal/update', patch)),
  changePassword: (data: { oldPassword: string; newPassword: string }) =>
    guardEnvelope(api.put('/person/password', data)),
  listEmpowers: (scope: 'currentperson' | 'to') =>
    guardEnvelope(api.get(scope === 'currentperson' ? '/person/empower/list/currentperson' : '/person/empower/list/to')),
  toggleEmpower: (id: string, on: boolean) =>
    guardEnvelope(api.get(`/person/empower/${encodeURIComponent(id)}/${on ? 'enable' : 'disable'}`)),
}

// 考勤门面：主链路（明细/请假/申诉）与 AttendanceApp 进阶面板（v2 配置/考勤组/排班/
// 统计展示/钉钉企微同步等）的全部读写端点统一经 guardEnvelope，拦截 HTTP 200 +
// type=error 的假成功信封；每条路径/动词逐一对照后端注册表，不新增未注册路由。
export const attendanceService = {
  // ── 主链路：明细 / 请假 / 申诉 ──
  listDetails: (month: string, page: number, size = 20) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendancedetail/filter/list?month=${encodeURIComponent(month)}&page=${page}&size=${size}`)),
  listLeaves: (page: number, size: number, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post(`/attendance/assemble/control/v2/leave/list/${page}/size/${size}`, body)),
  listAppeals: (page = 1, size = 20) =>
    guardEnvelope(api.get(`/attendance/appeal/list?page=${page}&size=${size}`)),
  auditAppeal: (id: string, auditStatus: string) =>
    guardEnvelope(api.post('/attendance/appeal/audit', { id, auditStatus })),
  auditAppealV2: (id: string, auditStatus: string) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendanceappealInfo/audit', { id, auditStatus })),
  checkAppeal: (id: string) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendanceappealInfo/check', { id, checked: true })),
  updateAppealStatus: (id: string, status: string) =>
    guardEnvelope(api.post(`/attendance/assemble/control/attendanceappealInfo/appeal/${encodeURIComponent(id)}`, { status })),
  archiveAppeal: (id: string) =>
    guardEnvelope(api.post(`/attendance/assemble/control/attendanceappealInfo/archive/${encodeURIComponent(id)}`, {})),
  toggleAttendanceType: (code: string, enabled: boolean) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendancesetting/enable/type', { code, enabled })),
  exportStatistics: (body: { startDate: string; endDate: string; person: string }) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/detail/statistic/export/filter', body)),
  runStatistic: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/statistic/do', body)),
  // ── v2 配置 / 控件 / 模板 / 统计 ──
  getV2Config: () => guardEnvelope(api.get('/attendance/assemble/control/v2/config')),
  getV2MyControls: () => guardEnvelope(api.get('/attendance/assemble/control/v2/my/controls')),
  getV2LeaveTemplate: () => guardEnvelope(api.get('/attendance/assemble/control/v2/leave/template')),
  getV2ConfigPerson: () => guardEnvelope(api.get('/attendance/assemble/control/v2/config/person')),
  saveV2Config: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/config', body)),
  saveV2ConfigPerson: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/config/person', body)),
  getV2RecordTemplate: () => guardEnvelope(api.get('/attendance/assemble/control/v2/record/template')),
  getV2DetailStatisticRecord: (detailId: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/v2/detail/statistic/${encodeURIComponent(detailId)}/list/record`)),
  filterV2DetailStatistic: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/detail/statistic/filter', body)),
  getUuidRandom: () => guardEnvelope(api.get('/attendance/assemble/control/uuid/random')),
  // ── v2 考勤组 / 排班 / 班次 ──
  listV2Groups: (page: number, size: number, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post(`/attendance/assemble/control/v2/group/list/${page}/size/${size}`, body)),
  getV2Group: (id: string) => guardEnvelope(api.get(`/attendance/assemble/control/v2/group/${encodeURIComponent(id)}`)),
  createV2Group: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/group', body)),
  updateV2Group: (body: Record<string, unknown>) =>
    guardEnvelope(api.put('/attendance/assemble/control/v2/group', body)),
  deleteV2Group: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/v2/group/${encodeURIComponent(id)}/delete`)),
  refreshV2GroupParticipate: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/v2/group/${encodeURIComponent(id)}/refresh/participate`)),
  rebuildV2GroupDetail: (groupId: string, date: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/v2/group/rebuild/detail/group/${encodeURIComponent(groupId)}/date/${encodeURIComponent(date)}`,
      ),
    ),
  getV2GroupByPersonDate: (person: string, date: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/v2/group/person/${encodeURIComponent(person)}/date/${encodeURIComponent(date)}`,
      ),
    ),
  listV2GroupSchedulesFilter: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/groupschedule/list/filter', body)),
  getV2GroupScheduleConfig: (groupId: string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/v2/groupschedule/config/group/${encodeURIComponent(groupId)}`),
    ),
  listV2GroupScheduleMonth: (groupId: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/v2/groupschedule/list/group/${encodeURIComponent(groupId)}/month/${encodeURIComponent(month)}`,
      ),
    ),
  createV2GroupSchedule: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/groupschedule', body)),
  listV2Shifts: (page: number, size: number, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post(`/attendance/assemble/control/v2/shift/list/${page}/size/${size}`, body)),
  getV2Shift: (id: string) => guardEnvelope(api.get(`/attendance/assemble/control/v2/shift/${encodeURIComponent(id)}`)),
  createV2Shift: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/shift/create', body)),
  updateV2Shift: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/shift/update', body)),
  deleteV2Shift: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/v2/shift/delete/${encodeURIComponent(id)}`)),
  // ── v2 请假 / 打卡记录 / 申诉 / 明细 ──
  createV2Leave: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/leave', body)),
  deleteV2Leave: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/v2/leave/delete/${encodeURIComponent(id)}`)),
  importV2Leave: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/leave/import', body)),
  getV2LeaveImportResultFlag: (flag: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/v2/leave/import/result/flag/${encodeURIComponent(flag)}`)),
  listV2Records: (page: number, size: number, body?: Record<string, unknown>) =>
    guardEnvelope(api.post(`/attendance/assemble/control/v2/record/list/${page}/size/${size}`, body)),
  getV2Record: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/v2/record/${encodeURIComponent(id)}`)),
  deleteV2RecordByPeople: (person: string, date: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/v2/record/delete/people/${encodeURIComponent(person)}/date/${encodeURIComponent(date)}`,
      ),
    ),
  importV2RecordsDaily: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/record/import/daily', body)),
  importV2Records: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/record/import', body)),
  listV2Appeals: (page: number, size: number, body?: Record<string, unknown>) =>
    guardEnvelope(api.post(`/attendance/assemble/control/v2/appeal/list/${page}/size/${size}`, body)),
  listV2ManagerAppeals: (page: number, size: number, body?: Record<string, unknown>) =>
    guardEnvelope(api.post(`/attendance/assemble/control/v2/appeal/list/manager/${page}/size/${size}`, body)),
  getV2Appeal: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/v2/appeal/${encodeURIComponent(id)}`)),
  getV2AppealManagerStatus: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/v2/appeal/${encodeURIComponent(id)}/manager/status`)),
  resetV2AppealStatus: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/v2/appeal/${encodeURIComponent(id)}/reset/status`)),
  getV2AppealStartCheck: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/v2/appeal/${encodeURIComponent(id)}/start/check`)),
  startV2AppealProcess: (id: string) =>
    guardEnvelope(api.post(`/attendance/assemble/control/v2/appeal/${encodeURIComponent(id)}/start/process`, {})),
  endV2AppealProcess: (id: string) =>
    guardEnvelope(api.post(`/attendance/assemble/control/v2/appeal/${encodeURIComponent(id)}/end/process`, {})),
  listV2Details: (page: number, size: number, body?: Record<string, unknown>) =>
    guardEnvelope(api.post(`/attendance/assemble/control/v2/detail/list/${page}/size/${size}`, body)),
  rebuildV2Detail: (person: string, date: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/v2/detail/rebuild/person/${encodeURIComponent(person)}/date/${encodeURIComponent(date)}`,
      ),
    ),
  checkV2MyRestDate: (date: string) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/my/rest/date/check', { date })),
  // ── v2 打卡点 ──
  createV2Workplace: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/workplace', body)),
  deleteV2Workplace: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/v2/workplace/${encodeURIComponent(id)}`)),
  listV2WorkplacesByIds: (ids: string[]) =>
    guardEnvelope(api.post('/attendance/assemble/control/v2/workplace/list/ids', { ids })),
  listV2WorkplacesAll: () => guardEnvelope(api.get('/attendance/assemble/control/v2/workplace/list/all')),
  // ── 打卡地点 / 设置项 ──
  listWorkplaces: () => guardEnvelope(api.get('/attendance/assemble/control/workplace/list/all')),
  createWorkplace: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/workplace', body)),
  deleteWorkplace: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/workplace/${encodeURIComponent(id)}`)),
  getWorkplace: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/workplace/${encodeURIComponent(id)}`)),
  listSettings: () => guardEnvelope(api.get('/attendance/assemble/control/attendancesetting/list/all')),
  createSetting: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendancesetting', body)),
  deleteSetting: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendancesetting/${encodeURIComponent(id)}`)),
  getSetting: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendancesetting/${encodeURIComponent(id)}`)),
  getSettingByCode: (code: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendancesetting/code/${encodeURIComponent(code)}`)),
  getAttendanceTypeEnable: () => guardEnvelope(api.get('/attendance/assemble/control/attendancesetting/enable/type')),
  // ── 考勤明细（v1 / 移动端 / 分析 / 归档 / 筛选游标）──
  createDetail: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendancedetail', body)),
  getDetail: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendancedetail/${encodeURIComponent(id)}`)),
  deleteDetail: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendancedetail/${encodeURIComponent(id)}`)),
  receiveDetail: (id: string) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendancedetail/recive', { id })),
  receiveMobileDetail: (personId: string, date: string) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendancedetail/mobile/recive', { personId, date })),
  listMobileMyDetails: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendancedetail/mobile/my', body)),
  getMobileMyDetail: () => guardEnvelope(api.get('/attendance/assemble/control/attendancedetail/mobile/my')),
  listDetailsByFile: (fileId: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendancedetail/list/${encodeURIComponent(fileId)}`)),
  listMobileDetails: (page: number, count: number) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendancedetail/mobile/filter/list/page/${page}/count/${count}`)),
  getMobileDetail: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendancedetail/mobile/${encodeURIComponent(id)}`)),
  previewMobileDetails: () =>
    guardEnvelope(api.get('/attendance/assemble/control/attendancedetail/mobile/mobilepreview')),
  deleteMobileDetail: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendancedetail/mobile/${encodeURIComponent(id)}`)),
  analyseDetail: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendancedetail/analyse', body)),
  getDetailAnalyseById: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendancedetail/analyse/id/${encodeURIComponent(id)}`)),
  analyseDetailById: (id: string) =>
    guardEnvelope(api.post(`/attendance/assemble/control/attendancedetail/analyse/id/${encodeURIComponent(id)}`, {})),
  analyseDetailRange: (startDate: string, endDate: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/attendancedetail/analyse/${encodeURIComponent(startDate)}/${encodeURIComponent(endDate)}`,
      ),
    ),
  redoDetailAnalyse: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendancedetail/analyse/redo', body)),
  archiveDetailById: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendancedetail/archive/${encodeURIComponent(id)}`)),
  archiveDetail: (id: string) =>
    guardEnvelope(api.post(`/attendance/assemble/control/attendancedetail/archive/${encodeURIComponent(id)}`, {})),
  checkDetailWithPersonByCycle: (year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/attendancedetail/checkDetailWithPersonByCycle/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  listDetailFilterTopUnit: () =>
    guardEnvelope(api.get('/attendance/assemble/control/attendancedetail/filter/list/topUnit')),
  listDetailFilterUnit: () => guardEnvelope(api.get('/attendance/assemble/control/attendancedetail/filter/list/unit')),
  listDetailFilterUser: () => guardEnvelope(api.get('/attendance/assemble/control/attendancedetail/filter/list/user')),
  listDetailFilterTopUnitByPut: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.put('/attendance/assemble/control/attendancedetail/filter/list/topUnit', body)),
  listDetailFilterUnitByPut: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.put('/attendance/assemble/control/attendancedetail/filter/list/unit', body)),
  listDetailFilterUserByPut: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.put('/attendance/assemble/control/attendancedetail/filter/list/user', body)),
  listDetailFilterNext: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/attendancedetail/filter/list/${encodeURIComponent(id)}/next/${count}`),
    ),
  listDetailFilterPrev: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/attendancedetail/filter/list/${encodeURIComponent(id)}/prev/${count}`),
    ),
  listDetailFilterNextByPut: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/attendancedetail/filter/list/${encodeURIComponent(id)}/next/${count}`, body),
    ),
  listDetailFilterPrevByPut: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/attendancedetail/filter/list/${encodeURIComponent(id)}/prev/${count}`, body),
    ),
  listNonesignPersons: () =>
    guardEnvelope(api.get('/attendance/assemble/control/attendancedetail/list/persons/nonesign')),
  listNonesignPersonsByPut: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.put('/attendance/assemble/control/attendancedetail/list/persons/nonesign', body)),
  // ── 申诉（v1 attendanceappealInfo 及兼容归档）──
  putAppealAudit: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.put('/attendance/assemble/control/attendanceappealInfo/audit', body)),
  putAppealCheck: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.put('/attendance/assemble/control/attendanceappealInfo/check', body)),
  putAppealStatus: (id: string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/attendanceappealInfo/appeal/${encodeURIComponent(id)}`, body),
    ),
  getAppealArchive: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendanceappealInfo/archive/${encodeURIComponent(id)}`)),
  deleteAppeal: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendanceappealInfo/${encodeURIComponent(id)}`)),
  getAppealInfo: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendanceappealInfo/${encodeURIComponent(id)}`)),
  listAppealInfoFilterNext: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/attendanceappealInfo/filter/list/${encodeURIComponent(id)}/next/${count}`),
    ),
  listAppealInfoFilterPrev: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/attendanceappealInfo/filter/list/${encodeURIComponent(id)}/prev/${count}`),
    ),
  listAppealInfoManagerNext: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/attendanceappealInfo/manager/list/${encodeURIComponent(id)}/next/${count}`),
    ),
  listAppealInfoFilterNextByPut: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/attendanceappealInfo/filter/list/${encodeURIComponent(id)}/next/${count}`, body),
    ),
  listAppealInfoManagerNextByPut: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/attendanceappealInfo/manager/list/${encodeURIComponent(id)}/next/${count}`, body),
    ),
  startAppealWorkflow: (id: string) =>
    guardEnvelope(
      api.post(`/attendance/assemble/control/attendanceappealInfo/workflow/appeal/${encodeURIComponent(id)}`, {}),
    ),
  syncAppealWorkflow: (appealId: string) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendanceappealInfo/workflow/sync', { appealId })),
  archiveAppealLegacy: (id: string) =>
    guardEnvelope(api.post(`/attendance/appeal/archive/${encodeURIComponent(id)}`, {})),
  // ── 自助假期 / 简易假期 ──
  listSelfHolidays: () => guardEnvelope(api.get('/attendance/assemble/control/attendanceselfholiday/list/all')),
  createSelfHoliday: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendanceselfholiday', body)),
  deleteSelfHoliday: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendanceselfholiday/${encodeURIComponent(id)}`)),
  getSelfHoliday: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendanceselfholiday/${encodeURIComponent(id)}`)),
  listSelfHolidayFilterNext: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/attendanceselfholiday/filter/list/${encodeURIComponent(id)}/next/${count}`),
    ),
  listSelfHolidayFilterPrev: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/attendanceselfholiday/filter/list/${encodeURIComponent(id)}/prev/${count}`),
    ),
  listSelfHolidayFilterNextByPut: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/attendanceselfholiday/filter/list/${encodeURIComponent(id)}/next/${count}`, body),
    ),
  listSelfHolidayFilterPrevByPut: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/attendanceselfholiday/filter/list/${encodeURIComponent(id)}/prev/${count}`, body),
    ),
  getSelfHolidaySimpleByDocId: (docId: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/selfholidaysimple/docId/${encodeURIComponent(docId)}`)),
  deleteSelfHolidaySimple: (docId: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/selfholidaysimple/docId/${encodeURIComponent(docId)}`)),
  // ── 排班设置 / 员工配置 / 工作日 / 管理员 / 统计需求日志 / 统计周期 / 导入文件 ──
  listSchedules: () => guardEnvelope(api.get('/attendance/assemble/control/attendanceschedulesetting/list/all')),
  createSchedule: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendanceschedulesetting', body)),
  deleteSchedule: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendanceschedulesetting/${encodeURIComponent(id)}`)),
  getSchedule: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendanceschedulesetting/${encodeURIComponent(id)}`)),
  listSchedulesByUnit: (unit: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendanceschedulesetting/list/unit/${encodeURIComponent(unit)}`)),
  listSchedulesByTopUnit: (unit: string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/attendanceschedulesetting/list/topUnit/${encodeURIComponent(unit)}`),
    ),
  listEmployeeConfigs: () => guardEnvelope(api.get('/attendance/assemble/control/attendanceemployeeconfig/list/all')),
  createEmployeeConfig: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendanceemployeeconfig', body)),
  deleteEmployeeConfig: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendanceemployeeconfig/${encodeURIComponent(id)}`)),
  getEmployeeConfig: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendanceemployeeconfig/${encodeURIComponent(id)}`)),
  listWorkdayConfigs: () => guardEnvelope(api.get('/attendance/assemble/control/attendanceworkdayconfig/list/all')),
  createWorkdayConfig: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendanceworkdayconfig', body)),
  deleteWorkdayConfig: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendanceworkdayconfig/${encodeURIComponent(id)}`)),
  getWorkdayConfig: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendanceworkdayconfig/${encodeURIComponent(id)}`)),
  filterWorkdayConfigs: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendanceworkdayconfig/filter', body)),
  listAdmins: () => guardEnvelope(api.get('/attendance/assemble/control/attendanceadmin/list/all')),
  createAdmin: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendanceadmin', body)),
  deleteAdmin: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendanceadmin/${encodeURIComponent(id)}`)),
  getAdmin: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendanceadmin/${encodeURIComponent(id)}`)),
  listStatRequireLogs: () =>
    guardEnvelope(api.get('/attendance/assemble/control/attendancestatisticrequirelog/list/all')),
  createStatRequireLog: (body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendancestatisticrequirelog', body)),
  deleteStatRequireLog: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendancestatisticrequirelog/${encodeURIComponent(id)}`)),
  getStatRequireLog: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendancestatisticrequirelog/${encodeURIComponent(id)}`)),
  createStatisticalCycle: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/assemble/control/attendancestatisticalcycle', body)),
  deleteStatisticalCycle: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendancestatisticalcycle/${encodeURIComponent(id)}`)),
  getStatisticalCycle: (id: string) =>
    guardEnvelope(api.get(`/attendance/assemble/control/attendancestatisticalcycle/${encodeURIComponent(id)}`)),
  deleteImportFile: (id: string) =>
    guardEnvelope(api.delete(`/attendance/assemble/control/attendanceimportfileinfo/${encodeURIComponent(id)}`)),
  // ── 考勤核心实体（attendance / attendance_core_entity / attendance_core_record）──
  listAttendanceRecords: () => guardEnvelope(api.get('/attendance/record/list')),
  listStatisticalCycles: () => guardEnvelope(api.get('/attendance/statistical/cycle/list/all')),
  listEmployeeConfigsAll: () => guardEnvelope(api.get('/attendance/employee/config/list/all')),
  listAdminsLegacy: () => guardEnvelope(api.get('/attendance/admin/list/all')),
  listRulesLegacy: () => guardEnvelope(api.get('/attendance/rule/list')),
  listCoreRecords: () => guardEnvelope(api.get('/attendance/core/entity/record/list')),
  listCoreRules: () => guardEnvelope(api.get('/attendance/core/entity/rule/list')),
  createCoreRecord: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/core/entity/record/create', body)),
  updateCoreRecord: (id: string, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post(`/attendance/core/entity/record/${encodeURIComponent(id)}/update`, body)),
  deleteCoreRecord: (id: string, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post(`/attendance/core/entity/record/${encodeURIComponent(id)}/delete`, body)),
  createCoreRule: (body: Record<string, unknown>) =>
    guardEnvelope(api.post('/attendance/core/entity/rule/create', body)),
  updateCoreRule: (id: string, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post(`/attendance/core/entity/rule/${encodeURIComponent(id)}/update`, body)),
  deleteCoreRule: (id: string, body: Record<string, unknown> = {}) =>
    guardEnvelope(api.post(`/attendance/core/entity/rule/${encodeURIComponent(id)}/delete`, body)),
  // ── 考勤控制规则 ──
  listControlRules: () => guardEnvelope(api.get('/attendance/assemble/control/rule/list')),
  toggleRule: (id: string) =>
    guardEnvelope(api.post(`/attendance/assemble/control/rule/${encodeURIComponent(id)}/toggle`, {})),
  // ── 钉钉 / 企微同步与统计 ──
  listDingdingSync: () => guardEnvelope(api.get('/attendance/assemble/control/dingding/sync/list')),
  listQywxSync: () => guardEnvelope(api.get('/attendance/assemble/control/qywx/sync/list')),
  startDingdingSync: (from: string, to: string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/dingding/sync/from/${encodeURIComponent(from)}/to/${encodeURIComponent(to)}/start`),
    ),
  startQywxSync: (from: string, to: string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/qywx/sync/from/${encodeURIComponent(from)}/to/${encodeURIComponent(to)}/start`),
    ),
  triggerDingdingPersonStat: (year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/dingding/statistic/person/year/${encodeURIComponent(year)}/month/${encodeURIComponent(month)}`,
      ),
    ),
  getDingdingYearUnitStat: (year: string, month: string, day: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/dingding/statistic/unit/year/${encodeURIComponent(year)}/month/${encodeURIComponent(month)}/day/${encodeURIComponent(day)}`,
      ),
    ),
  getQywxYearPersonStat: (year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/qywx/statistic/person/year/${encodeURIComponent(year)}/month/${encodeURIComponent(month)}`,
      ),
    ),
  getQywxYearUnitStat: (year: string, month: string, day: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/qywx/statistic/unit/year/${encodeURIComponent(year)}/month/${encodeURIComponent(month)}/day/${encodeURIComponent(day)}`,
      ),
    ),
  getDingdingPersonStat: (id: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/dingdingstatistic/person/${encodeURIComponent(id)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getDingdingPersonUnitStat: (id: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/dingdingstatistic/person/unit/${encodeURIComponent(id)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getDingdingUnitMonthStat: (id: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/dingdingstatistic/unit/${encodeURIComponent(id)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getQywxPersonStat: (id: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/qywxstatistic/person/${encodeURIComponent(id)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getQywxPersonUnitStat: (id: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/qywxstatistic/person/unit/${encodeURIComponent(id)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getQywxUnitMonthStat: (id: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/qywxstatistic/unit/${encodeURIComponent(id)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  // ── 统计展示：分页游标（GET 读 / PUT 筛选读，五个家族各下一屏、上一屏）──
  listStatisticsPersonMonthNext: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/statisticshow/filter/personMonth/list/${encodeURIComponent(id)}/next/${count}`),
    ),
  listStatisticsPersonMonthPrev: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/statisticshow/filter/personMonth/list/${encodeURIComponent(id)}/prev/${count}`),
    ),
  listStatisticsTopUnitDayNext: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/statisticshow/filter/topUnitDay/list/${encodeURIComponent(id)}/next/${count}`),
    ),
  listStatisticsTopUnitDayPrev: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/statisticshow/filter/topUnitDay/list/${encodeURIComponent(id)}/prev/${count}`),
    ),
  listStatisticsTopUnitMonthNext: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/statisticshow/filter/topUnitMonth/list/${encodeURIComponent(id)}/next/${count}`),
    ),
  listStatisticsTopUnitMonthPrev: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/statisticshow/filter/topUnitMonth/list/${encodeURIComponent(id)}/prev/${count}`),
    ),
  listStatisticsUnitDayNext: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/statisticshow/filter/unitDay/list/${encodeURIComponent(id)}/next/${count}`),
    ),
  listStatisticsUnitDayPrev: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/statisticshow/filter/unitDay/list/${encodeURIComponent(id)}/prev/${count}`),
    ),
  listStatisticsUnitMonthNext: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/statisticshow/filter/unitMonth/list/${encodeURIComponent(id)}/next/${count}`),
    ),
  listStatisticsUnitMonthPrev: (id: string, count: number | string) =>
    guardEnvelope(
      api.get(`/attendance/assemble/control/statisticshow/filter/unitMonth/list/${encodeURIComponent(id)}/prev/${count}`),
    ),
  putStatisticsPersonMonthNext: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/statisticshow/filter/personMonth/list/${encodeURIComponent(id)}/next/${count}`, body),
    ),
  putStatisticsPersonMonthPrev: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/statisticshow/filter/personMonth/list/${encodeURIComponent(id)}/prev/${count}`, body),
    ),
  putStatisticsTopUnitDayNext: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/statisticshow/filter/topUnitDay/list/${encodeURIComponent(id)}/next/${count}`, body),
    ),
  putStatisticsTopUnitDayPrev: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/statisticshow/filter/topUnitDay/list/${encodeURIComponent(id)}/prev/${count}`, body),
    ),
  putStatisticsTopUnitMonthNext: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/statisticshow/filter/topUnitMonth/list/${encodeURIComponent(id)}/next/${count}`, body),
    ),
  putStatisticsTopUnitMonthPrev: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/statisticshow/filter/topUnitMonth/list/${encodeURIComponent(id)}/prev/${count}`, body),
    ),
  putStatisticsUnitDayNext: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/statisticshow/filter/unitDay/list/${encodeURIComponent(id)}/next/${count}`, body),
    ),
  putStatisticsUnitDayPrev: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/statisticshow/filter/unitDay/list/${encodeURIComponent(id)}/prev/${count}`, body),
    ),
  putStatisticsUnitMonthNext: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/statisticshow/filter/unitMonth/list/${encodeURIComponent(id)}/next/${count}`, body),
    ),
  putStatisticsUnitMonthPrev: (id: string, count: number | string, body: Record<string, unknown> = {}) =>
    guardEnvelope(
      api.put(`/attendance/assemble/control/statisticshow/filter/unitMonth/list/${encodeURIComponent(id)}/prev/${count}`, body),
    ),
  // ── 统计展示：按日 / 按年月各维度只读 ──
  getStatisticsUnitDay: (name: string, date: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/unit/day/${encodeURIComponent(name)}/${encodeURIComponent(date)}`,
      ),
    ),
  getStatisticsUnitDayTopUnit: (name: string, date: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/unit/day/topUnit/${encodeURIComponent(name)}/${encodeURIComponent(date)}`,
      ),
    ),
  getStatisticsUnitTopUnitMonth: (name: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/unit/topUnit/${encodeURIComponent(name)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getStatisticsPersonsUnitSubnested: (name: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/persons/unit/subnested/${encodeURIComponent(name)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getStatisticsUnitSubnested: (name: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/unit/subnested/${encodeURIComponent(name)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getStatisticsTopUnitMonth: (name: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/topUnit/${encodeURIComponent(name)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getStatisticsUnitMonth: (name: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/unit/${encodeURIComponent(name)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getStatisticsPerson: (name: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/person/${encodeURIComponent(name)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getStatisticsPersonsUnit: (name: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/persons/unit/${encodeURIComponent(name)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getStatisticsTopUnitDay: (name: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/topUnit/day/${encodeURIComponent(name)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getStatisticsUnitDayByMonth: (name: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/unit/day/${encodeURIComponent(name)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
  getStatisticsUnitSum: (name: string, year: string, month: string) =>
    guardEnvelope(
      api.get(
        `/attendance/assemble/control/statisticshow/unit/sum/${encodeURIComponent(name)}/${encodeURIComponent(year)}/${encodeURIComponent(month)}`,
      ),
    ),
}

// JPush 运维门面：设备/模板/推送实体读写均经 guardEnvelope 拦截 HTTP 200 + type:error 假成功，
// 所有端点与请求体形状与 JPushApp.vue 原有裸 api.* 调用逐条保持一致。
export const jpushService = {
  listDevices: () => guardEnvelope(api.get('/jpush/device/list')),
  listTemplates: () => guardEnvelope(api.get('/jpush/template/list')),
  getDevice: (id: string) => guardEnvelope(api.get(`/jpush/device/${encodeURIComponent(id)}`)),
  getTemplate: (id: string) => guardEnvelope(api.get(`/jpush/template/${encodeURIComponent(id)}`)),
  getCoreDevice: (id: string) => guardEnvelope(api.get(`/jpush/core/entity/device/${encodeURIComponent(id)}`)),
  getCoreTemplate: (id: string) => guardEnvelope(api.get(`/jpush/core/entity/template/${encodeURIComponent(id)}`)),
  listCoreDevices: () => guardEnvelope(api.get('/jpush/core/entity/device/list')),
  listCoreTemplates: () => guardEnvelope(api.get('/jpush/core/entity/template/list')),
  listPushEntities: () => guardEnvelope(api.get('/jpush_assemble_control/list/jpushs')),
  getPushEntity: (id: string) => guardEnvelope(api.get(`/jpush_assemble_control/get/jpush/${encodeURIComponent(id)}`)),
  getPushAlias: (id: string) => guardEnvelope(api.get(`/jpush/get/${encodeURIComponent(id)}`)),
  listPushAlias: () => guardEnvelope(api.get('/jpush/list')),
  getAssembleConfig: () => guardEnvelope(api.get('/jpush/assemble/control/config')),
  getControlConfig: () => guardEnvelope(api.get('/jpush_assemble_control/get/control/config')),
  listControlApps: () => guardEnvelope(api.get('/jpush_assemble_control/list/control/apps')),
  checkDevice: (deviceName: string, deviceType: string, pushType: string) =>
    guardEnvelope(api.get(`/jpush_assemble_control/device/check/${deviceName}/${deviceType}/${pushType}`)),
  getPushTypeConfig: () => guardEnvelope(api.get('/jpush_assemble_control/device/config/push/type')),
  unbindNew: (deviceName: string, deviceType: string, pushType: string) =>
    guardEnvelope(api.get(`/jpush_assemble_control/device/unbind/new/${deviceName}/${deviceType}/${pushType}`)),
  createPush: (title: string, content: string) => guardEnvelope(api.post('/jpush/create', { title, content })),
  savePush: (id: string, body: { title: string }) =>
    guardEnvelope(api.post(`/jpush/save/${encodeURIComponent(id)}`, body)),
  deletePush: (id: string) => guardEnvelope(api.post(`/jpush/delete/${encodeURIComponent(id)}`, {})),
  bindDevice: (deviceName: string) =>
    guardEnvelope(api.post('/jpush_assemble_control/device/bind', { deviceName })),
  unbindAllPersonDevices: () =>
    guardEnvelope(api.post('/jpush_assemble_control/device/admin/unbind/all/person', {})),
  unbindDevice: (deviceName: string, deviceType: string) =>
    guardEnvelope(
      api.delete(
        `/jpush_assemble_control/device/unbind/${encodeURIComponent(deviceName)}/${encodeURIComponent(deviceType)}`,
      ),
    ),
  registerCoreDevice: (body: { userId: string; platform: string; token: string }) =>
    guardEnvelope(api.post('/jpush/core/entity/device/create', body)),
  deleteCoreDevice: (id: string) =>
    guardEnvelope(api.delete(`/jpush/core/entity/device/${encodeURIComponent(id)}`)),
  sendMessage: () => guardEnvelope(api.post('/jpush_assemble_control/message/send', {})),
  sendTestMessage: () => guardEnvelope(api.post('/jpush_assemble_control/message/test/send', {})),
  sendWxTemplateTest: (person: string, body: { template_id: string; content: string }) =>
    guardEnvelope(api.post(`/mpweixin/menu/test/send/to/${encodeURIComponent(person)}`, body)),
  bindControlDevice: (body: { deviceName: string; deviceType: string; pushType: string }) =>
    guardEnvelope(api.post('/jpush/assemble/control/device/bind', body)),
}

// 日志审计与全局搜索门面：统一经 guardEnvelope 拦截 type=error，保留原双信封解包形状与取消信号。
export const logService = {
  list: () => guardEnvelope(api.get('/log/list')),
}

export const searchService = {
  queryView: (key: string, options?: { signal?: AbortSignal }) =>
    guardEnvelope(api.post('/queryview/search', { key }, options)),
}

// SDK 下载 URL 解析的门面读取口（只暴露路径解析，不暴露裸 api 客户端）。
export const downloadFacade = {
  resolveUrl: (path: string) => api.resolveDownloadUrl(path),
}

// 只追加新键，既有 apis.auth/process/message 等键恒等不变。
Object.assign(apis, {
  workbench: workbenchService,
  approval: approvalTaskService,
  org: orgPersonService,
  content: contentCenterService,
  processStart: processStartService,
  columnAdmin: columnAdminService,
  fileAdmin: fileAdminService,
  collect: collectService,
  draft: draftService,
  recycle: recycleService,
  calendar: calendarService,
  announcement: announcementService,
  settings: settingsService,
  personal: personalService,
  attendance: attendanceService,
  jpush: jpushService,
  log: logService,
  search: searchService,
  download: downloadFacade,
})

// ── t1000：审批自动化规则的类型（后端 approval_automation.rs 的响应形状）──

/** 规则列表项。`event`/`action` 对应旧的 event_type/action_type。 */
export type AutomationRule = {
  id: number
  name: string
  enabled: boolean
  event: string
  action: string
  action_config: Record<string, unknown>
}
/** 列表响应：全局开关（持久化，t21）+ 规则数组。 */
export type AutomationRuleList = { enabled: boolean; rules: AutomationRule[] }
/** 列表查询参数：enabled 过滤 + 分页。 */
export type AutomationRuleListParams = { enabled?: boolean; limit?: number; offset?: number }
/** 创建规则 body（event_type 当前只允许 task_completed）。 */
export type AutomationRuleCreate = {
  name: string
  event_type: string
  action_type: 'webhook' | 'message'
  action_config: Record<string, unknown>
}
