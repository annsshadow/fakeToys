<template>
  <div class="page-shell account-management" data-testid="account-management-view">
    <PageHeader title="账号管理" subtitle="账号概览 → 账号列表 → 返回通讯录。读写登录账号，缺失以 — 占位。" />
    <NoticeBar tone="info" text="账号列表来自登录账号（auth_person）；编辑、锁定、解锁、重置密码都直接作用于登录账号，失败时显示系统给出的原因。" />

    <section class="o2-card am-overview" role="region" aria-label="账号概览">
      <div class="o2-panel-head">
        <h2>账号概览</h2>
        <span class="o2-panel-head__meta">只读聚合 · 组织人员名册</span>
      </div>
      <p class="am-source" role="alert">数据源：登录账号（auth_person）。部门归属来自组织名册，登录账号本身不记录部门；请在通讯录查看。缺失字段以 — 占位。</p>
      <p class="am-source" role="note">列表按登录账号唯一标识升序，单页最多返回 100 个账号。</p>
      <form class="o2-searchbar" role="search" @submit.prevent="onSearch">
        <span class="o2-searchbar__field">
          <label class="o2-searchbar__label" for="am-q">搜索账号</label>
          <input id="am-q" v-model="keyword" placeholder="搜索姓名 / 手机 / 邮箱" aria-label="搜索账号" />
        </span>
        <span class="o2-searchbar__actions">
          <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
          <button v-if="appliedKeyword" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="clearKeyword">清除筛选</button>
        </span>
      </form>
    </section>

    <section class="o2-card am-accounts" role="region" aria-label="账号列表">
      <div class="o2-panel-head">
        <h2>账号列表</h2>
        <span class="o2-panel-head__meta">共 {{ filteredAccounts.length }} 个账号</span>
        <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm am-retry" @click="reloadAccounts">重新加载</button>
      </div>
      <form v-if="editing" class="o2-searchbar" data-testid="am-edit" @submit.prevent="submitEdit">
        <span class="o2-searchbar__field">
          <label class="o2-searchbar__label" for="am-edit-name">姓名</label>
          <input id="am-edit-name" v-model="editForm.name" />
        </span>
        <span class="o2-searchbar__field">
          <label class="o2-searchbar__label" for="am-edit-mobile">手机</label>
          <input id="am-edit-mobile" v-model="editForm.mobile" />
        </span>
        <span class="o2-searchbar__field">
          <label class="o2-searchbar__label" for="am-edit-email">邮箱</label>
          <input id="am-edit-email" v-model="editForm.email" />
        </span>
        <span class="o2-searchbar__actions">
          <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="saving">{{ saving ? '保存中…' : '保存' }}</button>
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="cancelEdit">取消</button>
        </span>
      </form>
      <form v-if="resetKey" class="o2-searchbar" data-testid="am-reset" @submit.prevent="submitReset">
        <span class="o2-searchbar__field">
          <label class="o2-searchbar__label" for="am-reset-password">新密码</label>
          <input id="am-reset-password" v-model="resetPwd" type="password" autocomplete="new-password" />
        </span>
        <span class="o2-searchbar__field">
          <label class="o2-searchbar__label" for="am-reset-confirm">确认新密码</label>
          <input id="am-reset-confirm" v-model="resetConfirm" type="password" autocomplete="new-password" />
        </span>
        <span class="o2-searchbar__actions">
          <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="saving">{{ saving ? '重置中…' : '确认重置' }}</button>
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="cancelReset">取消</button>
        </span>
      </form>
      <p v-if="actionError" class="am-action" role="alert">{{ actionError }}</p>
      <p v-if="actionMessage" class="am-action" role="status">{{ actionMessage }}</p>
      <div v-if="accounts.length > 0 && !accountsQuery.isLoading.value" class="o2-table-head am-table-head" aria-hidden="true">
        <span>姓名</span><span>手机</span><span>邮箱</span><span>部门</span><span>状态</span><span>操作</span>
      </div>
      <p v-if="accounts.length > 0" class="am-source" data-testid="am-paging-note" role="note">
        已从服务端加载 {{ accounts.length }} 个账号<template v-if="serverTotal !== null">（共 {{ serverTotal }} 个）</template>，按登录账号唯一标识升序。
      </p>
      <AsyncState :loading="accountsQuery.isLoading.value" :error="accountsLoadError" @retry="reloadAccounts">
        <div v-if="accountsForbidden" data-testid="am-admin-required">
          <EmptyState title="需要管理员权限" :description="ADMIN_ONLY_HINT" />
        </div>
        <EmptyState v-else-if="accounts.length === 0" title="暂无账号数据" description="数据源：登录账号（auth_person）" />
        <ul v-else class="am-list o2-table-wrap" data-testid="am-list">
          <li v-for="row in pagedAccounts" :key="accountKey(row)" class="o2-table-row">
            <div class="o2-row-lead">
              <span class="o2-avatar" aria-hidden="true">{{ initials(row) }}</span>
              <span class="o2-cell-strong">{{ String(row.name ?? '—') }}</span>
            </div>
            <span class="o2-cell"><span class="o2-cell-key">手机</span>{{ String(row.mobile ?? '—') }}</span>
            <span class="o2-cell"><span class="o2-cell-key">邮箱</span>{{ String(row.email ?? '—') }}</span>
            <span class="o2-cell" :data-unit="String(row.unitId ?? '')"><span class="o2-cell-key">部门</span>{{ unitLabel(row) }}</span>
            <span class="o2-cell" data-testid="am-status" :data-locked="row.locked === true"><span class="o2-cell-key">状态</span>{{ isLocked(row) ? '已锁定' : '启用' }}</span>
            <span class="o2-cell o2-cell-actions">
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="startEdit(row)">编辑</button>
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="toggleLock(row)">{{ isLocked(row) ? '解锁' : '锁定' }}</button>
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="openReset(row)">重置密码</button>
            </span>
          </li>
        </ul>
        <p v-if="loadMoreError" class="am-action" role="alert">{{ loadMoreError }}</p>
        <div v-if="hasMore" class="am-more">
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" data-testid="am-load-more" :disabled="loadingMore" @click="loadMore">
            {{ loadingMore ? '加载中…' : '加载更多' }}
          </button>
        </div>
        <Pagination :page="page" :page-size="pageSize" :total="filteredAccounts.length" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
      </AsyncState>
    </section>

    <section class="o2-card am-back" role="region" aria-label="返回通讯录">
      <h2>返回通讯录</h2>
      <p>完整组织与人员信息请在通讯录查看。</p>
      <router-link class="o2-cta-link" to="/org/directory">返回通讯录 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
    </section>
  </div>
