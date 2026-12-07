<template>
  <div class="org-directory ai-page" data-testid="org-directory-view">
    <header class="detail-hero ai-panel glass-card">
      <div>
        <h1>组织通讯录</h1>
        <p>部门树 → 人员名册 → 人员详情，同页主从浏览；部门筛选与姓名搜索可叠加，详情深链统一为 /app/org/person/:id（旧 ?person= 链接仍可打开）。</p>
      </div>
      <nav class="view-switch" aria-label="通讯录视图">
        <router-link to="/app/org/directory?view=directory" :class="{ active: view === 'directory' }" :aria-current="view === 'directory' ? 'page' : undefined">名册</router-link>
        <router-link to="/app/org/directory?view=orgchart" :class="{ active: view === 'orgchart' }" :aria-current="view === 'orgchart' ? 'page' : undefined">部门树</router-link>
      </nav>
    </header>

    <div v-if="loadError" class="state error-state" role="alert">
      {{ loadError }}
      <button type="button" class="btn-sm" @click="reload">重试</button>
    </div>

    <div v-else class="org-master-detail" data-testid="org-master-detail">
      <section class="glass-card tree-panel" data-testid="org-dept-tree">
        <h2>部门树</h2>
        <p v-show="view === 'orgchart'" class="state orgchart-hint">部门树视图：展开/折叠层级，点击部门即可按部门筛选名册（可与姓名搜索叠加）。</p>
        <p v-if="treeQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="treeQuery.isError.value" class="state error-state" role="alert">部门树加载失败</p>
        <p v-else-if="departments.length === 0" class="state">暂无部门数据</p>
        <ul v-else class="dept-list">
          <li v-for="(dept, i) in departments" :key="String(dept.id ?? dept.name ?? i)">
            <dept-tree-node :node="dept" :depth="0" :selected-id="selectedUnitId" :expanded="expandedIds" @select="selectDepartment" @toggle="toggleDept" />
          </li>
        </ul>
      </section>

      <section class="glass-card list-panel" data-testid="org-person-list">
        <h2>人员名册</h2>
        <form class="search-form" data-testid="org-person-search" @submit.prevent="onSearch">
          <label class="sr-only" for="org-person-q">搜索姓名</label>
          <input id="org-person-q" v-model="keyword" placeholder="搜索姓名" aria-label="搜索姓名" />
          <button type="submit" class="btn-sm">搜索</button>
          <button v-if="appliedKeyword || selectedUnitId" type="button" class="btn-sm" @click="clearFilters">清除筛选</button>
        </form>
        <p v-if="selectedUnitId || appliedKeyword" class="filter-hint" role="status">
          当前筛选：{{ selectedUnitId ? '部门 ' + String(selectedUnitId) : '全部部门' }} · {{ appliedKeyword ? '姓名含「' + appliedKeyword + '」' : '全部姓名' }}（两项可叠加）
        </p>
        <p v-if="peopleQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="peopleQuery.isError.value" class="state error-state" role="alert">名册加载失败</p>
        <p v-else-if="people.length === 0" class="state">暂无人员数据</p>
        <ul v-else class="person-list">
          <li v-for="(person, i) in people" :key="String(person.id ?? person.unique ?? i)">
            <button type="button" class="person-link" @click="selectPerson(person)">
              {{ String(person.name ?? person.unique ?? '未命名人员') }}
            </button>
            <router-link class="person-detail-link" :to="'/app/org/person/' + String(person.id ?? person.unique ?? '')">查看详情</router-link>
          </li>
        </ul>
      </section>

      <section v-show="view !== 'orgchart'" class="glass-card detail-panel" data-testid="org-person-detail">
        <h2>人员详情</h2>
        <p v-if="view === 'detail' && !selectedPersonId" class="state" role="status">当前为详情视图（?view=detail 兼容入口）：请从人员名册选择一人查看详情</p>
        <p v-else-if="!selectedPersonId" class="state">从名册选择人员查看详情</p>
        <template v-else-if="detailQuery.isLoading.value"><p class="state">加载中...</p></template>
        <p v-else-if="detailQuery.isError.value" class="state error-state" role="alert">详情加载失败</p>
        <dl v-else-if="personDetail" class="kv">
          <dt>姓名</dt><dd>{{ String(personDetail.name ?? personDetail.userName ?? '—') }}</dd>
          <dt>账号</dt><dd>{{ String(personDetail.credential ?? personDetail.id ?? '—') }}</dd>
          <dt>部门</dt><dd>{{ String(personDetail.unitName ?? personDetail.unit ?? '—') }}</dd>
          <dt>手机号</dt><dd>{{ String(personDetail.cell ?? personDetail.phone ?? '—') }}</dd>
          <dt>邮箱</dt><dd>{{ String(personDetail.email ?? '—') }}</dd>
        </dl>
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, defineComponent, h, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

