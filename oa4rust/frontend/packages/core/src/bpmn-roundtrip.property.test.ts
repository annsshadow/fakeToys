// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment jsdom
/**
 * BPMN 往返属性式测试：固定种子伪随机画布（1–30 节点，随机业务字段与连线），
 * 每个画布 exportBpmn → importBpmn → exportBpmn，用 DOMParser 比较语义模型
 * （节点标签/id、连线 source/target、DI 坐标与扩展字段），并检查业务字段经导入后
 * 逐字段等值。失败时打印种子并做删除式缩小（删节点/删连线后仍失败则保留）。
 *
 * 不引入新依赖：伪随机用 mulberry32，缩小只做「删除后仍失败」。
 */
import { describe, expect, it } from 'vitest'
import { type BpmnCanvasDefinition, type BpmnCanvasEdge, type BpmnCanvasNode, exportBpmn } from './bpmn-export'
import { importBpmn } from './bpmn-import'

const BASE_SEED = 20261221
const CASE_COUNT = 100
const BPMN_NS = 'http://www.omg.org/spec/BPMN/20100524/MODEL'
const BPMNDI_NS = 'http://www.omg.org/spec/BPMN/20100524/DI'
const DC_NS = 'http://www.omg.org/spec/DD/20100524/DC'
const DI_NS = 'http://www.omg.org/spec/DD/20100524/DI'
const OA4_NS = 'http://oa4rust.local/schema/bpmn/extension'

/** 画布节点类型全集；parallel 在导入时归一为 gate_and（文档化），XML 层仍是 parallelGateway。 */
const NODE_TYPES = ['start', 'end', 'task', 'approval', 'gate_xor', 'gate_and', 'parallel'] as const

const FIELD_NAMES = ['assignee', 'script', 'note', 'formId', 'weight', 'enabled', 'payload', '标签', 'quoted"name']

const LABELS = ['', '开始', '经理审批', '并行处理', '通过 "引号"', '<标签> & 符号', "单引号'"]

const CONDITIONS = ['${days > 3}', '${ok && "a" < "b"}', '审批条件', '  空格条件  ']

/** 业务字段值文本：覆盖中文、引号、尖括号、空串、前后空格、换行、XML 实体、emoji。 */
const VALUE_TEXTS = [
  '',
  '纯中文审批意见',
  '包含 "双引号"',
  "单引号'",
  '<tag> & "quoted"',
  '  前后空格  ',
  '多行\n第二行',
  '${days > 3 && ok}',
  '&amp; 已是实体',
  'emoji 🚀',
  '0',
]

/** mulberry32：32 位状态的确定性伪随机，同一种子每次生成同一画布。 */
function mulberry32(seed: number): () => number {
  let state = seed >>> 0
  return () => {
    state = (state + 0x6d2b79f5) >>> 0
    let value = state
    value = Math.imul(value ^ (value >>> 15), value | 1)
    value ^= value + Math.imul(value ^ (value >>> 7), value | 61)
    return ((value ^ (value >>> 14)) >>> 0) / 4294967296
  }
}

function int(rng: () => number, min: number, max: number): number {
  return min + Math.floor(rng() * (max - min + 1))
}

function pick<T>(rng: () => number, items: readonly T[]): T {
  return items[int(rng, 0, items.length - 1)] as T
}

function shuffle<T>(rng: () => number, items: T[]): void {
  for (let index = items.length - 1; index > 0; index--) {
    const other = int(rng, 0, index)
    const temporary = items[index] as T
    items[index] = items[other] as T
    items[other] = temporary
  }
}

function randomValue(rng: () => number): unknown {
  switch (int(rng, 0, 4)) {
    case 0:
      return pick(rng, VALUE_TEXTS)
    case 1:
      return pick(rng, [0, -1, 3.5, 1e6, -0.25, int(rng, -1000, 1000)])
    case 2:
      return rng() < 0.5
    case 3:
      return null
    default:
      return rng() < 0.5
        ? { fields: [pick(rng, VALUE_TEXTS), int(rng, 0, 9)], required: rng() < 0.5 }
        : [int(rng, 0, 9), pick(rng, VALUE_TEXTS), null]
  }
}

function makeNode(rng: () => number, index: number): BpmnCanvasNode {
  const node: BpmnCanvasNode = {
    id: `n${index}`,
    type: pick(rng, NODE_TYPES),
    x: int(rng, 0, 900),
    y: int(rng, 0, 700),
  }
  if (rng() < 0.7) node.label = pick(rng, LABELS)
  if (rng() < 0.6) {
    node.w = int(rng, 20, 200)
    node.h = int(rng, 20, 120)
  }
  const names = [...FIELD_NAMES]
  shuffle(rng, names)
  const fieldCount = int(rng, 0, 4)
  for (const name of names.slice(0, fieldCount)) node[name] = randomValue(rng)
  return node
}

