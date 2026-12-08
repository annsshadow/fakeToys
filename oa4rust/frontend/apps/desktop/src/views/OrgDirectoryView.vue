<template>
  <div class="page-shell org-directory" data-testid="org-directory-view">
    <PageHeader title="组织通讯录" subtitle="渐进浏览：先看部门树 → 选部门展名册 → 点人员开详情抽屉，抽屉可关闭。" />
    <NoticeBar tone="info" text="初始只显示部门树；选中部门后展开人员名册，点选人员打开详情抽屉（可关闭）。真实字段缺失以「—」显示。" />

    <AsyncState :loading="treeQuery.isLoading.value || peopleQuery.isLoading.value" :error="loadError" @retry="reload">
      <div class="org-master-detail" :class="{ 'has-selection': !!selectedUnitId, 'has-detail': !!selectedPersonId }" data-testid="org-master-detail">
        <section class="o2-card tree-panel" data-testid="org-dept-tree">
          <h2>部门树</h2>
          <p class="state orgchart-hint">展开/折叠层级，点击部门即可按部门筛选名册。</p>
          <EmptyState v-if="departments.length === 0" title="暂无部门数据" />
          <ul v-else class="dept-list">
            <li v-for="(dept, i) in departments" :key="String(dept.id ?? dept.name ?? i)">
              <dept-tree-node :node="dept" :depth="0" :selected-id="selectedUnitId" :expanded="expandedIds" @select="selectDepartment" @toggle="toggleDept" />
            </li>
          </ul>
        </section>

        <section v-if="selectedUnitId" class="o2-card list-panel" data-testid="org-person-list">
          <h2>人员名册</h2>
          <form class="search-form" data-testid="org-person-search" @submit.prevent="onSearch">
            <label class="sr-only" for="org-person-q">搜索姓名</label>
            <input id="org-person-q" v-model="keyword" placeholder="搜索姓名" aria-label="搜索姓名" />
            <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
            <button v-if="appliedKeyword || selectedUnitId" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="clearFilters">清除筛选</button>
          </form>
          <p v-if="selectedUnitId || appliedKeyword" class="filter-hint" role="status">当前筛选：{{ selectedUnitId ? '部门 ' + selectedUnitId : '全部部门' }} · {{ appliedKeyword ? '姓名含「' + appliedKeyword + '」' : '全部姓名' }}</p>
          <EmptyState v-if="people.length === 0" title="暂无人员数据" />
          <ul v-else class="person-list o2-list">
            <li v-for="(person, i) in people" :key="String(person.id ?? person.unique ?? i)" class="o2-list-row">
              <div class="o2-row-main">
                <button type="button" class="person-link o2-row-title" :class="{ selected: selectedPersonId === String(person.id ?? person.unique ?? '') }" :aria-current="selectedPersonId === String(person.id ?? person.unique ?? '') ? 'true' : undefined" @click="selectPerson(person)">{{ String(person.name ?? person.unique ?? '未命名人员') }}</button>
              </div>
            </li>
          </ul>
        </section>

        <section v-if="selectedPersonId || !selectedUnitId" class="o2-card detail-panel" data-testid="org-person-detail" role="dialog" aria-label="人员详情">
          <button v-if="selectedPersonId" type="button" class="btn-sm detail-close" aria-label="关闭人员详情" @click="closeDetail">×</button>
          <h2>人员详情</h2>
          <p v-if="!selectedPersonId">请从人员名册选择一人查看详情</p>
          <p v-else-if="detailQuery.isLoading.value" class="state" role="status">加载中...</p>
          <p v-else-if="detailQuery.isError.value" class="state error-state" role="alert">详情加载失败</p>
          <dl v-else-if="personDetail" class="kv o2-kv">
            <dt>姓名</dt><dd>{{ String(personDetail.name ?? personDetail.userName ?? '—') }}</dd>
            <dt>账号</dt><dd>{{ String(personDetail.credential ?? personDetail.id ?? '—') }}</dd>
            <dt>部门</dt><dd>{{ String(personDetail.unitName ?? personDetail.unit ?? '—') }}</dd>
            <dt>手机号</dt><dd>{{ String(personDetail.cell ?? personDetail.phone ?? '—') }}</dd>
            <dt>邮箱</dt><dd>{{ String(personDetail.email ?? '—') }}</dd>
          </dl>
        </section>
      </div>
    </AsyncState>
  </div>
</template>

