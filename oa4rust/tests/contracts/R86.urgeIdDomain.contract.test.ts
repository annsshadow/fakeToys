// @vitest-environment jsdom
// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, it, expect, vi, beforeEach } from 'vitest'

const ROOT = resolve(import.meta.dirname, '../..')
const FACADE = resolve(ROOT, 'frontend/packages/apis/src/domainFacades.ts')
const VIEW = resolve(ROOT, 'frontend/apps/desktop/src/views/StartedWorkView.vue')
const R9 = readFileSync(resolve(ROOT, 'frontend/apps/desktop/src/views/R9.startedWork.contract.test.ts'), 'utf8')
const R29 = readFileSync(resolve(ROOT, 'frontend/apps/desktop/src/views/R29.approvalCc.contract.test.ts'), 'utf8')
const R35 = readFileSync(resolve(ROOT, 'frontend/apps/desktop/src/views/R35.workbenchStarted.contract.test.ts'), 'utf8')
const ASSEMBLE_ROUTES = readFileSync(resolve(ROOT, 'backend/crates/processplatform_assemble_surface/src/routes.rs'), 'utf8')
const SERVICE_ROUTES = readFileSync(resolve(ROOT, 'backend/crates/processplatform_service_processing/src/routes.rs'), 'utf8')
const ASSEMBLE_LIB = readFileSync(resolve(ROOT, 'backend/crates/processplatform_assemble_surface/src/lib.rs'), 'utf8')
const SERVICE_LIB = readFileSync(resolve(ROOT, 'backend/crates/processplatform_service_processing/src/lib.rs'), 'utf8')

const facadeSrc = () => readFileSync(FACADE, 'utf8')
const viewSrc = () => readFileSync(VIEW, 'utf8')
const SHA = (s: string) => createHash('sha256').update(s).digest('hex')

const STRICT = true
const WORK_ID = 'W-R86-ALPHA'
const TASK_ID = 'T-R86-OMEGA'
const LIST_PATH = '/api/processplatform/assemble/surface/task/list/work/'
const URGE_PATH = '/api/processplatform/service/processing/task/'

const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => { calls.push({ verb: 'get', path }); return Promise.resolve({ data: {} }) },
    post: (path: string) => { calls.push({ verb: 'post', path }); return Promise.resolve({ data: {} }) },
    put: (path: string) => { calls.push({ verb: 'put', path }); return Promise.resolve({ data: {} }) },
    delete: (path: string) => { calls.push({ verb: 'delete', path }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0 })

function urgeBody(): string {
  const m = viewSrc().match(/async function urge\(work: StartedRow\): Promise<void> \{([\s\S]*?)\n\}/)
  if (!m) throw new Error('missing urge body')
  return m[1]
}

type Call = { fn: string; arg: unknown }
async function runUrge(work: Record<string, unknown>, taskRows: any[]): Promise<{ calls: Call[]; status: string }> {
  const traced: Call[] = []
  const approvalTaskService = {
    listTaskByWork: (wid: string) => { traced.push({ fn: 'list', arg: wid }); return Promise.resolve({ data: { data: taskRows } }) },
    urgeTask: (tid: string) => { traced.push({ fn: 'urge', arg: tid }); return Promise.resolve({ data: {} }) },
  }
  const body = urgeBody().replace(/:\s*any\b/g, '')
  const ctx = 'function asRows(v){ var l=(v&&v.data&&v.data.data)||(v&&v.data)||v; return Array.isArray(l)?l:[]; }\n'
    + 'var urgeStatus = { value: "" };\n'
    + 'async function urge(work) {' + body + '\n}\n'
    + 'return urge(work).then(function(){ return { calls: traced, status: urgeStatus.value }; });'
  // eslint-disable-next-line @typescript-eslint/no-implied-eval
  return new Function('approvalTaskService', 'work', 'traced', ctx)(approvalTaskService, work, traced) as Promise<{ calls: Call[]; status: string }>
}

