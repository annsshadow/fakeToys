<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script setup lang="ts">
/**
 * 流程 BPMN 导入/导出（管理工作台）。
 *
 * 画布 JSON 从流程定义接口装载（parseProcessDefinition），导入成功后用
 * serializeProcessDefinition 回到同一份定义结构，再走既有的
 * POST /processplatform/assemble/designer/save/{id} 保存路径。
 */
import { onMounted, ref } from 'vue'
import { processStartService } from '../../../../packages/apis/src/domainFacades'
import type { BpmnCanvasDefinition } from '../../../../packages/core/src/bpmn-export'
import BpmnIoPanel from '../components/BpmnIoPanel.vue'
import {
  type JsonObject,
  type ProcessCanvasDefinition,
  parseProcessDefinition,
  serializeProcessDefinition,
} from '../contracts/process-definition'

interface ProcessRow {
  id: string
  name: string
}

const processes = ref<ProcessRow[]>([])
const selectedId = ref('')
const processName = ref('')
const canvas = ref<ProcessCanvasDefinition | null>(null)
const baseDefinition = ref<JsonObject>({})
const loading = ref(false)
const saving = ref(false)
const error = ref('')
const notice = ref('')

function messageOf(e: unknown): string {
  return e instanceof Error ? e.message : String(e)
}

async function loadProcesses(): Promise<void> {
  loading.value = true
  error.value = ''
  try {
    const envelope = (await processStartService.startableProcesses('all')) as { data?: unknown }
    const rows = Array.isArray(envelope?.data) ? envelope.data : []
    processes.value = rows
      .map((row) => {
        const item = row as Record<string, unknown>
        return { id: String(item.id ?? ''), name: String(item.name ?? item.processName ?? '') }
      })
      .filter((row) => row.id)
  } catch (e) {
    error.value = `流程列表加载失败：${messageOf(e)}`
  } finally {
    loading.value = false
  }
}

async function selectProcess(): Promise<void> {
  canvas.value = null
  notice.value = ''
  error.value = ''
  if (!selectedId.value) return
  loading.value = true
  try {
    const envelope = (await processStartService.getProcessDefinition(selectedId.value)) as { data?: unknown }
    const payload = envelope?.data ?? envelope
    const parsed = parseProcessDefinition(payload)
    canvas.value = parsed.canvas
    baseDefinition.value = parsed.definition
    processName.value = processes.value.find((row) => row.id === selectedId.value)?.name ?? ''
  } catch (e) {
    error.value = `流程定义加载失败：${messageOf(e)}`
  } finally {
    loading.value = false
  }
}

function onCanvasUpdate(next: BpmnCanvasDefinition): void {
  canvas.value = next as unknown as ProcessCanvasDefinition
}

async function onSave(imported: BpmnCanvasDefinition): Promise<void> {
  if (!selectedId.value || saving.value) return
  saving.value = true
  error.value = ''
  notice.value = ''
  try {
    const definition = serializeProcessDefinition(imported as unknown as ProcessCanvasDefinition, {
      id: selectedId.value,
      name: processName.value,
      base: baseDefinition.value,
    })
    await processStartService.saveProcessDefinition(selectedId.value, definition)
    baseDefinition.value = definition
    notice.value = '已保存流程定义'
  } catch (e) {
    // 画布已由 BpmnIoPanel 的 update:definition 替换：保存失败时保留导入结果供重试，并明确告知未落库。
    error.value = `已导入但保存失败：${messageOf(e)}（画布已保留，可重新导入或稍后重试）`
  } finally {
    saving.value = false
  }
}

onMounted(loadProcesses)
</script>

<template>
  <section class="bpmn-page">
    <header class="bpmn-page-header">
      <h1>流程 BPMN 导入导出</h1>
      <p class="bpmn-page-hint">选择流程后导出 .bpmn 文件；导入成功会替换画布并保存。</p>
    </header>

    <label class="bpmn-page-field">
      <span>流程</span>
      <select v-model="selectedId" data-testid="bpmn-process-select" :disabled="loading" @change="selectProcess">
        <option value="">请选择流程</option>
        <option v-for="row in processes" :key="row.id" :value="row.id">{{ row.name || row.id }}</option>
      </select>
    </label>

    <p v-if="loading" role="status">加载中…</p>
    <p v-if="notice" class="bpmn-page-notice" role="status" data-testid="bpmn-page-notice">{{ notice }}</p>
    <p v-if="error" class="bpmn-page-error" role="alert" data-testid="bpmn-page-error">{{ error }}</p>

    <template v-if="canvas">
      <p class="bpmn-page-summary" data-testid="bpmn-canvas-summary">
        当前画布：{{ canvas.nodes.length }} 个节点 / {{ canvas.edges.length }} 条连线
      </p>
      <BpmnIoPanel
        :definition="canvas"
        :process-name="processName || selectedId"
        @update:definition="onCanvasUpdate"
        @save="onSave"
      />
    </template>
  </section>
</template>

<style scoped>
.bpmn-page {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 16px;
}
.bpmn-page-header h1 {
  margin: 0 0 4px;
  font-size: 18px;
}
.bpmn-page-hint {
  margin: 0;
  color: var(--text-secondary, #667085);
}
.bpmn-page-field {
  display: flex;
  gap: 8px;
  align-items: center;
  max-width: 420px;
}
.bpmn-page-field select {
  flex: 1;
  padding: 6px 8px;
  border: 1px solid var(--border, #d0d5dd);
  border-radius: 6px;
  background: var(--surface, #fff);
  color: inherit;
}
.bpmn-page-summary {
  margin: 0;
  font-weight: 600;
}
.bpmn-page-notice {
  margin: 0;
  color: var(--success, #15803d);
}
.bpmn-page-error {
  margin: 0;
  color: var(--danger, #b91c1c);
}
</style>
