<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="dir-view modern-page ai-page" data-testid="org-directory-business-view">
    <header class="modern-hero ai-panel" data-testid="org-directory-header">
      <div class="hero-copy">
        <h1>组织通讯录</h1>
        <p class="subtitle" data-testid="org-directory-subtitle">查找同事、浏览部门结构，快速定位组织内的联系人</p>
      </div>
      <span class="modern-chip hero-chip">ORGANIZATION</span>
    </header>

    <section class="search-section modern-section modern-card" data-testid="org-search-section">
      <div class="panel-header">
        <h2>人员搜索</h2>
        <span class="hint">按姓名、部门或工号查找同事</span>
      </div>
      <form class="search-form" data-testid="org-search-form" @submit.prevent="onPersonSearch">
        <input
          ref="personSearch"
          v-model="personQuery"
          type="search"
          class="search-input"
          placeholder="输入姓名、部门或工号"
          aria-label="搜索人员"
          data-testid="org-search-input"
          @input="unitFilter = ''; lastAction = $event.target.value"
        />
        <button type="submit" class="run-btn" :disabled="busy" data-testid="org-search-button">
          {{ busy ? '查询中…' : '搜索人员' }}
        </button>
      </form>
    </section>

    <div class="directory-grid modern-grid">
      <section class="tree-section modern-section modern-card" data-testid="org-tree-section">
        <div class="panel-header">
          <h2>组织架构</h2>
          <span class="hint">点击部门筛选人员</span>
        </div>
        <ul class="org-tree" data-testid="org-department-tree">
          <li class="tree-root">
            <span class="tree-node">公司总部</span>
            <ul>
              <li v-for="dept in ['产品部', '研发部', '市场部', '人事行政部', '财务部']" :key="dept" class="tree-branch">
                <button
                  type="button"
                  class="tree-node"
                  data-testid="org-department-node"
                  @click="applyDepartmentFilter(dept)"
                >
                  {{ dept }}
                </button>
              </li>
            </ul>
          </li>
        </ul>
      </section>

      <section class="person-section modern-section modern-card" data-testid="org-person-section">
        <div class="panel-header">
          <h2>人员列表</h2>
          <button type="button" class="run-btn" :disabled="busy" data-testid="org-person-reload" @click="loadPersonFilter">加载名册</button>
        </div>
        <div class="result-meta" data-testid="org-person-meta">共 {{ personCount }} 人 · 第 {{ personPage }} / {{ personPageTotalPages }} 页</div>
        <div class="dept-tree-panel" data-testid="dept-tree-panel">
          <div class="panel-header">
            <h3>部门树</h3>
            <button type="button" class="run-btn" data-testid="dept-tree-retry" @click="loadDeptTree">加载部门树</button>
          </div>
          <div class="org-create-unit" data-testid="org-create-unit-form">
            <button type="button" class="org-create-toggle" data-testid="org-create-unit-btn" :aria-expanded="showUnitCreate" @click="showUnitCreate = !showUnitCreate">{{ showUnitCreate ? '收起' : '新建部门' }}</button>
            <form v-if="showUnitCreate" @submit.prevent="createUnitFromForm">
              <input v-model="newDeptName" class="org-create-input" data-testid="org-create-unit-name" placeholder="部门名称" aria-label="部门名称" />
              <input v-model="newDeptParent" class="org-create-input" data-testid="org-create-unit-parent" placeholder="父级部门 ID / 名称（可选）" aria-label="父级部门" />
              <button type="submit" class="run-btn" data-testid="org-create-unit-submit" :disabled="unitCreating">{{ unitCreating ? '创建中…' : '提交创建' }}</button>
            </form>
            <div v-if="unitCreateError" class="load-error" data-testid="org-create-unit-error">{{ unitCreateError }}</div>
          </div>
          <div v-if="deptTreeError" class="load-error" data-testid="dept-tree-error">
            <span>{{ deptTreeError }}</span>
            <button type="button" class="run-btn" data-testid="dept-tree-error-retry" @click="loadDeptTree">重试加载</button>
          </div>
          <div v-else-if="deptTreeLoading && deptTree.length === 0" class="dept-tree-loading" data-testid="dept-tree-loading">部门树加载中…</div>
          <div v-else-if="deptTree.length === 0" class="modern-empty" data-testid="dept-tree-empty">暂无部门树数据，请点击「加载部门树」</div>
          <ul v-else class="dept-tree-list" data-testid="dept-tree-list">
            <li v-for="d in deptTree.slice(0, 30)" :key="String(d.id ?? d.name)">{{ d.name ?? d.id }}</li>
          </ul>
        </div>
        <div v-if="loadError" class="load-error" data-testid="org-load-error">
          <span>{{ loadError }}</span>
          <button type="button" class="run-btn" data-testid="org-load-retry" @click="loadPersonFilter">重试加载</button>
        </div>
        <ul class="person-list modern-grid" data-testid="org-person-list">
          <li
            v-for="(r, i) in rows"
            :key="i"
            class="person-item modern-card"
          >
            <span class="person-avatar">{{ fmt(r.name ?? r.unique ?? r.credential ?? '') }}</span>
            <span class="person-info">
              <span class="person-name">{{ fmt(r.name ?? r.unique ?? r.credential ?? '') }}</span>
              <span class="person-dept">{{ fmt(r.unitName ?? r.unit ?? r.department ?? r.unitId ?? '') }}</span>
            </span>
            <span class="person-contact">{{ fmt(r.mobile ?? r.phone ?? r.email ?? '') }}</span>
          </li>
        </ul>
        <div v-if="rows.length === 0" class="modern-empty" data-testid="org-person-empty">
          <span class="empty-icon">👥</span>
          <p>{{ busy ? '名册加载中…' : '暂无人员数据，请点击「加载名册」或搜索人员' }}</p>
        </div>
        <div class="pager-bar" data-testid="org-person-pager" data-oa-contact-scope="org-person">
          <button type="button" class="page-btn" data-oa-contact-adv="prev" :disabled="busy || personPage <= 1" @click="personFilterPage(-1)">上一页</button>
          <button type="button" class="page-btn" data-oa-contact-adv="next" :disabled="busy || personPage >= personPageTotalPages" @click="personFilterPage(1)">下一页</button>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { api } from '@oa4rust/sdk'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useAsyncAction } from '../composables/useAsyncAction'
