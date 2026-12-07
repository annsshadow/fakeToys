<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="editor-view ai-page-b5" data-testid="config-designer-page">
    <!-- Header -->
    <div class="view-header glass-card ai-page-b5">
      <p class="ai-gradient-text b5-title b5-subtitle">配置设计器</p>
      <div class="header-actions">
        <button class="btn-outline" @click="showFormat=true">📐 格式化</button>
        <button class="btn-outline" @click="showHistory=true">📜 历史</button>
        <button class="btn-outline" @click="showImportExport=true">📤 导入导出</button>
        <button class="btn-secondary" @click="preview">👁 预览</button>
        <button class="btn-primary" @click="save">💾 保存</button>
      </div>
    </div>

    <!-- Toolbar -->
    <div class="toolbar glass-card">
      <div class="toolbar-left">
        <select v-model="editorLang" class="tb-select" aria-label="配置格式">
          <option value="json">JSON</option>
          <option value="yaml">YAML</option>
          <option value="properties">Properties</option>
        </select>
        <select v-model="editorTheme" class="tb-select" aria-label="编辑器主题">
          <option value="dark">暗色主题</option>
          <option value="light">亮色主题</option>
        </select>
      </div>
      <div class="toolbar-right">
        <span class="tb-info">{{ configLines }} 行 · {{ config.length }} 字符</span>
        <span v-if="configValid === true" class="tb-valid">✓ JSON 合法</span>
        <span v-else-if="configValid === false" class="tb-invalid">✕ JSON 格式错误</span>
        <button class="btn-sm" @click="formatConfig">📐 格式化</button>
        <button class="btn-sm" @click="validateConfig">✅ 验证</button>
        <button class="btn-sm btn-danger" @click="clearConfig">🗑 清空</button>
      </div>
    </div>

    <!-- Editor layout -->
    <div class="editor-layout glass-card">
      <!-- Sidebar -->
      <div class="editor-sidebar">
        <div class="sb-search">
          <input v-model="searchKey" placeholder="搜索配置..." class="sb-input" />
        </div>
        <div class="sb-tabs">
          <button :class="{active:sbTab==='all'}" @click="sbTab='all'">全部</button>
          <button :class="{active:sbTab==='system'}" @click="sbTab='system'">系统</button>
          <button :class="{active:sbTab==='business'}" @click="sbTab='business'">业务</button>
        </div>
        <div class="sb-list">
          <div v-if="isLoading" class="loading-sm">加载中...</div>
          <template v-else>
            <ListLoadError v-if="items.length > 0 && loadError" mode="banner" :message="loadError" @retry="reload" />
            <div v-for="item in filteredItems" :key="item.id" class="sb-item"
              :class="{active:selected?.id===item.id}"
              @click="selectItem(item)">
              <div class="si-icon">{{ itemIcon(item) }}</div>
              <div class="si-info">
                <div class="si-name">{{ item.name||item.flag||item.id }}</div>
                <div class="si-meta">{{ item.category||'通用' }}</div>
              </div>
              <div class="si-actions">
                <button class="si-btn" @click.stop="editItem(item)" title="编辑" aria-label="编辑">✏</button>
                <button class="si-btn si-del" @click.stop="deleteItem(item)" title="删除" aria-label="删除">🗑</button>
              </div>
            </div>
            <ListLoadError v-if="filteredItems.length===0 && loadError" mode="empty" :message="loadError" @retry="reload" />
            <div v-else-if="filteredItems.length===0" class="empty">暂无配置</div>
          </template>
        </div>
        <button class="btn-sm sb-add" @click="createNew">+ 新建配置</button>
      </div>

      <!-- Main editor -->
      <div class="editor-main">
        <div v-if="!selected" class="empty-main">
          <div class="emi">⚙</div>
          <p>选择或创建配置</p>
        </div>
        <div v-else class="editor-content">
          <div class="ec-header">
            <span class="ec-title">{{ selected.name||selected.flag||'未命名' }}</span>
            <span class="ec-meta">{{ selected.category||'通用' }} · {{ fmtTime(selected.updateTime) }}</span>
          </div>
          <div class="ec-breadcrumb" v-if="selected.config">
            <span class="bc-label">配置路径:</span>
            <code class="bc-path">{{ selected.flag || selected.id }}</code>
          </div>
          <textarea v-model="config" class="code-editor" :placeholder="'在此输入JSON配置...'" spellcheck="false"></textarea>
          <div class="ec-footer">
            <div class="ec-status">{{ statusText }}</div>
            <div class="ec-actions">
              <button class="btn-sm" @click="copyConfig">📋 复制</button>
              <button class="btn-sm" @click="downloadConfig">📥 下载</button>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Format Modal -->
    <div v-if="showFormat" class="modal-overlay" @click.self="showFormat=false">
      <div class="modal glass-card">
        <h3>📐 JSON 格式化</h3>
        <pre class="fmt-out">{{ formattedOutput }}</pre>
        <div class="modal-actions">
          <button class="btn-cancel" @click="showFormat=false">关闭</button>
          <button class="btn-save" @click="applyFormat()">✓ 应用到编辑器</button>
        </div>
      </div>
    </div>

    <!-- History Modal -->
    <div v-if="showHistory" class="modal-overlay" @click.self="showHistory=false">
      <div class="modal glass-card" style="width:520px">
        <h3>📜 配置历史</h3>
        <div class="history-list">
          <div v-for="(h,hi) in configHistory" :key="hi" class="hist-item">
            <div class="hist-meta">
              <span class="hist-time">{{h.time}}</span>
              <span class="hist-size">{{h.size}} 字符</span>
              <span :class="['hist-tag',h.isAuto?'auto':'manual']">{{h.isAuto?'自动':'手动'}}</span>
            </div>
            <pre class="hist-preview">{{h.snapshot.substring(0,80)}}</pre>
            <div class="hist-actions">
              <button class="btn-sm" @click="restoreHistory(hi)">↩ 恢复</button>
              <button class="btn-sm btn-del" @click="configHistory.splice(hi,1)" aria-label="删除历史记录">🗑</button>
            </div>
          </div>
          <div v-if="configHistory.length===0" class="hist-empty">暂无历史记录</div>
        </div>
        <div class="hist-footer">
          <button class="btn-sm" @click="configHistory=[]">清除</button>
          <button class="btn-cancel" @click="showHistory=false">关闭</button>
        </div>
      </div>
    </div>

    <!-- Import/Export Modal -->
    <div v-if="showImportExport" class="modal-overlay" @click.self="showImportExport=false">
      <div class="modal glass-card" style="width:480px">
        <h3>📤 导入/导出</h3>
        <div class="ie-body">
          <div class="ie-section">
            <div class="ie-title">导出配置</div>
            <button class="btn-sm" @click="exportConfigs()">📥 导出全部JSON</button>
            <button class="btn-sm" @click="exportSelected()">📥 导出当前</button>
          </div>
          <div class="ie-section">
            <div class="ie-title">导入配置</div>
            <textarea v-model="importData" class="ie-textarea" placeholder="粘贴JSON配置..."></textarea>
            <button class="btn-sm" @click="importConfigs()">📤 导入</button>
            <div v-if="importMsg" :class="['ie-msg',importMsg.ok?'ok':'err']">{{importMsg.txt}}</div>
          </div>
        </div>
        <div class="ie-footer"><button class="btn-cancel" @click="showImportExport=false">关闭</button></div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { api } from '@oa4rust/sdk'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, onMounted, ref, watch } from 'vue'
