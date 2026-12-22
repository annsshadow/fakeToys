<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script setup lang="ts">
/**
 * 流程 BPMN 导入/导出（管理工作台）。
 *
 * 画布 JSON 从流程定义接口装载（parseProcessDefinition），导入成功后仅替换本地画布。
 * 后端 designer/save 端点已在安全整改（commit 4d0ef4531）中下线，本页不再调用已删除的保存接口。
 */
import { onMounted, ref } from 'vue'
import { processStartService } from '../../../../packages/apis/src/domainFacades'
import type { BpmnCanvasDefinition } from '../../../../packages/core/src/bpmn-export'
import BpmnIoPanel from '../components/BpmnIoPanel.vue'
import { type ProcessCanvasDefinition, parseProcessDefinition } from '../contracts/process-definition'

interface ProcessRow {
  id: string
  name: string
}

const processes = ref<ProcessRow[]>([])
const selectedId = ref('')
const processName = ref('')
const canvas = ref<ProcessCanvasDefinition | null>(null)
const loading = ref(false)
const error = ref('')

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
  error.value = ''
  if (!selectedId.value) return
  loading.value = true
  try {
    const envelope = (await processStartService.getProcessDefinition(selectedId.value)) as { data?: unknown }
    const payload = envelope?.data ?? envelope
    const parsed = parseProcessDefinition(payload)
    canvas.value = parsed.canvas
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


onMounted(loadProcesses)
</script>

<template>
  <section class="bpmn-page">
    <header class="bpmn-page-header">
      <h1>流程 BPMN 导入导出</h1>
      <p class="bpmn-page-hint">选择流程后导出 .bpmn 文件；导入成功仅替换本地画布，不会写回服务器。</p>
    </header>

    <label class="bpmn-page-field">
      <span>流程</span>
      <select v-model="selectedId" data-testid="bpmn-process-select" :disabled="loading" @change="selectProcess">
        <option value="">请选择流程</option>
        <option v-for="row in processes" :key="row.id" :value="row.id">{{ row.name || row.id }}</option>
      </select>
    </label>

    <p v-if="loading" role="status">加载中…</p>
    <p v-if="error" class="bpmn-page-error" role="alert" data-testid="bpmn-page-error">{{ error }}</p>

    <template v-if="canvas">
      <p class="bpmn-page-summary" data-testid="bpmn-canvas-summary">
        当前画布：{{ canvas.nodes.length }} 个节点 / {{ canvas.edges.length }} 条连线
      </p>
      <BpmnIoPanel
        :definition="canvas"
        :process-name="processName || selectedId"
        @update:definition="onCanvasUpdate"
      />
    </template>
  </section>
</template>

<style scoped>
.bpmn-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4);
}
.bpmn-page-header h1 {
  margin: 0 0 var(--space-1);
  font-size: var(--font-size-lg);
}
.bpmn-page-hint {
  margin: 0;
  color: var(--ink-secondary);
}
.bpmn-page-field {
  display: flex;
  gap: var(--space-2);
  align-items: center;
  max-width: calc(var(--space-8) * 8);
}
.bpmn-page-field select {
  flex: 1;
  padding: var(--space-2);
  border: calc(var(--space-1) / 4) solid var(--hairline);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: inherit;
}
.bpmn-page-summary {
  margin: 0;
  font-weight: 600;
}
.bpmn-page-notice {
  margin: 0;
  color: var(--success);
}
.bpmn-page-error {
  margin: 0;
  color: var(--danger);
}
</style>