</template>

<script setup lang="ts">
import { PageHeader, NoticeBar, EmptyState, AsyncState, Pagination } from '@oa4rust/ui'
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'
import { ADMIN_ONLY_HINT, isForbiddenError } from './adminAccess'
type Row = Record<string, unknown>
function asRows(value: unknown): Row[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Row[]) : []
}
function accountKey(row: Row): string { return String(row.id ?? row.uniqueId ?? row.name ?? '—') }
// 头像首字：取姓名前两字，无姓名时退回账号键首字；只做展示，不参与业务判断。
function initials(row: Row): string { const name = String(row.name ?? row.unique ?? '?').trim(); return name ? name.slice(0, 2) : '?' }
/** 登录账号单页上限（后端 count.clamp(1,100)）：与列表提示文案同源。 */
const ACCOUNTS_PAGE_SIZE = 100
/** 服务端信封里的总数：control 的 page_result 带 count；取不到就回 null（不猜）。 */
function envelopeCount(value: unknown): number | null {
  const v = value as any
  const n = v?.count ?? v?.data?.count ?? v?.total ?? v?.data?.total
  return typeof n === 'number' && Number.isFinite(n) ? n : null
}
const accountsQuery = useQuery({
  queryKey: ['r41', 'org', 'accounts'],
  queryFn: async () => {
    const response = await orgPersonService.listLoginAccounts()
    return { rows: asRows(response), total: envelopeCount(response) }
  },
})
/** 首屏（第一页）行。 */
const loadedAccounts = computed<Row[]>(() => accountsQuery.data.value?.rows ?? [])
/** 服务端声明的账号总数。 */
const serverTotal = computed<number | null>(() => accountsQuery.data.value?.total ?? null)
// 追加页：keyset 游标（上一页末行的 unique_id）取回的后续行。
const extraAccounts = ref<Row[]>([])
const loadingMore = ref(false)
const loadMoreError = ref('')
/** 最近一次追加页的行数：没有总数时用它判断「是否可能还有下一页」。 */
const lastExtraPageSize = ref(0)
/** 按账号键去重合并：游标分页的理论边界（并发写）也不能让同一个人出现两次。 */
function mergeAccounts(...lists: Row[][]): Row[] {
  const seen = new Set<string>()
  const out: Row[] = []
  for (const row of lists.flat()) {
    const key = accountKey(row)
    if (seen.has(key)) continue
    seen.add(key)
    out.push(row)
  }
  return out
}
const accounts = computed(() => mergeAccounts(loadedAccounts.value, extraAccounts.value))
/**
 * 是否还有下一页：
 * - 有服务端总数：已加载数 < 总数；
 * - 没有总数：最近一页满页（100）就意味着可能还有（宁可多给一个按钮，也不静默截断）。
 */
