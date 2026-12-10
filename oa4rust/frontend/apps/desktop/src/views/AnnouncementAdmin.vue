<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="page-shell announcement-page">
    <PageHeader
      title="公告管理"
      eyebrow="系统管理 · 管理员"
      subtitle="发布、编辑与删除面向 H5 首页公告区的公告。所有写操作真实调用后端，删除前二次确认。"
    >
      <template #notice>
        <NoticeBar tone="warn" text="公告对所有 H5 用户可见；删除为软删，列表立即不再展示。" />
      </template>
    </PageHeader>

    <section class="o2-card announcement-compose" aria-label="新建公告">
      <h2>新建公告</h2>
      <form class="announcement-form" @submit.prevent="submitCreate">
        <label class="announcement-field">
          <span>标题 <em aria-hidden="true">*</em></span>
          <input
            id="ann-title"
            v-model="form.title"
            maxlength="200"
            placeholder="公告标题"
            :aria-invalid="Boolean(formError)"
            aria-describedby="ann-form-error"
          />
        </label>
        <label class="announcement-field">
          <span>正文</span>
          <textarea id="ann-content" v-model="form.content" rows="4" placeholder="公告正文（可选）" />
        </label>
        <p v-if="formError" id="ann-form-error" class="announcement-error" role="alert">{{ formError }}</p>
        <button type="submit" class="announcement-btn" :disabled="creating">
          {{ creating ? '发布中…' : '发布公告' }}
        </button>
      </form>
    </section>

    <section v-if="editingId" class="o2-card announcement-edit" data-testid="announcement-edit" aria-label="编辑公告">
      <h2>编辑公告</h2>
      <form class="announcement-form" @submit.prevent="submitEdit">
        <label class="announcement-field">
          <span>标题 <em aria-hidden="true">*</em></span>
          <input id="ann-edit-title" v-model="editForm.title" maxlength="200" placeholder="公告标题" />
        </label>
        <label class="announcement-field">
          <span>正文</span>
          <textarea id="ann-edit-content" v-model="editForm.content" rows="4" placeholder="公告正文（可选）" />
        </label>
        <p v-if="editError" class="announcement-error" data-testid="announcement-edit-error" role="alert">{{ editError }}</p>
        <div class="announcement-edit__actions">
          <button type="submit" class="announcement-btn" :disabled="saving">{{ saving ? '保存中…' : '保存修改' }}</button>
          <button type="button" class="announcement-btn announcement-btn--ghost" @click="cancelEdit">取消编辑</button>
        </div>
      </form>
    </section>

    <section class="o2-card announcement-list" aria-label="公告列表">
      <div class="announcement-list__head">
        <h2>公告列表</h2>
        <button type="button" class="announcement-btn announcement-btn--ghost" :disabled="loading" @click="load">刷新</button>
      </div>
      <AsyncState :loading="loading" :error="loadError" @retry="load">
        <EmptyState
          v-if="!rows.length"
          title="暂无公告"
          description="发布第一条公告后，H5 首页公告区会立即展示。"
        />
        <ul v-else class="announcement-rows">
          <li v-for="row in rows" :key="row.id" class="announcement-row" data-testid="announcement-row">
            <div class="announcement-row__body">
              <strong class="announcement-row__title">{{ row.title || '未命名公告' }}</strong>
              <p v-if="row.content" class="announcement-row__content">{{ row.content }}</p>
              <small class="announcement-row__meta">
                发布人：{{ row.creator || '—' }} · {{ formatBusinessDateTime(row.create_time) }}
              </small>
            </div>
            <div class="announcement-row__actions">
              <button type="button" class="announcement-btn announcement-btn--ghost" @click="startEdit(row)">编辑</button>
              <button type="button" class="announcement-btn announcement-btn--danger" @click="askDelete(row)">删除</button>
            </div>
          </li>
        </ul>
      </AsyncState>
      <p v-if="writeError" class="announcement-error" data-testid="announcement-write-error" role="alert">{{ writeError }}</p>
    </section>

    <div v-if="pendingDelete" class="announcement-confirm" data-testid="announcement-confirm" role="dialog" aria-modal="true" aria-label="确认删除公告">
      <div class="announcement-confirm__panel o2-card">
        <p>确认删除公告「{{ pendingDelete.title || '未命名公告' }}」？删除后 H5 首页不再展示。</p>
        <div class="announcement-confirm__actions">
          <button type="button" class="announcement-btn announcement-btn--ghost" @click="pendingDelete = null">取消</button>
          <button type="button" class="announcement-btn announcement-btn--danger" :disabled="deleting" @click="confirmDelete">确认删除</button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { api } from '@oa4rust/sdk'
import { AsyncState, EmptyState, NoticeBar, PageHeader } from '@oa4rust/ui'
import { onMounted, reactive, ref } from 'vue'
import { formatBusinessDateTime } from '../utils/date'
import { toast } from '../utils/toast'

type AnnouncementRow = { id: string; title?: string | null; content?: string | null; creator?: string | null; create_time?: string | null }