import { installContactSheetShortcut } from '../utils/contactSheetShortcut'
import { confirmMsg, toast } from '../utils/toast'

function writeSucceeded(resp: any): boolean {
  if (!resp || typeof resp !== 'object') return false
  if (resp.type === 'error' || resp.success === false) return false
  if (!(resp.type === 'success' || (resp.type === undefined && resp.success !== false))) return false
  return !!resp.data?.id
}

type Tab = 'person' | 'unit' | 'identity' | 'group' | 'role' | 'manage' | 'auth'
const tabs: Array<{ key: Tab; label: string }> = [
  { key: 'person', label: '人员' },
  { key: 'unit', label: '单位' },
  { key: 'identity', label: '身份' },
  { key: 'group', label: '群组' },
  { key: 'role', label: '角色/目录' },
  { key: 'manage', label: '成员管理' },
  { key: 'auth', label: '认证/密码' },
]
const tab = ref<Tab>('person')
const busy = ref(false)
const rows = ref<Record<string, unknown>[]>([])
const loadError = ref('')
const lastAction = ref('—')
const personQuery = ref('')
const unitFilter = ref('')
// 服务端分页：页码/页大小/总数都由后端 person_list_filter_paging 负责，
// 前端只按 count 算总页数；不把「本页拿到几行」当成总人数。
const personPage = ref(1)
const personPageSize = 20
const personCount = ref(0)
const personPageTotalPages = computed(() => Math.max(1, Math.ceil(personCount.value / personPageSize)))

const tabHint = computed(
  () =>
    ({
      person: '人员查询：全量 / 按单位（直连·嵌套·模糊）/ 上下级 / 按角色·身份·群组·属性 / 登录活跃',
      unit: '单位查询：全量 / 子单位·上级单位（直连·嵌套）/ 层级·类型 / 按身份·人员 / 单位属性·职务',
      identity: '身份查询：全量 / 按人员·单位·群组 / 主职身份',
      group: '群组查询：全量 / 按身份·人员 / 子群组·上级群组（直连·嵌套）',
      role: '角色查询 + 部门树 + 用户清单',
      manage: '群组成员增删 / 职务成员更新 / 人员·单位属性保存（先在上方查询，再点下方写动作）',
      auth: '组织认证台（登录/登出/当前/全设备登出/切换用户/两步验证）+ 人员口令（重置/有效期/校验）',
    })[tab.value] ?? '',
)

