<script setup lang="ts">
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'
import { useRoute } from 'vue-router'

/**
 * P3-02：/app/org/person/:id 专属人员详情深链。
 * id 域一致：route.params.id（人员 id）按名直传 getPersonDetail，
 * 不做任何伪造映射；数据只走人员门面，四态真实不造假成功。
 */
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
const loadError = computed(() => {
  const e = detailQuery.error.value
  return e instanceof Error ? e.message : ''
})
const isLoading = computed(() => detailQuery.isLoading.value)
const isEmpty = computed(() => !isLoading.value && !loadError.value &&
  Object.keys(detail.value).length === 0)

function reload(): void { void detailQuery.refetch() }

function listText(value: unknown): string {
  return Array.isArray(value) && value.length > 0 ? value.map(String).join('、') : '—'
}
</script>

<template>
  <div class="person-detail ai-page" data-testid="person-detail-view">
    <header class="detail-hero ai-panel glass-card">
      <div>
        <h1>人员详情</h1>
        <p>基本信息 / 身份与角色 / 返回通讯录</p>
      </div>
    </header>

    <div v-if="loadError" class="state error-state" role="alert">
      {{ loadError }}
      <button type="button" class="btn-sm" @click="reload">重试</button>
    </div>

    <p v-else-if="isLoading" class="state" role="status">加载中...</p>

    <p v-else-if="isEmpty" class="state" role="status">暂无人员信息（—）</p>

    <div v-else class="person-detail-body">
      <section class="glass-card basic-section" role="region" aria-label="基本信息">
        <h2>基本信息</h2>
        <dl class="kv">
          <dt>姓名</dt><dd>{{ String(detail.name ?? detail.userName ?? '—') }}</dd>
          <dt>账号</dt><dd>{{ String(detail.credential ?? detail.id ?? '—') }}</dd>
          <dt>部门</dt><dd>{{ String(detail.unitName ?? detail.unit ?? '—') }}</dd>
          <dt>手机号</dt><dd>{{ String(detail.cell ?? detail.phone ?? '—') }}</dd>
          <dt>邮箱</dt><dd>{{ String(detail.email ?? '—') }}</dd>
        </dl>
      </section>

      <section class="glass-card identity-section" role="region" aria-label="身份与角色">
        <h2>身份与角色</h2>
        <dl class="kv">
          <dt>身份</dt><dd>{{ listText(detail.identityList) }}</dd>
          <dt>角色</dt><dd>{{ listText(detail.roleList) }}</dd>
          <dt>所属组织</dt><dd>{{ listText(detail.unitList) }}</dd>
        </dl>
      </section>

      <section class="glass-card back-section" role="region" aria-label="返回通讯录">
        <h2>返回通讯录</h2>
        <button type="button" class="btn-sm" @click="reload">刷新</button>
        <router-link class="btn-sm" to="/app/org/directory">返回通讯录</router-link>
      </section>
    </div>
  </div>
</template>

<style scoped>
.person-detail { padding: var(--space-5); max-width: 1180px; margin: 0 auto; }
.detail-hero { padding: var(--space-4); margin-bottom: var(--space-5); border-radius: var(--radius-lg); background: var(--surface); border: 1px solid var(--border-subtle); box-shadow: var(--shadow-elev-1); }
.detail-hero h1 { font-size: 1.6rem; margin: 0 0 var(--space-2); color: var(--text-primary); }
.detail-hero p { color: var(--text-muted); margin: 0; }
.state { padding: var(--space-3); color: var(--text-muted); }
.error-state { color: var(--danger); }
.btn-sm { padding: var(--space-2) var(--space-3); border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-elevated); color: var(--text-primary); cursor: pointer; text-decoration: none; display: inline-block; }
.person-detail-body { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--space-4); }
.person-detail-body .glass-card { padding: var(--space-4); border-radius: var(--radius-lg); background: var(--surface); border: 1px solid var(--border-subtle); box-shadow: var(--shadow-elev-1); }
.person-detail-body .glass-card h2 { font-size: 1.05rem; margin: 0 0 var(--space-3); color: var(--text-primary); }
.kv { display: grid; grid-template-columns: 84px minmax(0, 1fr); gap: var(--space-2) var(--space-3); }
.kv dt { color: var(--text-muted); }
.kv dd { margin: 0; color: var(--text-primary); }
@media (max-width: 860px) {
  .person-detail { padding: var(--space-3); }
  .person-detail-body { grid-template-columns: 1fr; }
}
</style>
