<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { PageHeader, NoticeBar, EmptyState, AsyncState, Pagination } from '@oa4rust/ui'
const keyword = ref(''); const appliedKeyword = ref(''); const selectedFolderId = ref('0'); const uploadStatus = ref('')
const page = ref(1); const pageSize = ref(20)
function asRows(value: unknown): Record<string, unknown>[] { const list = (value as any)?.data?.data ?? (value as any)?.data ?? value; return Array.isArray(list) ? (list as Record<string, unknown>[]) : [] }
const folderQuery = useQuery({ queryKey: ['r8', 'content', 'folders'], queryFn: async () => asRows(await contentCenterService.listFolders()) })
const folders = computed(() => folderQuery.data.value ?? [])
const queryKey = computed(() => ['r8', 'content', 'files', selectedFolderId.value])
const filesQuery = useQuery({ queryKey, queryFn: async () => asRows(await contentCenterService.listFiles(selectedFolderId.value)) })
const files = computed(() => filesQuery.data.value ?? [])
const filteredFiles = computed(() => {
  const kw = appliedKeyword.value.trim().toLowerCase()
  return files.value.filter((f) => {
    const matchKw = !appliedKeyword.value || String(f.name ?? f.fileName ?? '').toLowerCase().includes(kw)
    return matchKw
  })
})
const pagedFiles = computed(() => filteredFiles.value.slice((page.value - 1) * pageSize.value, page.value * pageSize.value))
const loadError = computed(() => { const e = folderQuery.error.value ?? filesQuery.error.value; return e instanceof Error ? e.message : '' })
function onSearch(): void { appliedKeyword.value = keyword.value.trim(); page.value = 1 }
function selectFolder(folder: Record<string, unknown>): void { selectedFolderId.value = String(folder.id ?? folder.folderId ?? '0'); appliedKeyword.value = ''; page.value = 1 }
async function onUpload(event?: Event): Promise<void> {
  const input = event?.target as HTMLInputElement | undefined; const file = input?.files?.[0]
  if (!file) { uploadStatus.value = '请选择文件'; return }
  const formData = new FormData(); formData.append('file', file); formData.append('folderId', selectedFolderId.value)
  try { uploadStatus.value = '上传中...'; await contentCenterService.uploadFile(formData); uploadStatus.value = `已上传：${file.name}`; void filesQuery.refetch() }
  catch { uploadStatus.value = '上传失败，请重试' }
}
function reload(): void { void folderQuery.refetch(); void filesQuery.refetch() }
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
</script>
<template>
  <div class="page-shell content-files" data-testid="content-files-view">
    <PageHeader title="内容中心 · 文件空间" subtitle="目录树 → 文件列表 → 上传入口，同页闭环" />
    <NoticeBar tone="info" text="文件名检索仅对当前目录做前端过滤；未加载字段统一显示「—」。" />
    <AsyncState :loading="folderQuery.isLoading.value || filesQuery.isLoading.value" :error="loadError" @retry="reload">
      <div class="content-files-master" data-testid="content-files-master">
      <section class="o2-card folder-panel">
        <h2>目录树</h2>
        <EmptyState v-if="folders.length === 0" title="暂无目录" description="可联系管理员创建目录" />
        <ul v-else class="folder-list">
          <li v-for="(folder, i) in folders" :key="String(folder.id ?? folder.folderId ?? i)">
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm folder-link" :class="{ active: selectedFolderId === String(folder.id ?? folder.folderId ?? '0') }" @click="selectFolder(folder)">{{ String(folder.name ?? folder.folderName ?? '未命名目录') }}</button>
          </li>
        </ul>
      </section>
      <section class="o2-card list-panel" data-testid="content-file-list">
        <h2>文件列表</h2>
        <form class="search-form" @submit.prevent="onSearch">
          <label class="sr-only" for="content-file-q">搜索文件名</label>
          <input id="content-file-q" v-model="keyword" aria-label="搜索文件名" placeholder="搜索文件名" />
          <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
        </form>
        <EmptyState v-if="filteredFiles.length === 0" title="暂无文件" description="当前目录没有匹配文件" />
        <div v-else class="o2-table-wrap">
          <table class="o2-table file-table">
            <thead><tr><th>文件名</th><th>大小</th><th>更新时间</th></tr></thead>
            <tbody>
              <tr v-for="(f, i) in pagedFiles" :key="String(f.id ?? f.fileId ?? i)" data-testid="content-file-row">
                <td class="o2-cell-strong">{{ String(f.name ?? f.fileName ?? '—') }}</td>
                <td>{{ String(f.size ?? '—') }}</td>
                <td>{{ String(f.updateTime ?? f.uploadTime ?? '—') }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <Pagination :page="page" :page-size="pageSize" :total="filteredFiles.length" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
      </section>
      <section class="o2-card upload-panel upload-zone" data-testid="content-upload-zone">
        <h2>上传文件</h2>
        <label class="sr-only" for="content-upload-input">选择要上传的文件</label>
        <input id="content-upload-input" type="file" aria-label="选择要上传的文件" @change="onUpload" />
        <p v-if="uploadStatus" class="state" role="status">{{ uploadStatus }}</p>
        <p v-else class="state">选择文件后自动上传至当前目录</p>
      </section>
      </div>
    </AsyncState>
  </div>
</template>
<style scoped>
.content-files-master { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: var(--space-3); align-items: start; }
.search-form { display: flex; flex-wrap: wrap; gap: var(--space-2); margin: var(--space-2) 0; }
.folder-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
.folder-link { width: 100%; text-align: left; }
.folder-link.active { font-weight: 700; }
.upload-zone { border: 2px dashed var(--hairline); border-radius: var(--radius-md); padding: var(--space-4); }
</style>