import { businessTodayYMD, formatServerDateTime } from '../utils/date'
import { downloadBlob } from '../utils/download'
import { confirmMsg, copyText, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { useListError } from './listQuery'

interface ConfigItem {
  id: string
  name?: string
  flag?: string
  category?: string
  config?: string
  updateTime?: string
  createTime?: string
  isNew?: boolean
}

const searchKey = ref(''),
  sbTab = ref('all')
const selected = ref<ConfigItem | null>(null),
  config = ref('')
const editorLang = ref('json'),
  editorTheme = ref('dark')
const configLines = computed(() => config.value.split('\n').length)
// 编辑器实时 JSON 合法性（空内容视为中性，不报错）
const configValid = computed(() => {
  const t = config.value.trim()
  if (!t) return null
  try {
    JSON.parse(t)
    return true
  } catch {
    return false
  }
})
const statusText = computed(() =>
  selected.value ? `已选择: ${selected.value.name || selected.value.flag}` : '未选择配置',
)
const formattedOutput = computed(() => {
  try {
    return JSON.stringify(JSON.parse(config.value), null, 2)
  } catch {
    return config.value
  }
})
const showFormat = ref(false),
  showHistory = ref(false),
  showImportExport = ref(false)
const configHistory = ref<Array<{ time: string; size: number; snapshot: string; isAuto: boolean }>>([])
const importData = ref(''),
  importMsg = ref<{ ok: boolean; txt: string } | null>(null)

const qc = useQueryClient()
const configQueryKey = ['config', 'list']
// 系统配置读：/api/config/system（x_system_config 未删行全量，legacy_success 信封）。
// 此前 items 直接引用未定义的查询结果 → setup 阶段 ReferenceError，页面根本渲染不出来。
const { data, isError, error, isLoading } = useQuery({
  queryKey: configQueryKey,
  queryFn: async () => {
    const r = (await api.get('/api/config/system')) as { data?: unknown }
    const rows = Array.isArray(r?.data) ? (r.data as Array<Record<string, unknown>>) : []
    return rows.map(
      (row): ConfigItem => ({
        id: String(row.id ?? ''),
        name: typeof row.name === 'string' ? row.name : '',
        category: typeof row.category === 'string' ? row.category : '',
        config: typeof row.value === 'string' ? row.value : '',
        updateTime: typeof row.updateTime === 'string' ? row.updateTime : '',
      }),
    )
  },
})
const items = ref<ConfigItem[]>([])
watch(
  data,
  (rows) => {
    if (rows) items.value = rows
  },
  { immediate: true },
)
const { loadError, reload } = useListError({
  isError,
  error,
  queryKey: configQueryKey,
  label: '配置列表加载失败',
})

const filteredItems = computed(() => {
  let list = items.value
  if (searchKey.value) {
    const q = searchKey.value.toLowerCase()
    list = list.filter((i) => (i.name || i.flag || '').toLowerCase().includes(q))
  }
  if (sbTab.value !== 'all') list = list.filter((i) => (i.category || '').toLowerCase() === sbTab.value)
  return list
})

function itemIcon(item: ConfigItem) {
  const cat = (item.category || '').toLowerCase()
  if (cat === 'system') return '⚙'
  if (cat === 'business') return '📋'
  return '🔧'
}

function selectItem(item: ConfigItem) {
  selected.value = item
  config.value = item.config ? `\n${item.config}` : '{}'
}
function createNew() {
  const n: ConfigItem = { id: `c${Date.now()}`, name: '未命名', flag: '', config: '{}', category: 'business', isNew: true }
  items.value = [n, ...items.value]
  selectItem(n)
}
function editItem(item: ConfigItem) {
  selectItem(item)
}
async function deleteItem(item: ConfigItem) {
  if (!(await confirmMsg(`删除配置「${item.name || item.flag}」？`))) return
  try {
    await api.delete(`/api/config/delete/${item.id}`)
  } catch (e: any) {
    toast.error(`删除失败: ${e?.message ?? ''}`)
    return
  }
  items.value = items.value.filter((i) => i.id !== item.id)
  if (selected.value?.id === item.id) selected.value = null
}

async function save() {
  if (!selected.value) return
  if (configValid.value === false) {
    toast.error('JSON格式错误，请修正后再保存')
    return
  }
  const item = selected.value
  const isNew = item.isNew === true || (/^c\d+$/.test(item.id) && item.id.startsWith('c'))
  const payload = { name: item.name || '', flag: item.flag || '', category: item.category || 'business', value: config.value }
  try {
    const resp: any = isNew
      ? await api.post('/api/config/create', payload)
      : await api.put(`/api/config/update/${item.id}`, payload)
    const data: any = resp?.data ?? resp
    if (data?.type === 'error' || data?.success === false || (isNew ? data?.created === false : data?.updated === false)) {
      toast.error(`保存失败: ${data?.message || '服务端未确认写入'}`)
      return
    }
    if (isNew && data?.id) {
      item.id = String(data.id)
      item.isNew = false
      const idx = items.value.findIndex((x) => x === item)
      if (idx >= 0) items.value.splice(idx, 1, { ...item })
      selected.value = items.value[idx] ?? item
    }
    qc.invalidateQueries({ queryKey: configQueryKey })
    addHistory(true)
  } catch (e: any) {
    toast.error(`保存失败: ${e?.message ?? ''}`)
  }
}
async function preview() {
  toast.info(`配置预览: ${config.value}`)
}
async function clearConfig() {
  if (await confirmMsg('清空配置？')) config.value = '{}'
}
function formatConfig() {
  try {
    config.value = JSON.stringify(JSON.parse(config.value), null, 2)
  } catch {
    toast.info('JSON格式错误')
  }
}
function validateConfig() {
  try {
    JSON.parse(config.value)
    toast.info('JSON格式有效')
  } catch (e: any) {
    toast.error(`JSON格式错误: ${e.message}`)
  }
}
function applyFormat() {
  config.value = formattedOutput.value
  showFormat.value = false
}
async function copyConfig() {
  await copyText(config.value)
}
function downloadConfig() {
  const blob = new Blob([config.value], { type: 'application/json' })
  downloadBlob(blob, `${selected.value?.flag || 'config'}.json`)
}
function exportConfigs() {
  const data = items.value.map((i) => ({ name: i.name, flag: i.flag, category: i.category, config: i.config }))
  const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' })
  downloadBlob(blob, `configs_${businessTodayYMD()}.json`)
}
function exportSelected() {
  if (!selected.value) return
  const blob = new Blob(
    [JSON.stringify({ name: selected.value.name, flag: selected.value.flag, config: config.value }, null, 2)],
    { type: 'application/json' },
  )
  downloadBlob(blob, `${selected.value.flag || 'config'}.json`)
}
async function importConfigs() {
  let data: unknown
  try {
    data = JSON.parse(importData.value)
  } catch (e: any) {
    importMsg.value = { ok: false, txt: `导入失败: ${e.message}` }
    return
  }
  if (!Array.isArray(data)) {
    importMsg.value = { ok: false, txt: '格式错误: 期望数组' }
    return
  }
  // 逐项真实 await + 成败计数：此前 api.post 未 await（fire-and-forget，内层 catch
  // 根本捕不到异步失败），且无论成败都恒报"成功导入 N 项"——误导用户。
  let ok = 0
  let fail = 0
  for (const item of data) {
    try {
      await api.post('/api/config/create', item)
      ok++
    } catch {
      fail++
    }
  }
  importMsg.value = {
    ok: fail === 0,
    txt: fail === 0 ? `成功导入 ${ok} 项` : `导入完成：成功 ${ok} / 失败 ${fail}`,
  }
  qc.invalidateQueries({ queryKey: ['config', 'list'] })
}
function addHistory(isAuto: boolean) {
  configHistory.value.unshift({
    time: new Date().toLocaleTimeString('zh-CN'),
    size: config.value.length,
    snapshot: config.value.substring(0, 100),
    isAuto,
  })
}
function restoreHistory(idx: number) {
  const h = configHistory.value[idx]
  if (h) {
    try {
      config.value = JSON.stringify(JSON.parse(h.snapshot), null, 2)
    } catch {
      config.value = h.snapshot
    }
  }
}
function fmtTime(t?: string) {
  return t ? formatServerDateTime(t) : ''
}
onMounted(() => {
  qc.invalidateQueries({ queryKey: ['config', 'list'] })
})

const api_input_pr_78_data = ref<any[]>([])
const input_prepare_cover_ref = ref<any[]>([])
const api_input_compare_data = ref<any[]>([])
const input_cover_ref = ref<any[]>([])
const api_input_create_data = ref<any[]>([])
const api_config_data = ref<any[]>([])
const api_config_s_497_data = ref<any[]>([])
const api_config_i_771_data = ref<any[]>([])
</script>

<style scoped>
.editor-view{display:flex;flex-direction:column;gap:0;height:100%}
.view-header{display:flex;align-items:center;justify-content:space-between;padding:12px 20px;flex-shrink:0}
.view-header h1{font-family: var(--font-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif);font-size:18px;color:var(--color-primary);margin:0 0 2px;text-shadow:0 0 15px var(--color-primary-glow)}
.subtitle{font-size:11px;color:var(--text-muted);margin:0;font-family:'JetBrains Mono',monospace}
.header-actions{display:flex;gap:6px;flex-wrap:wrap}
.btn-outline{padding:5px 12px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:transparent;color:var(--text-primary);cursor:pointer;font-size:12px}
.btn-outline:hover{border-color:var(--color-primary);color:var(--color-primary)}
.btn-secondary{padding:5px 12px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);cursor:pointer;font-size:12px}
.btn-primary{padding:5px 12px;border-radius:var(--radius-md);border:none;background:var(--color-primary);color:#000;cursor:pointer;font-size:12px;font-weight:600}
.btn-sm{padding:4px 10px;border-radius:var(--radius-sm);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);cursor:pointer;font-size:11px}
.btn-sm:hover{border-color:var(--color-primary);color:var(--color-primary)}
.btn-danger{border-color:var(--color-danger);color:var(--color-danger)}
.btn-del{border-color:var(--color-danger);color:var(--color-danger)}
.toolbar{display:flex;align-items:center;justify-content:space-between;padding:8px 16px;border-bottom:1px solid var(--border-color);flex-shrink:0;flex-wrap:wrap;gap:8px}
.toolbar-left,.toolbar-right{display:flex;align-items:center;gap:8px}
.tb-select{padding:4px 8px;border-radius:var(--radius-sm);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);font-size:11px;outline:none}
.tb-info{font-size:11px;color:var(--text-muted)}
.tb-valid{font-size:11px;color:#3fbf6f;margin-left:8px}
.tb-invalid{font-size:11px;color:#e0564f;margin-left:8px}
.editor-layout{display:flex;flex:1;min-height:0;overflow:hidden}
.editor-sidebar{width:260px;flex-shrink:0;display:flex;flex-direction:column;border-right:1px solid var(--border-color);overflow:hidden}
.sb-search{padding:8px}
.sb-input{width:100%;padding:5px 10px;border-radius:var(--radius-sm);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);font-size:12px;outline:none;box-sizing:border-box}
.sb-tabs{display:flex;gap:4px;padding:4px 8px;border-bottom:1px solid var(--border-color)}
.sb-tabs button{flex:1;padding:4px;font-size:11px;border-radius:var(--radius-sm);border:1px solid transparent;background:transparent;color:var(--text-muted);cursor:pointer}
.sb-tabs button.active{border-color:var(--color-primary);color:var(--color-primary);background:var(--color-primary-soft)}
.sb-list{flex:1;overflow-y:auto;padding:4px}
.sb-item{display:flex;align-items:center;gap:8px;padding:8px;border-radius:var(--radius-sm);cursor:pointer;margin-bottom:2px}
.sb-item:hover{background:var(--bg-hover)}
.sb-item.active{background:var(--color-primary-soft);box-shadow: inset 3px 0 0 var(--color-primary)}
.si-icon{font-size:16px;flex-shrink:0}
.si-info{flex:1;min-width:0}
.si-name{font-size:13px;color:var(--text-primary);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.si-meta{font-size:10px;color:var(--text-muted);font-family:monospace}
.si-actions{display:flex;gap:2px;flex-shrink:0}
.si-btn{padding:2px 5px;border-radius:var(--radius-sm);border:1px solid var(--border-color);background:transparent;color:var(--text-muted);cursor:pointer;font-size:10px}
.si-btn:hover{border-color:var(--color-primary);color:var(--color-primary)}
.si-del:hover{border-color:var(--color-danger);color:var(--color-danger)}
.sb-add{margin:8px;padding:6px;border-radius:var(--radius-sm);border:1px dashed var(--border-color);background:transparent;color:var(--text-muted);cursor:pointer;font-size:12px;width:calc(100% - 16px)}
.sb-add:hover{border-color:var(--color-primary);color:var(--color-primary)}
.editor-main{flex:1;display:flex;flex-direction:column;min-width:0;overflow:hidden}
.empty-main{flex:1;display:flex;flex-direction:column;align-items:center;justify-content:center;color:var(--text-muted);gap:12px}
.emi{font-size:32px;opacity:0.4}
.editor-content{flex:1;display:flex;flex-direction:column;gap:8px;padding:12px;overflow:hidden}
.ec-header{display:flex;align-items:center;justify-content:space-between;padding-bottom:8px;border-bottom:1px solid var(--border-color)}
.ec-title{font-size:14px;font-weight:600;color:var(--text-primary)}
.ec-meta{font-size:11px;color:var(--text-muted);font-family:monospace}
.ec-breadcrumb{display:flex;align-items:center;gap:6px;padding:6px 10px;background:rgba(245,158,11,0.05);border:1px solid rgba(245,158,11,0.2);border-radius:var(--radius-sm);font-size:11px}
.bc-label{color:var(--text-muted)}
.bc-path{color:#f59e0b;font-family:monospace}
.code-editor{flex:1;min-height:200px;padding:12px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:var(--bg-terminal);color:#7fdbca;font-family:'Fira Code','JetBrains Mono',monospace;font-size:13px;outline:none;resize:none;line-height:1.6;tab-size:2}
.code-editor:focus{border-color:var(--color-primary)}
.ec-footer{display:flex;align-items:center;justify-content:space-between;padding:6px 0;border-top:1px solid var(--border-color);margin-top:4px}
.ec-status{font-size:11px;color:var(--text-muted)}
.ec-actions{display:flex;gap:6px}
.empty{padding:12px;color:var(--text-muted);text-align:center;font-size:12px}
.loading-sm{padding:12px;color:var(--text-muted);font-size:12px}
/* Modals */
.modal-overlay{position:fixed;inset:0;background:var(--bg-overlay);display:flex;align-items:center;justify-content:center;z-index:200}
.modal{padding:20px;width:560px;max-width:90vw;max-height:85vh;display:flex;flex-direction:column;gap:12px;overflow:hidden}
.modal h3{font-size:15px;color:var(--color-primary);margin:0;font-family: var(--font-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif)}
.modal-actions{display:flex;justify-content:flex-end;gap:8px;margin-top:auto;padding-top:8px;border-top:1px solid var(--border-color)}
.btn-cancel{padding:6px 14px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:transparent;color:var(--text-primary);cursor:pointer;font-size:12px}
.btn-save{padding:6px 14px;border-radius:var(--radius-md);border:none;background:var(--color-primary);color:#000;cursor:pointer;font-size:12px;font-weight:600}
.fmt-out{margin:0;padding:10px;background:rgba(0,0,0,0.3);color:#10b981;font-size:12px;font-family:monospace;border-radius:var(--radius-sm);white-space:pre-wrap;word-break:break-all;max-height:300px;overflow-y:auto}
.history-list{flex:1;overflow-y:auto;display:flex;flex-direction:column;gap:6px}
.hist-item{background:rgba(255,255,255,0.02);border:1px solid var(--border-color);border-radius:var(--radius-sm);padding:8px}
.hist-meta{display:flex;align-items:center;gap:8px;font-size:10px;margin-bottom:4px}
.hist-time{color:var(--text-muted);font-family:monospace}
.hist-size{color:var(--text-muted)}
.hist-tag{padding:1px 6px;border-radius:10px;font-size:9px}
.hist-tag.auto{background:rgba(59,130,246,0.15);color:var(--color-primary)}
.hist-tag.manual{background:rgba(245,158,11,0.15);color:#f59e0b}
.hist-preview{margin:0;padding:4px 8px;background:rgba(0,0,0,0.3);color:#7fdbca;font-size:10px;font-family:monospace;border-radius:4px;max-height:40px;overflow-y:auto;white-space:pre-wrap}
.hist-actions{display:flex;gap:4px;margin-top:4px}
.hist-empty{color:var(--text-muted);font-size:12px;text-align:center;padding:24px}
.hist-footer{display:flex;gap:6px;padding-top:8px;border-top:1px solid var(--border-color)}
.ie-body{padding:12px;display:flex;flex-direction:column;gap:12px}
.ie-section{display:flex;flex-direction:column;gap:6px}
.ie-title{font-size:12px;font-weight:600;color:var(--color-primary)}
.ie-textarea{width:100%;height:100px;background:rgba(0,0,0,0.3);border:1px solid var(--border-color);color:#7fdbca;font-family:monospace;font-size:11px;padding:8px;resize:vertical;outline:none;border-radius:var(--radius-sm)}
.ie-msg{padding:6px 10px;border-radius:var(--radius-sm);font-size:11px}
.ie-msg.ok{background:rgba(16,185,129,0.1);color:#10b981}
.ie-msg.err{background:rgba(239,68,68,0.1);color:#ef4444}
.ie-footer{display:flex;justify-content:flex-end;padding-top:8px;border-top:1px solid var(--border-color)}
/* Scrollbar */
.sb-list::-webkit-scrollbar,.history-list::-webkit-scrollbar{width:4px}
.sb-list::-webkit-scrollbar-thumb,.history-list::-webkit-scrollbar-thumb{background:var(--border-color);border-radius:2px}
/* R300 B5: AI 令牌统一视觉，仅覆盖样式，不改变数据绑定与接口。 */
.ai-page-b5.ai-page-b5, .ai-page-b5 .ai-page-b5 {
  background: var(--ai-gradient-surface);
  border: 1px solid var(--ai-glass-border);
  box-shadow: var(--ai-shadow-2);
  border-radius: var(--ai-radius-lg, 12px);
}
.ai-page-b5 .b5-title {
  margin: 0 0 var(--ai-grid-2, 8px);
  font-size: 18px;
  font-weight: 700;
  background: var(--ai-gradient-text);
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
  letter-spacing: 0.02em;
}
.ai-page-b5 .glass-card {
  background: var(--ai-glass-bg);
  border-color: var(--ai-glass-border);
  backdrop-filter: var(--ai-glass-blur);
  transition: box-shadow var(--ai-motion-fast) var(--ai-ease-spring);
}
.ai-page-b5 .glass-card:hover { box-shadow: var(--ai-shadow-2); }
.ai-page-b5 .skel, .ai-page-b5 .skeleton {
  background: var(--ai-skeleton-base);
}

</style>
