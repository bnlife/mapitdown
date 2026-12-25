<script setup lang="ts">
import { computed } from 'vue'
import { useToolStore } from '@/stores/toolStore'
import { useSourceStore } from '@/stores/sourceStore'
import { useProjectStore } from '@/stores/projectStore'

const tool = useToolStore()
const sources = useSourceStore()
const project = useProjectStore()

const zoomText = computed(() => project.viewport.zoom.toFixed(1))
const maxZoom = computed(() => sources.active?.max_zoom ?? 19)
/** 放大超过底图瓦片上限时 MapLibre 会拉伸瓦片，明确提示原因。 */
const overLimit = computed(() => project.viewport.zoom > maxZoom.value + 0.01)
</script>

<template>
  <div class="flex h-7 shrink-0 items-center gap-3 border-t bg-card px-3 text-xs text-muted-foreground">
    <span :class="overLimit && 'font-medium text-amber-600'" :title="`当前底图瓦片上限 z${maxZoom}`">
      z{{ zoomText }} <span class="text-muted-foreground/70">/ z{{ maxZoom }}</span>
    </span>
    <span v-if="overLimit" class="text-amber-600">已超瓦片上限，画面会拉伸</span>
    <span v-if="tool.measureText">量测 {{ tool.measureText }}</span>
    <span v-if="tool.isDrawing">顶点 {{ tool.draft.length }}</span>
  </div>
</template>
