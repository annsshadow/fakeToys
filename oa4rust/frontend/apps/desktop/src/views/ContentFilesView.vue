<script setup lang="ts">
import { contentCenterService, fileAdminService } from '../../../../packages/apis/src/domainFacades'
import { api, extractErrorMessage } from '@oa4rust/sdk'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { PageHeader, NoticeBar, EmptyState, AsyncState, Pagination, ConfirmDialog, DataTable } from '@oa4rust/ui'
import type { TableColumn } from '@oa4rust/ui'
import { requireSuccess, describeFailure } from './envelopeGuard'
import { downloadBlob } from '../utils/download'
import { formatBusinessDateTime } from '../utils/date'
import { formatFileSize } from '../utils/formatSize'
const keyword = ref(''); const appliedKeyword = ref(''); const selectedFolderId = ref('0'); const uploadStatus = ref(''); const uploadError = ref('')
// t105 M3：上传在途防重 + 失败重试保留原文件（重试按钮不能再把 MouseEvent 当文件）。
const uploadBusy = ref(false); const uploadInput = ref<HTMLInputElement | null>(null); const lastUploadFile = ref<File | null>(null)
const page = ref(1); const pageSize = ref(20)
function asRows(value: unknown): Record<string, unknown>[] { const list = (value as any)?.data?.data ?? (value as any)?.data ?? value; return Array.isArray(list) ? (list as Record<string, unknown>[]) : [] }
const folderQuery = useQuery({ queryKey: ['r8', 'content', 'folders'], queryFn: async () => requireSuccess(await contentCenterService.listFolders()) as unknown })
const folders = computed(() => asRows(folderQuery.data.value))
const queryKey = computed(() => ['r8', 'content', 'files', selectedFolderId.value])
const filesQuery = useQuery({ queryKey, queryFn: async () => requireSuccess(await contentCenterService.listFiles(selectedFolderId.value)) as unknown })
const files = computed(() => asRows(filesQuery.data.value))
const filteredFiles = computed(() => { const kw = appliedKeyword.value.trim().toLowerCase(); return files.value.filter((f) => !appliedKeyword.value || String(f.name ?? f.fileName ?? '').toLowerCase().includes(kw)) })
const pagedFiles = computed(() => filteredFiles.value.slice((page.value - 1) * pageSize.value, page.value * pageSize.value))
const loadError = computed(() => { const e: any = folderQuery.error.value ?? filesQuery.error.value; return e instanceof Error ? e.message : '' })
const columns: TableColumn[] = [
  { key: 'name', label: '文件名' },
  { key: 'size', label: '大小', align: 'right' },
  { key: 'updateTime', label: '更新时间' },
]
function fileRowKey(row: Record<string, unknown>, index: number): string {
  return String(row.id ?? row.fileId ?? index)
}
function fileRowAttrs(row: Record<string, unknown>): Record<string, string> {
  return {
    'data-testid': 'content-file-row',
    tabindex: '0',
    role: 'button',
    'aria-label': '预览 ' + String(row.name ?? row.fileName ?? '文件'),
  }
}
// 当前目录名：仅用于上传区回显，取自已加载目录树真值，缺失退回目录 ID。
const currentFolderName = computed(() => {
  const hit = folders.value.find((folder) => String(folder.id ?? folder.folderId ?? '0') === selectedFolderId.value)
  return String(hit?.name ?? hit?.folderName ?? (selectedFolderId.value === '0' ? '根目录' : selectedFolderId.value))
})
// 上传落点文案：根目录直说；子目录用真实目录名（currentFolderName 已回退目录 ID，不臆造名称）。
const uploadTargetLabel = computed(() => (selectedFolderId.value === '0' ? '根目录' : '「' + currentFolderName.value + '」'))
const selectedFile = ref<Record<string, unknown> | null>(null)
// 更新时间统一分钟级展示：去掉微秒与时区后缀；空串 / 纯空白 / 缺字段都显示「—」，不留空白单元格。
function fileTimeText(row: Record<string, unknown>): string {
  const raw = String(row.updateTime ?? row.uploadTime ?? '').trim()
  return raw ? formatBusinessDateTime(raw) : '—'
}
function openPreview(file: Record<string, unknown>): void { selectedFile.value = file }
function closePreview(): void { selectedFile.value = null }
function onSearch(): void { appliedKeyword.value = keyword.value.trim(); page.value = 1 }
function clearKeyword(): void { keyword.value = ''; appliedKeyword.value = ''; page.value = 1 }
function selectFolder(folder: Record<string, unknown>): void { selectedFolderId.value = String(folder.id ?? folder.folderId ?? '0'); appliedKeyword.value = ''; page.value = 1 }
async function uploadFile(file: File): Promise<void> {
  if (uploadBusy.value) return
  // 后端 upload_file（file_assemble_control）已支持 multipart 的 folderId：缺省/root 落根目录，
  // 非 root 会校验目录存在与归属（无行 404、他人目录 403、admin 放行），x_file.folder_id 落真实目录 id。
  // 选中的是根目录时不传，保持后端缺省语义。
  const formData = new FormData(); formData.append('file', file)
  if (selectedFolderId.value !== '0') formData.append('folderId', selectedFolderId.value)
  uploadBusy.value = true
  try { uploadStatus.value = '上传中...'; uploadError.value = ''; requireSuccess(await contentCenterService.uploadFile(formData)); uploadStatus.value = '已上传到' + uploadTargetLabel.value + '：' + file.name; void folderQuery.refetch(); void filesQuery.refetch() }
  catch (error) { if (isForbiddenError(error)) forbidden.value = true; uploadError.value = describeFailure('上传失败', error); uploadStatus.value = '' }
  finally { uploadBusy.value = false }
}
async function onUpload(event?: Event): Promise<void> {
  const input = event?.target instanceof HTMLInputElement ? event.target : undefined
  const file = input?.files?.[0]
  if (!file) { uploadStatus.value = '请选择文件'; return }
  if (uploadBusy.value) return
  lastUploadFile.value = file
  await uploadFile(file)
  // 清空选择，允许再次选择同一个文件；重试用 lastUploadFile，不依赖 input。
  if (input) input.value = ''
}
function retryUpload(): void {
  if (uploadBusy.value) return
  if (lastUploadFile.value) { void uploadFile(lastUploadFile.value); return }
  uploadInput.value?.click()
}
function reload(): void { void folderQuery.refetch(); void filesQuery.refetch() }
// ── 下载：带鉴权的同源请求取字节，再交给 downloadBlob 落盘 ──
// SDK 没有导出 baseUrl：main.ts 在入口统一用 api.setBase 注入前缀。
// 这里读同一 api 实例的运行时 base（TS private 只是编译期修饰），不另存一份前缀字面量。
function apiBaseUrl(): string {
  const base = (api as unknown as { base?: string }).base ?? ''
  return base.replace(/\/+$/, '')
}
async function downloadFile(target?: Record<string, unknown>): Promise<void> {
  resetWriteState()
  const file = target ?? selectedFile.value
  if (!file) { writeError.value = '请先选择要下载的文件'; return }
  const id = String(file.id ?? file.fileId ?? '')
  if (!id) { writeError.value = '该文件没有服务端 ID，无法下载'; return }
  if (busy.value) return
  const fileName = String(file.name ?? file.fileName ?? id)
  busy.value = true
  try {
    const response = await fetch(apiBaseUrl() + '/file/assemble/control/file/' + encodeURIComponent(id) + '/download', { credentials: 'include' })
    if (!response.ok) {
      if (response.status === 403) forbidden.value = true
      const text = await response.text()
      let detail = text
      try { detail = extractErrorMessage(JSON.parse(text)) || text } catch { /* 非 JSON 错误体：保留原文 */ }
      throw new Error(detail || 'HTTP ' + response.status)
    }
    downloadBlob(await response.blob(), fileName)
    writeNotice.value = '已开始下载：' + fileName
  } catch (error) {
    if (isForbiddenError(error)) forbidden.value = true
    writeError.value = describeFailure('下载失败', error)
  } finally {
    busy.value = false
  }
}
// ── 写操作：新建文件夹 / 删除文件，均二次确认 + 失败原文 + 成功刷新 ──
type WriteKind = 'folder' | 'delete' | 'rename' | 'folderDelete'
const qc = useQueryClient()
const newFolderName = ref('')
const busy = ref(false)
const forbidden = ref(false)
function isForbiddenError(error: unknown): boolean {
  const message = error instanceof Error ? error.message : ''
  return /403|forbidden|无权限|权限不足/i.test(message)
}
const writeError = ref('')
const writeNotice = ref('')
const confirm = ref({ open: false, kind: 'folder' as WriteKind, title: '', message: '', confirmText: '确认', tone: 'primary' as 'primary' | 'danger', fileId: '', folderId: '', nextName: '' })
function resetWriteState(): void { writeError.value = ''; writeNotice.value = '' }
function askCreateFolder(): void {
  resetWriteState()
  const name = newFolderName.value.trim()
  if (!name) { writeError.value = '请先填写文件夹名称'; return }
  const parent = selectedFolderId.value === '0' ? '根目录' : '目录 ' + selectedFolderId.value
  confirm.value = { open: true, kind: 'folder', title: '新建文件夹', message: '确认在 ' + parent + ' 下新建文件夹「' + name + '」？', confirmText: '确认新建', tone: 'primary', fileId: '', folderId: '', nextName: '' }
}
function askDeleteFile(target?: Record<string, unknown>): void {
  resetWriteState()
  const file = target ?? selectedFile.value
  if (!file) { writeError.value = '请先选择要删除的文件'; return }
  const id = String(file.id ?? file.fileId ?? '')
  if (!id) { writeError.value = '该文件没有服务端 ID，无法删除'; return }
  confirm.value = { open: true, kind: 'delete', title: '删除文件', message: '确认删除文件「' + String(file.name ?? file.fileName ?? id) + '」？删除后不可恢复。', confirmText: '确认删除', tone: 'danger', fileId: id, folderId: '', nextName: '' }
}
// 重命名目标：目录行「重命名」→ 页内输入 → 同名二次确认链（不用 window.prompt）。
const renameTarget = ref<Record<string, unknown> | null>(null)
const renameTargetId = computed(() => String(renameTarget.value?.id ?? renameTarget.value?.folderId ?? ''))
const renameTargetName = computed(() => String(renameTarget.value?.name ?? renameTarget.value?.folderName ?? renameTargetId.value))
const renameName = ref('')
function beginRename(folder: Record<string, unknown>): void { resetWriteState(); renameTarget.value = folder; renameName.value = String(folder.name ?? folder.folderName ?? '') }
function cancelRename(): void { renameTarget.value = null; renameName.value = '' }
function askRenameFolder(): void {
  resetWriteState()
  const id = renameTargetId.value
  if (!id) { writeError.value = '该目录没有服务端 ID，无法重命名'; return }
  const oldName = renameTargetName.value
  const name = renameName.value.trim()
  if (!name) { writeError.value = '请先填写新的文件夹名称'; return }
  if (name === oldName) { writeError.value = '新名称与旧名称相同，无需重命名'; return }
  confirm.value = { open: true, kind: 'rename', title: '重命名文件夹', message: '确认把文件夹「' + oldName + '」重命名为「' + name + '」？', confirmText: '确认重命名', tone: 'primary', fileId: '', folderId: id, nextName: name }
}
function askDeleteFolder(folder: Record<string, unknown>): void {
  resetWriteState()
  const id = String(folder.id ?? folder.folderId ?? '')
  if (!id) { writeError.value = '该目录没有服务端 ID，无法删除'; return }
  const name = String(folder.name ?? folder.folderName ?? id)
  confirm.value = { open: true, kind: 'folderDelete', title: '删除文件夹', message: '确认删除文件夹「' + name + '」？目录内文件不会被删除，但目录将从列表移除。', confirmText: '确认删除', tone: 'danger', fileId: '', folderId: id, nextName: '' }
}
function writeErrorLabel(kind: WriteKind): string { return kind === 'rename' ? '重命名文件夹失败' : kind === 'folderDelete' ? '删除文件夹失败' : '' }
function cancelWrite(): void { if (!busy.value) confirm.value = { ...confirm.value, open: false } }
async function runWrite(): Promise<void> {
  if (busy.value) return
  const kind = confirm.value.kind
  busy.value = true
  writeError.value = ''
  writeNotice.value = ''
  try {
    if (kind === 'folder') {
      const body: { name: string; superior?: string } = { name: newFolderName.value.trim() }
      if (selectedFolderId.value !== '0') body.superior = selectedFolderId.value
      await fileAdminService.createFolder(body)
      writeNotice.value = '文件夹已创建：' + body.name
      newFolderName.value = ''
    } else if (kind === 'rename') {
      const name = confirm.value.nextName
      await fileAdminService.renameFolder({ id: confirm.value.folderId, name })
      writeNotice.value = '文件夹已重命名：' + name
      // 目录 id 未变：选中态保留，不重置 selectedFolderId。
      cancelRename()
    } else if (kind === 'folderDelete') {
      const folderId = confirm.value.folderId
      await fileAdminService.removeFolder(folderId)
      writeNotice.value = '文件夹已删除'
      if (selectedFolderId.value === folderId) selectedFolderId.value = '0'
      // 删除的是当前目录时必须复位到根目录，否则页面停在已消失目录上。
    } else {
      await fileAdminService.deleteFile(confirm.value.fileId)
      writeNotice.value = '文件已删除'
      selectedFile.value = null
    }
    confirm.value = { ...confirm.value, open: false }
    await qc.invalidateQueries({ queryKey: ['r8', 'content'] })
  } catch (error) {
    if (isForbiddenError(error)) forbidden.value = true
    const label = writeErrorLabel(kind)
    writeError.value = label ? describeFailure(label, error) : describeFailure(kind === 'folder' ? '新建文件夹失败' : '删除文件失败', error)
  } finally {
    busy.value = false
  }
}
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
</script>
<template>
  <div class="page-shell content-files" data-testid="content-files-view">
    <PageHeader title="内容中心 · 文件空间" subtitle="目录树 → 文件列表 → 上传入口，同页闭环" />
    <NoticeBar tone="info" text="文件名检索仅对当前目录做前端过滤；未加载字段统一显示「—」。" />
    <p v-if="writeError" class="state error-state" role="alert">{{ writeError }}</p>
    <p v-if="writeNotice" class="state" role="status">{{ writeNotice }}</p>
    <AsyncState :loading="folderQuery.isLoading.value || filesQuery.isLoading.value" :error="loadError" @retry="reload">
      <div class="content-files-master" data-testid="content-files-master">
        <section class="o2-card folder-panel">
          <div class="o2-panel-head">
            <h2>目录树</h2>
            <span class="o2-panel-head__meta">{{ folders.length }} 个</span>
          </div>
          <EmptyState v-if="folders.length === 0" title="暂无目录" description="可联系管理员创建目录" />
          <ul v-else class="folder-list">
            <li v-for="(folder, i) in folders" :key="String(folder.id ?? folder.folderId ?? i)" class="folder-row">
              <button
                type="button"
                class="folder-link"
                :class="{ active: selectedFolderId === String(folder.id ?? folder.folderId ?? '0') }"
                :aria-current="selectedFolderId === String(folder.id ?? folder.folderId ?? '0') ? 'true' : undefined"
                @click="selectFolder(folder)"
              >
                <span class="folder-icon" aria-hidden="true">▤</span>
                <span class="folder-name" :title="String(folder.name ?? folder.folderName ?? '未命名目录')">{{ String(folder.name ?? folder.folderName ?? '未命名目录') }}</span>
              </button>
              <span class="folder-ops">
                <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :aria-label="'重命名目录「' + String(folder.name ?? folder.folderName ?? '未命名目录') + '」'" :disabled="busy || forbidden" @click="beginRename(folder)">重命名</button>
                <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :aria-label="'删除目录「' + String(folder.name ?? folder.folderName ?? '未命名目录') + '」'" :disabled="busy || forbidden" @click="askDeleteFolder(folder)">删除</button>
              </span>
            </li>
          </ul>
          <div class="folder-write">
            <label class="sr-only" for="new-folder-name">新建文件夹名称</label>
            <input id="new-folder-name" v-model="newFolderName" class="folder-write-input" placeholder="新建文件夹名称" aria-label="新建文件夹名称" />
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="busy || forbidden" @click="askCreateFolder">新建文件夹</button>
          </div>
          <div v-if="renameTarget" class="folder-write rename-write" data-testid="rename-folder">
            <label class="sr-only" for="rename-folder-name">重命名文件夹名称</label>
            <input id="rename-folder-name" v-model="renameName" class="folder-write-input" placeholder="新文件夹名称" aria-label="新文件夹名称" />
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="busy || forbidden" @click="askRenameFolder">保存名称</button>
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="cancelRename">取消</button>
          </div>
        </section>
        <div class="files-main">
          <section class="o2-card list-panel" data-testid="content-file-list">
            <div class="o2-panel-head">
              <h2>文件列表</h2>
              <span class="o2-panel-head__meta">共 {{ filteredFiles.length }} 个文件</span>
            </div>
            <form class="o2-searchbar" @submit.prevent="onSearch">
              <span class="o2-searchbar__field">
                <label class="o2-searchbar__label" for="content-file-q">搜索文件名</label>
                <input id="content-file-q" v-model="keyword" aria-label="搜索文件名" placeholder="搜索文件名" />
              </span>
              <span class="o2-searchbar__actions">
                <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
                <button v-if="appliedKeyword" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="clearKeyword">清除筛选</button>
              </span>
            </form>
            <EmptyState v-if="filteredFiles.length === 0" title="暂无文件" description="当前目录没有匹配文件" />
            <DataTable
              v-else
              :columns="columns"
              :rows="pagedFiles"
              :row-key="fileRowKey"
              :row-attrs="fileRowAttrs"
              @row-click="openPreview"
            >
              <template #cell-name="{ row: f }"><span class="o2-cell-strong file-name">{{ String(f.name ?? f.fileName ?? '—') }}</span></template>
              <template #cell-size="{ row: f }">{{ formatFileSize(f.size) }}</template>
              <template #cell-updateTime="{ row: f }">{{ fileTimeText(f) }}</template>
              <template #actions="{ row: f }">
                <span class="file-row-actions">
                  <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="busy || forbidden" @click.stop="downloadFile(f)">下载</button>
                  <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="busy || forbidden" @click.stop="askDeleteFile(f)">删除</button>
                </span>
              </template>
            </DataTable>
            <Pagination :page="page" :page-size="pageSize" :total="filteredFiles.length" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
          </section>
          <section class="o2-card upload-panel upload-zone" data-testid="content-upload-zone">
            <div class="o2-panel-head">
              <h2>上传文件</h2>
              <span class="o2-panel-head__meta">当前目录：{{ currentFolderName }} · 上传落点：{{ uploadTargetLabel }}</span>
            </div>
            <label class="sr-only" for="content-upload-input">选择要上传的文件</label>
            <label class="dropzone" for="content-upload-input">
              <span class="dropzone-icon" aria-hidden="true">⇪</span>
              <span class="dropzone-title">点击选择文件</span>
              <span class="dropzone-hint">选择后自动上传到{{ uploadTargetLabel }}</span>
            </label>
            <input id="content-upload-input" ref="uploadInput" class="dropzone-input" type="file" aria-label="选择要上传的文件" :disabled="forbidden || uploadBusy" @change="onUpload" />
            <p v-if="uploadError" class="state error-state" role="alert">{{ uploadError }} <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="uploadBusy" @click="retryUpload">重试</button></p>
            <p v-else-if="uploadStatus" class="state" role="status">{{ uploadStatus }}</p>
            <p v-else class="state upload-hint">未选择文件时不发起请求。</p>
          </section>
        </div>
      </div>
      <div v-if="selectedFile" class="o2-drawer-backdrop" @click="closePreview"></div>
      <div v-if="selectedFile" class="o2-card o2-drawer-panel preview-drawer" data-testid="content-file-preview" role="dialog" aria-label="文件预览">
        <button type="button" class="o2-drawer-close" aria-label="关闭预览" @click="closePreview">×</button>
        <h2>{{ String(selectedFile.name ?? selectedFile.fileName ?? '—') }}</h2>
        <p>大小：{{ formatFileSize(selectedFile.size) }}</p>
        <p>更新时间：{{ selectedFile ? fileTimeText(selectedFile) : '—' }}</p>
        <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="busy || forbidden" @click="downloadFile()">下载</button>
        <button type="button" class="o2-btn o2-btn--danger o2-btn--sm" :disabled="busy || forbidden" @click="askDeleteFile()">删除该文件</button>
      </div>
    </AsyncState>
    <ConfirmDialog
      :open="confirm.open"
      :title="confirm.title"
      :message="confirm.message"
      :confirm-text="confirm.confirmText"
      :tone="confirm.tone"
      :busy="busy"
      @confirm="runWrite"
      @cancel="cancelWrite"
    />
  </div>
