// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R516 草稿箱契约：门面四端点逐字、发起页保存草稿与继续编辑回填、草稿箱三态/分页取 count/
 * 删除二次确认、路由与导航双登记。
 *
 * 四条独立反证都从真实源文件文本做一次性变异，先证明变异确实发生，再证明对应守卫会失守：
 *  ⑦ listMine 的 GET 改成 POST → 端点守卫必红；
 *  ⑧ 删除不再弹确认框 → 二次确认守卫必红；
 *  ⑨ 删掉审批组「草稿箱」导航项 → 导航守卫必红；
 *  ⑩ 删掉 main.ts 的 /approval/draft 路由块 → 路由守卫必红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}


const VDIR = import.meta.dirname
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const MAIN_TS = resolve(VDIR, '../main.ts')
const NAV = resolve(VDIR, '../../../../packages/ui/src/components/pcPrimaryNav.ts')
const SHELL = resolve(VDIR, '../../../../packages/ui/src/components/AppShell.vue')
const START = resolve(VDIR, 'StartProcessView.vue')
const BOX = resolve(VDIR, 'DraftBoxView.vue')

const facadeSrc = readFileSync(FACADE, 'utf8')
const mainSrc = readFileSync(MAIN_TS, 'utf8')
const navSrc = readFileSync(NAV, 'utf8')
const shellSrc = readFileSync(SHELL, 'utf8')
const startSrc = readFileSync(START, 'utf8')
const boxSrc = readFileSync(BOX, 'utf8')

const calls: Array<{ verb: string; path: string; body?: unknown }> = []
const H = vi.hoisted(() => ({
  draft: {} as Record<string, unknown>,
  formDefinition: {} as Record<string, unknown>,
}))
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => {
      calls.push({ verb: 'get', path: p })
      if (p.endsWith('/processing/startable')) {
        return Promise.resolve({ type: 'success', data: [{ id: 'p-1', name: '流程一', form: 'f-1' }] })
      }
      if (p.includes('/designer/get/')) {
        return Promise.resolve({ type: 'success', data: { begin: { form: 'f-1' } } })
      }
      if (p.startsWith('/form/')) {
        return Promise.resolve({ type: 'success', data: H.formDefinition })
      }
      if (p.includes('/draft/')) {
        return Promise.resolve({ type: 'success', data: H.draft })
      }
      return Promise.resolve({ data: {} })
    },
    post: (p: string, b?: unknown) => { calls.push({ verb: 'post', path: p, body: b }); return Promise.resolve({ data: {} }) },
    put: (p: string, b?: unknown) => { calls.push({ verb: 'put', path: p, body: b }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { calls.push({ verb: 'delete', path: p }); return Promise.resolve({ data: {} }) },
    upload: (p: string) => { calls.push({ verb: 'upload', path: p }); return Promise.resolve({ data: {} }) },
  },
  ApiError: class ApiError extends Error {},
  extractErrorMessage: (r: unknown) => String((r as { message?: string })?.message ?? ''),
  useSession: () => ({ state: { user: null } }),
}))
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<unknown>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      isLoading.value = true
      try {
        data.value = await opts.queryFn()
        error.value = null
      } catch (e) {
        error.value = e
      } finally {
        isLoading.value = false
      }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
  useQueryClient: () => ({ invalidateQueries: async () => {} }),
}))
vi.mock('vue-router', () => ({
  useRoute: () => ({ query: { draft: 'd-1' }, params: {} }),
  useRouter: () => ({ push: () => {} }),
}))
beforeEach(() => { calls.length = 0 })

/** 门面路径里的模板前缀字面量（测试源码不直接写模板定界符）。 */
const D = String.fromCharCode(36)
const EXPECTED_ENDPOINTS = [
  'put ' + D + '{SURFACE}/draft',
  'get ' + D + '{SURFACE}/draft/list/my/paging/' + D + '{page}/size/' + D + '{size}',
  'get ' + D + '{SURFACE}/draft/' + D + '{encodeURIComponent(id)}',
  'delete ' + D + '{SURFACE}/draft/' + D + '{encodeURIComponent(id)}',
]

/** 首个引号/反引号字符的下标（34/39/96），避免测试源码里出现模板定界符。 */
function firstQuoteIndex(s: string): number {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i)
    if (c === 34 || c === 39 || c === 96) return i
  }
  return -1
}

/** 门面 draftService 块：到下一个 export const 为止，避免把后续 collectService 算进来。 */
function draftBlock(src: string): { start: number; end: number; block: string } {
  const start = src.indexOf('export const draftService')
  if (start < 0) return { start: -1, end: -1, block: '' }
  const nextExport = src.indexOf('\nexport const ', start + 1)
  const end = nextExport < 0 ? src.indexOf('Object.assign(apis', start) : nextExport
  if (end < 0) return { start: -1, end: -1, block: '' }
  return { start, end, block: src.slice(start, end) }
}

