<script setup lang="ts">
import { computed } from 'vue'
import { Eye, EyeOff, Trash2, ChevronUp, ChevronDown, Crosshair, Upload, Layers3 } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import OverlayMenu from '@/components/map/OverlayMenu.vue'
import BuiltinMenu from '@/components/map/BuiltinMenu.vue'
import { ScrollArea } from '@/components/ui/scroll-area'
import { Slider } from '@/components/ui/slider'
import { useLayerStore } from '@/stores/layerStore'
import { useOverlayStore } from '@/stores/overlayStore'
import { useProjectStore } from '@/stores/projectStore'
import { parseKey } from '@/lib/stack'
import { open } from '@tauri-apps/plugin-dialog'
import { toast } from 'vue-sonner'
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

async function importHere() {
  const picked = await open({
    multiple: true,
    filters: [{ name: '地理数据', extensions: ['geojson', 'json', 'csv', 'tsv'] }],
  })
  if (!picked) return
  const paths = Array.isArray(picked) ? picked : [picked]
  const r = await layers.importFiles(paths)
  toast.success(`已导入 ${r.succeeded} 个图层`, {
    description: r.failures.length ? `${r.failures.length} 个失败：${r.failures.join('；')}` : undefined,
  })
  project.markDirty()
}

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
  <div class="panel h-full">
    <div class="panel-header">
      <span>图层</span>
      <div class="flex items-center gap-1">
        <OverlayMenu />
        <BuiltinMenu />
        <Button variant="ghost" size="icon" title="批量导入" @click="importHere">
          <Upload class="size-4" />
        </Button>
      </div>
    </div>

    <ScrollArea class="flex-1">
      <div class="flex flex-col gap-1 p-2">
        <div v-if="rows.length === 0"
          class="flex flex-col items-center gap-2 py-10 text-center text-sm text-muted-foreground">
          <span>还没有图层</span>
          <Button variant="secondary" size="default" @click="importHere">
            <Upload class="size-4" /> 批量导入数据
          </Button>
          <span class="text-xs">支持 GeoJSON / CSV，可多选</span>
          <span class="text-xs">点上方「叠加层」加参考瓦片，或「专题」加文物点层</span>
        </div>

        <div v-for="row in rows" :key="row.key"
          :class="cn('rounded-md', row.kind === 'raster' && 'border border-border px-1 py-1')">
          <div :class="cn('sidebar-item group', row.visible === false && 'opacity-50',
            row.kind === 'vector' && layers.activeId === row.id && 'sidebar-item-active')"
            @click="activate(row)">
            <div class="flex min-w-0 flex-1 items-center gap-2">
              <Button variant="ghost" size="icon" class="size-6 shrink-0"
                :title="row.visible ? '隐藏' : '显示'" @click.stop="toggle(row)">
                <Eye v-if="row.visible" class="size-3.5" />
                <EyeOff v-else class="size-3.5" />
              </Button>
              <Layers3 v-if="row.kind === 'raster'" class="size-3.5 shrink-0 text-muted-foreground" />
              <span class="truncate text-sm"
                :title="row.attribution ? `${row.name} · 数据：${row.attribution}` : row.name">{{ row.name }}</span>
              <span v-if="row.kind === 'vector'" class="shrink-0 text-xs text-muted-foreground">
                {{ row.featureCount }}
              </span>
            </div>
            <div class="flex shrink-0 items-center opacity-0 transition-opacity group-hover:opacity-100">
              <Button v-if="row.bbox" variant="ghost" size="icon" class="size-6" title="缩放到图层"
                @click.stop="emit('fit', row.bbox!)">
                <Crosshair class="size-3" />
              </Button>
              <Button variant="ghost" size="icon" class="size-6" title="上移" @click.stop="project.moveStack(row.key, -1)">
                <ChevronUp class="size-3" />
              </Button>
              <Button variant="ghost" size="icon" class="size-6" title="下移" @click.stop="project.moveStack(row.key, 1)">
                <ChevronDown class="size-3" />
              </Button>
              <Button variant="ghost" size="icon" class="size-6" title="删除" @click.stop="removeRow(row)">
                <Trash2 class="size-3" />
              </Button>
            </div>
          </div>
          <div v-if="row.kind === 'raster'" class="flex items-center gap-2 px-2 pb-1">
            <span class="shrink-0 text-xs text-muted-foreground">透明度</span>
            <Slider class="flex-1" :model-value="[Math.round(row.opacity * 100)]" :min="0" :max="100" :step="5"
              @update:model-value="(v: unknown) => onOpacity(row, v)" />
            <span class="w-8 shrink-0 text-right text-xs text-muted-foreground">
              {{ Math.round(row.opacity * 100) }}%
            </span>
          </div>
        </div>
      </div>
    </ScrollArea>

    <div class="border-t p-2 text-xs text-muted-foreground">
      {{ overlays.overlays.length }} 叠加层 · {{ layers.layers.length }} 数据图层 · {{ layers.totalFeatures }} 个要素
    </div>
  </div>
</template>
