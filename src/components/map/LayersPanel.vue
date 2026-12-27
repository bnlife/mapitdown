<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { Eye, EyeOff, Trash2, Crosshair, Layers3, Shapes, GripVertical, Plus, Pencil } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { ScrollArea } from '@/components/ui/scroll-area'
import { Slider } from '@/components/ui/slider'
import { useLayerStore } from '@/stores/layerStore'
import { useOverlayStore } from '@/stores/overlayStore'
import { useProjectStore } from '@/stores/projectStore'
import { parseKey } from '@/lib/stack'
import { cn } from '@/lib/utils'

const emit = defineEmits<{ (e: 'fit', bbox: [number, number, number, number]): void }>()
const layers = useLayerStore()
const overlays = useOverlayStore()
const project = useProjectStore()

/** 把统一图层栈映射成渲染行；两类图层共用一个列表，顺序即渲染顺序（头部在上）。 */
interface StackRow {
  key: string
  kind: 'raster' | 'vector'
  id: string
  name: string
  visible: boolean
  opacity: number
  featureCount: number
  bbox?: [number, number, number, number]
  attribution?: string
}

const rows = computed<StackRow[]>(() =>
  project.stack.flatMap((key): StackRow[] => {
    const e = parseKey(key)
    if (!e) return []
    if (e.kind === 'raster') {
      const o = overlays.byId(e.id)
      return o
        ? [{ key, kind: 'raster', id: o.id, name: o.name, visible: o.visible, opacity: o.opacity, featureCount: 0 }]
        : []
    }
    const l = layers.layers.find((x) => x.id === e.id)
    return l
      ? [{
          key, kind: 'vector', id: l.id, name: l.name, visible: l.visible,
          opacity: 1, featureCount: l.collection.features.length, bbox: l.bbox, attribution: l.attribution,
        }]
      : []
  }),
)

/** 当前展开透明度调节的叠加层行（一次只展开一个，默认都收起，保持每层一行）。 */
const expandedRaster = ref<string | null>(null)
const dragKey = ref<string | null>(null)
const dropTarget = ref<{ key: string; pos: 'before' | 'after' } | null>(null)

function toggle(row: StackRow) {
  if (row.kind === 'raster') overlays.toggle(row.id)
  else layers.toggle(row.id)
}

function activate(row: StackRow) {
  if (row.kind !== 'vector') return
  expandedRaster.value = null
  layers.setActive(row.id)
}

function toggleRaster(row: StackRow) {
  if (row.kind !== 'raster') return
  expandedRaster.value = expandedRaster.value === row.id ? null : row.id
}

function onRowClick(row: StackRow) {
  if (row.kind === 'raster') toggleRaster(row)
  else activate(row)
}

function isVectorActive(row: StackRow): boolean {
  return row.kind === 'vector' && layers.activeId === row.id
}

function isRasterExpanded(row: StackRow): boolean {
  return row.kind === 'raster' && expandedRaster.value === row.id
}

function removeRow(row: StackRow) {
  if (expandedRaster.value === row.id) expandedRaster.value = null
  if (editingId.value === row.id) editingId.value = null
  if (row.kind === 'raster') overlays.remove(row.id)
  else layers.remove(row.id)
  project.markDirty()
}

function newDrawLayer() {
  layers.newDrawLayer()
  expandedRaster.value = null
}

/** 行内重命名：双击名称或点铅笔进入；Enter / 失焦保存，Esc 取消，空名不保存。 */
const editingId = ref<string | null>(null)
const editName = ref('')
let editInputEl: HTMLInputElement | null = null

function setEditInput(el: unknown) {
  editInputEl = el instanceof HTMLInputElement ? el : null
}

function startRename(row: StackRow) {
  if (row.kind !== 'vector') return
  editingId.value = row.id
  editName.value = row.name
  nextTick(() => {
    editInputEl?.focus()
    editInputEl?.select()
  })
}

function commitRename() {
  const id = editingId.value
  if (!id) return
  const name = editName.value.trim()
  editingId.value = null
  if (name) layers.rename(id, name)
}

function cancelRename() {
  editingId.value = null
}

function onOpacity(row: StackRow, v: unknown) {
  if (row.kind !== 'raster') return
  const arr = Array.isArray(v) ? v : []
  const n = Number(arr[0] ?? 100)
  if (Number.isFinite(n)) overlays.setOpacity(row.id, n / 100)
}

function onDragStart(e: DragEvent, row: StackRow) {
  dragKey.value = row.key
  dropTarget.value = null
  const dt = e.dataTransfer
  if (!dt) return
  dt.effectAllowed = 'move'
  dt.setData('text/plain', row.key)
  const rowEl = (e.currentTarget as HTMLElement | null)?.closest('.layer-row') as HTMLElement | null
  if (rowEl) dt.setDragImage(rowEl, 18, 16)
}

function onDragEnd() {
  dragKey.value = null
  dropTarget.value = null
}

function dropPosOf(e: DragEvent, row: StackRow): 'before' | 'after' | null {
  const group = e.currentTarget as HTMLElement | null
  const rowEl = group?.querySelector('.layer-row') as HTMLElement | null
  if (!rowEl) return null
  const r = rowEl.getBoundingClientRect()
  return e.clientY < r.top + r.height / 2 ? 'before' : 'after'
}

function onDragOver(e: DragEvent, row: StackRow) {
  if (!dragKey.value || dragKey.value === row.key) return
  const pos = dropPosOf(e, row)
  if (!pos) return
  const cur = dropTarget.value
  if (!cur || cur.key !== row.key || cur.pos !== pos) {
    dropTarget.value = { key: row.key, pos }
  }
  if (e.dataTransfer) e.dataTransfer.dropEffect = 'move'
}