const columns = computed(() => {
  const keys = new Set<string>()
  for (const r of rows.value.slice(0, 30)) for (const k of Object.keys(r)) keys.add(k)
  return [...keys].slice(0, 8)
})
function fmt(v: unknown): string {
  if (v === null || v === undefined) return '—'
  if (typeof v === 'object') return JSON.stringify(v).slice(0, 60)
  return String(v).slice(0, 60) || '—'
}
const s = <T>(p: Promise<T> | T): Promise<T | null> => Promise.resolve(p).catch(() => null)
function take(resp: unknown): Record<string, unknown>[] {
  const d = (resp as any)?.data
  if (Array.isArray(d)) return d as Record<string, unknown>[]
  if (Array.isArray((d as any)?.data)) return (d as any).data
  if (Array.isArray((d as any)?.personList)) return (d as any).personList
  if (Array.isArray((d as any)?.unitList)) return (d as any).unitList
  if (Array.isArray((d as any)?.identityList)) return (d as any).identityList
  if (Array.isArray((d as any)?.groupList)) return (d as any).groupList
  if (Array.isArray((d as any)?.roleList)) return (d as any).roleList
  if (d && typeof d === 'object') return [d as Record<string, unknown>]
  return []
}
async function runAll(fns: Array<() => Promise<void>>): Promise<void> {
  busy.value = true
  for (const f of fns) await f()
  busy.value = false
}
async function collect(label: string, p: Promise<unknown>): Promise<void> {
  const r = await s(p)
  if (r === null) {
    toast.error(`${label} 查询失败`)
    return
  }
  const list = take(r)
  if (list.length) rows.value = list
  lastAction.value = `${label}（${list.length} 行）`
}

// ── 人员 ────────────────────────────────────────────────────────────
// 后端 person_list_filter_paging 返回 { count, page, size, data }，包在
// ActionResult.data 里；count 是全表计数，data 才是当前页。
interface PagedPeople {
  count?: number
  page?: number
  size?: number
  data?: unknown
}
function withTimeout(p: Promise<unknown>, ms: number): Promise<unknown> {
  let timer: ReturnType<typeof setTimeout> | undefined
  return Promise.race([
    p,
    new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error('请求超时')), ms)
    }),
  ]).finally(() => {
    if (timer !== undefined) clearTimeout(timer)
  })
}
const PERSON_LOAD_TIMEOUT_MS = 10000
const DEPT_TREE_TIMEOUT_MS = 10000
const deptTree = ref<Array<Record<string, unknown>>>([])
const deptTreeLoading = ref(false)
const deptTreeError = ref('')
async function loadDeptTree(): Promise<void> {
  deptTreeLoading.value = true
  deptTreeError.value = ''
  try {
    const resp = await withTimeout(api.get('/api/departments/tree'), DEPT_TREE_TIMEOUT_MS)
    const list = take(resp)
    deptTree.value = list
    lastAction.value = `部门树（${list.length} 行）`
  } catch (e) {
    const message = e instanceof Error ? e.message : '未知错误'
    deptTreeError.value = `部门树加载失败：${message}。请检查网络或稍后重试。`
    toast.error(deptTreeError.value)
  } finally {
    deptTreeLoading.value = false
  }
}
const showUnitCreate = ref(false)
const newDeptName = ref('')
const newDeptParent = ref('')
const unitCreating = ref(false)
const unitCreateError = ref('')
async function createUnitFromForm(): Promise<void> {
  const name = newDeptName.value.trim()
  if (!name) {
    unitCreateError.value = '请输入部门名称'
    return
  }
  unitCreating.value = true
  unitCreateError.value = ''
  try {
    const r: any = await withTimeout(
      api.post('/api/organization/assemble/control/unit', { name, parentId: newDeptParent.value.trim() }),
      DEPT_TREE_TIMEOUT_MS,
    )
    if (!writeSucceeded(r)) {
      toast.error(r?.message || '部门未创建，请重试')
      return
    }
    newDeptName.value = ''
    newDeptParent.value = ''
    showUnitCreate.value = false
    toast.success(`部门「${name}」已创建`)
    void loadDeptTree()
  } catch (e) {
    const message = e instanceof Error ? e.message : '未知错误'
    unitCreateError.value = `新建部门失败：${message}。请检查名称或父级是否有效。`
    toast.error(unitCreateError.value)
  } finally {
    unitCreating.value = false
  }
}
async function loadPersonFilter(): Promise<void> {
  busy.value = true
  loadError.value = ''
  try {
    const body: Record<string, string> = {}
    const kw = personQuery.value.trim()
    if (unitFilter.value) body.unitId = unitFilter.value
    else if (kw) body.name = kw
    const resp = await withTimeout(
      api.post(
        `/api/organization/assemble/control/person/list/filter/${personPage.value}/size/${personPageSize}`,
        body,
      ),
      PERSON_LOAD_TIMEOUT_MS,
    )
    const page = (resp as { data?: PagedPeople }).data
    const list = Array.isArray(page?.data) ? (page.data as Record<string, unknown>[]) : []
    personCount.value = Number(page?.count ?? list.length)
    rows.value = list
    lastAction.value = `人员过滤 · 第 ${page?.page ?? personPage.value} 页（${list.length}/${personCount.value} 行）`
  } catch (e) {
    const message = e instanceof Error ? e.message : '未知错误'
    loadError.value = `名册加载失败：${message}。请检查网络或稍后重试。`
    toast.error(loadError.value)
  } finally {
    busy.value = false
  }
}
function onPersonSearch(): void {
  unitFilter.value = ''
  personPage.value = 1
  void loadPersonFilter()
}
const deptTreeAction = useAsyncAction(async () => {
  return await withTimeout(api.get('/api/departments/tree'), DEPT_TREE_TIMEOUT_MS)
})
function applyDepartmentFilter(dept: string): void {
  unitFilter.value = dept
  personQuery.value = dept
  personPage.value = 1
  lastAction.value = dept
  void deptTreeAction.run()
  void loadPersonFilter()
}
let disposeContactShortcut: (() => void) | undefined
onMounted(() => {
  void loadPersonFilter()
  void loadDeptTree()
  disposeContactShortcut = installContactSheetShortcut(document, { scope: 'org-person' })
})
onUnmounted(() => {
  disposeContactShortcut?.()
})
async function personFilterPage(delta: number): Promise<void> {
  const next = personPage.value + delta
  if (next < 1 || next > personPageTotalPages.value) return
  personPage.value = next
  await loadPersonFilter()
}
function runPerson(): void {
  void runAll([
    async () => collect('全量人员(all/object)', api.get('/api/person/list/all/object')),
    async () => collect('人员清单(list/object)', api.post('/api/person/list/object', {})),
    async () => {
      const u = prompt('单位标识（多个用逗号分隔）:', '') || ''
      if (!u) return
      const unitList = u
        .split(',')
        .map((x) => x.trim())
        .filter(Boolean)
      await collect('按单位直查(sub/direct/object)', api.post('/api/person/list/unit/sub/direct/object', { unitList }))
      await collect('按单位嵌套(sub/nested/object)', api.post('/api/person/list/unit/sub/nested/object', { unitList }))
      await collect('按单位模糊(direct/like)', api.post('/api/person/list/unit/sub/direct/like/object', { unitList }))
      await collect(
        '按单位嵌套模糊(nested/like)',
        api.post('/api/person/list/unit/sub/nested/like/object', { unitList }),
      )
    },
    async () => {
      const p = prompt('人员标识（上下级查询，逗号分隔）:', '') || ''
      if (!p) return
      const personList = p
        .split(',')
        .map((x) => x.trim())
        .filter(Boolean)
      await collect('下属(直连)', api.post('/api/person/list/person/sub/direct/object', { personList }))
      await collect('下属(嵌套)', api.post('/api/person/list/person/sub/nested/object', { personList }))
      await collect('上级(直连)', api.post('/api/person/list/person/sup/direct/object', { personList }))
      await collect('上级(嵌套)', api.post('/api/person/list/person/sup/nested/object', { personList }))
    },
    async () => {
      const r = prompt('角色标识（逗号分隔）:', '') || ''
      if (r) {
        const roleList = r
          .split(',')
          .map((x) => x.trim())
          .filter(Boolean)
        await collect('按角色查人', api.post('/api/person/list/role/object', { roleList }))
      }
      const g = prompt('群组标识（逗号分隔）:', '') || ''
      if (g) {
        const groupList = g
          .split(',')
          .map((x) => x.trim())
          .filter(Boolean)
        await collect('按群组查人', api.post('/api/person/list/group/object', { groupList }))
      }
      await collect('按身份查人', api.post('/api/person/list/identity/object', {}))
      await collect('人员属性清单', api.post('/api/person/list/personattribute/object', {}))
    },
    async () => {
      await collect('最近登录人员', api.post('/api/person/list/login/recent/object', {}))
      const after = prompt('登录时间晚于（YYYY-MM-DD）:', '') || ''
      await collect('指定时间后登录', api.post('/api/person/list/login/after/object', { date: after || '2026-01-01' }))
    },
  ])
}

