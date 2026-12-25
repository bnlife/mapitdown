<script setup lang="ts">
import { computed, ref } from 'vue'
import { Landmark, Check, ChevronDown } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuTrigger, DropdownMenuContent, DropdownMenuItem,
  DropdownMenuLabel, DropdownMenuSeparator,
} from '@/components/ui/dropdown-menu'
import { useLayerStore } from '@/stores/layerStore'
import { useProjectStore } from '@/stores/projectStore'
import { BUILTIN_DATASETS, type BuiltinDataset } from '@/lib/builtin'
import { toast } from 'vue-sonner'

const layers = useLayerStore()
const project = useProjectStore()

const groups = computed(() => {
  const map = new Map<string, BuiltinDataset[]>()
  for (const d of BUILTIN_DATASETS) {
    const arr = map.get(d.group) ?? []
    arr.push(d)
    map.set(d.group, arr)
  }
  return [...map.entries()].map(([name, datasets]) => ({ name, datasets }))
})

const addedCount = computed(() => BUILTIN_DATASETS.filter((d) => layers.hasBuiltin(d.id)).length)
const attributions = computed(() => [...new Set(BUILTIN_DATASETS.map((d) => d.attribution))])

/** 已添加则移除，未添加则读取内置数据并作为矢量图层压入统一图层栈。 */
async function toggle(d: BuiltinDataset, e: Event) {
  e.preventDefault()
  if (layers.hasBuiltin(d.id)) {
    const existing = layers.layers.find((l) => l.builtinId === d.id)
    if (existing) {
      layers.remove(existing.id)
      project.markDirty()
      toast(`已移除「${d.name}」`)
    }
    return
  }
  const added = await layers.addBuiltin(d)
  if (!added) {
    toast.error(`无法加载专题数据「${d.name}」`)
    return
  }
  project.markDirty()
  toast.success(`已添加「${d.name}」`, {
    description: `${d.featureCount} 处 · 数据 ${d.attribution}`,
  })
}
</script>

<template>
  <DropdownMenu>
    <DropdownMenuTrigger as-child>
      <Button variant="ghost" class="overlay-add-btn" title="内置专题数据">
        <Landmark class="size-3.5" />
        <span class="whitespace-nowrap">专题</span>
        <ChevronDown class="size-3" />
      </Button>
    </DropdownMenuTrigger>
    <DropdownMenuContent align="end" class="w-64">
      <DropdownMenuLabel class="flex items-center gap-2 text-xs font-medium">
        <Landmark class="size-3.5" /> 内置专题数据 · 添加为矢量图层
      </DropdownMenuLabel>
      <DropdownMenuSeparator />
      <template v-for="g in groups" :key="g.name">
        <div class="px-2 pb-0.5 pt-1 text-[11px] font-medium text-muted-foreground">{{ g.name }}</div>
        <DropdownMenuItem v-for="d in g.datasets" :key="d.id" class="gap-2"
          @select="(e: Event) => toggle(d, e)">
          <span class="min-w-0 flex-1">
            <span class="block truncate">{{ d.name }}</span>
            <span class="block truncate text-[10px] text-muted-foreground">{{ d.description }}</span>
          </span>
          <span class="shrink-0 text-[10px] tabular-nums text-muted-foreground">{{ d.featureCount }}</span>
          <Check v-if="layers.hasBuiltin(d.id)" class="size-3.5 shrink-0 text-primary" />
          <span v-else class="size-3.5 shrink-0" />
        </DropdownMenuItem>
      </template>
      <DropdownMenuSeparator />
      <div class="space-y-1 px-2 py-1 text-[11px] leading-4 text-muted-foreground">
        <div>{{ addedCount }} / {{ BUILTIN_DATASETS.length }} 已添加 · 与导入图层同栈</div>
        <div v-for="a in attributions" :key="a">数据 {{ a }}</div>
      </div>
    </DropdownMenuContent>
  </DropdownMenu>
</template>