</template>
<style scoped>
/* 三栏：固定宽度目录树 + 自适应主区（列表在上、上传在下）。共享原语见 o2-design.css。 */
.content-files-master { display: grid; grid-template-columns: 232px minmax(0, 1fr); gap: var(--space-3); align-items: start; }
.files-main { display: grid; grid-template-columns: minmax(0, 1fr); gap: var(--space-3); min-width: 0; }
.folder-panel { position: sticky; top: var(--space-3); max-height: calc(100vh - 140px); overflow: auto; }
.folder-list { display: flex; flex-direction: column; gap: 2px; margin: 0; padding: 0; list-style: none; }
.folder-link { display: flex; align-items: center; gap: var(--space-2); width: 100%; min-width: 0; padding: 8px var(--space-2); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--ink-secondary); font-size: var(--font-size-sm); text-align: left; cursor: pointer; transition: background var(--duration-fast) var(--ease-out), color var(--duration-fast) var(--ease-out); }
.folder-link:hover { background: var(--surface-2); color: var(--ink); }
.folder-link.active { background: var(--brand-soft); color: var(--brand); font-weight: var(--font-weight-semibold); }
.folder-icon { flex: none; color: var(--ink-muted); font-size: 12px; }
.folder-link.active .folder-icon { color: var(--brand); }
.folder-name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.file-name { max-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
:deep(.o2-table tbody tr) { cursor: pointer; }
:deep(.o2-table tbody tr:focus-visible) { background: var(--surface-2); outline: none; box-shadow: inset 3px 0 0 var(--brand); }
.upload-zone { border: 1px dashed var(--hairline); }
.dropzone { display: flex; flex-direction: column; align-items: center; gap: var(--space-1); padding: var(--space-5) var(--space-4); border: 1px dashed var(--hairline); border-radius: var(--radius-md); background: var(--surface-2); text-align: center; cursor: pointer; transition: border-color var(--duration-fast) var(--ease-out), background var(--duration-fast) var(--ease-out); }
.dropzone:hover { border-color: var(--brand); background: var(--brand-soft); }
.dropzone-icon { color: var(--brand); font-size: 20px; line-height: 1; }
.dropzone-title { color: var(--ink); font-size: var(--font-size-sm); font-weight: var(--font-weight-semibold); }
.dropzone-hint { color: var(--ink-muted); font-size: var(--font-size-xs); }
.dropzone-input { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; border: 0; }
.upload-hint { margin: var(--space-2) 0 0; color: var(--ink-muted); font-size: var(--font-size-xs); }
.error-state { color: var(--color-error); }
.folder-write { display: flex; gap: var(--space-2); margin-top: var(--space-3); }
.folder-row { display: flex; align-items: center; gap: var(--space-1); }
.folder-row .folder-link { flex: 1 1 auto; width: auto; min-width: 0; }
.folder-ops { display: flex; flex: none; gap: 2px; }
.folder-ops .o2-btn--sm { padding: 2px 6px; font-size: var(--font-size-xs); }
.rename-write { flex-wrap: wrap; }
.folder-write-input { box-sizing: border-box; flex: 1; min-width: 0; padding: 6px 8px; border: 1px solid var(--hairline); border-radius: var(--radius-sm); background: var(--surface-2); color: var(--ink); }
.file-row-actions { white-space: nowrap; }
.preview-drawer { display: flex; flex-direction: column; gap: var(--space-2); }
.preview-drawer h2 { margin: 0 0 var(--space-2); font-size: var(--font-size-md); }
@media (max-width: 960px) { .content-files-master { grid-template-columns: minmax(0, 1fr); } .folder-panel { position: static; max-height: none; } }
</style>