// ── 单位 ────────────────────────────────────────────────────────────
function runUnit(): void {
  void runAll([
    async () => collect('全量单位(list/object)', api.post('/api/unit/list/object', {})),
    async () => {
      const u = prompt('单位标识（逗号分隔）:', '') || ''
      const unitList = u
        ? u
            .split(',')
            .map((x) => x.trim())
            .filter(Boolean)
        : []
      await collect('子单位(直连)', api.post('/api/unit/list/unit/sub/direct/object', { unitList }))
      await collect('子单位(嵌套)', api.post('/api/unit/list/unit/sub/nested/object', { unitList }))
      await collect('上级单位(直连)', api.post('/api/unit/list/unit/sup/direct/object', { unitList }))
      await collect('上级单位(嵌套)', api.post('/api/unit/list/unit/sup/nested/object', { unitList }))
      await collect('单位下人员(嵌套)', api.post('/api/person/list/unit/sub/nested/object', { unitList }))
      await collect('单位下人员(直连)', api.post('/api/person/list/unit/sub/direct/object', { unitList }))
      await collect('单位下身份(嵌套)', api.post('/api/identity/list/unit/sub/nested/object', { unitList }))
    },
    async () => {
      await collect('单位层级', api.post('/api/unit/list/level/object', {}))
      await collect('按类型查单位(0)', api.get('/api/unit/list/type/0/object'))
      await collect('单位类型清单', api.post('/api/unit/list/types/object', {}))
      await collect('身份层级', api.post('/api/unit/identity/level/object', {}))
      await collect('身份类型', api.post('/api/unit/identity/type/object', {}))
      await collect('单位属性', api.post('/api/unit/list/unitattribute/object', {}))
      await collect('单位职务', api.post('/api/unit/list/unitduty/object', {}))
      // 十类功能2：单位×身份/人员 交叉清单（object 形态，全空体真实读）
      await collect('单位下身份清单', api.post('/api/unit/list/identity/object', {}))
      await collect('单位上级嵌套身份', api.post('/api/unit/list/identity/sup/nested/object', {}))
      await collect('单位下人员清单', api.post('/api/unit/list/person/object', {}))
      await collect('单位上级嵌套人员', api.post('/api/unit/list/person/sup/nested/object', {}))
      await collect('职务×身份×单位名', api.post('/api/unitduty/list/identity/unit/name/object', {}))
    },
  ])
}