function makeCanvas(rng: () => number): BpmnCanvasDefinition {
  const nodes = Array.from({ length: int(rng, 1, 30) }, (_, index) => makeNode(rng, index))
  const edges: BpmnCanvasEdge[] = []
  let edgeSeq = 0
  for (const from of nodes) {
    const outgoing = int(rng, 0, 2)
    for (let index = 0; index < outgoing; index++) {
      const edge: BpmnCanvasEdge = { id: `e${edgeSeq++}`, from: from.id, to: pick(rng, nodes).id }
      if (rng() < 0.4) edge.label = pick(rng, LABELS)
      if (rng() < 0.3) edge.condition = pick(rng, CONDITIONS)
      if (rng() < 0.3) {
        edge.waypoints = Array.from({ length: int(rng, 1, 3) }, () => ({ x: int(rng, 0, 900), y: int(rng, 0, 700) }))
      }
      edges.push(edge)
    }
  }
  shuffle(rng, edges)
  return { nodes, edges }
}

interface RoundTripModel {
  nodes: Array<{ id: string; tag: string; name: string }>
  flows: Array<{ id: string; from: string; to: string; name: string; condition: string }>
  shapes: Array<{ element: string; x: string; y: string; width: string; height: string }>
  waypoints: Array<{ element: string; points: string }>
  fields: Array<{ node: string; name: string; type: string; value: string }>
}

/** 用 DOMParser 抽取与顺序无关的语义模型。 */
function modelOf(xml: string): RoundTripModel {
  const document = new DOMParser().parseFromString(xml, 'application/xml')
  const parseError = document.querySelector('parsererror')
  if (parseError) throw new Error(`XML 解析失败：${parseError.textContent ?? ''}`)
  const process = document.getElementsByTagNameNS(BPMN_NS, 'process')[0]
  if (!process) throw new Error('缺少 bpmn:process')
  const children = Array.from(process.children)

  const nodes = children
    .filter(
      (element) =>
        element.namespaceURI === BPMN_NS && element.localName !== 'sequenceFlow' && element.localName !== 'documentation',
    )
    .map((element) => ({ id: element.getAttribute('id') ?? '', tag: element.localName, name: element.getAttribute('name') ?? '' }))
    .sort((a, b) => a.id.localeCompare(b.id))

  const flows = children
    .filter((element) => element.localName === 'sequenceFlow')
    .map((element) => ({
      id: element.getAttribute('id') ?? '',
      from: element.getAttribute('sourceRef') ?? '',
      to: element.getAttribute('targetRef') ?? '',
      name: element.getAttribute('name') ?? '',
      condition: Array.from(element.children).find((child) => child.localName === 'conditionExpression')?.textContent ?? '',
    }))
    .sort((a, b) => a.id.localeCompare(b.id))

  const shapes = Array.from(document.getElementsByTagNameNS(BPMNDI_NS, 'BPMNShape'))
    .map((element) => {
      const bounds = Array.from(element.children).find((child) => child.namespaceURI === DC_NS && child.localName === 'Bounds')
      return {
        element: element.getAttribute('bpmnElement') ?? '',
        x: bounds?.getAttribute('x') ?? '',
        y: bounds?.getAttribute('y') ?? '',
        width: bounds?.getAttribute('width') ?? '',
        height: bounds?.getAttribute('height') ?? '',
      }
    })
    .sort((a, b) => a.element.localeCompare(b.element))

  const waypoints = Array.from(document.getElementsByTagNameNS(BPMNDI_NS, 'BPMNEdge'))
    .map((element) => ({
      element: element.getAttribute('bpmnElement') ?? '',
      points: Array.from(element.children)
        .filter((child) => child.namespaceURI === DI_NS && child.localName === 'waypoint')
        .map((child) => `${child.getAttribute('x')},${child.getAttribute('y')}`)
        .join(' '),
    }))
    .sort((a, b) => a.element.localeCompare(b.element))

  const fields: RoundTripModel['fields'] = []
  for (const node of nodes) {
    const element = children.find((child) => child.getAttribute('id') === node.id)
    const extension = element
      ? Array.from(element.children).find((child) => child.localName === 'extensionElements')
      : undefined
    for (const field of extension ? Array.from(extension.children) : []) {
      if (field.namespaceURI !== OA4_NS || field.localName !== 'field') continue
      fields.push({
        node: node.id,
        name: field.getAttribute('name') ?? '',
        type: field.getAttribute('type') ?? '',
        value: field.textContent ?? '',
      })
    }
  }
  fields.sort((a, b) => `${a.node}\u0000${a.name}`.localeCompare(`${b.node}\u0000${b.name}`))

  return { nodes, flows, shapes, waypoints, fields }
}