/** 真实部门树节点：按 children 递归渲染层级，支持展开/折叠与选中高亮。 */
const DeptTreeNode = defineComponent({
  name: 'DeptTreeNode',
  props: { node: { type: Object as () => Record<string, unknown>, required: true }, depth: { type: Number, default: 0 }, selectedId: { type: String, default: '' }, expanded: { type: Object as () => Set<string>, required: true } },
  emits: ['select', 'toggle'],
  setup(props, { emit }) {
    return () => {
      const node = props.node
      const id = String(node.id ?? node.name ?? '')
      const children = Array.isArray(node.children) ? node.children as Record<string, unknown>[] : []
      const hasChildren = children.length > 0
      const isExpanded = props.expanded.has(id)
      return h('div', { class: 'dept-node' }, [
        h('div', { class: 'dept-row', style: { paddingLeft: (props.depth * 14) + 'px' } }, [
          hasChildren
            ? h('button', { type: 'button', class: 'dept-toggle', 'aria-label': (isExpanded ? '折叠 ' : '展开 ') + String(node.name ?? ''), onClick: () => emit('toggle', id) }, isExpanded ? '▾' : '▸')
            : h('span', { class: 'dept-leaf' }, '·'),
          h('button', {
            type: 'button',
            class: 'dept-link' + (props.selectedId === id ? ' selected' : ''),
            'aria-current': props.selectedId === id ? 'true' : undefined,
            onClick: () => emit('select', node),
          }, String(node.name ?? node.id ?? '未命名部门')),
        ]),
        hasChildren && isExpanded
          ? h('ul', { class: 'dept-children' }, children.map((child, i) => h('li', { key: String(child.id ?? child.name ?? i) }, [
              h(DeptTreeNode, { node: child, depth: props.depth + 1, selectedId: props.selectedId, expanded: props.expanded, onSelect: (n: Record<string, unknown>) => emit('select', n), onToggle: (cid: string) => emit('toggle', cid) }),
            ])))
          : null,
      ])
    }
  },
})

/** P3-01：部门树 + 人员名册 + 人员详情一页主从，数据全部经 orgPersonService 门面。 */
const route = useRoute()
const router = useRouter()
const keyword = ref('')
const appliedKeyword = ref('')
const selectedUnitId = ref('')
const expandedIds = ref<Set<string>>(new Set())
// 兼容读取旧 ?view=detail&person= 深链；新链接统一为 /app/org/person/:id。
const selectedPersonId = ref(String(route.params?.id ?? route.query.person ?? ''))

const view = computed(() => {
  const v = String(route.query.view ?? 'directory')
  return v === 'orgchart' || v === 'detail' ? v : 'directory'
})
// R6b F1：view/query.person 变化承担真实状态同步（详情入口、tab 切换初始化）。
watch(view, (next, prev) => {
  if (next === 'detail' && !selectedPersonId.value) {
    selectedPersonId.value = String(route.query.person ?? '')
  }
  if (next !== prev && next !== 'detail') {
    keyword.value = ''
    appliedKeyword.value = ''
    selectedUnitId.value = ''
  }
}, { immediate: true })
watch(() => route.query.person, (person) => {
  if (person) selectedPersonId.value = String(person)
})

function toggleDept(id: string): void {
  const next = new Set(expandedIds.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  expandedIds.value = next
}
function asRows(value: unknown): Record<string, unknown>[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Record<string, unknown>[]) : []
}