// ── 身份 ────────────────────────────────────────────────────────────
function runIdentity(): void {
  void runAll([
    async () => collect('身份清单(list/object)', api.post('/api/identity/list/object', {})),
    async () => {
      const p = prompt('人员标识（逗号分隔）:', '') || ''
      const personList = p
        ? p
            .split(',')
            .map((x) => x.trim())
            .filter(Boolean)
        : []
      await collect('按人员查身份', api.post('/api/identity/list/person/object', { personList }))
      await collect('主职身份', api.post('/api/identity/list/major/person/object', { personList }))
      await collect('单位+人员身份', api.post('/api/identity/list/unit/person/object', { personList }))
    },
    async () => {
      const u = prompt('单位标识（逗号分隔）:', '') || ''
      const unitList = u
        ? u
            .split(',')
            .map((x) => x.trim())
            .filter(Boolean)
        : []
      await collect('按单位(直连)查身份', api.post('/api/identity/list/unit/sub/direct/object', { unitList }))
      await collect('按单位(嵌套)查身份', api.post('/api/identity/list/unit/sub/nested/object', { unitList }))
      const g = prompt('群组标识（逗号分隔）:', '') || ''
      const groupList = g
        ? g
            .split(',')
            .map((x) => x.trim())
            .filter(Boolean)
        : []
      await collect('按群组查身份', api.post('/api/identity/list/group/object', { groupList }))
    },
  ])
}

// ── 群组 ────────────────────────────────────────────────────────────
function runGroup(): void {
  void runAll([
    async () => collect('群组清单(list/object)', api.post('/api/group/list/object', {})),
    async () => {
      const g = prompt('群组标识（逗号分隔）:', '') || ''
      const groupList = g
        ? g
            .split(',')
            .map((x) => x.trim())
            .filter(Boolean)
        : []
      await collect('子群组(直连)', api.post('/api/group/list/group/sub/direct/object', { groupList }))
      await collect('子群组(嵌套)', api.post('/api/group/list/group/sub/nested/object', { groupList }))
      await collect('上级群组(直连)', api.post('/api/group/list/group/sup/direct/object', { groupList }))
      await collect('上级群组(嵌套)', api.post('/api/group/list/group/sup/nested/object', { groupList }))
    },
    async () => {
      await collect('按身份查群组', api.post('/api/group/list/identity/object', {}))
      await collect('按人员查群组', api.post('/api/group/list/person/object', {}))
    },
  ])
}

// ── 角色 / 目录 ─────────────────────────────────────────────────────
function runRole(): void {
  void runAll([
    async () => collect('角色清单', api.post('/api/role/list/object', {})),
    async () => {
      const p = prompt('人员标识（逗号分隔）:', '') || ''
      const personList = p
        ? p
            .split(',')
            .map((x) => x.trim())
            .filter(Boolean)
        : []
      await collect('按人员查角色', api.post('/api/role/list/person/object', { personList }))
    },
    async () => {
      await loadDeptTree()
    },
    async () => collect('用户清单', api.get('/api/users/list')),
  ])
}

const RUNNERS: Record<Tab, () => void> = {
  person: runPerson,
  unit: runUnit,
  identity: runIdentity,
  group: runGroup,
  role: runRole,
  manage: () => toast.info('成员管理为写动作，请使用下方按钮逐项执行'),
  auth: () => toast.info('认证/密码为会话动作，请使用下方按钮逐项执行'),
}
function runCurrentTab(): void {
  rows.value = []
  RUNNERS[tab.value]()
}

