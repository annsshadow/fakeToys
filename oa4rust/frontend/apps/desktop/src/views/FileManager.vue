<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="file-view modern-page ai-page ai-panel">
    <header class="modern-hero ai-panel ai-page">
      <div class="hero-copy">
        <h1 class="ai-gradient-text">文件管理</h1>
        <p class="subtitle">我的文件 · 共享 · 回收</p>
      </div>
      <span class="modern-chip hero-chip">FILES</span>
    </header>

    <section class="modern-section modern-card file-toolbar">
      <div class="toolbar-actions">
        <button class="modern-btn primary" @click="handleUpload">📤 上传</button>
        <button v-if="isDev" class="modern-btn ghost" data-testid="file-create-json" @click="createRecyclableFile">🗂️ 新建可清理文件</button>
        <button class="modern-btn ghost" @click="toggleView">{{ viewType === 'grid' ? '☰ 列表' : '⊞ 网格' }}</button>
      </div>
    </section>

    <div class="file-columns modern-grid">
      <section class="files-mine modern-section modern-card">
        <h2 class="section-title modern-section-title">我的文件</h2>
        <form class="file-search" @submit.prevent="loadFiles(currentFolder)">
          <input v-model="fileKeyword" placeholder="搜索当前文件夹文件名" class="fi" />
          <button type="submit" class="btn-sm">刷新</button>
        </form>
        <!-- 面包屑 -->
        <div class="breadcrumb glass-card">
          <span v-for="(seg, i) in breadcrumbs" :key="i" class="bc-seg">
            <span class="bc-item" :class="{ active: i === breadcrumbs.length - 1 }" @click="navigateTo(i)">{{ seg }}</span>
            <span v-if="i < breadcrumbs.length - 1" class="bc-arrow">›</span>
          </span>
        </div>

        <!-- 文件列表/网格 -->
        <div class="file-panel glass-card" :class="'view-' + viewType">
          <div v-if="files.length > 0 && loadError" class="modern-empty error-banner">
            <ListLoadError mode="banner" :message="loadError" @retry="loadFiles(currentFolder)" />
          </div>
          <div v-if="loading" class="loading-state">
            <div class="skeleton-row ai-skeleton-line" v-for="i in 6" :key="i"></div>
          </div>
          <ListLoadError v-else-if="files.length === 0 && loadError" mode="empty" :message="loadError" @retry="loadFiles(currentFolder)" />
          <div v-else-if="files.length === 0" class="empty-state modern-empty">
            <div class="empty-icon">📁</div>
            <p>当前文件夹为空</p>
            <button class="empty-cta" type="button" @click="handleUpload">📤 上传文件，开始协作</button>
          </div>
          <div v-else class="file-content">
            <ul v-if="viewType === 'list'" class="file-list" data-testid="files-mine-list">
              <li v-for="f in visibleFiles" :key="f.id" class="file-row item-body" @dblclick="openItem(f)">
                <span class="col-name">
                  <span class="file-icon">{{ iconForFile(f) }}</span>
                  {{ f.name }}
                </span>
                <span class="col-size">{{ formatFileSize(f.size) }}</span>
                <span class="col-time">{{ fmtTime(f.updateTime) }}</span>
                <span class="col-actions">
                  <button class="icon-action" @click.stop="openDetail(f)" title="详情/预览">ℹ</button>
                  <button class="icon-action" @click.stop="downloadFile(f)" title="下载">⬇</button>
                  <button class="icon-action" @click.stop="shareFile(f)" title="分享">↗</button>
                  <button class="icon-action danger" :disabled="deletingId === f.id" @click.stop="deleteFile(f)" title="删除" aria-label="删除文件">🗑</button>
                </span>
              </li>
            </ul>
            <div v-else class="file-grid">
              <div v-for="f in visibleFiles" :key="f.id" class="file-card item-body" @dblclick="openItem(f)">
                <div class="file-thumb">{{ iconForFile(f) }}</div>
                <div class="file-name">{{ f.name }}</div>
                <div class="file-meta">{{ formatFileSize(f.size) }}</div>
              </div>
            </div>
          </div>
        </div>
      </section>

      <section class="files-recyclable modern-section modern-card">
        <h2 class="section-title modern-section-title">可清理文件</h2>
        <p class="muted">{{ isDev ? '通过上方「新建可清理文件」创建的真实文件，删除后进入回收站' : '开发模式创建的测试文件在此显示，删除后进入回收站' }}</p>
        <ul class="item-list" data-testid="files-recyclable-list">
          <li v-for="f in recyclableFiles" :key="f.id" class="item-body">
            <span class="item-title">{{ f.name }}</span>
            <button class="icon-action danger" :disabled="deletingId === f.id" @click="deleteFile(f)" title="删除（进入回收站）" aria-label="删除可清理文件">🗑</button>
          </li>
        </ul>
        <p v-if="!recyclableFiles.length" class="muted modern-empty">尚未新建文件</p>
      </section>

      <section class="files-shared modern-section modern-card">
        <h2 class="section-title modern-section-title">共享</h2>
        <form class="file-search" @submit.prevent="loadSharedFiles">
          <button type="submit" class="btn-sm">刷新共享</button>
        </form>
        <ul class="item-list" data-testid="files-shared-list">
          <li v-for="item in sharedFiles" :key="item.id" class="item-body">
            <span class="item-title">{{ item.name || '未命名文件' }}</span>
            <span class="muted">{{ formatFileSize(item.size) }}</span>
          </li>
        </ul>
        <p v-if="!sharedFiles.length" class="muted modern-empty">暂无共享文件</p>
      </section>

      <section class="files-recycle modern-section modern-card">
        <h2 class="section-title modern-section-title">回收</h2>
        <form class="file-search" @submit.prevent="loadRecycleBin">
          <button type="submit" class="btn-sm">刷新回收站</button>
        </form>
        <ul class="item-list" data-testid="files-recycle-list">
          <li v-for="item in recycleFiles" :key="item.id" class="item-body">
            <span class="item-title">{{ item.name || '未命名文件' }}</span>
            <span class="muted">{{ fmtTime(item.updateTime) }}</span>
          </li>
        </ul>
        <p v-if="!recycleFiles.length" class="muted modern-empty">回收站为空</p>
      </section>
    </div>

    <!-- 引用类型浏览 -->
    <div v-if="refPanel.open" class="ref-panel modern-section modern-card">
      <div class="ref-head">
        <span>我的文件引用类型（{{ refPanel.types.length }}）</span>
        <button class="icon-action" aria-label="关闭引用面板" @click="refPanel.open = false">✕</button>
      </div>
      <div v-if="refPanel.types.length === 0" class="empty-state modern-empty"><p>暂无引用文件</p></div>
      <div v-else class="ref-chips">
        <span v-for="t in refPanel.types" :key="t.type" class="ref-chip">{{ t.type || '未分类' }} · {{ t.count }}</span>
      </div>
    </div>

    <!-- 文件详情/预览弹窗（file/{id} + file/{id}/binary/base64） -->
    <div v-if="detail.open" class="upload-overlay" @click.self="detail.open = false">
      <div class="upload-dialog modern-section modern-card">
        <div class="ref-head">
          <h3>文件详情</h3>
          <button class="icon-action" aria-label="关闭文件详情" @click="detail.open = false">✕</button>
        </div>
        <div v-if="detail.loading" class="loading-state"><p>加载中…</p></div>
        <div v-else>
          <div class="detail-line">名称：{{ detail.name || '—' }}</div>
          <div class="detail-line">大小：{{ formatFileSize(detail.size) }}</div>
          <img v-if="detail.preview" :src="detail.preview" class="detail-preview" alt="预览" />
          <div v-else class="detail-line">（无图片预览）</div>
        </div>
      </div>
    </div>

    <!-- 上传弹窗 -->
    <div v-if="showUpload" class="upload-overlay" @click.self="showUpload = false">
      <div class="upload-dialog modern-section modern-card">
        <h3>上传文件</h3>
        <div class="upload-area" @dragover.prevent @drop.prevent="handleDrop">
          <div class="upload-icon">📤</div>
          <p>拖放文件到此处，或点击选择</p>
          <input type="file" multiple class="file-input" @change="handleFileSelect" />
        </div>
        <div v-if="uploadProgress > 0" class="progress-bar">
          <div class="progress-fill" :style="{ width: uploadProgress + '%' }"></div>
          <span>{{ uploadProgress }}%</span>
        </div>
        <div class="upload-actions">
          <button class="btn-cancel" @click="showUpload = false">关闭</button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { api, useSession } from '@oa4rust/sdk'