/** 门面 draftService 块里的「方法 路径」清单（模板表达式保留原文）。 */
function draftEndpoints(src: string): string[] {
  const { block } = draftBlock(src)
  if (!block) return []
  const out: string[] = []
  for (const line of block.split('\n')) {
    const match = /api\.(get|post|put|delete)\(/.exec(line)
    if (!match) continue
    const method = match[1]
    const open = match.index + match[0].length - 1
    const rest = line.slice(open + 1)
    const close = firstQuoteIndex(rest.slice(1))
    out.push(method + ' ' + rest.slice(1, close + 1))
  }
  return out
}

/** main.ts 里 /approval/draft 的路由块。 */
function routeBlock(src: string): string {
  const start = src.indexOf("path: '/approval/draft'")
  if (start < 0) return ''
  const open = src.lastIndexOf('{', start)
  const close = src.indexOf('\n        },', start)
  return close < 0 ? '' : src.slice(open, close)
}

/** 审批与任务组里的「草稿箱」导航项所在行。 */
function navItem(src: string): string {
  return src.split('\n').find((l) => l.includes("path: '/approval/draft'") && l.includes("label: '草稿箱'")) ?? ''
}

/** 删除是否走「先弹确认框、确认后才调门面」的闭环。 */
function hasConfirmFlow(src: string): boolean {
  return src.includes('<ConfirmDialog') && src.includes('@confirm="confirmDelete"') && src.includes('confirmOpen.value = true')
}

describe('R516 草稿箱（保存草稿 / 列表 / 继续编辑 / 删除）', () => {
  it('① 门面只新增 draftService 四方法，路径与动词逐字匹配已注册路由，单一 Object.assign 且 draft 键已追加', () => {
    expect(draftEndpoints(facadeSrc)).toEqual(EXPECTED_ENDPOINTS)
    expect([...facadeSrc.matchAll(/Object\.assign\(apis,/g)].length).toBe(1)
    const assignBlock = facadeSrc.slice(facadeSrc.indexOf('Object.assign(apis'))
    // t384 删除了 systemAdminService（t395 复核确认 0 调用）；不再期待它出现在聚合里。
    for (const key of ['workbench', 'approval', 'org', 'content', 'processStart', 'columnAdmin', 'fileAdmin', 'collect']) {
      expect(assignBlock, key).toContain(key + ': ')
    }
    expect(assignBlock, 'systemAdmin').not.toContain(normSrc('systemAdmin: systemAdminService'))
    expect(assignBlock).toContain(normSrc('draft: draftService,'))
  })

  it('② 运行时四个方法分别命中 PUT/GET/GET/DELETE 真路由，参数真编码', async () => {
    const facade = await import(FACADE)
    const svc = facade.draftService as any
    await svc.save('标题', 'p-1', '报销流程', { a: 'b' })
    await svc.listMine(2, 10)
    await svc.get('d/1')
    await svc.remove('d 2')
    expect(calls).toEqual([
      { verb: 'put', path: '/processplatform/assemble/surface/draft', body: { title: '标题', process: 'p-1', processName: '报销流程', data: { a: 'b' } } },
      { verb: 'get', path: '/processplatform/assemble/surface/draft/list/my/paging/2/size/10' },
      { verb: 'get', path: '/processplatform/assemble/surface/draft/d%2F1' },
      { verb: 'delete', path: '/processplatform/assemble/surface/draft/d%202' },
    ])
  })

  it('③ 发起页「保存草稿」走门面且不创建工作，startWork 仍先于 saveWorkData，成功后提示并可跳草稿箱', () => {
    expect(startSrc).not.toMatch(/\bapi\.(get|post|put|delete|patch)\(/)
    expect(startSrc).toContain(normSrc('draftService.save('))
    expect(startSrc).toContain(normSrc('title.value.trim(), selectedProcessId.value, selectedProcessName.value, { ...values.value }'))
    expect(startSrc.indexOf('.startWork(')).toBeLessThan(startSrc.indexOf('.saveWorkData('))
    expect(startSrc).toContain(normSrc('已保存到草稿箱'))
    expect(startSrc).toContain(normSrc('<NoticeBar tone="info" :text="draftNotice" />'))
    expect(startSrc).toContain(normSrc('<router-link to="/approval/draft">前往草稿箱</router-link>'))
    expect(startSrc).toContain("describeFailure('保存草稿失败', error)")
  })

  it('④ 继续编辑（行为断言）：草稿箱带 ?draft=id 跳发起页，发起页挂载后标题与表单值回填真值', async () => {
    // 跳转形状（router.push 的 path/query）已于 t699 行为化：真挂载 DraftBoxView、
    // 点「继续编辑」、router 替身捕获 push 实参；覆盖者 DraftBoxView.continueEdit.test.ts。
    // 本支覆盖回填：真挂载 StartProcessView 断言标题与表单值回填真值（t693 先红后绿回归见
    // StartProcessView.draftPrefill.test.ts）。
    H.draft = { title: '草稿标题', data: { reason: '草稿事由' }, process: 'p-1' }
    H.formDefinition = {
      moduleList: {
        'm-reason': { id: 'm-reason', type: 'Textfield', name: 'reason', label: '事由' },
      },
      layouts: { desktop: { root: ['m-reason'] }, mobile: { root: ['m-reason'] } },
    }
    const { default: View } = await import('./StartProcessView.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(View)
    app.mount(host)
    await settle()
    try {
      ;(host.querySelector('.process-item') as HTMLButtonElement).click()
      await settle(20)
      const title = host.querySelector('input[aria-label="事项标题"]') as HTMLInputElement
      const field = host.querySelector('.xform-runtime input') as HTMLInputElement
      expect(title?.value, '草稿标题没有回填').toBe('草稿标题')
      expect(field?.value, '草稿表单值没有回填').toBe('草稿事由')
    } finally {
      app.unmount()
      host.remove()
    }
  })

  it('⑤ 草稿箱三态齐备、分页取信封 count、删除二次确认且文案说明不可恢复', () => {
    expect(boxSrc).toContain(normSrc('<AsyncState :loading="listQuery.isLoading.value" :error="loadError" @retry="reload">'))
    expect(boxSrc).toContain(normSrc('<EmptyState v-if="rows.length === 0" title="暂无保存的草稿"'))
    expect(boxSrc).toContain(normSrc('<DataTable'))
    expect(boxSrc, 't581: prop 级注入证明裸标签断言不够').toContain(normSrc(':rows="rows"'))
    expect(boxSrc).toContain(normSrc('unwrapPage<Record<string, unknown>>(response)'))
    expect(boxSrc, '总数缺失时不得用当前页行数冒充总数').not.toContain(normSrc('count : list.length'))
    expect(boxSrc).not.toContain(normSrc('const total = computed(() => rows.value.length)'))
    expect(boxSrc).toContain(normSrc('<Pagination :page="page" :page-size="pageSize" :total="total"'))
    expect(hasConfirmFlow(boxSrc)).toBe(true)
    expect(boxSrc).toContain(normSrc('删除后不可恢复'))
  })

  it('⑥ /approval/draft 在 main.ts 注册且导航与 TARGET_IA_ROUTES 同时登记，六域与移动端四项未变', () => {
    const block = routeBlock(mainSrc)
    expect(block).toContain("path: '/approval/draft'")
    expect(block).toContain("component: () => import('./views/DraftBoxView.vue')")
    expect(block).toContain("meta: { title: '草稿箱' }")
    expect(navItem(navSrc)).not.toBe('')
    expect(navSrc).toContain("'/approval/draft',")
    const approvalGroup = navSrc.slice(navSrc.indexOf("label: '审批与任务'"), navSrc.indexOf("label: '组织与人员'"))
    expect(approvalGroup).toContain("{ path: '/approval/draft', label: '草稿箱', icon: 'note' }")
    const domains = navSrc
      .slice(navSrc.indexOf('export const PC_DOMAINS'), navSrc.indexOf('export const TARGET_IA_ROUTES'))
      .match(/'[^']+'/g)?.map((s) => s.slice(1, -1)) ?? []
    expect(domains).toEqual(['我的工作台', '审批与任务', '组织与人员', '内容中心', '系统管理', '日志与审计'])
    const mobileStart = shellSrc.indexOf('const mobileNavItems')
    const mobileBlock = shellSrc.slice(mobileStart, shellSrc.indexOf('\n]', mobileStart) + 2)
    for (const p of ['/workbench/today', '/approval/todo', '/content/files', '/personal']) {
      expect(mobileBlock).toContain("path: '" + p + "'")
    }
  })

  it('⑦ 反证一：草稿块里 listMine 的 GET 改成 POST → 端点守卫必红', () => {
    expect(draftEndpoints(facadeSrc)).toEqual(EXPECTED_ENDPOINTS)
    const { start, end, block } = draftBlock(facadeSrc)
    expect(block).not.toBe('')
    const mutatedBlock = block.replace('api.get(', 'api.post(')
    expect(mutatedBlock).not.toBe(block)
    const mutated = facadeSrc.slice(0, start) + mutatedBlock + facadeSrc.slice(end)
    expect(draftEndpoints(mutated)).not.toEqual(EXPECTED_ENDPOINTS)
  })

  it('⑧ 反证二：删除不再弹二次确认 → 确认守卫必红', () => {
    expect(hasConfirmFlow(boxSrc)).toBe(true)
    const mutated = boxSrc.replace('confirmOpen.value = true', '')
    expect(mutated).not.toBe(boxSrc)
    expect(hasConfirmFlow(mutated)).toBe(false)
  })

  it('⑨ 反证三：删掉审批组「草稿箱」导航项 → 导航守卫必红', () => {
    expect(navItem(navSrc)).not.toBe('')
    const mutated = navSrc.split('\n').filter((l) => !(l.includes("path: '/approval/draft'") && l.includes("label: '草稿箱'"))).join('\n')
    expect(mutated).not.toBe(navSrc)
    expect(navItem(mutated)).toBe('')
  })

  it('⑩ 反证四：删掉 main.ts 的 /approval/draft 路由块 → 路由守卫必红', () => {
    const block = routeBlock(mainSrc)
    expect(block).not.toBe('')
    const mutated = mainSrc.replace(block, '')
    expect(mutated).not.toBe(mainSrc)
    expect(routeBlock(mutated)).toBe('')
  })
})