// ── 成员管理（写动作）──────────────────────────────────────────────
async function manage(op: string): Promise<void> {
  try {
    if (op === 'groupAdd') {
      const flag = prompt('群组标识 (flag):', '') || ''
      const persons = prompt('新增成员（人员标识，逗号分隔）:', '') || ''
      if (!flag || !persons) return
      await api.put(`/api/organization/assemble/control/group/${encodeURIComponent(flag)}/add/member`, {
        personList: persons
          .split(',')
          .map((x) => x.trim())
          .filter(Boolean),
      })
      toast.success('群组成员已新增')
    } else if (op === 'groupRemove') {
      const flag = prompt('群组标识 (flag):', '') || ''
      const persons = prompt('移除成员（人员标识，逗号分隔）:', '') || ''
      if (!flag || !persons) return
      await api.put(`/api/organization/assemble/control/group/${encodeURIComponent(flag)}/delete/member`, {
        personList: persons
          .split(',')
          .map((x) => x.trim())
          .filter(Boolean),
      })
      toast.success('群组成员已移除')
    } else if (op === 'dutyUpdate') {
      const duty = prompt('职务名称 (unitDuty.name):', '') || ''
      const persons = prompt('成员（身份标识，逗号分隔）:', '') || ''
      if (!duty || !persons) return
      await api.put('/api/organization/assemble/control/unitduty/update/member', {
        unitDuty: { name: duty },
        identityList: persons
          .split(',')
          .map((x) => x.trim())
          .filter(Boolean),
      })
      toast.success('职务成员已更新')
    } else if (op === 'dutyUpdatePost') {
      const duty = prompt('职务名称 (unitDuty.name):', '') || ''
      const persons = prompt('成员（身份标识，逗号分隔）:', '') || ''
      if (!duty || !persons) return
      await api.post('/api/organization/assemble/control/unitduty/update/member', {
        unitDuty: { name: duty },
        identityList: persons
          .split(',')
          .map((x) => x.trim())
          .filter(Boolean),
      })
      toast.success('职务成员已更新(POST)')
    } else if (op === 'personAttr') {
      const flag = prompt('人员属性标识 (flag):', '') || ''
      if (!flag) return
      const value = prompt('属性值 (attributeValue.value):', '') || ''
      await api.put(`/api/organization/assemble/control/personattribute/${encodeURIComponent(flag)}`, {
        attributeValue: { value },
      })
      toast.success('人员属性已保存')
    } else if (op === 'unitAttr') {
      const flag = prompt('单位属性标识 (flag):', '') || ''
      if (!flag) return
      const value = prompt('属性值 (attributeValue.value):', '') || ''
      await api.put(`/api/organization/assemble/control/unitattribute/${encodeURIComponent(flag)}`, {
        attributeValue: { value },
      })
      toast.success('单位属性已保存')
    }
  } catch (e: any) {
    toast.error(`管理动作失败: ${e?.message ?? ''}`)
  }
}

// ── 十类功能2：组织认证台 + 人员口令（会话/写动作，用户触发逐项确认）────────
// 组织认证（auth crate 共享 handler：login{credential,password}·logout·whoami·
// safe/logout·switchuser{targetUnique}·two/factory/login）；人员口令管理
// （u2_person：reset/password 按 flag 重置、set/password/expired/time/{date} 设有效期、
// check/password{password} 校验口令策略）。
async function orgAuth(op: string): Promise<void> {
  try {
    if (op === 'orgLogin') {
      const credential = prompt('账号 (credential):', '') || ''
      const password = prompt('密码:', '') || ''
      if (!credential || !password) return
      await api.post('/api/organization/assemble/authentication/authentication', { credential, password })
    } else if (op === 'orgLogout') {
      if (!(await confirmMsg('登出组织会话？'))) return
      await api.delete('/api/organization/assemble/authentication/authentication')
    } else if (op === 'orgWho') {
      const r: any = await api.get('/api/organization/assemble/authentication/authentication')
      const u = (r?.data ?? {}) as Record<string, unknown>
      toast.success(`当前用户: ${u.unique || u.credential || '匿名'}`)
      return
    } else if (op === 'orgSafeLogout') {
      if (!(await confirmMsg('使当前用户所有会话全部过期（批量注销）？'))) return
      await api.get('/api/organization/assemble/authentication/authentication/safe/logout')
    } else if (op === 'orgSwitchUser') {
      const target = prompt('目标用户标识 (targetUnique):', '') || ''
      if (!target) return
      if (!(await confirmMsg(`切换到用户 ${target}？（仅管理员）`))) return
      await api.put('/api/organization/assemble/authentication/authentication/switchuser', { targetUnique: target })
    } else if (op === 'orgTwoFactorLogin') {
      const credential = prompt('账号 (credential):', '') || ''
      const password = prompt('密码:', '') || ''
      if (!credential || !password) return
      const r: any = await api.post('/api/organization/assemble/authentication/authentication/two/factory/login', {
        credential,
        password,
      })
      const phase = (r?.data as any)?.phase ?? (r?.data as any)?.stage
      toast.success(`两步验证已发起${phase ? `（阶段 ${phase}）` : ''}`)
      return
    } else if (op === 'personResetPwd') {
      const flag = encodeURIComponent(prompt('人员 flag:', '') || '')
      if (!(await confirmMsg(`重置人员 ${flag} 的口令？`))) return
      await api.get(`/api/organization/assemble/control/person/${flag}/reset/password`)
    } else if (op === 'personPwdExpired') {
      const flag = encodeURIComponent(prompt('人员 flag:', '') || '')
      const date = prompt('口令过期时间 (yyyy-MM-dd):', '2026-12-31') || '2026-12-31'
      await api.get(
        `/api/organization/assemble/control/person/${flag}/set/password/expired/time/${encodeURIComponent(date)}`,
      )
    } else if (op === 'personCheckPwd') {
      const password = prompt('待校验口令:', '') || ''
      const r: any = await api.post('/api/organization/assemble/control/person/check/password', { password })
      toast.success(`口令策略校验: ${r?.data?.value === true ? '合格' : '不合格'}`)
      return
    }
    toast.success(`认证/密码操作已提交 (${op})`)
  } catch (e: any) {
    toast.error(`操作失败: ${e?.message ?? ''}`)
  }
}
</script>