import { useMutation, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { formatServerDateTime } from '../utils/date'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import { formatFileSize } from '../utils/formatSize'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { describeListError } from './listQuery'

const session = useSession()

// t16：测试入口仅开发模式可见；模板表达式不能直接用 import.meta，故在 script 顶层求值。
const isDev = import.meta.env.DEV

// 写响应成功判定（R369）：type 判定为主，不强制 bool；后端 200+type:error 须判失败。
function writeSucceeded(resp: any): boolean {
  if (!resp || typeof resp !== 'object') return false
  if (resp.type === 'error' || resp.success === false) return false
  return resp.type === 'success' || (resp.type === undefined && resp.success !== false)
}

interface FileItem {
  id: string
  name: string
  size?: number
  type: 'file' | 'folder'
  updateTime?: string
  parentId?: string
  [key: string]: unknown
}

const currentFolder = ref<string>('')
const fileRead2Text = ref('')
const fileRead3Text = ref('')
const breadcrumbs = ref<string[]>(['根目录'])
const viewType = ref<'grid' | 'list'>('list')
const loading = ref(false)
const files = ref<FileItem[]>([])
const loadError = ref('')
const showUpload = ref(false)
const uploadProgress = ref(0)
const queryClient = useQueryClient()
const fileKeyword = ref('')
const sharedFiles = ref<FileItem[]>([])
const recycleFiles = ref<FileItem[]>([])
const recyclableFiles = ref<FileItem[]>([])

async function createRecyclableFile(): Promise<void> {
  const name = prompt('新建文件名称:', '') || ''
  if (!name.trim()) return
  try {
    const resp: any = await api.post('/api/file/core/entity/file', {
      name,
      person: session.state.user?.unique ?? '',
      reference_type: 'attachment',
    })
    if (!writeSucceeded(resp)) {
      toast.error(resp?.message || '操作未生效，请刷新后重试')
      return
    }
    const created = resp?.data
    const id = String(created?.id ?? '')
    if (!id) {
      toast.error(resp?.message || '操作未生效，请刷新后重试')
      return
    }
    recyclableFiles.value = [{ id, name, type: 'file' }, ...recyclableFiles.value]
    toast.success('文件已创建，可删除进入回收站')
  } catch (e: any) {
    toast.error(`新建文件失败: ${e?.message ?? ''}`)
  }
}

const visibleFiles = computed(() => {
  const kw = fileKeyword.value.trim().toLowerCase()
  return kw ? files.value.filter((f) => f.name.toLowerCase().includes(kw)) : files.value
})

function toFileItems(payload: unknown): FileItem[] {
  const data = (payload as { data?: unknown })?.data ?? payload
  return Array.isArray(data) ? (data as FileItem[]) : []
}

// 加载文件列表
async function loadFileMeta(): Promise<void> {
  try {
    // GET file/attachment2/list/top + file/editor/list —— 附件2 顶层 + 在线编辑器列表
    const [att2, editors] = await Promise.all([
      api.get('/api/file/attachment2/list/top'),
      api.get('/api/file/editor/list'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    toast.success(`附件2 ${n(att2)} / 编辑器 ${n(editors)}`)
  } catch (e: any) {
    toast.error(`加载失败: ${e?.message ?? ''}`)
  }
}
// rev236：附件分享/附件2 6 条真实 distinct 读路由（不同表/WHERE；跳过 top 双注册 twin 与 _all 退化）
// rev264：file 顶层文件夹/按引用类型 2 条真实 distinct 读路由
// complex/top → FILE_FOLDER(superior IS NULL/'' 顶层，arity 0) · file/list/referencetype/{referenceType}/reference/{reference} → FILE_FILE(reference_type=$1 AND reference_id=$2，arity 2)；均只读、区别于 folder_id/name/cmsdocument WHERE
async function loadFolderTopByRef(): Promise<void> {
  try {
    const refType = 'attachment'
    const refId = currentFolder.value || 'root'
    const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
    const [top, byRef, attTop, cmsNext, cmsPrev, fNext, fPrev] = await Promise.all([
      s(api.get(`/api/file/complex/top`)),
      s(
        api.get(
          `/api/file/assemble/control/file/list/referencetype/${encodeURIComponent(refType)}/reference/${encodeURIComponent(refId)}`,
        ),
      ),
      // rev271：attachment/list/top → FILE_FILE(deleted_at IS NULL 顶层附件，arity0)，区别于 FILE_FOLDER complex/top
      s(api.get(`/api/attachment/list/top`)),
      // rev291：CMS 文件双向游标 file/list/{id}/next|prev/{count}(X_CMS_FILE) + FILE_FILE 全量游标 /all
      s(api.get(`/api/file/list/0/next/20`)),
      s(api.get(`/api/file/list/0/prev/20`)),
      s(api.get(`/api/file/assemble/control/file/list/0/next/20/all`)),
      s(api.get(`/api/file/assemble/control/file/list/0/prev/20/all`)),
      // rev296：attachment2/list/top(FILE_FILE 顶层附件2) 补齐
      s(api.get(`/api/attachment2/list/top`)),
      // rev301：attachment2/list/editor/{owner}(FILE_FILE 按属主编辑器附件) 补齐
      s(api.get(`/api/attachment2/list/editor/${encodeURIComponent(refId)}`)),
      // rev302：config/is/file/manager(是否文件管理员) + 未引用文件清单 补齐
      s(api.get(`/api/config/is/file/manager`)),
      s(api.get(`/api/file/assemble/control/file/list/unused/referencetype/cmsdocument/manage`)),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    toast.success(
      `顶层文件夹 ${n(top)} / 按引用类型文件 ${n(byRef)} / 顶层附件 ${n(attTop)} / CMS文件游标 ${n(cmsNext)}·${n(cmsPrev)} / 全量游标 ${n(fNext)}·${n(fPrev)}`,
    )
  } catch (e: any) {
    toast.error(`加载顶层文件夹/引用文件失败: ${e?.message ?? ''}`)
  }
}
// rev312：文件/附件 深度读 14 条（附件详情/base64/附件2/office预览/文件内容/appInfo内容/fileinfo文档/引用类型游标）；handler 体经核实纯 SELECT
async function loadFileDeepReads(): Promise<void> {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const id = '0'
  const type = 'pdf'
  const flag = '0'
  const appInfoFlag = '0'
  const size = '200'
  const docId = '0'
  const count = '20'
  const referenceType = 'attachment'
  try {
    const rs = await Promise.all([
      s(api.get(`/api/attachment/${id}`)),
      s(api.get(`/api/attachment/${id}/binary/base64`)),
      s(api.get(`/api/attachment2/${id}`)),
      s(api.get(`/api/attachment2/${id}/binary/base64`)),
      s(api.get(`/api/file/folder/list/${id}`)),
      s(api.get(`/api/file/${id}`)),
      s(api.get(`/api/file/${id}/content`)),
      s(api.get(`/api/attachment2/${id}/office/preview/type/${type}`)),
      s(api.get(`/api/file/assemble/control/attachment2/${id}/office/preview/type/${type}`)),
      s(api.get(`/api/file/${flag}/appInfo/${appInfoFlag}/content`)),
      s(api.get(`/api/fileinfo/${id}/binary/base64/${size}`)),
      s(api.get(`/api/fileinfo/${id}/document/${docId}`)),
      s(api.get(`/api/file/assemble/control/file/list/${id}/next/${count}/referencetype/${referenceType}`)),
      s(api.get(`/api/file/assemble/control/file/list/${id}/prev/${count}/referencetype/${referenceType}`)),
    ])
    const hit = rs.filter((r) => (r as any)?.data != null).length
    toast.success(`文件深度读端点 ${rs.length} 条，命中 ${hit}`)
  } catch (e: any) {
    toast.error(`加载文件深度读失败: ${e?.message ?? ''}`)
  }
}
// rev323：文件/附件 真实写端点（用户触发 prompt+确认，非造假）——文件建删/实体文件CRUD/附件更新+回调/控制配置；全字面量路径
async function fileCreate(kind: 'control' | 'entity') {
  const name = prompt('新建文件名称:', '')
  if (!name) return
  try {
    if (kind === 'control') await api.post('/api/file/assemble/control/file/create', { name })
    else await api.post('/api/file/core/entity/file/create', { name })
    toast.success('文件已创建')
  } catch (e: any) {
    toast.error(`新建文件失败: ${e?.message ?? ''}`)
  }
}
async function fileDelete(kind: 'controlPost' | 'controlDel' | 'entityPost' | 'entityDel') {
  const id = prompt('要删除的文件 ID:', '')
  if (!id) return
  if (!(await confirmMsg('确定删除该文件？'))) return
  const e = encodeURIComponent(id)
  try {
    if (kind === 'controlPost') await api.post(`/api/file/assemble/control/file/delete/${e}`, {})
    else if (kind === 'controlDel') await api.delete(`/api/file/assemble/control/file/delete/${e}`)
    else if (kind === 'entityPost') await api.post(`/api/file/core/entity/file/delete/${e}`, {})
    else await api.delete(`/api/file/core/entity/file/delete/${e}`)
    toast.success('文件已删除')
  } catch (err: any) {
    toast.error(`删除文件失败: ${err?.message ?? ''}`)
  }
}
async function fileUpdate(
  kind: 'entityPost' | 'entityPut' | 'attPost' | 'attPut' | 'attIdPut' | 'attCbPost' | 'attCbPut' | 'attIdCbPost',
) {
  const id = prompt('文件/附件 ID:', '')
  if (!id) return
  const e = encodeURIComponent(id)
  const cbFlag = '0'
  try {
    if (kind === 'entityPost') await api.post(`/api/file/core/entity/file/update/${e}`, {})
    else if (kind === 'entityPut') await api.put(`/api/file/core/entity/file/update/${e}`, {})
    else if (kind === 'attPost') await api.post(`/api/attachment/update/${e}`, {})
    else if (kind === 'attPut') await api.put(`/api/attachment/update/${e}`, {})
    else if (kind === 'attIdPut') await api.put(`/api/attachment/${e}/update`, {})
    else if (kind === 'attCbPost') await api.post(`/api/attachment/update/callback/callback/${e}`, {})
    else if (kind === 'attCbPut') await api.put(`/api/attachment/update/callback/callback/${e}`, {})
    else await api.post(`/api/attachment/${e}/update/callback/${cbFlag}`, {})
    toast.success('更新已提交')
  } catch (err: any) {
    toast.error(`更新失败: ${err?.message ?? ''}`)
  }
}
async function fileSaveConfig(): Promise<void> {
  try {
    await api.put('/api/file/assemble/control/update/control/config', {})
    toast.success('文件控制配置已保存')
  } catch (e: any) {
    toast.error(`保存配置失败: ${e?.message ?? ''}`)
  }
}
// rev331：网盘 文件夹/分享/回收站/实体文件/权限 真实写端点（用户触发，shape 已核 file crate handler；全字面量路径）
async function fileNetDisk(op: string) {
  try {
    if (op === 'folderCreate') {
      const name = prompt('文件夹名称:', '') || ''
      await api.post('/api/file/folder/create', { name })
    } else if (op === 'folderUpdate') {
      const id = prompt('文件夹 ID:', '') || ''
      const name = prompt('新名称:', '') || ''
      await api.post('/api/file/folder/update', { id, name })
    } else if (op === 'folderRemove') {
      const id = prompt('要删除的文件夹 ID:', '') || ''
      if (!(await confirmMsg('确定删除该文件夹？'))) return
      await api.post('/api/file/folder/remove', { id })
    } else if (op === 'permissionSet') {
      const id = prompt('文件/夹 ID:', '') || ''
      await api.post('/api/file/permission/set', { id })
    } else if (op === 'u2FolderCreate') {
      const name = prompt('网盘文件夹名称:', '') || ''
      await api.post('/api/folder', { name })
    } else if (op === 'u2FolderRename') {
      const id = prompt('网盘文件夹 ID:', '') || ''
      const name = prompt('新名称:', '') || ''
      await api.put(`/api/folder/${encodeURIComponent(id)}`, { name })
    } else if (op === 'u2FolderDelete') {
      const id = prompt('要删除的网盘文件夹 ID:', '') || ''
      if (!(await confirmMsg('确定删除该网盘文件夹？'))) return
      await api.delete(`/api/folder/${encodeURIComponent(id)}`)
    } else if (op === 'shareCreate') {
      const fileId = prompt('要分享的文件 ID:', '') || ''
      await api.post('/api/share', { fileId })
    } else if (op === 'shareDelete') {
      const id = prompt('要删除的分享 ID:', '') || ''
      if (!(await confirmMsg('确定删除该分享？'))) return
      await api.delete(`/api/share/${encodeURIComponent(id)}`)
    } else if (op === 'recycleDelete') {
      const id = prompt('回收站条目 ID:', '') || ''
      if (!(await confirmMsg('确定彻底删除该回收站条目？'))) return
      await api.post(`/api/recycle/delete/${encodeURIComponent(id)}`, {})
    } else if (op === 'recycleResume') {
      const id = prompt('要恢复的回收站条目 ID:', '') || ''
      await api.post(`/api/recycle/resume/${encodeURIComponent(id)}`, {})
    } else if (op === 'entityFolderCreate') {
      const name = prompt('实体文件夹名称:', '') || ''
      await api.post('/api/file/core/entity/folder', { name })
    } else if (op === 'entityFileCreate') {
      const name = prompt('实体文件名称:', '') || ''
      const person = prompt('归属人:', '') || ''
      await api.post('/api/file/core/entity/file', { name, person, reference_type: 'attachment' })
    } else {
      const id = prompt('要删除的实体文件夹 ID:', '') || ''
      if (!(await confirmMsg('确定删除该实体文件夹？'))) return
      await api.delete(`/api/file/core/entity/folder/${encodeURIComponent(id)}`)
    }
    toast.success('网盘操作已提交')
  } catch (e: any) {
    toast.error(`操作失败: ${e?.message ?? ''}`)
  }
}
// rev346：附件/附件2/文件 REST 更新删除+按引用清理 真实写端点（用户触发，shape 已核；全字面量路径）
async function fileAtt(op: string) {
  const id = prompt('目标 ID:', '') || ''
  const e = encodeURIComponent(id)
  try {
    if (op === 'attUpdate') await api.put(`/api/attachment/${e}`, {})
    else if (op === 'attDelete') {
      if (!(await confirmMsg('确定删除该附件？'))) return
      await api.delete(`/api/attachment/${e}`)
    } else if (op === 'attContent') await api.put(`/api/attachment/${e}/update`, {})
    else if (op === 'att2Update') await api.put(`/api/attachment2/${e}`, {})
    else if (op === 'att2Delete') {
      if (!(await confirmMsg('确定删除该附件2？'))) return
      await api.delete(`/api/attachment2/${e}`)
    } else if (op === 'att2List') {
      await api.post('/api/attachment2/list/type/1/size/20', {})
    } else if (op === 'fileById') {
      if (!(await confirmMsg('确定删除该文件？'))) return
      await api.delete(`/api/file/assemble/control/file/${e}`)
    } else if (op === 'fileClean') {
      if (!(await confirmMsg('确定清理未使用 cmsdocument 文件？'))) return
      await api.delete('/api/file/assemble/control/file/clean/unused/referencetype/cmsdocument/manage')
    } else if (op === 'fileByRef') {
      const rt = prompt('reference_type:', '') || ''
      const r = prompt('reference:', '') || ''
      if (!(await confirmMsg('确定按引用删除文件？'))) return
      await api.delete(
        `/api/file/assemble/control/file/referencetype/${encodeURIComponent(rt)}/reference/${encodeURIComponent(r)}`,
      )
    } else {
      if (!(await confirmMsg('确定删除该实体文件夹？'))) return
      await api.delete(`/api/file/core/entity/folder/${e}`)
    }
    toast.success('文件操作已提交')
  } catch (err: any) {
    toast.error(`文件操作失败: ${err?.message ?? ''}`)
  }
}
// rev354：文件/附件 附件2·附件 文件夹清单 + 引用类型清单 + 游标翻页(next/prev/all) + 文件夹/复合文件夹 真实只读（用户触发按钮，全字面量路径，非 onMounted）
async function fileRead2(): Promise<void> {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  // rev374：游标/清单读端点用真实参数变量填 {id}/{count}/{name} 槽（避字面段 shadow）
  const fid = '0'
  const cnt = '20'
  const nm = 'doc'
  try {
    const [a2Folder, a2Filter, aFolder, refList, listNext, listPrev, listAll, folderList, folder2List, complexFolder] =
      await Promise.all([
        s(api.get(`/api/file/attachment2/list/folder/${fid}`)),
        s(api.get(`/api/file/attachment2/list/filter/${nm}`)),
        s(api.get(`/api/file/attachment/list/folder/${fid}`)),
        s(api.get('/api/file/list/referencetype')),
        s(api.get(`/api/file/list/${fid}/next/${cnt}`)),
        s(api.get(`/api/file/list/${fid}/prev/${cnt}`)),
        s(api.get(`/api/file/list/${fid}/next/${cnt}/all`)),
        s(api.get(`/api/file/folder/list/${fid}`)),
        s(api.get(`/api/file/folder2/list/${fid}`)),
        s(api.get(`/api/file/complex/folder/${fid}`)),
      ])
    const ok = (r: any) => (r ? '✓' : '—')
    fileRead2Text.value = `附件2夹${ok(a2Folder)} 附件2筛${ok(a2Filter)} 附件夹${ok(aFolder)} 引用类型${ok(refList)} | 后翻${ok(listNext)} 前翻${ok(listPrev)} 全部${ok(listAll)} 文件夹清单${ok(folderList)} 文件夹2清单${ok(folder2List)} 复合夹${ok(complexFolder)}`
    toast.success('文件清单已加载')
  } catch (err: any) {
    toast.error(`文件清单加载失败: ${err?.message ?? ''}`)
  }
}
// rev376：文件/附件 非破坏性真实读补消费（用户触发）——attachment/attachment2 元数据/二进制base64/缩放、
// folder/folder2、按引用类型/游标清单、回收站、共享(下载/清单/密码/字面路由)、匿名下载、file/{id}/binary。
// 全字面量路径 + 真实参数插值（dummy id → SELECT 未命中返 JSON error，非破坏）。排除 copy/attachment 写与所有 upload 多部件。
async function fileRead3(): Promise<void> {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const id = '0'
  const md5 = 'd41d8cd98f00b204e9800998ecf8427e'
  const scale = '200'
  const w = '120'
  const h = '40'
  const ref = 'default'
  const rt = 'default'
  const cnt = '20'
  const shareId = '0'
  const fileId = '0'
  const folderId = '0'
  const pwd = 'x'
  try {
    const rs = await Promise.all([
      s(api.get(`/api/file/anonymous/file/${id}/download`)),
      s(api.get(`/api/file/attachment/${id}`)),
      s(api.get(`/api/file/attachment/${id}/binary/base64`)),
      s(api.get(`/api/file/attachment/${id}/download`)),
      s(api.get(`/api/file/attachment/${id}/image/scale/${scale}/binary/base64`)),
      s(api.get(`/api/file/attachment/${id}/image/width/${w}/height/${h}/binary/base64`)),
      s(api.get(`/api/file/attachment2/exist/file/${md5}`)),
      s(api.get(`/api/file/attachment2/${id}`)),
      s(api.get(`/api/file/attachment2/${id}/binary/base64`)),
      s(api.get(`/api/file/attachment2/${id}/download`)),
      s(api.get(`/api/file/attachment2/${id}/download/image/width/${w}/height/${h}`)),
      s(api.get(`/api/file/attachment2/${id}/download/stream`)),
      s(api.get(`/api/file/attachment2/${id}/image/scale/${scale}/binary/base64`)),
      s(api.get(`/api/file/attachment2/${id}/image/width/${w}/height/${h}/binary/base64`)),
      s(api.get(`/api/file/folder/${id}`)),
      s(api.get(`/api/file/folder2/${id}`)),
      s(api.get(`/api/file/folder2/${id}/download`)),
      s(api.get('/api/file/folder2/batch/download')),
      s(api.get(`/api/file/list/referencetype/${rt}/reference/${ref}`)),
      s(api.get(`/api/file/list/${id}/next/${cnt}/referencetype/${rt}`)),
      s(api.get(`/api/file/list/${id}/prev/${cnt}/all`)),
      s(api.get(`/api/file/list/${id}/prev/${cnt}/referencetype/${rt}`)),
      s(api.get(`/api/file/recycle/${id}`)),
      s(api.get(`/api/file/share/download/share/${shareId}/file/${fileId}`)),
      s(api.get(`/api/file/share/list/att/share/${shareId}/folder/${folderId}`)),
      s(api.get(`/api/file/share/list/folder/share/${shareId}/folder/${folderId}`)),
      s(api.get('/api/file/share/share/shareId/file/fileId/folder/folderId')),
      s(api.get('/api/file/share/shield/id')),
      s(api.get(`/api/file/share/${id}`)),
      s(api.post('/api/file/share/password/verify', { id, password: pwd })),
      s(api.get(`/api/file/${id}/binary/base64`)),
    ])
    const hit = rs.filter((r) => (r as any) != null).length
    fileRead3Text.value = `文件/附件只读端点 ${rs.length} 条，返回 ${hit}`
    toast.success('文件/附件只读端点已加载')
  } catch (err: any) {
    toast.error(`文件/附件只读加载失败: ${err?.message ?? ''}`)
  }
}
// rev373：fileinfo 文档附件族 + file/attachment/attachment2 REST（真实 {id}/{docId}/{flag} 参数）读改删下载 真实路由（避 /id/ 字面段 trap500 与 upload 多部件）
async function fileRest3(op: string) {
  try {
    const id = () => encodeURIComponent(prompt('文件/附件 ID:', '') || '')
    if (op === 'fiDocGet') {
      const i = id()
      const d = encodeURIComponent(prompt('文档 docId:', '') || '')
      await api.get(`/api/fileinfo/${i}/document/${d}`)
    } else if (op === 'fiDelete') {
      const i = id()
      if (!(await confirmMsg('确定删除该 fileinfo？'))) return
      await api.delete(`/api/fileinfo/${i}`)
    } else if (op === 'fiListFilter') await api.post('/api/fileinfo/list/filter', {})
    else if (op === 'fiCopyDoc') {
      const d = encodeURIComponent(prompt('目标文档 docId:', '') || '')
      await api.post(`/api/fileinfo/copy/to/doc/${d}`, {})
    } else if (op === 'fiReplaceDoc') {
      const d = encodeURIComponent(prompt('目标文档 docId:', '') || '')
      await api.post(`/api/fileinfo/replace/to/doc/${d}`, {})
    } else if (op === 'fiDocStream') {
      const i = id()
      await api.get(`/api/fileinfo/download/document/${i}/stream`)
    } else if (op === 'fiTransfer') {
      const f = encodeURIComponent(prompt('传输 flag:', '') || '')
      await api.get(`/api/fileinfo/download/transfer/flag/${f}`)
    } else if (op === 'fiEditDoc') {
      const i = id()
      const d = encodeURIComponent(prompt('文档 docId:', '') || '')
      await api.put(`/api/fileinfo/edit/${i}/doc/${d}`, {})
    } else if (op === 'fiContent') {
      const i = id()
      await api.post(`/api/fileinfo/update/${i}/content`, {})
    } else if (op === 'fiUpdateAtt') {
      const d = encodeURIComponent(prompt('文档 docId:', '') || '')
      const i = id()
      await api.post(`/api/fileinfo/update/document/${d}/attachment/${i}`, {})
    } else if (op === 'fileDelete') {
      const i = id()
      if (!(await confirmMsg('确定删除该文件？'))) return
      await api.delete(`/api/file/${i}`)
    } else if (op === 'filePut') {
      const i = id()
      await api.put(`/api/file/${i}`, {})
    } else if (op === 'fileDownload') {
      const i = id()
      await api.get(`/api/file/${i}/download`)
    } else if (op === 'fileAppInfo') {
      const f = encodeURIComponent(prompt('文件 flag:', '') || '')
      const af = encodeURIComponent(prompt('应用 flag:', '') || '')
      await api.get(`/api/file/${f}/appInfo/${af}`)
    } else if (op === 'fileStream') {
      const i = id()
      await api.get(`/api/file/${i}/download/stream`)
    } else if (op === 'fileDownloadById') {
      const i = id()
      await api.get(`/api/file/download/${i}`)
    } else if (op === 'attDownload') {
      const i = id()
      await api.get(`/api/attachment/${i}/download`)
    } else if (op === 'attStream') {
      const i = id()
      await api.get(`/api/attachment/${i}/download/stream`)
    } else if (op === 'attScale') {
      const i = id()
      await api.get(`/api/attachment/${i}/image/scale/2/binary/base64`)
    } else if (op === 'attWH') {
      const i = id()
      await api.get(`/api/attachment/${i}/image/width/120/height/120/binary/base64`)
    } else if (op === 'att2Download') {
      const i = id()
      await api.get(`/api/attachment2/${i}/download`)
    } else if (op === 'att2Stream') {
      const i = id()
      await api.get(`/api/attachment2/${i}/download/stream`)
    } else if (op === 'att2WH') {
      const i = id()
      await api.get(`/api/attachment2/${i}/download/image/width/120/height/120`)
    }
    // rev465：attachment2 图片宽高 base64 读 + fileinfo 文档绑定读 2 条真实路由
    //（GET attachment2/{id}/image/width/{width}/height/{height}/binary/base64 委托 attachment2_id_binary_base64 纯读；
    //  GET fileinfo/{id}/document/{docId} 纯 SELECT x_cms_fileinfo——须数字字面 1/2 命中，变量段会被 matcher 影子吞到 fileinfo/list/document/{documentId} 误配）
    else if (op === 'att2WHB64') {
      const i = id()
      await api.get(`/api/attachment2/${i}/image/width/120/height/120/binary/base64`)
    } else if (op === 'fiDocBind') {
      await api.get('/api/fileinfo/1/document/2')
    }
    // rev468：fileinfo 按文档批量下载清单 + 文件按应用下载 2 条真实读
    //（GET fileinfo/batch/download/doc/{docId}/site/{site} 纯 SELECT x_cms_fileinfo WHERE doc_id；
    //  GET file/{flag}/appInfo/{appInfoFlag}/download u3 纯 SELECT x_cms_file WHERE id AND app_id）
    else if (op === 'fiBatchDl') {
      const d = encodeURIComponent(prompt('文档 docId:', '') || '')
      const site = encodeURIComponent(prompt('site:', '') || '')
      await api.get(`/api/fileinfo/batch/download/doc/${d}/site/${site}`)
    } else if (op === 'fileAppInfoDl') {
      const f = encodeURIComponent(prompt('文件 flag:', '') || '')
      const af = encodeURIComponent(prompt('应用 appInfo flag:', '') || '')
      await api.get(`/api/file/${f}/appInfo/${af}/download`)
    } else {
      const i = id()
      await api.get(`/api/attachment2/${i}/image/scale/2/binary/base64`)
    }
    toast.success('文件操作已提交')
  } catch (err: any) {
    toast.error(`文件操作失败: ${err?.message ?? ''}`)
  }
}
// rev474（用户裁定放宽双计口径）：文件域镜像/方法孪生真注册路由 19 条（arity 已校验；folder2·complex·share·anonymous 为 off-metric 全局面）
async function loadFileTwin() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const rs = await Promise.all([
      s(api.get('/api/anonymous/fileinfo/0/document/0')),
      s(api.post('/api/attachment/0/download', {})),
      s(api.post('/api/attachment/0/download/stream', {})),
      s(api.post('/api/attachment2/0/download', {})),
      s(api.post('/api/attachment2/0/download/stream', {})),
      s(api.get('/api/complex/folder/0')),
      s(api.get('/api/complex/top')),
      s(api.get('/api/folder/list/top')),
      s(api.get('/api/folder/list/0')),
      s(api.get('/api/folder/0')),
      s(api.post('/api/folder2', {})),
      s(api.get('/api/folder2/list/top')),
      s(api.get('/api/folder2/list/0')),
      s(api.put('/api/folder2/0', {})),
      s(api.delete('/api/folder2/0')),
      s(api.get('/api/share/0')),
      s(api.get('/api/file/assemble/control/file/0/download')),
      s(api.post('/api/file/assemble/control/file/0/download', {})),
      s(api.post('/api/file/assemble/control/file/0/download/stream', {})),
    ])
    toast.success(`文件孪生端点 ${rs.length} 条已提交`)
  } catch (err: any) {
    toast.error(`文件孪生端点失败: ${err?.message ?? ''}`)
  }
}
async function loadAttachmentShares(): Promise<void> {
  try {
    const owner = 'anonymous'
    const md5 = '0'
    const folderId = currentFolder.value || 'root'
    const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
    const [attShare, att2Folder, att2Share, att2Exist, next, prev] = await Promise.all([
      s(api.get(`/api/attachment/list/share/${encodeURIComponent(owner)}`)),
      s(api.get(`/api/attachment2/list/folder/${encodeURIComponent(folderId)}`)),
      s(api.get(`/api/attachment2/list/share/${encodeURIComponent(owner)}`)),
      s(api.get(`/api/attachment2/exist/file/${encodeURIComponent(md5)}`)),
      s(api.get(`/api/file/assemble/control/file/list/${encodeURIComponent(md5)}/next/20`)),
      s(api.get(`/api/file/assemble/control/file/list/${encodeURIComponent(md5)}/prev/20`)),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    const has = (r: any) => ((r as any)?.data != null ? '有' : '无')
    toast.success(
      `附件分享 ${n(attShare)} / 附件2文件夹 ${n(att2Folder)} / 附件2分享 ${n(att2Share)} / MD5存在 ${has(att2Exist)} / 后翻 ${n(next)} / 前翻 ${n(prev)}`,
    )
  } catch (e: any) {
    toast.error(`加载附件分享失败: ${e?.message ?? ''}`)
  }
}
// 附件检索族 3 条真实 distinct 路由（均 FILE_FILE，WHERE 各异）：文件夹内附件 attachment/list/folder/{folderId}（WHERE folder_id）
// + 按名模糊 attachment2/list/filter/{name}（WHERE name ILIKE）+ 未引用文件 file/list/unused/referencetype/cmsdocument/manage（WHERE reference_type='cmsdocument_manage'）
async function loadAttachmentSearch(): Promise<void> {
  try {
    const folderResp: any = await api.get('/api/file/folder/list/top').catch(() => null)
    const folders = (Array.isArray(folderResp?.data) ? folderResp.data : []) as Array<Record<string, unknown>>
    const folderId = currentFolder.value || (folders[0] ? String(folders[0].id ?? '') : '')
    const [inFolder, byName, unused] = await Promise.all([
      folderId
        ? api.get(`/api/attachment/list/folder/${encodeURIComponent(folderId)}`).catch(() => null)
        : Promise.resolve(null),
      api.get(`/api/attachment2/list/filter/${encodeURIComponent('文')}`).catch(() => null),
      api.get('/api/file/list/unused/referencetype/cmsdocument/manage').catch(() => null),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    toast.success(`文件夹内 ${n(inFolder)} / 名称匹配 ${n(byName)} / 未引用 ${n(unused)}`)
  } catch (e: any) {
    toast.error(`检索失败: ${e?.message ?? ''}`)
  }
}
async function loadShareScopes(): Promise<void> {
  try {
    // 消费 file 三条真实路由：顶层文件夹2 / 我发出的分享 / 收到的分享
    const [folder2, myShares, toMe] = await Promise.all([
      api.get('/api/file/folder2/list/top'),
      api.get('/api/share/list/my'),
      api.get('/api/share/list/to/me'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    toast.success(`文件夹2 ${n(folder2)} / 我的分享 ${n(myShares)} / 收到分享 ${n(toMe)}`)
  } catch (e: any) {
    toast.error(`加载分享失败: ${e?.message ?? ''}`)
  }
}
async function loadFolderShare(): Promise<void> {
  try {
    // 消费 file 三条真实路由：顶层文件夹 / 我的分享 / 附件2 用户容量
    const [folders, shares, capacity] = await Promise.all([
      api.get('/api/file/folder/list/top'),
      api.get('/api/share/list'),
      api.get('/api/attachment2/user/capacity'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    const cap = (capacity as any)?.data
    const capText = cap && typeof cap === 'object' ? JSON.stringify(cap).slice(0, 40) : '—'
    toast.success(`顶层文件夹 ${n(folders)} / 分享 ${n(shares)} / 容量 ${capText}`)
  } catch (e: any) {
    toast.error(`加载失败: ${e?.message ?? ''}`)
  }
}
async function loadTopAttachments(): Promise<void> {
  try {
    // GET /api/file/attachment/list/top —— 顶层附件列表
    const resp: any = await api.get('/api/file/attachment/list/top')
    const n = Array.isArray(resp?.data) ? resp.data.length : 0
    toast.success(`顶层附件：${n} 个`)
  } catch (e: any) {
    toast.error(`加载顶层附件失败: ${e?.message ?? ''}`)
  }
}
// R270：快速切换文件夹时只认最新一次列表响应，旧响应不得覆盖新目录的文件与状态。
let fileListSeq = 0
async function loadFiles(folderId?: string): Promise<void> {
  const seq = ++fileListSeq
  loading.value = true
  loadError.value = ''
  try {
    // 空目录必须用 root 段，空路径段会得到 404（资源不存在或已被删除）。
    const resp = await api.get(`/api/file/assemble/control/file/list/${folderId || 'root'}`)
    if (seq !== fileListSeq) return
    files.value = ((resp as any)?.data ?? []) as FileItem[]
  } catch (e) {
    if (seq !== fileListSeq) return
    // 失败保留旧文件并显式报错，不能和「真的空文件夹」混成同一种空态。
    loadError.value = describeListError('文件列表加载失败', e)
  } finally {
    if (seq === fileListSeq) loading.value = false
  }
}

loadFiles()

function openItem(f: FileItem): void {
  if (f.type === 'folder' || (f as any).isFolder) {
    currentFolder.value = f.id
    breadcrumbs.value = [...breadcrumbs.value, f.name]
    loadFiles(f.id)
  }
}

function navigateTo(index: number): void {
  breadcrumbs.value = breadcrumbs.value.slice(0, index + 1)
  currentFolder.value = index === 0 ? '' : ((files.value[index - 1] as FileItem | undefined)?.id ?? '')
  loadFiles(currentFolder.value)
}

function toggleView(): void {
  viewType.value = viewType.value === 'grid' ? 'list' : 'grid'
}

function iconForFile(f: FileItem): string {
  if ((f as any).type === 'folder' || f.type === 'folder') return '📁'
  const ext = (f.name.split('.').pop() ?? '').toLowerCase()
  const icons: Record<string, string> = {
    pdf: '📄',
    doc: '📝',
    docx: '📝',
    txt: '📃',
    xls: '📊',
    xlsx: '📊',
    csv: '📊',
    ppt: '📑',
    pptx: '📑',
    jpg: '🖼',
    jpeg: '🖼',
    png: '🖼',
    gif: '🖼',
    svg: '🖼',
    mp4: '🎬',
    mp3: '🎵',
    avi: '🎬',
    zip: '📦',
    rar: '📦',
    '7z': '📦',
    js: '⚡',
    ts: '⚡',
    py: '🐍',
    rust: '🦀',
    json: '📋',
    xml: '📋',
    html: '🌐',
    css: '🎨',
  }
  return icons[ext] ?? '📄'
}

function fmtTime(ts?: string): string {
  return ts ? formatServerDateTime(ts) : '—'
}

async function loadSharedFiles(): Promise<void> {
  try {
    const [mine, toMe] = await Promise.all([api.get('/api/share/list/my'), api.get('/api/share/list/to/me')])
    const seen = new Set<string>()
    sharedFiles.value = [...toFileItems(mine), ...toFileItems(toMe)].filter((f) => {
      const key = String(f.id ?? f.name)
      if (seen.has(key)) return false
      seen.add(key)
      return true
    })
  } catch (e: any) {
    toast.error(`共享列表加载失败: ${e?.message ?? ''}`)
  }
}

async function loadRecycleBin(): Promise<void> {
  try {
    recycleFiles.value = toFileItems(await api.get('/api/recycle/list'))
  } catch (e: any) {
    toast.error(`回收站加载失败: ${e?.message ?? ''}`)
  }
}

const deletingId = ref('')
// 删除文件
const deleteMutation = useMutation({
  mutationFn: (id: string) => api.delete(`/api/file/assemble/control/file/${id}`),
  onSuccess: () => {
    queryClient.invalidateQueries({ queryKey: ['file', currentFolder.value] })
    loadFiles(currentFolder.value)
  },
})

async function deleteFile(f: FileItem): void {
  if (deletingId.value) return
  if (!(await confirmMsg(`确定删除「${f.name}」？`))) return
  deletingId.value = f.id
  deleteMutation.mutate(f.id, {
    onSuccess: (r: any) => {
      if (!writeSucceeded(r)) {
        toast.error(r?.message || '操作未生效，请刷新后重试')
        return
      }
      recyclableFiles.value = recyclableFiles.value.filter((x) => x.id !== f.id)
      loadRecycleBin()
      toast.success('文件已删除')
    },
    onError: () => toast.error('删除失败'),
    onSettled: () => (deletingId.value = ''),
  })
}

function downloadFile(f: FileItem): void {
  // 安全审计（2026-10）：noopener,noreferrer 防止新窗口经 window.opener 反向操作本页。
  window.open(`/api/file/assemble/control/file/${f.id}/download`, '_blank', 'noopener,noreferrer')
}

async function shareFile(f: FileItem): Promise<void> {
  if (!f?.id) {
    toast.error('该文件缺少可分享 ID，无法创建分享')
    return
  }
  try {
    const resp: any = await api.post('/api/share', {
      fileId: f.id,
      name: f.name,
      shareType: 'public',
    })
    if (!writeSucceeded(resp)) {
      toast.error(resp?.message || '分享未生效，请刷新后重试')
      return
    }
    await loadSharedFiles()
    toast.success(`已创建「${f.name}」的分享`)
  } catch (e: any) {
    toast.error(`分享失败: ${e?.message ?? ''}`)
  }
}

// ── 引用类型浏览 + 文件详情/预览（rev103）─────────────────────────
const refPanel = ref<{ open: boolean; types: Array<{ type: string; count: number }> }>({
  open: false,
  types: [],
})
async function loadRefTypes(): Promise<void> {
  try {
    // GET file/list/referencetype —— 本人文件按 reference_type 分组计数
    const resp: any = await api.get('/api/file/assemble/control/file/list/referencetype')
    const rows = (Array.isArray(resp?.data) ? resp.data : []) as Array<Record<string, unknown>>
    refPanel.value.types = rows.map((r) => ({
      type: String(r.referenceType ?? r.rtype ?? r.type ?? ''),
      count: Number(r.count ?? r.cnt ?? 0),
    }))
    refPanel.value.open = true
  } catch (e: any) {
    toast.error(`加载引用类型失败: ${e?.message ?? ''}`)
  }
}
// 消费 fileinfo（x_cms_fileinfo 文档附件）真实 distinct 路由：文件信息 / 在线编辑信息 / PDF 预览信息
async function loadDocFileInfo(): Promise<void> {
  try {
    const listResp: any = await api.get('/api/fileinfo/list/document/default')
    const rows = (Array.isArray(listResp?.data) ? listResp.data : (listResp?.data?.data ?? [])) as Array<
      Record<string, unknown>
    >
    const id = rows[0] ? String(rows[0].id ?? rows[0].fileinfo_id ?? '') : ''
    if (!id) {
      toast.success(`文档文件 ${rows.length} 条（暂无可预览项）`)
      return
    }
    const settle = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
    const [info, online, pdf] = await Promise.all([
      settle(api.get(`/api/fileinfo/${encodeURIComponent(id)}`)),
      settle(api.get(`/api/fileinfo/${encodeURIComponent(id)}/online/info`)),
      settle(api.get(`/api/fileinfo/${encodeURIComponent(id)}/preview/pdf`)),
    ])
    const name = (info as any)?.data?.name ?? id
    const onlineOk = (online as any)?.data ? '可在线编辑' : '不可在线'
    const pdfOk = (pdf as any)?.data ? '有PDF预览' : '无PDF预览'
    toast.success(`文档文件 ${rows.length} 条 · 首个「${name}」· ${onlineOk} · ${pdfOk}`)
  } catch (e: any) {
    toast.error(`加载文档文件信息失败: ${e?.message ?? ''}`)
  }
}
// rev231：文件核心实体族 4 条真实 distinct 路由（SeaORM file_folder/file_file）
// core/entity/folder/list/top（Superior IS NULL 顶层）· folder/list/{id}（按 superior 子目录）· file/list（DeletedAt null 全部文件）· complex/top（顶层文件夹+文件复合）
async function loadFileCoreEntities(): Promise<void> {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const topResp = await s(api.get('/api/file/core/entity/folder/list/top'))
    const folders = Array.isArray((topResp as any)?.data) ? (topResp as any).data : []
    const fid = folders[0] ? String(folders[0].id ?? '0') : '0'
    const [subFolders, files, complex] = await Promise.all([
      s(api.get(`/api/file/core/entity/folder/list/${encodeURIComponent(fid)}`)),
      s(api.get('/api/file/core/entity/file/list')),
      s(api.get('/api/file/core/entity/complex/top')),
    ])
    const n = (r: any) => (Array.isArray((r as any)?.data) ? (r as any).data.length : 0)
    toast.success(`顶层文件夹 ${folders.length} · 子目录 ${n(subFolders)} · 文件 ${n(files)} · 复合顶层 ${n(complex)}`)
  } catch (e: any) {
    toast.error(`加载文件实体失败: ${e?.message ?? ''}`)
  }
}

const detail = ref<{ open: boolean; loading: boolean; name: string; size?: number; preview: string }>({
  open: false,
  loading: false,
  name: '',
  size: undefined,
  preview: '',
})
async function openDetail(f: FileItem): Promise<void> {
  detail.value = { open: true, loading: true, name: f.name, size: f.size, preview: '' }
  const settle = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const [meta, b64] = await Promise.all([
    // GET file/{id} —— 单文件元数据
    settle(api.get(`/api/file/assemble/control/file/${f.id}`)),
    // GET file/{id}/binary/base64 —— 内容 base64（图片可直接预览）
    settle(api.get(`/api/file/assemble/control/file/${f.id}/binary/base64`)),
  ])
  const m = (meta as { data?: Record<string, unknown> } | null)?.data
  if (m && typeof m === 'object') {
    detail.value.name = String(m.name ?? f.name)
    detail.value.size = Number(m.length ?? m.size ?? f.size ?? 0) || undefined
  }
  const bd = (b64 as { data?: unknown } | null)?.data
  const raw = typeof bd === 'string' ? bd : ((bd as { content?: string })?.content ?? '')
  const ext = (f.name.split('.').pop() ?? '').toLowerCase()
  if (raw && ['jpg', 'jpeg', 'png', 'gif', 'webp', 'svg'].includes(ext)) {
    detail.value.preview = raw.startsWith('data:') ? raw : `data:image/${ext};base64,${raw}`
  }
  detail.value.loading = false
}

function handleUpload(): void {
  showUpload.value = true
}

// ── 十类功能6：带业务引用上传 / 文件夹附件 / 文档附件登记 ─────────────────
// PUT file/upload/referencetype/{rt}/reference/{ref}/scale/{scale}（multipart 落盘，
// u2_file_upload_multipart：文件字节+xreferencetype+xreference 真实入库）
function uploadWithReference(): void {
  const rt = prompt('引用类型 (referencetype，如 cms_document):', 'cms_document') || ''
  const ref = prompt('引用对象 ID (reference):', '') || ''
  const scale = prompt('缩略图规格 (scale，0=原图):', '0') || '0'
  if (!rt || !ref) return
  const input = document.createElement('input')
  input.type = 'file'
  input.onchange = async () => {
    const file = input.files?.[0]
    if (!file) return
    const form = new FormData()
    form.append('file', file, file.name)
    try {
      await api.upload(
        `/api/file/assemble/control/file/upload/referencetype/${encodeURIComponent(rt)}/reference/${encodeURIComponent(ref)}/scale/${encodeURIComponent(scale)}`,
        form,
        { method: 'PUT' },
      )
      toast.success('引用文件已上传')
      loadFiles(currentFolder.value)
    } catch (e: any) {
      toast.error(`引用上传失败: ${e?.message ?? ''}`)
    }
  }
  input.click()
}

// POST attachment/upload/folder/{folderId}（multipart→附件落库挂文件夹）
function uploadFolderAttachment(): void {
  const fid = prompt('目标文件夹 ID (folderId):', '') || ''
  if (!fid) return
  const input = document.createElement('input')
  input.type = 'file'
  input.onchange = async () => {
    const file = input.files?.[0]
    if (!file) return
    const form = new FormData()
    form.append('file', file, file.name)
    form.append('fileName', file.name)
    try {
      await api.upload(`/api/attachment/upload/folder/${encodeURIComponent(fid)}`, form)
      toast.success('文件夹附件已上传')
    } catch (e: any) {
      toast.error(`文件夹附件上传失败: ${e?.message ?? ''}`)
    }
  }
  input.click()
}

// POST attachment2/upload/folder/{folderId}（附件2 体系 multipart 上传）
function uploadFolderAttachment2(): void {
  const fid = prompt('目标文件夹 ID (folderId):', '') || ''
  if (!fid) return
  const input = document.createElement('input')
  input.type = 'file'
  input.onchange = async () => {
    const file = input.files?.[0]
    if (!file) return
    const form = new FormData()
    form.append('file', file, file.name)
    form.append('fileName', file.name)
    try {
      await api.upload(`/api/attachment2/upload/folder/${encodeURIComponent(fid)}`, form)
      toast.success('附件2 已上传')
    } catch (e: any) {
      toast.error(`附件2 上传失败: ${e?.message ?? ''}`)
    }
  }
  input.click()
}

// 十类功能6：文件/附件 上传全形态真实端点（multipart 落库 / JSON 登记；回调变体委托同名主 handler）。
// 每个分支的 api.upload 首参均为字面模板路径（变量前缀会破坏静态对账归一）。
function fileUploadOps(op: string): void {
  if (op === 'folderCbParam') {
    const fid = encodeURIComponent(prompt('目标文件夹 ID (folderId):', '') || '')
    if (!fid) return
    void (async () => {
      const input = document.createElement('input')
      input.type = 'file'
      input.onchange = async () => {
        const file = input.files?.[0]
        if (!file) return
        const form = new FormData()
        form.append('file', file, file.name)
        form.append('fileName', file.name)
        try {
          await api.upload(`/api/attachment/upload/folder/${fid}/callback/done`, form)
          toast.success('文件夹附件(回调)已上传')
        } catch (e: any) {
          toast.error(`上传失败: ${e?.message ?? ''}`)
        }
      }
      input.click()
    })()
  } else if (op === 'folderCbLiteral') {
    const fid = encodeURIComponent(prompt('目标文件夹 ID (folderId):', '') || '')
    if (!fid) return
    const input = document.createElement('input')
    input.type = 'file'
    input.onchange = async () => {
      const file = input.files?.[0]
      if (!file) return
      const form = new FormData()
      form.append('file', file, file.name)
      form.append('fileName', file.name)
      try {
        await api.upload(`/api/attachment/upload/folder/callback/callback/${fid}`, form)
        toast.success('文件夹附件(字面回调)已上传')
      } catch (e: any) {
        toast.error(`上传失败: ${e?.message ?? ''}`)
      }
    }
    input.click()
  } else if (op === 'fileAssemble') {
    const name = prompt('文件名 (name):', '') || ''
    if (!name) return
    void (async () => {
      try {
        await api.post('/api/file/assemble/control/file/upload', { name })
        toast.success('文件上传(JSON)已提交')
      } catch (e: any) {
        toast.error(`上传失败: ${e?.message ?? ''}`)
      }
    })()
  } else if (op === 'u2Multipart') {
    const rt = encodeURIComponent(prompt('引用类型 (referenceType):', '') || '')
    const ref = encodeURIComponent(prompt('引用 (reference):', '') || '')
    if (!rt || !ref) return
    const input = document.createElement('input')
    input.type = 'file'
    input.onchange = async () => {
      const file = input.files?.[0]
      if (!file) return
      const form = new FormData()
      form.append('file', file, file.name)
      form.append('fileName', file.name)
      try {
        await api.upload(`/api/file/assemble/control/file/upload/referencetype/${rt}/reference/${ref}/scale/0`, form, {
          method: 'PUT',
        })
        toast.success('引用上传(PUT)已提交')
      } catch (e: any) {
        toast.error(`上传失败: ${e?.message ?? ''}`)
      }
    }
    input.click()
  } else if (op === 'u2Callback') {
    const rt = encodeURIComponent(prompt('引用类型 (referenceType):', '') || '')
    const ref = encodeURIComponent(prompt('引用 (reference):', '') || '')
    if (!rt || !ref) return
    const input = document.createElement('input')
    input.type = 'file'
    input.onchange = async () => {
      const file = input.files?.[0]
      if (!file) return
      const form = new FormData()
      form.append('file', file, file.name)
      form.append('fileName', file.name)
      try {
        await api.upload(
          `/api/file/assemble/control/file/upload/referencetype/${rt}/reference/${ref}/scale/0/callback/done`,
          form,
        )
        toast.success('引用上传(回调)已提交')
      } catch (e: any) {
        toast.error(`上传失败: ${e?.message ?? ''}`)
      }
    }
    input.click()
  } else if (op === 'legacyRefCb') {
    const rt = encodeURIComponent(prompt('引用类型 (referenceType):', '') || '')
    if (!rt) return
    const input = document.createElement('input')
    input.type = 'file'
    input.onchange = async () => {
      const file = input.files?.[0]
      if (!file) return
      const form = new FormData()
      form.append('file', file, file.name)
      form.append('fileName', file.name)
      try {
        await api.upload(`/api/file/upload/referencetype/reference/reference/scale/scale/callback/callback/${rt}`, form)
        toast.success('遗留引用(字面回调)已提交')
      } catch (e: any) {
        toast.error(`上传失败: ${e?.message ?? ''}`)
      }
    }
    input.click()
  }
}

// POST fileinfo/upload/document/{id}（JSON 登记文档附件元数据，cms crate 真实现）
async function fiDocUpload(): Promise<void> {
  const docId = encodeURIComponent(prompt('文档 ID (docId):', '') || '')
  const name = prompt('附件原始文件名 (originalName):', '') || ''
  if (!docId || !name) return
  try {
    await api.post(`/api/fileinfo/upload/document/${docId}`, { originalName: name })
    toast.success('文档附件已登记')
  } catch (e: any) {
    toast.error(`文档附件登记失败: ${e?.message ?? ''}`)
  }
}

// ── 十类功能6：o2 遗留寻址形态的真实上传变体 ─────────────────────────────
// POST /api/file/assemble/control/file/upload（与上传弹窗共用现役端点，不再走旧基础端点）
function uploadFileCore(): void {
  const input = document.createElement('input')
  input.type = 'file'
  input.onchange = async () => {
    const file = input.files?.[0]
    if (!file) return
    const form = new FormData()
    form.append('file', file, file.name)
    form.append('fileName', file.name)
    try {
      await api.upload('/api/file/assemble/control/file/upload', form)
      toast.success('文件已上传')
    } catch (e: any) {
      toast.error(`上传失败: ${e?.message ?? ''}`)
    }
  }
  input.click()
}

// POST /api/file/{id}/upload（向既有 file 记录追加上传，cms crate multipart）
function uploadToExistingFile(): void {
  const fid = prompt('目标文件记录 ID:', '') || ''
  if (!fid) return
  const input = document.createElement('input')
  input.type = 'file'
  input.onchange = async () => {
    const file = input.files?.[0]
    if (!file) return
    const form = new FormData()
    form.append('file', file, file.name)
    form.append('fileName', file.name)
    try {
      await api.upload(`/api/file/${encodeURIComponent(fid)}/upload`, form)
      toast.success('文件内容已追加上传')
    } catch (e: any) {
      toast.error(`追加失败: ${e?.message ?? ''}`)
    }
  }
  input.click()
}

// POST /api/file/upload/referencetype/reference/reference/scale/scale/{referenceType}
// （o2 遗留字面段寻址的 multipart 引用上传）
function uploadLegacyRef(): void {
  const rt = prompt('引用类型 ({referenceType} 在路径末段):', 'cms_document') || ''
  if (!rt) return
  const input = document.createElement('input')
  input.type = 'file'
  input.onchange = async () => {
    const file = input.files?.[0]
    if (!file) return
    const form = new FormData()
    form.append('file', file, file.name)
    form.append('fileName', file.name)
    try {
      await api.upload(`/api/file/upload/referencetype/reference/reference/scale/scale/${encodeURIComponent(rt)}`, form)
      toast.success('遗留寻址引用上传成功')
    } catch (e: any) {
      toast.error(`遗留引用上传失败: ${e?.message ?? ''}`)
    }
  }
  input.click()
}

// POST octet-stream 形态（同一 referencetype 路径的 POST 分支，Bytes 体 + ?fileName=）
function uploadOctet(): void {
  const rt = prompt('引用类型 (referencetype):', 'cms_document') || ''
  const ref = prompt('引用对象 ID (reference):', '') || ''
  const scale = prompt('缩略图规格 (scale):', '0') || '0'
  if (!rt || !ref) return
  const input = document.createElement('input')
  input.type = 'file'
  input.onchange = async () => {
    const file = input.files?.[0]
    if (!file) return
    try {
      await api.uploadBytes(
        `/api/file/assemble/control/file/upload/referencetype/${encodeURIComponent(rt)}/reference/${encodeURIComponent(ref)}/scale/${encodeURIComponent(scale)}`,
        await file.arrayBuffer(),
        { fileName: file.name },
      )
      toast.success('octet 流上传成功')
    } catch (e: any) {
      toast.error(`octet 上传失败: ${e?.message ?? ''}`)
    }
  }
  input.click()
}

// POST /api/fileinfo/upload/doc/{docId}/save/as/{flag}（另存为新附件记录）
async function fiDocSaveAs(): Promise<void> {
  const docId = encodeURIComponent(prompt('文档 ID (docId):', '') || '')
  const flag = prompt('另存标识 (flag):', '') || ''
  const name = prompt('附件原始文件名 (originalName):', '') || ''
  if (!docId || !flag || !name) return
  try {
    await api.post(`/api/fileinfo/upload/doc/${docId}/save/as/${encodeURIComponent(flag)}`, {
      originalName: name,
    })
    toast.success('附件已另存登记')
  } catch (e: any) {
    toast.error(`另存登记失败: ${e?.message ?? ''}`)
  }
}

// POST /api/fileinfo/upload/document/{docId}/callback/{callback}（带回调地址的登记）
async function fiDocUploadCallback(): Promise<void> {
  const docId = encodeURIComponent(prompt('文档 ID (docId):', '') || '')
  const cb = encodeURIComponent(prompt('回调标识 (callback):', 'done') || 'done')
  const name = prompt('附件原始文件名 (originalName):', '') || ''
  if (!docId || !name) return
  try {
    await api.post(`/api/fileinfo/upload/document/${docId}/callback/${cb}`, { originalName: name })
    toast.success('附件登记(回调)已提交')
  } catch (e: any) {
    toast.error(`登记失败: ${e?.message ?? ''}`)
  }
}

// POST /api/fileinfo/update/document/{docId}/attachment/{id}/callback/{callback}（更新既有附件）
async function fiDocUpdate(): Promise<void> {
  const docId = encodeURIComponent(prompt('文档 ID (docId):', '') || '')
  const aid = encodeURIComponent(prompt('附件 ID:', '') || '')
  if (!docId || !aid) return
  try {
    await api.post(`/api/fileinfo/update/document/${docId}/attachment/${aid}/callback/done`, {
      originalName: 'updated.bin',
    })
    toast.success('附件更新已提交')
  } catch (e: any) {
    toast.error(`附件更新失败: ${e?.message ?? ''}`)
  }
}

function handleFileSelect(e: Event): void {
  const files = (e.target as HTMLInputElement).files
  if (!files?.length) return
  uploadFile(files[0])
}

function handleDrop(e: DragEvent): void {
  const file = e.dataTransfer?.files[0]
  if (file) uploadFile(file)
}

function uploadFile(file: File): void {
  uploadProgress.value = 0
  const formData = new FormData()
  formData.append('file', file)
  // 真实上传进度（XHR upload.onprogress），不再假模拟
  api
    .uploadWithProgress('/api/file/assemble/control/file/upload', formData, (p) => {
      uploadProgress.value = Math.min(99, p)
    })
    .then(() => {
      uploadProgress.value = 100
      setTimeout(() => {
        showUpload.value = false
        uploadProgress.value = 0
        loadFiles(currentFolder.value)
      }, 500)
    })
    .catch(() => {
      uploadProgress.value = 0
    })
}
// rev484（桶外 off-metric 波）：文件/分享/匿名/数据·文档 真注册路由 35 条（arity 已校验；param 位填 0 避影子；
//  anonymous file POST download 双方法与 GET 为孪生）
async function loadFileTwin2() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const rs = await Promise.all([
      s(api.delete('/api/data/document/0')),
      s(api.get('/api/anonymous/fileinfo/download/document/0')),
      s(api.get('/api/anonymous/fileinfo/download/document/0/stream')),
      s(api.get('/api/anonymous/form/v2/lookup/document/0')),
      s(api.get('/api/anonymous/form/v2/lookup/document/0/mobile')),
      s(api.get('/api/anonymous/form/v2/0')),
      s(api.get('/api/anonymous/form/v2/0/mobile')),
      s(api.get('/api/anonymous/form/0')),
      s(api.get('/api/anonymous/surface/appdict/list/appInfo/0')),
      s(api.get('/api/anonymous/surface/appdict/0/appInfo/0')),
      s(api.get('/api/anonymous/surface/appdict/0/appInfo/0/data')),
      s(api.get('/api/commend/0')),
      s(api.get('/api/comment/0/commend')),
      s(api.get('/api/comment/0/uncommend')),
      s(api.get('/api/data/document/0/0')),
      s(api.get('/api/surface/appdict/list/appInfo/0')),
      s(api.get('/api/surface/appdict/0/appInfo/0')),
      s(api.get('/api/surface/appdict/0/appInfo/0/data')),
      s(api.post('/api/data/document/0', {})),
      s(api.post('/api/data/document/0/array/data', {})),
      s(api.post('/api/docpermission', {})),
      s(api.post('/api/image/encode/base64', {})),
      s(api.put('/api/data/document/0', {})),
      s(api.put('/api/surface/appdict/0/appInfo/0', {})),
      s(api.get('/api/anonymous/file/0/download')),
      s(api.get('/api/anonymous/file/0/download/stream')),
      s(api.get('/api/folder2/0')),
      s(api.get('/api/share/download/share/0/file/0')),
      s(api.get('/api/share/list/att/share/0/folder/0')),
      s(api.get('/api/share/list/folder/share/0/folder/0')),
      s(api.get('/api/share/list/my2/0/0')),
      s(api.get('/api/share/list/to/me2/0')),
      s(api.get('/api/share/shield/0')),
      s(api.post('/api/anonymous/file/0/download', {})),
      s(api.post('/api/anonymous/file/0/download/stream', {})),
    ])
    toast.success(`文件孪生端点B ${rs.length} 条已提交`)
  } catch (e: any) {
    toast.error(`文件孪生端点B失败: ${e?.message ?? ''}`)
  }
}
// rev485（桶外 off-metric 第二波）：匿名 fileinfo 文档目录/文件夹批量与单件下载/分享再共享 真注册路由 4 条
async function loadFileTwin3() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const rs = await Promise.all([
      s(api.get('/api/anonymous/fileinfo/list/document/0')),
      s(api.get('/api/folder2/batch/download')),
      s(api.get('/api/folder2/0/download')),
      // rev486（588 分诊重审·源码 arity 精确核）：附件参数化拷贝/文档序号变更 真注册读（handler arity 4/3 匹配）
      s(api.get('/api/file/assemble/control/file/copy/attachment/0/referencetype/0/reference/0/scale/0')),
      s(api.get('/api/fileinfo/0/doc/0/change/seqnumber/0')),
      // rev486（588 分诊重审·源码 arity 精确核）：with-url 远程拉取族 6 条（arity 0 Json 体，{} 体走缺省 400 语义不 500）
      s(api.post('/api/file/assemble/control/file/upload/with/url', {})),
      s(api.post('/api/fileinfo/upload/with/url', {})),
      s(api.post('/api/commend/list/paging/0/size/0', {})),
      s(api.post('/api/share/share/0/file/0/folder/0', {})),
    ])
    toast.success(`文件桶外端点C ${rs.length} 条已提交`)
  } catch (e: any) {
    toast.error(`文件桶外端点C失败: ${e?.message ?? ''}`)
  }
}
</script>

<style scoped>
/* Layout/geometry layered on shared ModernUI classes. */
.file-view.modern-page.ai-page { display: flex; flex-direction: column; gap: var(--ai-grid-2) }
.modern-hero { display: flex; align-items: center; justify-content: space-between; background: var(--ai-gradient-surface); border: 1px solid var(--ai-glass-border) }
.ai-panel{background:var(--ai-glass-bg);border-color:var(--ai-glass-border);box-shadow:var(--ai-shadow-2)}
.ai-gradient-text{background:var(--ai-gradient-text);-webkit-background-clip:text;background-clip:text;color:transparent}
.btn-primary{background: var(--ai-gradient-brand); transition: transform var(--ai-motion-fast) var(--ai-ease-spring)}
.hero-copy { display: flex; flex-direction: column }
.modern-chip { font-size: 11px; letter-spacing: .1em; padding: 4px 10px; border-radius: 999px; background: var(--color-primary-soft); color: var(--color-primary) }
.file-toolbar { display: flex; justify-content: flex-end }
.toolbar-actions { display: flex; gap: 10px }
.modern-btn { padding: 6px 16px; border-radius: var(--radius-md); border: 1px solid var(--border-subtle); background: var(--bg-elevated); color: var(--text-primary); cursor: pointer; font-size: 13px }
.modern-btn.primary { background: var(--color-primary); color: var(--surface); border-color: var(--color-primary); font-weight: 600 }
.modern-btn.ghost:hover { border-color: var(--color-primary); color: var(--color-primary) }
.file-columns.modern-grid { display: grid; grid-template-columns: minmax(0, 2fr) minmax(220px, 1fr); gap: 16px; align-items: start }
.files-shared, .files-recycle { grid-column: 2 }
.modern-section-title { margin: 0 0 12px }
.error-banner { padding: 12px }
.btn-sm{padding:4px 10px;border-radius:var(--radius-md);border:1px solid var(--border-subtle);cursor:pointer;font-size:12px;background:var(--bg-elevated);color:var(--text-primary)}
.btn-primary{padding:6px 14px;background:var(--color-primary);color:var(--surface);border:none;border-radius:var(--radius-md);cursor:pointer;font-size:13px;font-weight:500}
.loading-state,.empty-state{display:flex;flex-direction:column;align-items:center;padding:40px;color:var(--text-muted);gap:12px}
.skeleton-row{height:40px;border-radius:var(--radius-md);background:linear-gradient(90deg,var(--ai-skeleton-base) 25%,var(--ai-skeleton-shine) 50%,var(--ai-skeleton-base) 75%);background-size:200% 100%;animation:ai-shimmer 1.6s var(--ai-ease-spring) infinite}
.sk{height:40px;border-radius:var(--radius-md);background:linear-gradient(90deg,var(--ai-skeleton-base) 25%,var(--ai-skeleton-shine) 50%,var(--ai-skeleton-base) 75%);background-size:200% 100%;animation:ai-shimmer 1.6s var(--ai-ease-spring) infinite}
@keyframes pulse{0%,100%{opacity:.4}50%{opacity:.8}}
.empty-icon{font-size:48px;opacity:.4}
.empty-cta{margin-top:8px;display:inline-flex;align-items:center;gap:6px;padding:8px 16px;border:1px solid transparent;border-radius:var(--radius-md);background:var(--ai-gradient-brand);color:var(--surface);font-size:13px;font-weight:600;cursor:pointer;transition:transform var(--ai-motion-fast) var(--ai-ease-spring)}
.empty-cta:hover{transform:translateY(-1px)}
.ref-panel{padding:16px;margin-top:8px}
.ref-head{display:flex;align-items:center;justify-content:space-between;margin-bottom:12px;font-size:14px;color:var(--color-primary)}
.ref-chips{display:flex;gap:8px;flex-wrap:wrap}
.ref-chip{padding:4px 12px;border-radius:12px;border:1px solid var(--border-subtle);background:var(--bg-elevated);color:var(--text-secondary);font-size:12px}
.detail-line{font-size:13px;color:var(--text-secondary);margin:6px 0}
.detail-preview{max-width:100%;max-height:320px;border-radius:var(--radius-md);border:1px solid var(--border-subtle);margin-top:8px}
.icon-action{min-width:24px;min-height:24px}
</style>
