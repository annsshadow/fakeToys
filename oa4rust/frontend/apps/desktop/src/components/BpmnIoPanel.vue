<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script setup lang="ts">
/**
 * BPMN 导入/导出面板：导出当前画布为 .bpmn 文件；导入 .bpmn 成功后仅替换本地画布。
 * 后端 designer/save 端点已在安全整改中下线，本面板不再触发保存请求。
 * 失败只显示原因、不动画布（导入是原子的：importBpmn 完整解析成功才 emit）。
 */
import { ref } from 'vue'
import {
  type BpmnCanvasDefinition,
  exportBpmn,
} from '../../../../packages/core/src/bpmn-export'
import { BpmnImportError, importBpmn } from '../../../../packages/core/src/bpmn-import'

const props = defineProps<{
  definition: BpmnCanvasDefinition
  processName: string
}>()

const emit = defineEmits<{
  'update:definition': [definition: BpmnCanvasDefinition]
}>()

const error = ref('')
const notice = ref('')
const warnings = ref<string[]>([])
const fileInput = ref<HTMLInputElement>()

/** 文件名清洗：去掉 Windows/Unix 非法字符，压空白，限长，空名兜底。 */
function sanitizeFileName(name: string): string {
  const cleaned = name
    .replace(/[\\/:*?"<>|]+/g, '_')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, 80)
  return cleaned || 'process'
}

function exportFile(): void {
  error.value = ''
  notice.value = ''
  try {
    const xml = exportBpmn(props.definition, { includeDiagram: true })
    const blob = new Blob([xml], { type: 'application/xml' })
    const url = URL.createObjectURL(blob)
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = `${sanitizeFileName(props.processName)}.bpmn`
    document.body.appendChild(anchor)
    anchor.click()
    anchor.remove()
    URL.revokeObjectURL(url)
    notice.value = `已导出 BPMN：${anchor.download}`
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  }
}

async function onFileChange(event: Event): Promise<void> {
  error.value = ''
  notice.value = ''
  warnings.value = []
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  // 立刻清空，允许再次选择同一个文件。
  input.value = ''
  if (!file) return
  try {
    const imported = importBpmn(await file.text())
    const canvas: BpmnCanvasDefinition = { nodes: imported.nodes, edges: imported.edges }
    emit('update:definition', canvas)
    warnings.value = (imported.warnings ?? []).map((warning) => warning.message)
    notice.value = `已导入 ${imported.nodes.length} 个节点（仅本地预览；后端流程定义保存端点已下线，未落库）`
  } catch (e) {
    error.value = e instanceof BpmnImportError ? e.message : `导入失败：${e instanceof Error ? e.message : String(e)}`
  }
}
</script>

<template>
  <div class="bpmn-io" data-testid="bpmn-io-panel">
    <div class="bpmn-io-actions">
      <button type="button" class="bpmn-io-button" data-testid="bpmn-export" @click="exportFile">导出 BPMN</button>
      <button type="button" class="bpmn-io-button" data-testid="bpmn-import-trigger" @click="fileInput?.click()">
        导入 BPMN
      </button>
      <input
        ref="fileInput"
        class="bpmn-io-file"
        type="file"
        accept=".bpmn,.xml,application/xml,text/xml"
        data-testid="bpmn-import-input"
        @change="onFileChange"
      />
    </div>
    <p v-if="notice" class="bpmn-io-notice" role="status" data-testid="bpmn-notice">{{ notice }}</p>
    <p v-if="error" class="bpmn-io-error" role="alert" data-testid="bpmn-error">{{ error }}</p>
    <ul v-if="warnings.length" class="bpmn-io-warnings" role="status" data-testid="bpmn-warnings">
      <li v-for="warning in warnings.slice(0, 5)" :key="warning">{{ warning }}</li>
      <li v-if="warnings.length > 5" class="bpmn-io-warnings-more">另有 {{ warnings.length - 5 }} 条</li>
    </ul>
  </div>
</template>

<style scoped>
.bpmn-io-actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
}
.bpmn-io-button {
  padding: var(--space-2) var(--space-3);
  border: calc(var(--space-1) / 4) solid var(--hairline);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: inherit;
  cursor: pointer;
}
.bpmn-io-button:hover {
  border-color: var(--brand);
}
.bpmn-io-file {
  position: absolute;
  width: calc(var(--space-1) / 4);
  height: calc(var(--space-1) / 4);
  overflow: hidden;
  clip: rect(0 0 0 0);
  white-space: nowrap;
}
.bpmn-io-notice {
  margin: var(--space-2) 0 0;
  color: var(--success);
}
.bpmn-io-error {
  margin: var(--space-2) 0 0;
  color: var(--danger);
}
.bpmn-io-warnings {
  margin: var(--space-2) 0 0;
  padding-left: var(--space-5);
  color: var(--warning);
}
.bpmn-io-warnings-more {
  list-style: none;
  margin-left: calc(-1 * var(--space-5));
  font-weight: 600;
}
</style>