<style scoped>
.dir-view.modern-page { display: flex; flex-direction: column; gap: 16px; height: 100% }
.hero-copy { display: flex; flex-direction: column }
.modern-hero { display: flex; align-items: center; justify-content: space-between }
.modern-chip { font-size: 11px; letter-spacing: .1em; padding: 4px 10px; border-radius: 999px; background: var(--color-primary-soft); color: var(--color-primary) }
.directory-grid.modern-grid { display: grid; grid-template-columns: minmax(240px, 1fr) minmax(0, 2fr); gap: 16px; align-items: start }
.org-tree,.org-tree ul { list-style: none; margin: 0; padding-left: 0 }
.org-tree ul { margin-left: 14px; border-left: 1px solid var(--border-subtle); padding-left: 12px }
.tree-root,.tree-branch { position: relative; margin: 4px 0 }
.tree-node { display: inline-flex; align-items: center; min-height: 32px; padding: 5px 12px; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-elevated); color: var(--text-primary); font-size: 13px }
.tree-root > .tree-node { font-weight: 700; color: var(--color-primary) }
.person-list.modern-grid { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 12px }
.person-item.modern-card { display: flex; align-items: center; gap: 10px }
.modern-empty { padding: 30px; text-align: center; color: var(--text-muted) }
.load-error { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; padding: 10px 14px; margin-bottom: 12px; border: 1px solid var(--ai-glass-border); border-radius: calc(var(--ai-grid-1) + 2px); background: var(--ai-glass-bg); color: var(--text-secondary); font-size: 12px }
.empty-icon { font-size: 30px }
.view-header { padding: 16px 24px }
.view-header h1 { font-family: var(--font-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif); font-size: 20px; color: var(--color-primary); margin: 0 0 4px }
.subtitle { font-size: 12px; color: var(--text-muted); margin: 0; font-family: 'JetBrains Mono', monospace }
.tabs { display: flex; gap: 8px; padding: 10px 16px }
.tab-btn { padding: 8px 18px; background: var(--bg-elevated); border: 1px solid var(--border-subtle); border-radius: var(--radius-md); color: var(--text-secondary); font-size: 13px; cursor: pointer }
.tab-btn.on { background: var(--color-primary); color: #000; border-color: var(--color-primary); font-weight: 600 }
.panel { padding: 14px 16px; display: flex; flex-direction: column; gap: 10px; overflow: auto }
.panel-head { display: flex; align-items: center; justify-content: space-between; gap: 12px }
.hint { font-size: 12px; color: var(--text-muted) }
.run-btn { padding: 6px 16px; background: var(--color-primary); color: #000; border: none; border-radius: var(--radius-md); font-size: 12px; font-weight: 600; cursor: pointer }
.run-btn:disabled { opacity: 0.5 }
.page-btn { padding: 6px 12px; background: transparent; border: 1px solid var(--border-subtle); border-radius: var(--radius-md); color: var(--text-secondary); font-size: 12px; cursor: pointer }
.page-btn:disabled { opacity: 0.4; cursor: not-allowed }
.pager-bar { display: flex; align-items: center; flex-wrap: wrap; gap: 8px }
.result-meta { font-size: 12px; color: var(--text-secondary); font-family: 'JetBrains Mono', monospace }
.table-wrap { overflow: auto }
.data-table { width: 100%; border-collapse: collapse; font-size: 12px }
.data-table th { text-align: left; color: var(--text-muted); padding: 6px 10px; border-bottom: 1px solid var(--border-subtle); position: sticky; top: 0; background: var(--bg-elevated) }
.data-table td { padding: 6px 10px; border-bottom: 1px solid var(--border-subtle); color: var(--text-primary) }
.cell { max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
.empty { padding: 30px; text-align: center; color: var(--text-muted); font-size: 13px }
.manage-row { display: flex; flex-wrap: wrap; gap: 8px }
/* R300 B3：通讯录域 AI 令牌覆盖。 */
.ai-page.dir-view { transition: background var(--ai-motion-fast) var(--ai-ease-spring); }
.ai-page .modern-hero { background: var(--ai-gradient-surface); border: 1px solid var(--ai-glass-border); border-radius: var(--ai-grid-2); padding: var(--ai-grid-3); backdrop-filter: var(--ai-glass-blur); }
.ai-page .modern-hero h1 { background: var(--ai-gradient-text); -webkit-background-clip: text; background-clip: text; color: transparent; }
.ai-page .search-form { display: grid; grid-template-columns: 1fr auto; gap: var(--ai-grid-2); align-items: center; }
.ai-page .search-section,
.ai-page .tree-section,
.ai-page .person-section { background: var(--ai-glass-bg); border: 1px solid var(--ai-glass-border); backdrop-filter: var(--ai-glass-blur); box-shadow: var(--ai-shadow-1); border-radius: var(--ai-grid-2); }
.ai-page .tree-node { background: var(--ai-glass-bg); border: 1px solid var(--ai-glass-border); border-radius: calc(var(--ai-grid-1) + 2px); transition: background var(--ai-motion-fast) var(--ai-ease-spring), transform var(--ai-motion-fast) var(--ai-ease-spring); }
.ai-page .tree-node:hover { transform: translateX(2px); border-color: var(--ai-indigo); }
.ai-page .run-btn { background: var(--ai-gradient-brand); color: #fff; border: 0; border-radius: calc(var(--ai-grid-1) + 2px); }
.ai-page .person-avatar { background: var(--ai-gradient-brand); color: #fff; border-radius: 50%; display: inline-flex; align-items: center; justify-content: center; font-weight: 700; transition: transform var(--ai-motion-fast) var(--ai-ease-spring); }
.ai-page .person-item:hover .person-avatar { transform: scale(1.08); }
.ai-page .person-item { background: var(--ai-glass-bg); border: 1px solid var(--ai-glass-border); box-shadow: var(--ai-shadow-1); }
.ai-page .dept-tree-panel { margin-top: var(--ai-grid-2); padding: var(--ai-grid-2); border: 1px solid var(--ai-glass-border); border-radius: var(--ai-grid-2); background: var(--ai-glass-bg); backdrop-filter: var(--ai-glass-blur); }
.ai-page .dept-tree-panel .panel-header { display: flex; align-items: center; justify-content: space-between; gap: var(--ai-grid-2); }
.ai-page .dept-tree-panel .panel-header h3 { margin: 0; font-size: 14px; }
.ai-page .dept-tree-loading { padding: var(--ai-grid-2); color: var(--text-muted); }
.ai-page .dept-tree-list { list-style: none; margin: var(--ai-grid-1) 0 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); gap: var(--ai-grid-1); }
.ai-page .dept-tree-list li { padding: 6px 10px; border: 1px solid var(--ai-glass-border); border-radius: 8px; background: var(--ai-glass-bg); }
.ai-page .org-create-unit { margin-bottom: var(--ai-grid-2); padding: var(--ai-grid-2); border: 1px solid var(--ai-glass-border); border-radius: var(--ai-grid-2); background: var(--ai-glass-bg); }
.ai-page .org-create-unit form { display: grid; gap: var(--ai-grid-1); margin-top: var(--ai-grid-1); }
.ai-page .org-create-toggle { padding: 7px 12px; border-radius: var(--radius-md); border: 1px solid var(--ai-indigo); background: var(--ai-glass-bg); color: var(--text-primary); font-size: 12px; cursor: pointer; }
.ai-page .org-create-input { padding: 7px 10px; border-radius: var(--radius-md); border: 1px solid var(--ai-glass-border); background: var(--bg-elevated); color: var(--text-primary); font-size: 12px; }
.ai-page .run-btn { background: var(--ai-gradient-brand); color: #fff; border: 0; border-radius: calc(var(--ai-grid-1) + 2px); padding: 7px 12px; cursor: pointer; }
</style>