const treeQuery = useQuery({
  queryKey: ['r6', 'org', 'departments'],
  queryFn: async () => {
    const response: any = await orgPersonService.getDepartmentTree()
    return asRows(response)
  },
})
const departments = computed(() => treeQuery.data.value ?? [])

const peopleQuery = useQuery({
  queryKey: computed(() => ['r6', 'org', 'people', appliedKeyword.value, selectedUnitId.value]),
  queryFn: async () => {
    // 部门筛选与姓名搜索叠加：两者同时存在时 body 同时带 unitId 与 name。
    const body: Record<string, unknown> = {}
    if (selectedUnitId.value) body.unitId = selectedUnitId.value
    if (appliedKeyword.value) body.name = appliedKeyword.value
    const response: any = await orgPersonService.searchPeople(body)
    return asRows(response)
  },
})
const people = computed(() => peopleQuery.data.value ?? [])

const detailQuery = useQuery({
  queryKey: computed(() => ['r6', 'org', 'person', selectedPersonId.value]),
  enabled: computed(() => !!selectedPersonId.value),
  queryFn: async () => {
    const response: any = await orgPersonService.getPersonDetail(selectedPersonId.value)
    return (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>
  },
})
const personDetail = computed(() => detailQuery.data.value ?? null)
const loadError = computed(() => {
  const e = treeQuery.error.value ?? peopleQuery.error.value
  return e instanceof Error ? e.message : ''
})
function reload(): void { void treeQuery.refetch(); void peopleQuery.refetch() }
function onSearch(): void {
  // 保留部门筛选，仅更新姓名关键字，实现可叠加。
  appliedKeyword.value = keyword.value.trim()
}
function clearFilters(): void {
  selectedUnitId.value = ''
  appliedKeyword.value = ''
  keyword.value = ''
}
function selectDepartment(dept: Record<string, unknown>): void {
  // 保留姓名关键字，仅更新部门筛选，实现可叠加。
  selectedUnitId.value = String(dept.id ?? dept.name ?? '')
}
function selectPerson(person: Record<string, unknown>): void {
  const id = String(person.id ?? person.unique ?? '')
  selectedPersonId.value = id
  // 详情深链唯一：/app/org/person/:id；不再写 ?view=detail&person=。
  void router.push({ path: '/app/org/person/' + id })
}
</script>

<style scoped>
.org-master-detail { display: grid; grid-template-columns: 220px minmax(240px, 1fr) minmax(240px, 1fr); gap: var(--space-3); align-items: start; }
.view-switch { display: flex; gap: var(--space-3); flex-wrap: wrap; }
.view-switch a.active { font-weight: 700; text-decoration: underline; color: var(--color-primary, var(--brand)); }
.orgchart-hint { color: var(--text-muted); font-size: .85rem; }
.filter-hint { color: var(--text-secondary); font-size: .85rem; margin-bottom: var(--space-2); }
.person-detail-link { margin-left: var(--space-2); font-size: .75rem; color: var(--color-primary, var(--brand)); }
.dept-list, .person-list { list-style: none; padding: 0; margin: 0; }
.dept-row { display: flex; align-items: center; gap: var(--space-1); }
.dept-toggle { border: 0; background: transparent; cursor: pointer; color: var(--text-muted); min-width: 1.2em; }
.dept-leaf { min-width: 1.2em; color: var(--text-muted); }
.dept-children { list-style: none; padding: 0; margin: 0; }
.dept-link, .person-link { text-align: left; border: 0; background: transparent; padding: var(--space-1) var(--space-1); cursor: pointer; color: var(--text-primary); }
.dept-link.selected { font-weight: 700; color: var(--color-primary, var(--brand)); }
.kv { display: grid; grid-template-columns: 84px 1fr; gap: var(--space-1) var(--space-3); }
@media (max-width: 1040px) {
  .org-master-detail { grid-template-columns: 200px minmax(220px, 1fr); }
  .detail-panel { grid-column: 1 / -1; }
}
@media (max-width: 720px) {
  .org-master-detail { grid-template-columns: 1fr; }
  .detail-panel { grid-column: auto; }
  .view-switch { gap: var(--space-2); }
}
</style>
