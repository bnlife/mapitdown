<script setup lang="ts">
import { computed } from 'vue'
import { ChevronUp } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { useToolStore } from '@/stores/toolStore'
import { useSourceStore } from '@/stores/sourceStore'
import { useOverlayStore } from '@/stores/overlayStore'
import { useProjectStore } from '@/stores/projectStore'
import { formatCoord } from '@/lib/utils'
import type { ToolMode } from '@/types'

const emit = defineEmits<{ (e: 'open-basemap'): void }>()

const tool = useToolStore()
const sources = useSourceStore()
const overlays = useOverlayStore()
const project = useProjectStore()

const MODE_LABEL: Record<ToolMode, string> = {
  pan: '拖动/缩放', point: '画点', line: '画线', polygon: '画面',
  'measure-line': '测距', 'measure-polygon': '测面积',
}
const toolLabel = computed(() => MODE_LABEL[tool.mode] ?? '浏览')
const coordText = computed(() =>
  tool.cursor ? formatCoord(tool.cursor[0], tool.cursor[1]) : '—',
)
const zoomText = computed(() => project.viewport.zoom.toFixed(1))
const maxZoom = computed(() => sources.active?.max_zoom ?? 19)
/** 放大超过底图瓦片上限时 MapLibre 会拉伸瓦片，明确提示原因。 */
const overLimit = computed(() => project.viewport.zoom > maxZoom.value + 0.01)
</script>

<template>
  <div class="flex h-7 shrink-0 items-center gap-3 border-t bg-card px-3 text-xs text-muted-foreground">
    <span class="text-foreground" :title="tool.statusText">{{ toolLabel }}</span>
    <span class="h-3 w-px bg-border" />
    <span>坐标 {{ coordText }}</span>
    <span :class="overLimit && 'font-medium text-amber-600'" :title="`当前底图瓦片上限 z${maxZoom}`">
      z{{ zoomText }} <span class="text-muted-foreground/70">/ z{{ maxZoom }}</span>
    </span>
    <span v-if="overLimit" class="text-amber-600">已超瓦片上限，画面会拉伸</span>
    <span v-if="tool.measureText">量测 {{ tool.measureText }}</span>
    <span v-if="tool.isDrawing">顶点 {{ tool.draft.length }}</span>
    <span class="ml-auto flex min-w-0 items-center gap-2">
      <span class="shrink-0">叠加 {{ overlays.overlays.length }}</span>
      <span class="h-3 w-px shrink-0 bg-border" />
      <Button variant="ghost" size="default" class="status-basemap-btn" title="打开底图选择器"
        @click="emit('open-basemap')">
        <span class="truncate">底图 {{ sources.active?.name ?? '—' }}</span>
        <ChevronUp class="size-3 shrink-0" />
      </Button>
    </span>
  </div>
</template>