function onDragLeave(e: DragEvent, row: StackRow) {
  const group = e.currentTarget as HTMLElement | null
  const to = e.relatedTarget
  if (group && to instanceof Node && group.contains(to)) return
  if (dropTarget.value?.key === row.key) dropTarget.value = null
}

/** 把被拖动的行插到目标行的上方 / 下方，写回统一图层栈。 */
function onDrop(e: DragEvent, row: StackRow) {
  const key = dragKey.value
  const pos = dropPosOf(e, row)
  dragKey.value = null
  dropTarget.value = null
  if (!key || key === row.key || !pos) return
  const from = project.stack.indexOf(key)
  const targetIdx = project.stack.indexOf(row.key)
  if (from < 0 || targetIdx < 0) return
  let insert = pos === 'after' ? targetIdx + 1 : targetIdx
  if (from < insert) insert -= 1
  project.moveStackTo(key, insert)
}
</script>

<template>
  <div class="flex h-full flex-col bg-card">
    <ScrollArea class="min-h-0 flex-1">
      <div class="flex flex-col gap-1 p-2">
        <button type="button" class="layer-new-btn" title="新建空白绘制图层并设为活动图层"
          @click="newDrawLayer">
          <Plus class="size-3.5" /> 新建图层
        </button>

        <div v-if="rows.length === 0"
          class="flex flex-col items-center gap-1.5 px-4 py-10 text-center">
          <span class="text-muted-foreground">还没有图层</span>
          <span class="text-muted-foreground">点上方「新建图层」，或顶栏叠加图标</span>
        </div>

        <div v-for="row in rows" :key="row.key"
          :class="['layer-group',
            isVectorActive(row) && 'layer-group-active',
            isRasterExpanded(row) && 'layer-group-expanded',
            dragKey === row.key && 'layer-dragging',
            dropTarget?.key === row.key && `layer-drop-${dropTarget.pos}`]"
          @dragover.prevent="onDragOver($event, row)"
          @dragleave="onDragLeave($event, row)"
          @drop.prevent="onDrop($event, row)">
          <div :class="cn('layer-row group cursor-pointer',
            row.visible === false && 'opacity-50',
            isVectorActive(row) && 'layer-row-active')"
            @click="onRowClick(row)">
            <span class="layer-drag-handle" draggable="true" title="拖动排序"
              @click.stop @dragstart="onDragStart($event, row)" @dragend="onDragEnd">
              <GripVertical class="size-3.5" />
            </span>
            <Button variant="ghost" size="icon" class="size-6 shrink-0"
              :title="row.visible ? '隐藏' : '显示'" @click.stop="toggle(row)">
              <Eye v-if="row.visible" class="size-3.5" />
              <EyeOff v-else class="size-3.5" />
            </Button>
            <Layers3 v-if="row.kind === 'raster'" class="size-3.5 shrink-0 text-muted-foreground" />
            <Shapes v-else class="size-3.5 shrink-0 text-muted-foreground" />
            <input v-if="editingId === row.id" :ref="setEditInput" v-model="editName"
              class="layer-name-input" maxlength="60" aria-label="图层名称"
              @click.stop @dblclick.stop @pointerdown.stop
              @keydown.enter.prevent.stop="commitRename" @keydown.esc.prevent.stop="cancelRename"
              @blur="commitRename" />
            <span v-else class="min-w-0 flex-1 truncate"
              :title="row.attribution ? `${row.name} · ${row.attribution}` : '双击重命名'"
              @dblclick.stop="startRename(row)">{{ row.name }}</span>
            <button v-if="row.kind === 'raster'" type="button"
              :class="['layer-opacity-chip', isRasterExpanded(row) && 'layer-opacity-chip-open']"
              :title="expandedRaster === row.id ? '收起透明度' : '调整透明度'"
              @click.stop="toggleRaster(row)">{{ Math.round(row.opacity * 100) }}%</button>
            <span v-else
              class="shrink-0 pr-1 tabular-nums text-muted-foreground">{{ row.featureCount }}</span>
            <div class="layer-row-actions">
              <Button v-if="row.kind === 'vector' && editingId !== row.id" variant="ghost" size="icon"
                class="size-6" title="重命名" @click.stop="startRename(row)">
                <Pencil class="size-3" />
              </Button>
              <Button v-if="row.bbox" variant="ghost" size="icon" class="size-6" title="缩放到图层"
                @click.stop="emit('fit', row.bbox!)">
                <Crosshair class="size-3" />
              </Button>
              <Button variant="ghost" size="icon" class="size-6" title="删除" @click.stop="removeRow(row)">
                <Trash2 class="size-3" />
              </Button>
            </div>
          </div>
          <div v-if="row.kind === 'raster' && expandedRaster === row.id" class="layer-opacity">
            <span class="shrink-0 text-muted-foreground">透明度</span>
            <Slider class="flex-1" :model-value="[Math.round(row.opacity * 100)]" :min="0" :max="100" :step="5"
              @update:model-value="(v: unknown) => onOpacity(row, v)" />
            <span class="w-10 shrink-0 text-right tabular-nums text-muted-foreground">
              {{ Math.round(row.opacity * 100) }}%
            </span>
          </div>
        </div>
      </div>
    </ScrollArea>

    <div class="layer-footer">
      {{ overlays.overlays.length }} 叠加层 · {{ layers.layers.length }} 数据图层 · {{ layers.totalFeatures }} 个要素
    </div>
  </div>
</template>