<script setup lang="ts">
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, defineComponent, h, ref } from 'vue'
import { useRoute } from 'vue-router'
import { PageHeader, NoticeBar, EmptyState, AsyncState } from '@oa4rust/ui'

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
          hasChildren ? h('button', { type: 'button', class: 'dept-toggle', 'aria-label': (isExpanded ? '折叠 ' : '展开 ') + String(node.name ?? ''), onClick: () => emit('toggle', id) }, isExpanded ? '▾' : '▸') : h('span', { class: 'dept-leaf' }, '·'),
          h('button', { type: 'button', class: 'dept-link' + (props.selectedId === id ? ' selected' : ''), 'aria-current': props.selectedId === id ? 'true' : undefined, onClick: () => emit('select', node) }, String(node.name ?? node.id ?? '未命名部门')),
        ]),
        hasChildren && isExpanded ? h('ul', { class: 'dept-children' }, children.map((child, i) => h('li', { key: String(child.id ?? child.name ?? i) }, [
          h(DeptTreeNode, { node: child, depth: props.depth + 1, selectedId: props.selectedId, expanded: props.expanded, onSelect: (n: Record<string, unknown>) => emit('select', n), onToggle: (cid: string) => emit('toggle', cid) }),
        ]))) : null,
      ])
    }
  },
})

const route = useRoute()
const keyword = ref('')
const appliedKeyword = ref('')
const selectedUnitId = ref('')
const expandedIds = ref<Set<string>>(new Set())
const selectedPersonId = ref(String(route.params?.id ?? route.query.person ?? ''))

function asRows(value: unknown): Record<string, unknown>[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Record<string, unknown>[]) : []
}
const treeQuery = useQuery({ queryKey: ['r6', 'org', 'departments'], queryFn: async () => asRows(await orgPersonService.getDepartmentTree()) })
const departments = computed(() => treeQuery.data.value ?? [])
const peopleQuery = useQuery({
  queryKey: computed(() => ['r6', 'org', 'people', appliedKeyword.value, selectedUnitId.value]),
  queryFn: async () => {
    const body: Record<string, unknown> = {}
    if (selectedUnitId.value) body.unitId = selectedUnitId.value
    if (appliedKeyword.value) body.name = appliedKeyword.value
    return asRows(await orgPersonService.searchPeople(body))
  },
})
const people = computed(() => peopleQuery.data.value ?? [])
const detailQuery = useQuery({
  queryKey: computed(() => ['r6', 'org', 'person', selectedPersonId.value]),
  enabled: computed(() => !!selectedPersonId.value),
  queryFn: async () => {
    const response: any = await orgPersonService.getPersonDetail(selectedPersonId.value)
    return (response?.data?.data ?? response?.data ?? response ?? {}) as Record<string, unknown>
  },
})
const personDetail = computed(() => detailQuery.data.value ?? null)
const loadError = computed(() => { const e = treeQuery.error.value ?? peopleQuery.error.value; return e instanceof Error ? e.message : '' })
function reload(): void { void treeQuery.refetch(); void peopleQuery.refetch() }
function onSearch(): void { appliedKeyword.value = keyword.value.trim() }
function clearFilters(): void { selectedUnitId.value = ''; appliedKeyword.value = ''; keyword.value = '' }
function selectDepartment(dept: Record<string, unknown>): void { selectedUnitId.value = String(dept.id ?? dept.name ?? '') }
function selectPerson(person: Record<string, unknown>): void { selectedPersonId.value = String(person.id ?? person.unique ?? '') }
function closeDetail(): void { selectedPersonId.value = '' }
function toggleDept(id: string): void {
  const next = new Set(expandedIds.value)
  if (next.has(id)) next.delete(id); else next.add(id)
  expandedIds.value = next
}
</script>

<style scoped>
.org-master-detail { display: grid; grid-template-columns: minmax(240px, 1fr); gap: var(--space-3); align-items: start; }
.org-master-detail.has-selection { grid-template-columns: 220px minmax(240px, 1fr); }
.org-master-detail.has-detail { grid-template-columns: 220px minmax(240px, 1fr) minmax(240px, 1fr); }
.detail-close { position: absolute; right: 12px; top: 12px; }
.detail-panel { position: relative; }
.orgchart-hint { color: var(--ink-muted); font-size: .85rem; }
.filter-hint { color: var(--ink-secondary); font-size: .85rem; margin-bottom: var(--space-2); }
.dept-list, .person-list { list-style: none; padding: 0; margin: 0; }
.dept-row { display: flex; align-items: center; gap: var(--space-1); }
.dept-toggle { border: 0; background: transparent; cursor: pointer; color: var(--ink-muted); min-width: 1.2em; }
.dept-leaf { min-width: 1.2em; color: var(--ink-muted); }
.dept-children { list-style: none; padding: 0; margin: 0; }
.dept-link, .person-link { text-align: left; border: 0; background: transparent; padding: var(--space-1) var(--space-1); cursor: pointer; color: var(--ink); }
.dept-link.selected, .person-link.selected { font-weight: 700; color: var(--brand); }
@media (max-width: 1040px) { .org-master-detail.has-detail { grid-template-columns: 200px minmax(220px, 1fr); } .detail-panel { position: fixed; right: 0; top: 0; bottom: 0; width: min(420px, 100vw); z-index: 21; overflow-y: auto; border-radius: 0; } }
@media (max-width: 720px) { .org-master-detail.has-selection, .org-master-detail.has-detail { grid-template-columns: 1fr; } }
</style>
