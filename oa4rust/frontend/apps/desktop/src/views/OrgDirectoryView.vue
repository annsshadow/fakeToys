<template>
  <div class="org-directory ai-page" data-testid="org-directory-view">
    <header class="detail-hero ai-panel glass-card">
      <div>
        <h1>组织通讯录</h1>
        <p>部门树 → 人员名册 → 人员详情，同页主从浏览</p>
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
        <p v-if="treeQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="treeQuery.isError.value" class="state error-state" role="alert">部门树加载失败</p>
        <p v-else-if="departments.length === 0" class="state">暂无部门数据</p>
        <ul v-else class="dept-list">
          <li v-for="(dept, i) in departments" :key="String(dept.id ?? dept.name ?? i)">
            <button type="button" class="dept-link" @click="selectDepartment(dept)">
              {{ String(dept.name ?? dept.id ?? '未命名部门') }}
            </button>
          </li>
        </ul>
      </section>

      <section class="glass-card list-panel" data-testid="org-person-list">
        <h2>人员名册</h2>
        <form class="search-form" data-testid="org-person-search" @submit.prevent="onSearch">
          <label class="sr-only" for="org-person-q">搜索姓名</label>
          <input id="org-person-q" v-model="keyword" placeholder="搜索姓名" aria-label="搜索姓名" />
          <button type="submit" class="btn-sm">搜索</button>
        </form>
        <p v-if="peopleQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="peopleQuery.isError.value" class="state error-state" role="alert">名册加载失败</p>
        <p v-else-if="people.length === 0" class="state">暂无人员数据</p>
        <ul v-else class="person-list">
          <li v-for="(person, i) in people" :key="String(person.id ?? person.unique ?? i)">
            <button type="button" class="person-link" @click="selectPerson(person)">
              {{ String(person.name ?? person.unique ?? '未命名人员') }}
            </button>
            <router-link class="person-detail-link" :to="'/app/org/directory?view=detail&person=' + String(person.id ?? person.unique ?? '')">查看详情</router-link>
          </li>
        </ul>
      </section>

      <section v-show="view !== 'orgchart'" class="glass-card detail-panel" data-testid="org-person-detail">
        <h2>人员详情</h2>
        <p v-if="view === 'detail' && !selectedPersonId" class="state" role="status">当前为详情视图：{{ selectedPersonId ? '正在加载人员详情' : '请从人员名册选择一人查看详情' }}</p>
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
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

/** P3-01：部门树 + 人员名册 + 人员详情一页主从，数据全部经 orgPersonService 门面。 */
const route = useRoute()
const router = useRouter()
const keyword = ref('')
const appliedKeyword = ref('')
const selectedUnitId = ref('')
const selectedPersonId = ref(String(route.query.person ?? ''))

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
    const body: Record<string, unknown> = {}
    if (selectedUnitId.value) body.unitId = selectedUnitId.value
    else if (appliedKeyword.value) body.name = appliedKeyword.value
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
  selectedUnitId.value = ''
  appliedKeyword.value = keyword.value.trim()
}
function selectDepartment(dept: Record<string, unknown>): void {
  selectedUnitId.value = String(dept.id ?? dept.name ?? '')
  appliedKeyword.value = ''
  keyword.value = ''
}
function selectPerson(person: Record<string, unknown>): void {
  const id = String(person.id ?? person.unique ?? '')
  selectedPersonId.value = id
  void router.replace({ path: '/app/org/directory', query: { ...route.query, view: 'detail', person: id } })
}
</script>

<style scoped>
.org-master-detail { display: grid; grid-template-columns: 220px minmax(240px, 1fr) minmax(240px, 1fr); gap: 12px; align-items: start; }
.view-switch { display: flex; gap: 10px; }
.view-switch a.active { font-weight: 700; text-decoration: underline; }
.person-detail-link { margin-left: 8px; font-size: 12px; }
.dept-list, .person-list { list-style: none; padding: 0; margin: 0; }
.dept-link, .person-link { width: 100%; text-align: left; border: 0; background: transparent; padding: 6px 4px; cursor: pointer; }
.kv { display: grid; grid-template-columns: 84px 1fr; gap: 4px 10px; }
</style>
