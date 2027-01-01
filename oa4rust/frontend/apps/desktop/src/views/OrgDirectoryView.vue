<template>
  <div class="page-shell org-directory" data-testid="org-directory-view">
    <PageHeader title="组织通讯录" subtitle="渐进浏览：先看部门树 → 选部门展名册 → 点人员开详情抽屉，抽屉可关闭。" />
    <NoticeBar tone="info" text="初始只显示部门树；选中部门后展开人员名册，点选人员打开详情抽屉（可关闭）。真实字段缺失以「—」显示。" />

    <AsyncState :loading="treeQuery.isLoading.value || peopleQuery.isLoading.value" :error="loadError" @retry="reload">
      <div v-if="directoryForbidden" data-testid="od-admin-required">
        <NoticeBar tone="warning" :text="ADMIN_ONLY_HINT" />
      </div>
      <div class="org-master-detail" :class="{ 'has-selection': !!selectedUnitId, 'has-detail': !!selectedPersonId }" data-testid="org-master-detail">
        <section class="o2-card tree-panel" data-testid="org-dept-tree">
          <div class="o2-panel-head">
            <h2>组织架构</h2>
            <span class="o2-panel-head__meta">{{ departments.length }} 个顶级部门</span>
            <span class="dept-actions">
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-dept-create-toggle" @click="openDeptCreate">新增部门</button>
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-dept-rename-toggle" :disabled="!selectedUnitId" @click="openDeptRename">重命名</button>
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-dept-delete-toggle" :disabled="!selectedUnitId" @click="openDeptDelete">删除</button>
            </span>
          </div>
          <p class="orgchart-hint">展开 / 折叠层级，点击部门按部门筛选名册。</p>
          <p class="orgchart-hint" data-testid="org-dept-parent-hint">父部门：{{ deptParentLabel }}<template v-if="selectedUnitId"> · 当前选中：{{ selectedUnitName ? selectedUnitName + '（' + selectedUnitId + '）' : selectedUnitId }}</template></p>
          <form v-if="deptForm === 'create' || deptForm === 'rename'" class="o2-searchbar" data-testid="org-dept-form" @submit.prevent="submitDeptForm">
            <span class="o2-searchbar__field">
              <label class="o2-searchbar__label" for="org-dept-name">{{ deptForm === 'create' ? '新部门名称' : '部门新名称' }}</label>
              <input id="org-dept-name" v-model="deptName" placeholder="部门名称" />
            </span>
            <span class="o2-searchbar__actions">
              <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="deptSaving">{{ deptSaving ? '保存中…' : '保存' }}</button>
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="cancelDeptForm">取消</button>
            </span>
          </form>
          <div v-if="deptForm === 'delete'" class="o2-searchbar" data-testid="org-dept-delete-confirm">
            <span class="o2-searchbar__field">确认删除部门「{{ findUnitName(selectedUnitId) || selectedUnitId }}」？（后端软删，人员不随删）</span>
            <span class="o2-searchbar__actions">
              <button type="button" class="o2-btn o2-btn--danger o2-btn--sm" :disabled="deptSaving" @click="confirmDeptDelete">确认删除</button>
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="cancelDeptForm">取消</button>
            </span>
          </div>
          <p v-if="deptError" class="state error-state" role="alert">{{ deptError }}</p>
          <p v-if="deptMessage" class="filter-hint" role="status">{{ deptMessage }}</p>
          <EmptyState v-if="departments.length === 0 && !directoryForbidden" title="暂无部门数据" />
          <ul v-else class="dept-list">
            <li v-for="(dept, i) in departments" :key="String(dept.id ?? dept.name ?? i)">
              <dept-tree-node :node="dept" :depth="0" :selected-id="selectedUnitId" :expanded="expandedIds" @select="selectDepartment" @toggle="toggleDept" />
            </li>
          </ul>
        </section>

        <section v-if="selectedUnitId" class="o2-card list-panel" data-testid="org-person-list">
          <div class="o2-panel-head">
            <h2>人员名册</h2>
            <span class="o2-panel-head__meta" data-testid="org-person-count">第 {{ page }} 页 · 本页 {{ people.length }} 人<template v-if="peopleTotal !== null"> / 共 {{ peopleTotal }} 人</template></span>
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-person-create-toggle" :aria-expanded="createOpen" @click="createOpen = !createOpen">{{ createOpen ? '收起' : '新增人员' }}</button>
          </div>
          <form class="o2-searchbar" data-testid="org-person-search" @submit.prevent="onSearch">
            <span class="o2-searchbar__field">
              <label class="o2-searchbar__label" for="org-person-q">搜索姓名</label>
              <input id="org-person-q" v-model="keyword" placeholder="搜索姓名" aria-label="搜索姓名" />
            </span>
            <span class="o2-searchbar__actions">
              <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
              <button v-if="appliedKeyword || selectedUnitId" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="clearFilters">清除筛选</button>
            </span>
          </form>
          <form v-if="createOpen" class="o2-searchbar" data-testid="org-person-create" @submit.prevent="submitCreate">
            <span class="o2-searchbar__field">
              <label class="o2-searchbar__label" for="org-person-name">姓名（必填）</label>
              <input id="org-person-name" v-model="createForm.name" placeholder="如：张三" />
            </span>
            <span class="o2-searchbar__field">
              <label class="o2-searchbar__label" for="org-person-mobile">手机号</label>
              <input id="org-person-mobile" v-model="createForm.mobile" placeholder="可选" />
            </span>
            <span class="o2-searchbar__field">
              <label class="o2-searchbar__label" for="org-person-email">邮箱</label>
              <input id="org-person-email" v-model="createForm.email" placeholder="可选" />
            </span>
            <span class="o2-searchbar__actions">
              <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="creating">{{ creating ? '保存中…' : '保存' }}</button>
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="cancelCreate">取消</button>
            </span>
          </form>
          <p v-if="createError" class="state error-state" role="alert">{{ createError }}</p>
          <p v-if="createMessage" class="filter-hint" role="status">{{ createMessage }}</p>
          <p v-if="selectedUnitId || appliedKeyword" class="filter-hint" role="status">当前筛选：{{ selectedUnitId ? '部门 ' + selectedUnitId : '全部部门' }} · {{ appliedKeyword ? '姓名含「' + appliedKeyword + '」' : '全部姓名' }}</p>
          <EmptyState v-if="people.length === 0 && !directoryForbidden" title="暂无人员数据" />
          <ul v-else class="person-list o2-list">
            <li v-for="(person, i) in people" :key="String(person.id ?? person.unique ?? i)" class="o2-list-row person-row" :class="{ selected: selectedPersonId === String(person.id ?? person.unique ?? '') }">
              <span class="o2-avatar" aria-hidden="true">{{ initials(person) }}</span>
              <span class="o2-row-main">
                <button type="button" class="person-link o2-row-title" :class="{ selected: selectedPersonId === String(person.id ?? person.unique ?? '') }" :aria-current="selectedPersonId === String(person.id ?? person.unique ?? '') ? 'true' : undefined" @click="selectPerson(person)">{{ String(person.name ?? person.unique ?? '未命名人员') }}</button>
                <span v-if="personMeta(person)" class="person-meta">{{ personMeta(person) }}</span>
              </span>
              <span class="person-arrow" aria-hidden="true">›</span>
            </li>
          </ul>
          <!-- t321：后端本来就是分页端点（page/size，count 在信封里），这里把页控件补回来。 -->
          <div class="org-person-pager" data-testid="org-person-pager">
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-person-prev" :disabled="!hasPrevPage" @click="prevPage">上一页</button>
            <span class="org-person-pager__meta">第 {{ page }} 页</span>
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-person-next" :disabled="!hasNextPage" @click="nextPage">下一页</button>
          </div>
        </section>

        <div v-if="selectedPersonId" class="o2-drawer-backdrop" @click="closeDetail"></div>
        <section v-if="selectedPersonId" class="o2-card o2-drawer-panel detail-panel" data-testid="org-person-detail" role="dialog" aria-label="人员详情">
          <button type="button" class="o2-drawer-close" aria-label="关闭人员详情" @click="closeDetail">×</button>
          <div class="detail-head">
            <span class="o2-avatar detail-avatar" aria-hidden="true">{{ initials(personDetail ?? {}) }}</span>
            <div>
              <h2>人员详情</h2>
              <p class="detail-sub">{{ String(personDetail?.name ?? personDetail?.userName ?? '—') }}</p>
            </div>
          </div>
          <p v-if="detailQuery.isLoading.value" class="state" role="status">加载中...</p>
          <p v-else-if="detailQuery.isError.value" class="state error-state" role="alert">详情加载失败</p>
          <dl v-else-if="personDetail" class="kv o2-kv">
            <dt>姓名</dt><dd>{{ String(personDetail.name ?? personDetail.userName ?? '—') }}</dd>
            <dt>账号</dt><dd>{{ textOrDash(personDetail.person ?? personDetail.credential) }}</dd>
            <dt>部门</dt><dd>{{ String(personDetail.unitName ?? personDetail.unit ?? '—') }}</dd>
            <dt>手机号</dt><dd>{{ String(personDetail.cell ?? personDetail.phone ?? '—') }}</dd>
            <dt>邮箱</dt><dd>{{ String(personDetail.email ?? '—') }}</dd>
          </dl>
          <p v-if="personDetail && textOrDash(personDetail.person ?? personDetail.credential) === '—'" class="detail-note" role="note" data-testid="org-person-account-note">组织人员未关联登录账号；账号由账号体系单独维护。</p>
          <p v-if="personDetail" class="detail-note" data-testid="org-person-login-state" role="status"><template v-if="loginLinked">登录账号 {{ loginLinked }}：{{ loginLoading ? '状态读取中…' : loginError ? '状态读取失败' : loginLocked ? '已锁定' : '未锁定' }}</template><template v-else>未关联登录账号：锁定只更新组织名册，无法限制登录。</template></p>
          <div class="detail-actions o2-cell-actions" data-testid="org-person-actions">
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-person-edit-toggle" @click="openPersonEdit">编辑</button>
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-person-lock-toggle" @click="togglePersonLock">{{ selectedPersonLocked ? '解锁' : '锁定' }}</button>
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-person-reset-password" :disabled="!loginLinked" :title="loginLinked ? undefined : '该人员未关联登录账号，无法重置登录密码'" @click="openPasswordReset">重置密码</button>
            <button type="button" class="o2-btn o2-btn--danger o2-btn--sm" data-testid="org-person-delete-toggle" @click="personDeleteOpen = true">删除</button>
          </div>
          <div class="detail-actions o2-cell-actions" data-testid="org-person-link">
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-person-link-toggle" @click="linkOpen = !linkOpen">{{ linkOpen ? '收起关联' : '关联登录账号' }}</button>
          </div>
          <form v-if="linkOpen" class="o2-searchbar" data-testid="org-person-link-form" @submit.prevent="submitLink">
            <span class="o2-searchbar__field">
              <label class="o2-searchbar__label" for="org-person-link-account">登录账号</label>
              <input id="org-person-link-account" v-model="linkAccount" list="org-link-accounts" placeholder="输入或选择已有登录账号" autocomplete="off" />
            </span>
            <datalist id="org-link-accounts"><option v-for="a in linkCandidates" :key="a.uniqueId" :value="a.uniqueId">{{ a.name }}</option></datalist>
            <p v-if="linkError" class="state error-state" role="alert" data-testid="org-person-link-error">{{ linkError }}</p>
            <p v-if="linkCandidateError" class="state error-state" role="alert" data-testid="org-person-link-candidate-error">
              {{ linkCandidateError }}
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-person-link-candidate-retry" @click="loadLinkCandidates">重试加载候选</button>
            </p>
            <span class="o2-searchbar__actions">
              <button class="o2-btn o2-btn--primary o2-btn--sm" type="submit" :disabled="linkBusy">{{ linkBusy ? '提交中…' : '保存关联' }}</button>
              <button class="o2-btn o2-btn--ghost o2-btn--sm" type="button" @click="linkOpen = false">取消</button>
            </span>
          </form>
          <button v-if="personDetail && textOrDash(personDetail.person ?? personDetail.credential) !== '—'" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="org-person-unlink" :disabled="linkBusy" @click="submitUnlink">解除关联</button>
          <p v-if="linkNotice" class="detail-note" role="status" data-testid="org-person-link-notice">{{ linkNotice }}</p>
          <form v-if="personEditOpen" class="o2-searchbar" data-testid="org-person-edit" @submit.prevent="submitPersonEdit">
            <span class="o2-searchbar__field">
              <label class="o2-searchbar__label" for="org-person-edit-name">姓名</label>
              <input id="org-person-edit-name" v-model="personEditForm.name" />
            </span>
            <span class="o2-searchbar__field">
              <label class="o2-searchbar__label" for="org-person-edit-mobile">手机号</label>
              <input id="org-person-edit-mobile" v-model="personEditForm.mobile" />
            </span>
            <span class="o2-searchbar__field">
              <label class="o2-searchbar__label" for="org-person-edit-email">邮箱</label>
              <input id="org-person-edit-email" v-model="personEditForm.email" />
            </span>
            <span class="o2-searchbar__actions">
              <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="personSaving">{{ personSaving ? '保存中…' : '保存' }}</button>
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="cancelPersonEdit">取消</button>
            </span>
          </form>
          <form v-if="resetOpen" class="o2-searchbar" data-testid="org-person-reset" @submit.prevent="submitPasswordReset">
            <span class="o2-searchbar__field">
              <label class="o2-searchbar__label" for="org-person-reset-password">新密码</label>
              <input id="org-person-reset-password" v-model="resetForm.password" type="password" autocomplete="new-password" placeholder="6-64 位，含字母与数字" />
            </span>
            <span class="o2-searchbar__field">
              <label class="o2-searchbar__label" for="org-person-reset-confirm">确认新密码</label>
              <input id="org-person-reset-confirm" v-model="resetForm.confirm" type="password" autocomplete="new-password" placeholder="再次输入" />
            </span>
            <span class="o2-searchbar__actions">
              <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="personSaving">{{ personSaving ? '保存中…' : '确认重置' }}</button>
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="cancelPasswordReset">取消</button>
            </span>
          </form>
          <p v-if="resetError" class="state error-state" role="alert">{{ resetError }}</p>
          <div v-if="personDeleteOpen" class="o2-searchbar" data-testid="org-person-delete-confirm">
            <span class="o2-searchbar__field">确认删除人员 {{ selectedPersonId }}？（后端软删）</span>
            <span class="o2-searchbar__actions">
              <button type="button" class="o2-btn o2-btn--danger o2-btn--sm" :disabled="personSaving" @click="confirmPersonDelete">确认删除</button>
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="personDeleteOpen = false">取消</button>
            </span>
          </div>
          <p v-if="personActionError" class="state error-state" role="alert">{{ personActionError }}</p>
          <p v-if="personActionMessage" class="filter-hint" role="status">{{ personActionMessage }}</p>
        </section>
      </div>
    </AsyncState>
  </div>