const rows = ref<AnnouncementRow[]>([])
const loading = ref(false)
const loadError = ref('')
const form = reactive({ title: '', content: '' })
const formError = ref('')
const creating = ref(false)
const writeError = ref('')
const pendingDelete = ref<AnnouncementRow | null>(null)
const deleting = ref(false)
const editingId = ref<string | null>(null)
const editForm = reactive({ title: '', content: '' })
const editError = ref('')
const saving = ref(false)

function errorText(e: unknown, fallback: string): string {
  const message = (e as { message?: unknown } | null)?.message
  return typeof message === 'string' && message ? message : fallback
}

async function load(): Promise<void> {
  loading.value = true
  loadError.value = ''
  try {
    const response = await api.get('/ai/assemble/control/ann/list')
    rows.value = Array.isArray(response.data) ? (response.data as AnnouncementRow[]) : []
  } catch (e) {
    loadError.value = errorText(e, '公告列表加载失败')
  } finally {
    loading.value = false
  }
}

async function submitCreate(): Promise<void> {
  formError.value = ''
  writeError.value = ''
  const title = form.title.trim()
  if (!title) {
    formError.value = '标题不能为空'
    return
  }
  creating.value = true
  try {
    await api.post('/ai/assemble/control/ann/create', { title, content: form.content.trim() })
    form.title = ''
    form.content = ''
    await load()
    toast.success('公告已发布')
  } catch (e) {
    formError.value = errorText(e, '发布失败')
  } finally {
    creating.value = false
  }
}

function askDelete(row: AnnouncementRow): void {
  writeError.value = ''
  pendingDelete.value = row
}

async function confirmDelete(): Promise<void> {
  const target = pendingDelete.value
  if (!target) return
  deleting.value = true
  try {
    await api.post('/ai/assemble/control/ann/delete/' + encodeURIComponent(target.id))
    pendingDelete.value = null
    await load()
    toast.success('公告已删除')
  } catch (e) {
    writeError.value = errorText(e, '删除失败')
  } finally {
    deleting.value = false
  }
}

function startEdit(row: AnnouncementRow): void {
  editingId.value = row.id
  editForm.title = row.title ?? ''
  editForm.content = row.content ?? ''
  editError.value = ''
}

function cancelEdit(): void {
  editingId.value = null
  editForm.title = ''
  editForm.content = ''
  editError.value = ''
}

async function submitEdit(): Promise<void> {
  editError.value = ''
  const id = editingId.value
  if (!id) return
  const title = editForm.title.trim()
  if (!title) {
    editError.value = '标题不能为空'
    return
  }
  saving.value = true
  try {
    await api.post('/ai/assemble/control/ann/update', { id, title, content: editForm.content.trim() })
    toast.success('公告已更新')
    cancelEdit()
    await load()
  } catch (e) {
    editError.value = errorText(e, '保存失败')
  } finally {
    saving.value = false
  }
}

onMounted(() => {
  void load()
})
</script>

<style scoped>
.announcement-page { display: grid; gap: 16px; }
.announcement-form { display: grid; gap: 12px; max-width: 640px; }
.announcement-field { display: grid; gap: 6px; font-size: 14px; }
.announcement-field input,
.announcement-field textarea { padding: 8px 10px; border: 1px solid var(--o2-border, #d4d4d8); border-radius: 8px; font: inherit; }
.announcement-error { color: var(--o2-danger, #b91c1c); font-size: 13px; margin: 8px 0 0; }
.announcement-btn { padding: 7px 14px; border-radius: 8px; border: 1px solid transparent; background: var(--o2-primary, #2563eb); color: #fff; cursor: pointer; }
.announcement-btn:disabled { opacity: 0.6; cursor: not-allowed; }
.announcement-btn--ghost { background: transparent; color: inherit; border-color: var(--o2-border, #d4d4d8); }
.announcement-btn--danger { background: var(--o2-danger, #b91c1c); }
.announcement-list__head { display: flex; align-items: center; justify-content: space-between; }
.announcement-rows { list-style: none; margin: 0; padding: 0; display: grid; gap: 10px; }
.announcement-row { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; padding: 10px 12px; border: 1px solid var(--o2-border, #e4e4e7); border-radius: 10px; }
.announcement-row__body { display: grid; gap: 4px; }
.announcement-row__title { font-size: 15px; }
.announcement-row__content { margin: 0; color: var(--o2-text-secondary, #52525b); font-size: 13px; }
.announcement-row__meta { color: var(--o2-text-tertiary, #71717a); }
.announcement-row__actions { display: flex; gap: 8px; }
.announcement-edit__actions { display: flex; gap: 10px; }
.announcement-confirm { position: fixed; inset: 0; display: grid; place-items: center; background: rgba(0, 0, 0, 0.35); z-index: 60; }
.announcement-confirm__panel { max-width: 420px; padding: 18px; display: grid; gap: 14px; }
.announcement-confirm__actions { display: flex; justify-content: flex-end; gap: 10px; }
</style>