const hasMore = computed(() => {
  if (loadedAccounts.value.length === 0) return false
  if (serverTotal.value !== null) return accounts.value.length < serverTotal.value
  const lastPage = extraAccounts.value.length > 0 ? lastExtraPageSize.value : loadedAccounts.value.length
  return lastPage >= ACCOUNTS_PAGE_SIZE
})
async function loadMore(): Promise<void> {
  if (loadingMore.value || !hasMore.value) return
  const last = accounts.value[accounts.value.length - 1]
  const cursor = String(last?.unique_id ?? last?.uniqueId ?? last?.id ?? '')
  if (!cursor) { loadMoreError.value = '缺少分页游标，无法继续加载'; return }
  loadingMore.value = true
  loadMoreError.value = ''
  try {
    const response = await orgPersonService.listLoginAccountsAfter(cursor, ACCOUNTS_PAGE_SIZE)
    const rows = asRows(response)
    extraAccounts.value = mergeAccounts(extraAccounts.value, rows)
    lastExtraPageSize.value = rows.length
  } catch (e) {
    loadMoreError.value = e instanceof Error ? e.message : '加载更多失败'
  } finally {
    loadingMore.value = false
  }
}
// t196：403 是「无管理员权限」，不是空列表也不是可重试故障；提示交给 am-admin-required 空态。
const accountsForbidden = computed(() => isForbiddenError(accountsQuery.error.value))
const accountsLoadError = computed(() => {
  if (accountsForbidden.value) return ''
  const e = accountsQuery.error.value
  return e instanceof Error ? e.message : ''
})
function reloadAccounts(): void { extraAccounts.value = []; lastExtraPageSize.value = 0; loadMoreError.value = ''; void accountsQuery.refetch() }
// t37：单位名映射。部门列显示单位名称，映射缺失或加载失败时回退 unitId，绝不空白。
const unitQuery = useQuery({ queryKey: ['r41', 'org', 'units'], queryFn: async () => asRows(await orgPersonService.getDepartmentTree()) })
const unitNames = computed<Map<string, string>>(() => {
  const map = new Map<string, string>()
  function walk(rows: Row[]): void {
    for (const row of rows) {
      const id = String(row.id ?? row.unitId ?? ''); const name = String(row.name ?? row.unitName ?? '')
      if (id && name) map.set(id, name)
      const children = (row as any)?.children
      if (Array.isArray(children)) walk(children as Row[])
    }
  }
  walk(unitQuery.data.value ?? [])
  return map
})
watch(() => unitQuery.error.value, (e) => {
  if (e) console.warn('[AccountManagementView] 单位名列表加载失败，部门列回退显示 unitId：', e)
})
function unitLabel(row: Row): string { const id = String(row.unitId ?? ''); return id ? unitNames.value.get(id) ?? id : '—' }
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
const keyword = ref('')
const appliedKeyword = ref('')
const page = ref(1)
const pageSize = ref(20)
function onSearch(): void { appliedKeyword.value = keyword.value.trim(); page.value = 1 }
function clearKeyword(): void { keyword.value = ''; appliedKeyword.value = ''; page.value = 1 }
const filteredAccounts = computed(() => {
  const q = appliedKeyword.value.toLowerCase()
  if (!q) return accounts.value
  return accounts.value.filter((row) => [row.name, row.mobile, row.email].some((v) => String(v ?? '').toLowerCase().includes(q)))
})
const pagedAccounts = computed(() => filteredAccounts.value.slice((page.value - 1) * pageSize.value, page.value * pageSize.value))
// t184：账号写操作（编辑 / 锁定 / 解锁 / 重置密码）全部作用于登录账号（auth_person）。
// 锁定态只读服务端 locked 真值，不再用前端 Set 自己记账（刷新即丢，且与登录脱节）。
const editingKey = ref('')
const editForm = ref({ name: '', mobile: '', email: '' })
const saving = ref(false)
const actionError = ref('')
const actionMessage = ref('')
const resetKey = ref('')
const resetPwd = ref('')
const resetConfirm = ref('')
const editing = computed(() => !!editingKey.value)
function isLocked(row: Row): boolean { return row.locked === true }
function startEdit(row: Row): void {
  editingKey.value = accountKey(row)
  editForm.value = { name: String(row.name ?? ''), mobile: String(row.mobile ?? ''), email: String(row.email ?? '') }
  actionError.value = ''; actionMessage.value = ''
}
function cancelEdit(): void { editingKey.value = ''; actionError.value = '' }
async function submitEdit(): Promise<void> {
  if (!editingKey.value || saving.value) return
  actionError.value = ''
  saving.value = true
  try {
    await orgPersonService.updateLoginAccount(editingKey.value, { name: editForm.value.name.trim(), mobile: editForm.value.mobile.trim(), email: editForm.value.email.trim() })
    actionMessage.value = '账号资料已更新'
    editingKey.value = ''
    reloadAccounts()
  } catch (e) {
    actionError.value = e instanceof Error ? e.message : '更新账号失败'
  } finally {
    saving.value = false
  }
}
async function toggleLock(row: Row): Promise<void> {
  const key = accountKey(row)
  const next = !isLocked(row)
  if (saving.value) return
  actionError.value = ''
  saving.value = true
  try {
    await orgPersonService.setLoginAccountLocked(key, next)
    actionMessage.value = next ? '已锁定账号' : '已解锁账号'
    reloadAccounts()
  } catch (e) {
    actionError.value = e instanceof Error ? e.message : '锁定状态变更失败'
  } finally {
    saving.value = false
  }
}
function openReset(row: Row): void {
  resetKey.value = accountKey(row)
  resetPwd.value = ''
  resetConfirm.value = ''
  actionError.value = ''
  actionMessage.value = ''
}
function cancelReset(): void { resetKey.value = ''; resetPwd.value = ''; resetConfirm.value = '' }
/** 与后端一致：6-64 位且同时包含字母与数字。 */
function passwordInvalid(value: string): string {
  if (value.length < 6 || value.length > 64 || !/[A-Za-z]/.test(value) || !/\d/.test(value)) return '密码需 6-64 位且同时包含字母与数字'
  return ''
}
async function submitReset(): Promise<void> {
  const key = resetKey.value
  if (!key || saving.value) return
  actionError.value = ''
  if (resetPwd.value !== resetConfirm.value) { actionError.value = '两次输入的密码不一致'; return }
  const invalid = passwordInvalid(resetPwd.value)
  if (invalid) { actionError.value = invalid; return }
  saving.value = true
  try {
    await orgPersonService.resetLoginAccountPassword(key, resetPwd.value)
    actionMessage.value = '密码已重置，可用新密码登录'
    cancelReset()
  } catch (e) {
    actionError.value = e instanceof Error ? e.message : '重置密码失败'
  } finally {
    saving.value = false
  }
}
const totalPages = computed(() => Math.max(1, Math.ceil(filteredAccounts.value.length / pageSize.value)))
watch(totalPages, (n) => { if (page.value > n) page.value = n })
</script>

<style scoped>
/* 只保留本页布局胶水；表格行/单元格/检索条/头像一律消费 o2-design.css 的共享原语。 */
.account-management { max-width: 1180px; margin: 0 auto; }
.am-overview, .am-accounts, .am-back { margin-bottom: var(--space-3); }
.am-source { margin: 0 0 var(--space-3); color: var(--ink-muted); font-size: var(--font-size-xs); }
.am-list { list-style: none; padding: 0; margin: 0; border-top: 0; border-radius: 0 0 var(--radius-md) var(--radius-md); }
.am-table-head { margin-top: var(--space-2); }
.am-action { margin: 0 0 var(--space-2); color: var(--ink-muted); font-size: var(--font-size-xs); }
@media (min-width: 721px) {
  .am-table-head, .am-list .o2-table-row { grid-template-columns: minmax(0, 1.4fr) repeat(4, minmax(0, 1fr)) minmax(0, 1.3fr); }
}
</style>