describe('R86 StartedWorkView 催办 id 域错配修复（行为级活契约）', () => {
  it('①三点实证：urge handler 按 task id 鉴权 + 双注册 + 解析端点真注册 + work 域 WHERE xwork 同域', () => {
    expect(SERVICE_LIB, 'urge handler 必须按 Task actor 鉴权').toContain('U4ActorKey::Task')
    expect(SERVICE_LIB).toContain('pub async fn task_id_urge')
    expect(SERVICE_ROUTES, 'urge 双注册').toContain('task/urge/{id}')
    expect(SERVICE_ROUTES).toContain('task/{id}/urge')
    expect(ASSEMBLE_ROUTES, '解析端点真注册').toContain('/api/processplatform/assemble/surface/task/list/work/{work}')
    expect(ASSEMBLE_LIB).toContain('pub async fn task_list_work_work')
    const fn = ASSEMBLE_LIB.slice(ASSEMBLE_LIB.indexOf('pub async fn task_list_work_work'), ASSEMBLE_LIB.indexOf('pub async fn task_list_id_next_count'))
    expect(fn, '解析端点按 work 域同域查询').toContain('WHERE xwork = $1')
    expect(fn, '解析结果 id 来自 xid 即 task id').toContain('"xid"')
    expect(fn, '解析端点只读幂等：仅 pool 无 Session').not.toContain('session: Option<Extension<Session>>')
  })

  it('②门面新增 listTaskByWork 走已注册 work 域解析端点；既有 listStarted/urgeTask 路径逐字不变', async () => {
    const src = facadeSrc()
    expect(src).toContain('work/list/my/paging/1/size/20')
    if (STRICT) {
      expect(src, '缺少 listTaskByWork').toMatch(/listTaskByWork:\s*\(workId:\s*string\)/)
      expect(src, '解析端点路径错').toContain('task/list/work/')
      const listLine = src.split('\n').filter((l) => l.indexOf('list/work/') >= 0)[0] || ''
      expect(listLine, 'workId 必须走路径参数编码').toContain('encodeURIComponent(workId)')
      const o = (await import(FACADE) as any).approvalTaskService
      await o.listTaskByWork(WORK_ID)
      expect(calls).toEqual([{ verb: 'get', path: LIST_PATH + WORK_ID }])
    } else {
      expect(src, '软化反证：跳过解析方法决定性断言').toBeTruthy()
    }
    calls.length = 0
    const o = (await import(FACADE) as any).approvalTaskService
    await o.urgeTask(TASK_ID)
    expect(calls, 'urgeTask 既有路径不得改').toEqual([{ verb: 'get', path: URGE_PATH + TASK_ID + '/urge' }])
  })

  it('③【决定性】urge 先按 work id 解析 task id，再对解析出的 task id 催办（绝不传 work id）', async () => {
    const rows = [{ id: TASK_ID, createTime: '2026-01-01', updateTime: '2026-01-02' }]
    const r = await runUrge({ id: WORK_ID, title: 'R86 预算审批' }, rows)
    if (STRICT) {
      expect(r.calls, '调用序列必须是 解析→催办').toEqual([
        { fn: 'list', arg: WORK_ID },
        { fn: 'urge', arg: TASK_ID },
      ])
      expect(r.calls.some((c) => c.fn === 'urge' && c.arg === WORK_ID), '催办误用 work id').toBe(false)
    } else {
      expect(r.calls.some((c) => c.fn === 'urge'), '软化反证：只要求发生催办').toBe(true)
    }
    expect(r.status).toContain('已催办')
  })

  it('④解析不到 task id / 无 work id 时诚实短路，禁伪造催办（mock 真实形状仅三字段）', async () => {
    expect(Object.prototype.hasOwnProperty.call({ id: TASK_ID, createTime: '', updateTime: '' }, 'taskId')).toBe(false)
    const empty = await runUrge({ id: WORK_ID }, [])
    const noId = await runUrge({}, [{ id: TASK_ID }])
    if (STRICT) {
      expect(empty.calls.filter((c) => c.fn === 'urge').length, '无 task id 禁催办').toBe(0)
      expect(empty.status).toContain('未找到')
      expect(noId.calls.length, '无 work id 禁解析禁催办').toBe(0)
      expect(noId.status).toContain('缺少')
    } else {
      expect(empty.calls.some((c) => c.fn === 'urge') || noId.calls.some((c) => c.fn === 'urge'), '软化反证：旧实现至少发起一次催办').toBe(true)
    }
  })

  it('⑤R16c 诚实降级文案 + 当前节点破折号占位保留 + R9/R29/R35 守卫锚点零改', () => {
    const v = viewSrc()
    if (STRICT) expect(v, '缺 R16c 说明文案').toContain('数据源暂不提供当前节点')
    expect(v, '当前节点仍按名取值').toContain('w.currentActivity')
    expect(v, '占位破折号保留').toContain('—')
    expect(v, '催办点击入口保留').toContain('@click="urge(w)"')
    expect(v, '催办体内仍直接调门面').toMatch(/async function urge[\s\S]*?approvalTaskService\.urgeTask\(/)
    expect(R9, 'R9 守卫催办断言不得改').toContain('urge 未调用门面催办')
    expect(R29, 'R29 守卫 urgeTask 键不得改').toContain('既有 urgeTask 被改')
    expect(R35, 'R35 守卫催办入口不得改').toContain('@click="urge(w)"')
  })
})