</template>

<script setup lang="ts">
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, defineComponent, h, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { PageHeader, NoticeBar, EmptyState, AsyncState } from '@oa4rust/ui'
import { ADMIN_ONLY_HINT, isForbiddenError } from './adminAccess'
import { textOrDash } from '../utils/display'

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
/** 名册分页（t321）：后端 person/list/filter/{page}/size/{size} 本就是分页端点。 */
const PAGE_SIZE = 20
const page = ref(1)
const expandedIds = ref<Set<string>>(new Set())
const selectedPersonId = ref(String(route.params?.id ?? route.query.person ?? ''))

function asRows(value: unknown): Record<string, unknown>[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Record<string, unknown>[]) : []
}
/**
 * 名册响应 → 行 + 总数。
 *
 * 后端 `person_list_filter_paging`（u2_person.rs:992-1002）返回
 * `{ count, page, size, data }`；`count` 是同一过滤条件下的总数。
 * 没有 count 时返回 null，调用方只能用「本页满 size」的弱判据（如实标注）。
 */
function asPage(value: unknown): { rows: Record<string, unknown>[]; count: number | null } {
  const payload = (value as any)?.data ?? value
  const rows = Array.isArray(payload?.data) ? (payload.data as Record<string, unknown>[]) : Array.isArray(payload) ? (payload as Record<string, unknown>[]) : []
  const count = typeof payload?.count === 'number' ? payload.count : null
  return { rows, count }
}
const treeQuery = useQuery({ queryKey: ['r6', 'org', 'departments'], queryFn: async () => asRows(await orgPersonService.getDepartmentTree()) })
const departments = computed(() => treeQuery.data.value ?? [])
const peopleQuery = useQuery({
  queryKey: computed(() => ['r6', 'org', 'people', appliedKeyword.value, selectedUnitId.value, page.value]),
  enabled: computed(() => !!selectedUnitId.value || !!appliedKeyword.value),
  queryFn: async () => {
    const body: Record<string, unknown> = {}
    if (selectedUnitId.value) body.unitId = selectedUnitId.value
    if (appliedKeyword.value) body.name = appliedKeyword.value
    return asPage(await orgPersonService.searchPeople(body, page.value, PAGE_SIZE))
  },
})
const people = computed(() => peopleQuery.data.value?.rows ?? [])
const peopleTotal = computed(() => peopleQuery.data.value?.count ?? null)
const hasPrevPage = computed(() => page.value > 1)
const hasNextPage = computed(() => {
  const total = peopleTotal.value
  if (total !== null) return page.value * PAGE_SIZE < total
  // 服务端没给总数时的弱判据：本页满 size 就认为可能还有下一页。
  return people.value.length === PAGE_SIZE
})
function prevPage(): void { if (hasPrevPage.value) page.value -= 1 }
function nextPage(): void { if (hasNextPage.value) page.value += 1 }
// 页码越界（删除人员 / 总数缩水后）时回退到最后一页，不显示空列表。
watch(peopleQuery.data, (d) => {
  if (!d || d.rows.length > 0 || page.value <= 1) return
  const last = d.count !== null ? Math.max(1, Math.ceil(d.count / PAGE_SIZE)) : page.value - 1
  if (last < page.value) page.value = last
})
const detailQuery = useQuery({
  queryKey: computed(() => ['r6', 'org', 'person', selectedPersonId.value]),
  enabled: computed(() => !!selectedPersonId.value),
  queryFn: async () => {
    const response: any = await orgPersonService.getPersonDetail(selectedPersonId.value)
    return (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>
  },
})
const personDetail = computed(() => detailQuery.data.value ?? null)
// t196：403 = 无管理员权限，交给 od-admin-required 提示；不再伪装成空列表或原始错误。
const directoryForbidden = computed(() => isForbiddenError(treeQuery.error.value) || isForbiddenError(peopleQuery.error.value))
const loadError = computed(() => {
  if (directoryForbidden.value) return ''
  const e = treeQuery.error.value ?? peopleQuery.error.value
  return e instanceof Error ? e.message : ''
})
function reload(): void { void treeQuery.refetch(); void peopleQuery.refetch() }
function onSearch(): void { page.value = 1; appliedKeyword.value = keyword.value.trim() }
function clearFilters(): void { page.value = 1; selectedUnitId.value = ''; appliedKeyword.value = ''; keyword.value = '' }
// 头像首字 / 副标题：仅做展示派生，不参与业务判定。
function initials(row: Record<string, unknown>): string { const name = String(row.name ?? row.userName ?? row.unique ?? '?').trim(); return name ? name.slice(0, 2) : '?' }
function personMeta(person: Record<string, unknown>): string {
  const parts = [person.unitName ?? person.unit, person.mobile ?? person.cell ?? person.phone, person.email]
    .map((v) => String(v ?? '').trim())
    .filter((v) => v !== '' && v !== '—')
  return parts.join(' · ')
}
// 切部门必须回到第 1 页：否则新部门的第 N 页可能是空的（旧部门的页码被带过来）。
function selectDepartment(dept: Record<string, unknown>): void { selectedUnitId.value = String(dept.id ?? dept.name ?? ''); page.value = 1 }
function selectPerson(person: Record<string, unknown>): void { selectedPersonId.value = String(person.id ?? person.unique ?? '') }
function closeDetail(): void { selectedPersonId.value = '' }
// 新增人员：单位取当前选中部门，成功后刷新名册与部门树（后端 person_create 为管理员端点）。
const createOpen = ref(false)
const creating = ref(false)
const createError = ref('')
const createMessage = ref('')
const createForm = ref({ name: '', mobile: '', email: '' })
function cancelCreate(): void { createOpen.value = false; createError.value = '' }
async function submitCreate(): Promise<void> {
  const name = createForm.value.name.trim()
  createError.value = ''
  createMessage.value = ''
  if (!name) { createError.value = '请输入姓名'; return }
  if (creating.value) return
  creating.value = true
  try {
    await orgPersonService.createPerson({ name, mobile: createForm.value.mobile.trim(), email: createForm.value.email.trim(), unitId: selectedUnitId.value })
    createMessage.value = '已新增 ' + name
    createForm.value = { name: '', mobile: '', email: '' }
    createOpen.value = false
    await peopleQuery.refetch()
    await treeQuery.refetch()
  } catch (e) {
    createError.value = e instanceof Error ? e.message : '新增人员失败'
  } finally {
    creating.value = false
  }
}
// t3：组织管理写操作。全部经 orgPersonService 已注册 control 端点，信封错误在此转为可见提示，不伪造成功。
const deptForm = ref<'' | 'create' | 'rename' | 'delete'>('')
const deptName = ref('')
const deptSaving = ref(false)
const deptError = ref('')
const deptMessage = ref('')
function findUnitName(id: string): string {
  let found = ''
  function walk(rows: Record<string, unknown>[]): void {
    for (const row of rows) {
      if (found) return
      if (String(row.id ?? row.name ?? '') === id) { found = String(row.name ?? ''); return }
      const children = row.children
      if (Array.isArray(children)) walk(children as Record<string, unknown>[])
    }
  }
  walk(departments.value)
  return found
}
/** 选中部门在树里的原始行：用于读 parentId/parent_id，而不是把选中 id 当父部门。 */
function findUnitRow(id: string): Record<string, unknown> | null {
  let found: Record<string, unknown> | null = null
  function walk(rows: Record<string, unknown>[]): void {
    for (const row of rows) {
      if (found) return
      if (String(row.id ?? row.name ?? '') === id) { found = row; return }
      const children = row.children
      if (Array.isArray(children)) walk(children as Record<string, unknown>[])
    }
  }
  walk(departments.value)
  return found
}
const selectedUnitName = computed(() => findUnitName(selectedUnitId.value))
/** 父部门：未选中或选中顶级 → 「顶级」；否则父部门名，查不到回落 parentId 本身（绝不回落选中部门自己的 id）。 */
const deptParentLabel = computed(() => {
  const id = selectedUnitId.value
  if (!id) return '顶级'
  const row = findUnitRow(id)
  const parentId = String(row?.parentId ?? row?.parent_id ?? '')
  if (!parentId) return '顶级'
  return findUnitName(parentId) || parentId
})
function openDeptCreate(): void { deptForm.value = 'create'; deptName.value = ''; deptError.value = ''; deptMessage.value = '' }
function openDeptRename(): void {
  if (!selectedUnitId.value) { deptError.value = '请先在部门树中选中部门'; return }
  deptForm.value = 'rename'; deptName.value = findUnitName(selectedUnitId.value); deptError.value = ''; deptMessage.value = ''
}
function openDeptDelete(): void {
  if (!selectedUnitId.value) { deptError.value = '请先在部门树中选中部门'; return }
  deptForm.value = 'delete'; deptError.value = ''; deptMessage.value = ''
}
function cancelDeptForm(): void { deptForm.value = ''; deptError.value = '' }
async function submitDeptForm(): Promise<void> {
  const name = deptName.value.trim()
  deptError.value = ''
  if (!name) { deptError.value = '请输入部门名称'; return }
  if (deptSaving.value) return
  deptSaving.value = true
  try {
    if (deptForm.value === 'create') {
      const created = await orgPersonService.createUnit({ name, parentId: selectedUnitId.value })
      const envelope = (created ?? {}) as { data?: { id?: unknown }; id?: unknown }
      const newId = String(envelope.data?.id ?? envelope.id ?? '')
      deptMessage.value = '已新增部门 ' + name
      if (newId) selectedUnitId.value = newId
    } else if (deptForm.value === 'rename') {
      await orgPersonService.updateUnit(selectedUnitId.value, { name })
      deptMessage.value = '已重命名部门为 ' + name
    }
    deptForm.value = ''
    await treeQuery.refetch()
  } catch (e) {
    deptError.value = e instanceof Error ? e.message : '部门操作失败'
  } finally {
    deptSaving.value = false
  }
}
async function confirmDeptDelete(): Promise<void> {
  if (!selectedUnitId.value || deptSaving.value) return
  deptError.value = ''
  deptSaving.value = true
  try {
    const removedId = selectedUnitId.value
    const removedName = findUnitName(removedId) || removedId
    await orgPersonService.deleteUnit(removedId)
    deptMessage.value = '已删除部门 ' + removedName
    selectedUnitId.value = ''
    deptForm.value = ''
    await treeQuery.refetch()
  } catch (e) {
    deptError.value = e instanceof Error ? e.message : '删除部门失败'
  } finally {
    deptSaving.value = false
  }
}
const selectedPersonRow = computed<Record<string, unknown> | null>(() => people.value.find((p) => String(p.id ?? p.unique ?? '') === selectedPersonId.value) ?? null)
// t192：登录账号域（auth_person）真值。关联键是组织人员的 person 列（登录 unique_id），未关联为空串。
const loginAccount = ref<Record<string, unknown> | null>(null)
const loginLoading = ref(false)
const loginError = ref('')
const loginLinked = computed(() => String(personDetail.value?.person ?? '').trim())
const loginLocked = computed(() => loginAccount.value?.locked === true)
const orgPersonLocked = computed(() => String(selectedPersonRow.value?.status ?? '').toLowerCase().includes('lock'))
/** 已关联读登录域 locked 真值；未关联才退回组织名册 status（并在文案上说明）。 */
const selectedPersonLocked = computed(() => (loginLinked.value ? loginLocked.value : orgPersonLocked.value))
function accountPayload(response: unknown): Record<string, unknown> | null {
  const envelope = response as { data?: unknown } | null | undefined
  const outer = envelope?.data
  const inner = outer && typeof outer === 'object' && !Array.isArray(outer) && 'data' in (outer as Record<string, unknown>)
    ? (outer as Record<string, unknown>).data
    : outer
  return inner && typeof inner === 'object' && !Array.isArray(inner) ? (inner as Record<string, unknown>) : null
}
async function refreshLoginAccount(): Promise<void> {
  const person = loginLinked.value
  loginError.value = ''
  if (!person) { loginAccount.value = null; return }
  loginLoading.value = true
  try {
    loginAccount.value = accountPayload(await orgPersonService.getLoginAccount(person))
  } catch (e) {
    loginAccount.value = null
    loginError.value = e instanceof Error ? e.message : '登录账号状态读取失败'
  } finally {
    loginLoading.value = false
  }
}
// personDetail 到手 / 切换人员时拉取登录域真值，禁止用 x_org_person.status 冒充登录态。
watch(loginLinked, () => { void refreshLoginAccount() }, { immediate: true })
const personEditOpen = ref(false)
const personDeleteOpen = ref(false)
const personSaving = ref(false)
const personActionError = ref('')
const personActionMessage = ref('')
const personEditForm = ref({ name: '', mobile: '', email: '' })
async function refreshPersonViews(): Promise<void> {
  if (selectedUnitId.value || appliedKeyword.value) await peopleQuery.refetch()
  await detailQuery.refetch()
}
// t204：建立/解除组织人员与登录账号（x_org_person.person ↔ auth_person.unique_id）的关联。
// 候选账号只用于 datalist 提示：加载失败不阻塞表单，手动输入 unique_id 仍可提交。
const linkOpen = ref(false)
const linkAccount = ref('')
const linkBusy = ref(false)
const linkError = ref('')
const linkNotice = ref('')
const linkCandidates = ref<{ uniqueId: string; name: string }[]>([])
const linkCandidateError = ref('')
let linkCandidatesLoaded = false
async function loadLinkCandidates(): Promise<void> {
  if (linkCandidatesLoaded) return
  linkCandidatesLoaded = true
  linkCandidateError.value = ''
  try {
    const rows = asRows(await orgPersonService.listLoginAccounts())
    linkCandidates.value = rows
      .map((row) => ({ uniqueId: String(row.uniqueId ?? row.unique_id ?? row.id ?? ''), name: String(row.name ?? '') }))
      .filter((account) => account.uniqueId !== '')
  } catch (e) {
    // 失败不得静默折叠成「没有候选」：回滚 one-shot 标志并暴露重试入口。
    linkCandidates.value = []
    linkCandidatesLoaded = false
    linkCandidateError.value = e instanceof Error ? e.message : '登录账号候选加载失败'
  }
}
watch(selectedPersonId, (id) => { linkCandidateError.value = ''; if (id) void loadLinkCandidates() }, { immediate: true })
async function submitLink(): Promise<void> {
  const account = linkAccount.value.trim()
  linkError.value = ''
  linkNotice.value = ''
  if (!account) { linkError.value = '请输入登录账号'; return }
  if (!selectedPersonId.value || linkBusy.value) return
  linkBusy.value = true
  try {
    await orgPersonService.updatePerson(selectedPersonId.value, { person: account })
    linkNotice.value = '已关联登录账号 ' + account
    linkAccount.value = ''
    linkOpen.value = false
    await refreshPersonViews()
  } catch (e) {
    linkError.value = e instanceof Error ? e.message : '保存关联失败'
  } finally {
    linkBusy.value = false
  }
}
async function submitUnlink(): Promise<void> {
  if (!selectedPersonId.value || linkBusy.value) return
  linkError.value = ''
  linkNotice.value = ''
  linkBusy.value = true
  try {
    await orgPersonService.updatePerson(selectedPersonId.value, { person: null })
    linkNotice.value = '已解除登录账号关联'
    await refreshPersonViews()
  } catch (e) {
    linkError.value = e instanceof Error ? e.message : '解除关联失败'
    linkOpen.value = true
  } finally {
    linkBusy.value = false
  }
}
function openPersonEdit(): void {
  const row = selectedPersonRow.value ?? {}
  personEditForm.value = { name: String(row.name ?? ''), mobile: String(row.mobile ?? ''), email: String(row.email ?? '') }
  personEditOpen.value = true; personDeleteOpen.value = false; personActionError.value = ''; personActionMessage.value = ''
}
function cancelPersonEdit(): void { personEditOpen.value = false; personActionError.value = '' }
async function submitPersonEdit(): Promise<void> {
  if (!selectedPersonId.value || personSaving.value) return
  personActionError.value = ''
  personSaving.value = true
  try {
    await orgPersonService.updatePerson(selectedPersonId.value, { name: personEditForm.value.name.trim(), mobile: personEditForm.value.mobile.trim(), email: personEditForm.value.email.trim() })
    personActionMessage.value = '人员资料已更新'
    personEditOpen.value = false
    await refreshPersonViews()
  } catch (e) {
    personActionError.value = e instanceof Error ? e.message : '更新人员失败'
  } finally {
    personSaving.value = false
  }
}
async function togglePersonLock(): Promise<void> {
  if (!selectedPersonId.value || personSaving.value) return
  personActionError.value = ''
  personActionMessage.value = ''
  personSaving.value = true
  const person = loginLinked.value
  const targetLocked = !selectedPersonLocked.value
  try {
    if (person) {
      // 登录域为主：失败即抛错，不继续写组织名册、不提示成功。
      await orgPersonService.setLoginAccountLocked(person, targetLocked)
      if (targetLocked) {
        await orgPersonService.lockPerson(selectedPersonId.value, { desc: '管理员在通讯录锁定', lockExpiredTime: '' })
      } else {
        await orgPersonService.unlockPerson(selectedPersonId.value)
      }
      personActionMessage.value = targetLocked ? '已锁定登录账号与组织名册' : '已解锁登录账号与组织名册'
    } else {
      if (targetLocked) {
        await orgPersonService.lockPerson(selectedPersonId.value, { desc: '管理员在通讯录锁定', lockExpiredTime: '' })
      } else {
        await orgPersonService.unlockPerson(selectedPersonId.value)
      }
      personActionMessage.value = '该人员未关联登录账号，仅更新组织名册状态；无法限制登录'
    }
    await refreshPersonViews()
    await refreshLoginAccount()
  } catch (e) {
    personActionError.value = e instanceof Error ? e.message : '锁定状态变更失败'
  } finally {
    personSaving.value = false
  }
}
const resetOpen = ref(false)
const resetForm = ref({ password: '', confirm: '' })
const resetError = ref('')
function openPasswordReset(): void {
  if (!loginLinked.value) return
  resetOpen.value = true
  resetForm.value = { password: '', confirm: '' }
  resetError.value = ''
  personActionError.value = ''
  personActionMessage.value = ''
}
function cancelPasswordReset(): void { resetOpen.value = false; resetError.value = '' }
function passwordRuleError(password: string): string {
  if (password.length < 6 || password.length > 64 || !/[A-Za-z]/.test(password) || !/\d/.test(password)) return '密码需 6-64 位且同时包含字母与数字'
  return ''
}
async function submitPasswordReset(): Promise<void> {
  const person = loginLinked.value
  if (!person || personSaving.value) return
  resetError.value = ''
  const { password, confirm } = resetForm.value
  if (password !== confirm) { resetError.value = '两次输入的密码不一致'; return }
  const rule = passwordRuleError(password)
  if (rule) { resetError.value = rule; return }
  personSaving.value = true
  try {
    await orgPersonService.resetLoginAccountPassword(person, password)
    personActionMessage.value = '密码已重置，可用新密码登录'
    resetOpen.value = false
    resetForm.value = { password: '', confirm: '' }
  } catch (e) {
    resetError.value = e instanceof Error ? e.message : '重置密码失败'
  } finally {
    personSaving.value = false
  }
}
async function confirmPersonDelete(): Promise<void> {
  if (!selectedPersonId.value || personSaving.value) return
  personActionError.value = ''
  personSaving.value = true
  try {
    await orgPersonService.deletePerson(selectedPersonId.value)
    personActionMessage.value = '人员已删除'
    personDeleteOpen.value = false
    selectedPersonId.value = ''
    if (selectedUnitId.value) await peopleQuery.refetch()
    await treeQuery.refetch()
  } catch (e) {
    personActionError.value = e instanceof Error ? e.message : '删除人员失败'
  } finally {
    personSaving.value = false
  }
}
function toggleDept(id: string): void {
  const next = new Set(expandedIds.value)
  if (next.has(id)) next.delete(id); else next.add(id)
  expandedIds.value = next
}
</script>

<style scoped>
/* 布局骨架；行/胶囊/头像/检索条一律消费 o2-design.css 共享原语。 */
.org-master-detail { display: grid; grid-template-columns: minmax(240px, 420px); gap: var(--space-3); align-items: start; }
.org-master-detail.has-selection { grid-template-columns: 260px minmax(280px, 1fr); }
.org-master-detail.has-detail { grid-template-columns: 260px minmax(280px, 1fr); }
.tree-panel { position: sticky; top: var(--space-3); max-height: calc(100vh - 140px); overflow: auto; }
.orgchart-hint { margin: 0 0 var(--space-3); color: var(--ink-muted); font-size: var(--font-size-xs); }
.dept-actions { display: inline-flex; flex-wrap: wrap; gap: var(--space-1); }
.detail-actions { margin-top: var(--space-3); }
.filter-hint { margin: 0 0 var(--space-2); color: var(--ink-secondary); font-size: var(--font-size-xs); }
.dept-list, .person-list { list-style: none; padding: 0; margin: 0; }
.list-panel .o2-panel-head { flex-wrap: wrap; gap: var(--space-2); }
.list-panel .o2-panel-head__meta { margin-right: auto; }
/* t321 名册分页控件 */
.org-person-pager { display: flex; align-items: center; justify-content: flex-end; gap: var(--space-2); margin-top: var(--space-3); }
.org-person-pager__meta { color: var(--ink-muted); font-size: var(--font-size-xs); }

/* 部门树由内联渲染组件生成，scoped 选择器命不中它的节点，必须 :deep 穿透 */
:deep(.dept-row) { display: flex; align-items: center; gap: var(--space-1); min-height: 36px; padding-right: var(--space-2); border-radius: var(--radius-sm); }
:deep(.dept-row:hover) { background: var(--surface-2); }
:deep(.dept-toggle) { display: inline-flex; flex: none; align-items: center; justify-content: center; width: 22px; height: 22px; padding: 0; border: 1px solid var(--hairline); border-radius: var(--radius-sm); background: var(--surface); color: var(--ink-secondary); font-size: 10px; line-height: 1; cursor: pointer; transition: background var(--duration-fast) var(--ease-out), color var(--duration-fast) var(--ease-out), border-color var(--duration-fast) var(--ease-out); }
:deep(.dept-toggle:hover) { background: var(--brand-soft); color: var(--brand); }
:deep(.dept-leaf) { display: inline-flex; flex: none; align-items: center; justify-content: center; width: 22px; color: transparent; font-size: 0; }
:deep(.dept-leaf)::before { content: ''; width: 5px; height: 5px; border-radius: 50%; background: var(--hairline); }
:deep(.dept-children) { margin: 0 0 0 9px; padding: 0 0 0 6px; border-left: 1px dashed var(--hairline); list-style: none; }
:deep(.dept-link) { flex: 1 1 auto; min-width: 0; overflow: hidden; text-align: left; text-overflow: ellipsis; white-space: nowrap; padding: 4px var(--space-2); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--ink); font-size: var(--font-size-sm); cursor: pointer; }
:deep(.dept-link:hover) { color: var(--brand); }
:deep(.dept-link.selected) { background: var(--brand-soft); color: var(--brand); font-weight: var(--font-weight-semibold); }

