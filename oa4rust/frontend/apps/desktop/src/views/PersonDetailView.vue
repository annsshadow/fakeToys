<script setup lang="ts">
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { textOrDash } from '../utils/display'
import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { PageHeader, NoticeBar, EmptyState, AsyncState } from '@oa4rust/ui'
const route = useRoute()
const personId = computed(() => String(route.params.id ?? ''))
const detailQuery = useQuery({
  queryKey: computed(() => ['r25', 'org', 'person', personId.value]),
  enabled: computed(() => !!personId.value),
  queryFn: async () => {
    const response: any = await orgPersonService.getPersonDetail(personId.value)
    return (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>
  },
})
const detail = computed<Record<string, unknown>>(() => detailQuery.data.value ?? {})
const loadError = computed(() => { const e = detailQuery.error.value; return e instanceof Error ? e.message : '' })
const isLoading = computed(() => detailQuery.isLoading.value)
const isEmpty = computed(() => !isLoading.value && !loadError.value && Object.keys(detail.value).length === 0)
function reload(): void { void detailQuery.refetch() }
function listText(value: unknown): string { return Array.isArray(value) && value.length > 0 ? value.map(String).join('、') : '—' }
</script>
<template>
  <div class="person-detail page-shell" data-testid="person-detail-view">
    <PageHeader title="人员详情" subtitle="基本信息 / 身份与角色 / 返回通讯录" />
    <NoticeBar tone="info" text="字段按人员详情端点真实投影显示，缺失以 — 占位。" />
    <div v-if="loadError" class="state error-state" role="alert">
      {{ loadError }}
      <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="reload">重试</button>
    </div>
    <p v-else-if="isLoading" class="state" role="status">加载中...</p>
    <p v-else-if="isEmpty" class="state" role="status">暂无人员信息（—）</p>
    <div v-else class="person-detail-body">
        <section class="o2-card basic-section" role="region" aria-label="基本信息">
          <h2>基本信息</h2>
          <dl class="kv o2-kv">
            <dt>姓名</dt><dd>{{ textOrDash(detail.name ?? detail.userName) }}</dd>
            <dt>账号</dt><dd>{{ textOrDash(detail.person ?? detail.credential) }}</dd>
            <dt>部门</dt><dd>{{ textOrDash(detail.unitName ?? detail.unit) }}</dd>
            <dt>手机号</dt><dd>{{ textOrDash(detail.cell ?? detail.phone) }}</dd>
            <dt>邮箱</dt><dd>{{ textOrDash(detail.email) }}</dd>
          </dl>
          <p v-if="textOrDash(detail.person ?? detail.credential) === '—'" class="detail-note" role="note" data-testid="person-account-note">组织人员未关联登录账号；账号由账号体系单独维护。</p>
        </section>
        <section class="o2-card identity-section" role="region" aria-label="身份与角色">
          <h2>身份与角色</h2>
          <dl class="kv o2-kv">
            <dt>身份</dt><dd>{{ listText(detail.identityList) }}</dd>
            <dt>角色</dt><dd>{{ listText(detail.roleList) }}</dd>
            <dt>所属组织</dt><dd>{{ listText(detail.unitList) }}</dd>
          </dl>
        </section>
        <section class="o2-card back-section" role="region" aria-label="返回通讯录">
          <h2>返回通讯录</h2>
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="reload">刷新</button>
          <router-link class="o2-btn o2-btn--primary o2-btn--sm" to="/org/directory">返回通讯录 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
        </section>
      </div>
  </div>
</template>
<style scoped>
.person-detail { padding: var(--space-5); max-width: 1180px; margin: 0 auto; }
.person-detail-body { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--space-4); }
.person-detail-body .o2-card { padding: var(--space-4); }
.person-detail-body .o2-card h2 { font-size: 1.05rem; margin: 0 0 var(--space-3); }
.kv { display: grid; grid-template-columns: 84px minmax(0, 1fr); gap: var(--space-2) var(--space-3); }
.kv dt { color: var(--ink-muted); }
.kv dd { margin: 0; }
.detail-note { margin: var(--space-2) 0 0; color: var(--ink-muted); font-size: var(--font-size-xs); }
@media (max-width: 860px) { .person-detail-body { grid-template-columns: 1fr; } }
</style>
