<script setup lang="ts">
import { ref, watch } from 'vue'
import { Check, ChevronDown, Landmark, Layers3, Plus, Upload } from 'lucide-vue-next'
import { open } from '@tauri-apps/plugin-dialog'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuTrigger, DropdownMenuContent, DropdownMenuItem,
  DropdownMenuLabel, DropdownMenuSeparator,
} from '@/components/ui/dropdown-menu'
import { useSourceStore } from '@/stores/sourceStore'
import { useOverlayStore } from '@/stores/overlayStore'
import { useLayerStore } from '@/stores/layerStore'
import { useProjectStore } from '@/stores/projectStore'
import { getThumbnail } from '@/lib/thumbnail'
import { BUILTIN_DATASETS, type BuiltinDataset } from '@/lib/builtin'
import type { TileSource } from '@/types'

/**
 * 侧栏「＋ 添加」统一入口：把叠加层、内置专题、导入本地数据收进同一个菜单，
 * 取代原先并排的三个按钮。
 */
const sources = useSourceStore()
const overlays = useOverlayStore()
const layers = useLayerStore()
const project = useProjectStore()

const expanded = ref(false)
const thumbs = ref<Record<string, string>>({})

watch(expanded, async (v) => {
  if (!v) return
  for (const s of sources.overlayCatalog) {
    if (thumbs.value[s.id]) continue
    const url = await getThumbnail(s.id)
    if (url) thumbs.value = { ...thumbs.value, [s.id]: url }
  }
})

function toggleOverlay(s: TileSource, e: Event): void {
  e.preventDefault()
  overlays.toggleSource(s)
}

async function toggleBuiltin(d: BuiltinDataset, e: Event): Promise<void> {
  e.preventDefault()
  if (layers.hasBuiltin(d.id)) {
    const existing = layers.layers.find((l) => l.builtinId === d.id)
    if (existing) {
      layers.remove(existing.id)
      project.markDirty()
    }
    return
  }
  const added = await layers.addBuiltin(d)
  if (!added) {
    toast.error(`无法加载专题数据「${d.name}」`)
    return
  }
  project.markDirty()
}

async function importData(): Promise<void> {
  try {
    const picked = await open({
      multiple: true,
      filters: [{ name: '地理数据', extensions: ['geojson', 'json', 'csv', 'tsv'] }],
    })
    if (!picked) return
    const paths = Array.isArray(picked) ? picked : [picked]
    const r = await layers.importFiles(paths)
    if (r.failures.length) {
      toast.warning(`导入完成，${r.failures.length} 个文件失败`, { description: r.failures.join('；') })
    } else {
      toast.success(`已导入 ${r.succeeded} 个图层`)
    }
    project.markDirty()
  } catch (e) {
    toast.error(`导入失败: ${e}`)
  }
}
</script>

<template>
  <DropdownMenu v-model:open="expanded">
    <DropdownMenuTrigger as-child>
      <Button variant="ghost" size="default" class="overlay-add-btn" title="添加图层、专题数据或导入数据">
        <Plus class="size-3.5" />
        <span class="whitespace-nowrap">添加</span>
        <ChevronDown class="size-3 text-muted-foreground" />
      </Button>
    </DropdownMenuTrigger>
    <DropdownMenuContent align="end" class="w-72">
      <DropdownMenuLabel class="flex items-center gap-1.5 text-[11px] font-medium text-muted-foreground">
        <Layers3 class="size-3" /> 叠加层 · 参考瓦片
      </DropdownMenuLabel>
      <DropdownMenuItem v-for="s in sources.overlayCatalog" :key="s.id"
        class="gap-2" @select="(e: Event) => toggleOverlay(s, e)">
        <span class="overlay-thumb">
          <img v-if="thumbs[s.id]" :src="thumbs[s.id]" :alt="s.name" class="h-full w-full object-cover" />
        </span>
        <span class="min-w-0 flex-1 truncate">{{ s.name }}</span>
        <Check v-if="overlays.hasSource(s.id)" class="size-3.5 shrink-0 text-primary" />
        <span v-else class="size-3.5 shrink-0" />
      </DropdownMenuItem>

      <DropdownMenuSeparator />
      <DropdownMenuLabel class="flex items-center gap-1.5 text-[11px] font-medium text-muted-foreground">
        <Landmark class="size-3" /> 内置专题数据 · 矢量图层
      </DropdownMenuLabel>
      <DropdownMenuItem v-for="d in BUILTIN_DATASETS" :key="d.id"
        class="gap-2" @select="(e: Event) => toggleBuiltin(d, e)">
        <span class="min-w-0 flex-1">
          <span class="block truncate">{{ d.name }}</span>
          <span class="block truncate text-[10px] text-muted-foreground">{{ d.description }}</span>
        </span>
        <span class="shrink-0 text-[10px] tabular-nums text-muted-foreground">{{ d.featureCount }}</span>
        <Check v-if="layers.hasBuiltin(d.id)" class="size-3.5 shrink-0 text-primary" />
        <span v-else class="size-3.5 shrink-0" />
      </DropdownMenuItem>

      <DropdownMenuSeparator />
      <DropdownMenuItem class="gap-2" @select="() => importData()">
        <Upload class="size-3.5" />
        <span class="min-w-0 flex-1 truncate">导入本地数据</span>
        <span class="shrink-0 text-[10px] text-muted-foreground">GeoJSON / CSV</span>
      </DropdownMenuItem>
    </DropdownMenuContent>
  </DropdownMenu>
</template>