/* 人员名册 */
.person-row { display: flex; align-items: center; gap: var(--space-2); min-height: 52px; padding: var(--space-2) var(--space-2); border-radius: var(--radius-md); transition: background var(--duration-fast) var(--ease-out); }
.person-row:hover { background: var(--surface-2); }
.person-row.selected { background: var(--brand-soft); }
.person-link { display: block; width: 100%; text-align: left; padding: 0; border: 0; background: transparent; color: var(--ink); font-size: var(--font-size-sm); font-weight: var(--font-weight-semibold); cursor: pointer; }
.person-meta { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink-muted); font-size: var(--font-size-xs); }
.person-arrow { flex: none; color: var(--ink-muted); font-size: 16px; line-height: 1; }

/* 详情抽屉头部 */
.detail-head { display: flex; align-items: center; gap: var(--space-3); margin-bottom: var(--space-4); }
.detail-head h2 { margin: 0; }
.detail-avatar { width: 44px; height: 44px; font-size: var(--font-size-md); }
.detail-sub { margin: 2px 0 0; color: var(--ink-muted); font-size: var(--font-size-xs); }
.detail-note { margin: var(--space-2) 0 0; color: var(--ink-muted); font-size: var(--font-size-xs); }

@media (max-width: 1040px) { .org-master-detail.has-selection, .org-master-detail.has-detail { grid-template-columns: 220px minmax(240px, 1fr); } }
@media (max-width: 720px) { .org-master-detail.has-selection, .org-master-detail.has-detail { grid-template-columns: 1fr; } .tree-panel { position: static; max-height: none; } }
</style>