const CORE_KEYS = new Set(['id', 'type', 'label', 'x', 'y', 'w', 'h', '_extensions'])

/** 节点上由 extensionElements 承载的字段（按字段名排序，便于稳定比较）。 */
function businessFields(node: BpmnCanvasNode): Array<[string, unknown]> {
  return Object.entries(node)
    .filter(([key]) => !CORE_KEYS.has(key))
    .sort(([a], [b]) => a.localeCompare(b))
}

/** 返回失败原因；null 表示该画布往返完全无损。 */
function roundTripFailure(canvas: BpmnCanvasDefinition): string | null {
  let firstXml: string
  try {
    firstXml = exportBpmn(canvas, { includeDiagram: true })
  } catch (error) {
    return `第一次导出失败：${String(error)}`
  }
  const imported = importBpmn(firstXml)
  for (const node of canvas.nodes) {
    const back = imported.nodes.find((candidate) => candidate.id === node.id)
    if (!back) return `导入后缺少节点「${node.id}」`
    const expected = JSON.stringify(businessFields(node))
    const actual = JSON.stringify(businessFields(back))
    if (expected !== actual) return `节点「${node.id}」业务字段往返不一致：\n  源：${expected}\n  回：${actual}`
  }
  let secondXml: string
  try {
    secondXml = exportBpmn(imported, { includeDiagram: true })
  } catch (error) {
    return `第二次导出失败：${String(error)}`
  }
  const first = JSON.stringify(modelOf(firstXml))
  const second = JSON.stringify(modelOf(secondXml))
  if (first !== second) return `两次导出的语义模型不一致：\n  第一次：${first}\n  第二次：${second}`
  return null
}

/** 删除式缩小：逐个删节点（连带其连线）与连线，只要仍失败就保留。 */
function shrink(
  canvas: BpmnCanvasDefinition,
  stillFails: (candidate: BpmnCanvasDefinition) => boolean,
): BpmnCanvasDefinition {
  let current = canvas
  let progress = true
  while (progress) {
    progress = false
    for (let index = current.nodes.length - 1; index >= 0; index--) {
      const node = current.nodes[index]
      if (!node) continue
      const candidate: BpmnCanvasDefinition = {
        nodes: current.nodes.filter((_, position) => position !== index),
        edges: current.edges.filter((edge) => edge.from !== node.id && edge.to !== node.id),
      }
      if (candidate.nodes.length && stillFails(candidate)) {
        current = candidate
        progress = true
      }
    }
    for (let index = current.edges.length - 1; index >= 0; index--) {
      const candidate: BpmnCanvasDefinition = {
        nodes: current.nodes,
        edges: current.edges.filter((_, position) => position !== index),
      }
      if (stillFails(candidate)) {
        current = candidate
        progress = true
      }
    }
  }
  return current
}

describe('BPMN 往返属性式测试（固定种子）', () => {
  it(`${CASE_COUNT} 个随机画布 export → import → export 语义等价且业务字段不丢失`, () => {
    for (let index = 0; index < CASE_COUNT; index++) {
      const seed = BASE_SEED + index
      const canvas = makeCanvas(mulberry32(seed))
      const failure = roundTripFailure(canvas)
      if (!failure) continue
      const minimized = shrink(canvas, (candidate) => roundTripFailure(candidate) !== null)
      const remaining = roundTripFailure(minimized)
      expect(
        remaining,
        `种子 ${seed} 失败：${failure}\n` +
          `最小化画布（${minimized.nodes.length} 节点 / ${minimized.edges.length} 连线）：${JSON.stringify(minimized)}`,
      ).toBeNull()
    }
  })

  it('生成器本身合法且覆盖全部节点类型', () => {
    const seenTypes = new Set<string>()
    for (let index = 0; index < CASE_COUNT; index++) {
      const canvas = makeCanvas(mulberry32(BASE_SEED + index))
      expect(canvas.nodes.length).toBeGreaterThanOrEqual(1)
      expect(canvas.nodes.length).toBeLessThanOrEqual(30)
      const nodeIds = new Set(canvas.nodes.map((node) => node.id))
      const allIds = new Set([...nodeIds, ...canvas.edges.map((edge) => edge.id)])
      expect(allIds.size).toBe(canvas.nodes.length + canvas.edges.length)
      for (const node of canvas.nodes) seenTypes.add(node.type)
      for (const edge of canvas.edges) {
        expect(nodeIds.has(edge.from)).toBe(true)
        expect(nodeIds.has(edge.to)).toBe(true)
      }
    }
    expect([...seenTypes].sort()).toEqual([...NODE_TYPES].sort())
  })
})
