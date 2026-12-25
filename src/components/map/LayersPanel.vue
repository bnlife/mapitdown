<script setup lang="ts">
import { computed } from 'vue'
import { Eye, EyeOff, Trash2, ChevronUp, ChevronDown, Crosshair, Layers3, Shapes } from 'lucide-vue-next'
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

function toggle(row: StackRow) {
  if (row.kind === 'raster') overlays.toggle(row.id)
  else layers.toggle(row.id)
}

function activate(row: StackRow) {
  if (row.kind === 'vector') layers.setActive(row.id)
}

function removeRow(row: StackRow) {
  if (row.kind === 'raster') overlays.remove(row.id)
  else layers.remove(row.id)
  project.markDirty()
}

function onOpacity(row: StackRow, v: unknown) {
  if (row.kind !== 'raster') return
  const arr = Array.isArray(v) ? v : []
  const n = Number(arr[0] ?? 100)
  if (Number.isFinite(n)) overlays.setOpacity(row.id, n / 100)
}
</script>

<template>
  <div class="flex h-full flex-col bg-card">
    <ScrollArea class="min-h-0 flex-1">
      <div class="flex flex-col gap-0.5 p-2">
        <div v-if="rows.length === 0"
          class="flex flex-col items-center gap-1.5 px-4 py-10 text-center">
          <span class="text-sm text-muted-foreground">还没有图层</span>
          <span class="text-xs leading-relaxed text-muted-foreground">
            点右上角「添加」叠加参考瓦片、内置专题，或导入 GeoJSON / CSV
          </span>
        </div>

        <div v-for="row in rows" :key="row.key" class="layer-group">
          <div :class="cn('layer-row group', row.kind === 'vector' && 'cursor-pointer',
            row.visible === false && 'opacity-50',
            row.kind === 'vector' && layers.activeId === row.id && 'layer-row-active')"
            @click="activate(row)">
            <Button variant="ghost" size="icon" class="size-6 shrink-0"
              :title="row.visible ? '隐藏' : '显示'" @click.stop="toggle(row)">
              <Eye v-if="row.visible" class="size-3.5" />
              <EyeOff v-else class="size-3.5" />
            </Button>
            <Layers3 v-if="row.kind === 'raster'" class="size-3.5 shrink-0 text-muted-foreground" />
            <Shapes v-else class="size-3.5 shrink-0 text-muted-foreground" />
            <span class="min-w-0 flex-1 truncate text-[13px]"
              :title="row.attribution ? `${row.name} · 数据：${row.attribution}` : row.name">{{ row.name }}</span>
            <span v-if="row.kind === 'vector'"
              class="shrink-0 pr-1 text-[11px] tabular-nums text-muted-foreground">{{ row.featureCount }}</span>
            <div class="layer-row-actions">
              <Button v-if="row.bbox" variant="ghost" size="icon" class="size-6" title="缩放到图层"
                @click.stop="emit('fit', row.bbox!)">
                <Crosshair class="size-3" />
              </Button>
              <Button variant="ghost" size="icon" class="size-6" title="上移"
                @click.stop="project.moveStack(row.key, -1)">
                <ChevronUp class="size-3" />
              </Button>
              <Button variant="ghost" size="icon" class="size-6" title="下移"
                @click.stop="project.moveStack(row.key, 1)">
                <ChevronDown class="size-3" />
              </Button>
              <Button variant="ghost" size="icon" class="size-6" title="删除" @click.stop="removeRow(row)">
                <Trash2 class="size-3" />
              </Button>
            </div>
          </div>
          <div v-if="row.kind === 'raster'" class="layer-opacity">
            <span class="shrink-0 text-[11px] text-muted-foreground">透明度</span>
            <Slider class="flex-1" :model-value="[Math.round(row.opacity * 100)]" :min="0" :max="100" :step="5"
              @update:model-value="(v: unknown) => onOpacity(row, v)" />
            <span class="w-8 shrink-0 text-right text-[11px] tabular-nums text-muted-foreground">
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
