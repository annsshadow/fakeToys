<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

/** R8 P4-04：文件空间 = 目录树 + 文件列表 + 上传入口，同页闭环；数据全走内容中心门面。 */
const keyword = ref('')
const appliedKeyword = ref('')
const selectedFolderId = ref('0')
const uploadStatus = ref('')

function asRows(value: unknown): Record<string, unknown>[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Record<string, unknown>[]) : []
}

const folderQuery = useQuery({
  queryKey: ['r8', 'content', 'folders'],
  queryFn: async () => {
    const response: any = await contentCenterService.listFolders()
    return asRows(response)
  },
})
const folders = computed(() => folderQuery.data.value ?? [])

// 目录切换真实消费点：selectedFolderId 进入 queryKey，驱动文件列表重取。
const queryKey = computed(() => ['r8', 'content', 'files', selectedFolderId.value])
const filesQuery = useQuery({
  queryKey,
  queryFn: async () => {
    const response: any = await contentCenterService.listFiles(selectedFolderId.value)
    return asRows(response)
  },
})
const files = computed(() => filesQuery.data.value ?? [])

// 筛选真实消费点：keyword 经 onSearch 写入 appliedKeyword，再由 matchKw 谓词过滤列表。
const filteredFiles = computed(() => {
  const kw = appliedKeyword.value.trim().toLowerCase()
  return files.value.filter((f) => {
    const matchKw = !appliedKeyword.value || String(f.name ?? f.fileName ?? '').toLowerCase().includes(kw)
    return matchKw
  })
})
const loadError = computed(() => {
  const e = folderQuery.error.value ?? filesQuery.error.value
  return e instanceof Error ? e.message : ''
})
function onSearch(): void {
  appliedKeyword.value = keyword.value.trim()
}
function selectFolder(folder: Record<string, unknown>) {
  selectedFolderId.value = String(folder.id ?? folder.folderId ?? '0')
  appliedKeyword.value = ''
}
async function onUpload(event?: Event): Promise<void> {
  const input = event?.target as HTMLInputElement | undefined
  const file = input?.files?.[0]
  if (!file) {
    uploadStatus.value = '请选择文件'
    return
  }
  const formData = new FormData()
  formData.append('file', file)
  formData.append('folderId', selectedFolderId.value)
  try {
    uploadStatus.value = '上传中...'
    await contentCenterService.uploadFile(formData)
    uploadStatus.value = `已上传：${file.name}`
    void filesQuery.refetch()
  } catch {
    uploadStatus.value = '上传失败，请重试'
  }
}
function reload(): void {
  void folderQuery.refetch()
  void filesQuery.refetch()
}
</script>

<template>
  <div class="content-files ai-page" data-testid="content-files-view">
    <header class="detail-hero ai-panel glass-card">
      <div>
        <h1>内容中心 · 文件空间</h1>
        <p>目录树 → 文件列表 → 上传入口，同页闭环</p>
      </div>
    </header>

    <div v-if="loadError" class="state error-state" role="alert">
      {{ loadError }}
      <button type="button" class="btn-sm" @click="reload">重试</button>
    </div>

    <div v-else class="content-files-master" data-testid="content-files-master">
      <section class="glass-card tree-panel" data-testid="content-folder-tree">
        <h2>目录树</h2>
        <p v-if="folderQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="folders.length === 0" class="state">暂无目录</p>
        <ul v-else class="folder-list">
          <li v-for="(folder, i) in folders" :key="String(folder.id ?? folder.folderId ?? i)">
            <button type="button" class="folder-link" :class="{ active: selectedFolderId === String(folder.id ?? folder.folderId ?? '0') }" @click="selectFolder(folder)">
              {{ String(folder.name ?? folder.folderName ?? '未命名目录') }}
            </button>
          </li>
        </ul>
      </section>

      <section class="glass-card list-panel" data-testid="content-file-list">
        <h2>文件列表</h2>
        <form class="search-form" @submit.prevent="onSearch">
          <label class="sr-only" for="content-file-q">搜索文件名</label>
          <input id="content-file-q" v-model="keyword" aria-label="搜索文件名" placeholder="搜索文件名" />
          <button type="submit" class="btn-sm">搜索</button>
        </form>
        <p v-if="filesQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="filteredFiles.length === 0" class="state">暂无文件</p>
        <table v-else class="file-table">
          <thead>
            <tr><th>文件名</th><th>大小</th><th>更新时间</th></tr>
          </thead>
          <tbody>
            <tr v-for="(f, i) in filteredFiles" :key="String(f.id ?? f.fileId ?? i)" data-testid="content-file-row">
              <td>{{ String(f.name ?? f.fileName ?? '—') }}</td>
              <td>{{ String(f.size ?? '—') }}</td>
              <td>{{ String(f.updateTime ?? f.uploadTime ?? '—') }}</td>
            </tr>
          </tbody>
        </table>
      </section>

      <section class="glass-card upload-panel" data-testid="content-upload-zone">
        <h2>上传文件</h2>
        <label class="sr-only" for="content-upload-input">选择要上传的文件</label>
        <input id="content-upload-input" type="file" aria-label="选择要上传的文件" @change="onUpload" />
        <p v-if="uploadStatus" class="state" role="status">{{ uploadStatus }}</p>
        <p v-else class="state">选择文件后自动上传至当前目录</p>
      </section>
    </div>
  </div>
</template>
