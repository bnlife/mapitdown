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
const draggingKey = ref<string | null>(null)
const dropTarget = ref<{ key: string; pos: 'before' | 'after' } | null>(null)
const listEl = ref<HTMLElement | null>(null)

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

/**
 * 拖动排序：用 Pointer Events 自实现（不依赖 HTML5 DnD——Tauri WebView2 默认会接管系统拖放导致 drop 收不到）。
 * 把手按下后移动超过 4px 才算开始拖动；按指针 Y 命中目标行上半/下半显示插入线；松手写回图层栈，Esc/取消则放弃。
 */
interface DragState {
  key: string
  pointerId: number
  startX: number
  startY: number
  active: boolean
  handle: HTMLElement
}
const DRAG_SLOP = 4
let dragState: DragState | null = null

function onHandlePointerDown(e: PointerEvent, row: StackRow) {
  if (e.pointerType === 'mouse' && e.button !== 0) return
  if (rows.value.length < 2) return
  const handle = e.currentTarget as HTMLElement | null
  if (!handle) return
  e.preventDefault()
  try {
    handle.setPointerCapture(e.pointerId)
  } catch {
    /* 某些合成指针无捕获能力，退回 window 监听 */
  }
  dragState = { key: row.key, pointerId: e.pointerId, startX: e.clientX, startY: e.clientY, active: false, handle }
  window.addEventListener('pointermove', onHandlePointerMove)
  window.addEventListener('pointerup', onHandlePointerUp)
  window.addEventListener('pointercancel', onHandlePointerCancel)
  window.addEventListener('keydown', onHandleKeyDown)
}

function detachDragListeners() {
  window.removeEventListener('pointermove', onHandlePointerMove)
  window.removeEventListener('pointerup', onHandlePointerUp)
  window.removeEventListener('pointercancel', onHandlePointerCancel)
  window.removeEventListener('keydown', onHandleKeyDown)
}

/** 按指针纵坐标找落在哪一行的上半 / 下半（跳过被拖的源行）。 */
function locateDrop(y: number): { key: string; pos: 'before' | 'after' } | null {
  const root = listEl.value
  if (!root) return null
  const groups = Array.from(root.querySelectorAll<HTMLElement>('.layer-group'))
  for (const g of groups) {
    const key = g.dataset.key
    if (!key || key === dragState?.key) continue
    const rowEl = g.querySelector<HTMLElement>('.layer-row')
    if (!rowEl) continue
    const r = rowEl.getBoundingClientRect()
    if (y < r.top - 2 || y > r.bottom + 2) continue
    return { key, pos: y < r.top + r.height / 2 ? 'before' : 'after' }
  }
  return null
}

function onHandlePointerMove(e: PointerEvent) {
  const st = dragState
  if (!st || e.pointerId !== st.pointerId) return
  if (!st.active) {
    if (Math.hypot(e.clientX - st.startX, e.clientY - st.startY) <= DRAG_SLOP) return
    st.active = true
    draggingKey.value = st.key
  }
  const t = locateDrop(e.clientY)
  if (!t) {
    dropTarget.value = null
    return
  }
  const cur = dropTarget.value
  if (!cur || cur.key !== t.key || cur.pos !== t.pos) dropTarget.value = t
}

function onHandlePointerUp(e: PointerEvent) {
  const st = dragState
  if (!st || e.pointerId !== st.pointerId) return
  const target = dropTarget.value
  const active = st.active
  endDrag()
  if (active && target) applyDrop(st.key, target)
}

function onHandlePointerCancel() {
  endDrag()
}

function onHandleKeyDown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    e.preventDefault()
    endDrag()
  }
}

function endDrag() {
  const st = dragState
  dragState = null
  draggingKey.value = null
  dropTarget.value = null
  detachDragListeners()
  if (st) {
    try {
      st.handle.releasePointerCapture(st.pointerId)
    } catch {
      /* 已自动释放 */
    }
  }
}

/** 把被拖动的行插到目标行的上方 / 下方，写回统一图层栈。 */
function applyDrop(key: string, target: { key: string; pos: 'before' | 'after' }) {
  const from = project.stack.indexOf(key)
  const targetIdx = project.stack.indexOf(target.key)
  if (from < 0 || targetIdx < 0 || key === target.key) return
  let insert = target.pos === 'after' ? targetIdx + 1 : targetIdx
  if (from < insert) insert -= 1
  project.moveStackTo(key, insert)
}
</script>

<template>
  <div class="flex h-full flex-col bg-card">
    <ScrollArea class="min-h-0 flex-1">
      <div ref="listEl" class="flex flex-col gap-1 p-2">
        <button type="button" class="layer-new-btn" title="新建空白绘制图层并设为活动图层"
          @click="newDrawLayer">
          <Plus class="size-3.5" /> 新建图层
        </button>

        <div v-if="rows.length === 0"
          class="flex flex-col items-center gap-1.5 px-4 py-10 text-center">
          <span class="text-muted-foreground">还没有图层</span>
          <span class="text-muted-foreground">点上方「新建图层」，或顶栏叠加图标</span>
        </div>

        <div v-for="row in rows" :key="row.key" :data-key="row.key"
          :class="['layer-group',
            isVectorActive(row) && 'layer-group-active',
            isRasterExpanded(row) && 'layer-group-expanded',
            draggingKey === row.key && 'layer-dragging',
            dropTarget?.key === row.key && `layer-drop-${dropTarget.pos}`]">
          <div :class="cn('layer-row group cursor-pointer',
            row.visible === false && 'opacity-50',
            isVectorActive(row) && 'layer-row-active')"
            @click="onRowClick(row)">
            <span :class="['layer-drag-handle', draggingKey === row.key && 'layer-drag-handle-active']"
              title="拖动排序" @click.stop
              @pointerdown.stop="onHandlePointerDown($event, row)">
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
