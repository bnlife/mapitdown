<script setup lang="ts">
import { computed, ref } from 'vue'
import type { Component } from 'vue'
import {
  Ruler, AreaChart, ChevronDown, FolderOpen, Save, Upload, ListTodo, Plus,
  FileImage, FileJson, Database, Moon, Sun, Maximize2,
  CircleDot, Spline, Pentagon, Check,
} from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuTrigger, DropdownMenuContent,
  DropdownMenuItem, DropdownMenuSeparator,
} from '@/components/ui/dropdown-menu'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import SourceManagerDialog from '@/components/app/SourceManagerDialog.vue'
import OverlayChips from '@/components/app/OverlayChips.vue'
import { useToolStore } from '@/stores/toolStore'
import { useLayerStore } from '@/stores/layerStore'
import { useProjectStore } from '@/stores/projectStore'
import { useTaskStore } from '@/stores/taskStore'
import { buildProjectPayload } from '@/stores/taskStore'
import { open, save } from '@tauri-apps/plugin-dialog'
import { projectBridge } from '@/bridge/project'
import { log } from '@/bridge/log'
import { toast } from 'vue-sonner'
import type { ToolMode } from '@/types'

const emit = defineEmits<{
  (e: 'export-png'): void
  (e: 'open-tasks'): void
}>()

const tool = useToolStore()
const layers = useLayerStore()
const project = useProjectStore()
const tasks = useTaskStore()
const managerOpen = ref(false)

/** 只放几何工具（图标化，悬停出文字）；「浏览」是退出绘制后的默认状态，语义含混且冗余，不占工具位。 */
const modes: { mode: ToolMode; label: string; icon: Component }[] = [
  { mode: 'point', label: '画点', icon: CircleDot },
  { mode: 'line', label: '画线', icon: Spline },
  { mode: 'polygon', label: '画面', icon: Pentagon },
]
/** 再点一次当前工具即回到浏览，配合 Esc 作为退出绘制的入口。 */
function toggleMode(m: ToolMode) {
  tool.setMode(tool.mode === m ? 'pan' : m)
}
/** 量测主按钮：单击直接进入/退出测距；右侧小 ▾ 另选测面积。图标随当前量测模式切换。 */
const measureIcon = computed(() => (tool.mode === 'measure-polygon' ? AreaChart : Ruler))
const measureTip = computed(() =>
  tool.mode === 'measure-line' ? '测距中 · 点击退出'
    : tool.mode === 'measure-polygon' ? '测面积中 · 点击退出'
      : '测距（点击开始）',
)
function toggleMeasure() {
  tool.setMode(tool.isMeasure ? 'pan' : 'measure-line')
}
function pickMeasure(mode: 'measure-line' | 'measure-polygon') {
  tool.setMode(mode)
}

async function doImport() {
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
    await log('error', `FE::toolbar | import failed: ${e}`)
  }
}

/** 另存一份 .maploom.json 工程副本；当前任务仍走自动保存，不改动任务状态。 */
async function doSaveCopy() {
  try {
    const path = await save({
      filters: [{ name: 'Maploom 工程', extensions: ['maploom.json', 'json'] }],
      defaultPath: `${project.name}.maploom.json`,
    })
    if (!path) return
    await projectBridge.save(path, buildProjectPayload())
    toast.success('已另存工程副本')
  } catch (e) {
    toast.error(`保存失败: ${e}`)
  }
}

/** 打开 .maploom.json 作为新任务导入（v1 由后端自动升级），不覆盖当前任务。 */
async function doImportProject() {
  try {
    const path = await open({ filters: [{ name: 'Maploom 工程', extensions: ['maploom.json', 'json'] }] })
    if (!path) return
    const meta = await tasks.importProject(path)
    toast.success(`已导入任务「${meta.name}」`)
  } catch (e) {
    toast.error(`导入失败: ${e}`)
  }
}

async function doNewTask() {
  try {
    await tasks.createTask()
    toast.success('已新建任务')
  } catch (e) {
    toast.error(`新建失败: ${e}`)
  }
}

async function doExportGeojson() {
  try {
    const fc = layers.mergedCollection()
    if (fc.features.length === 0) {
      toast.warning('没有可导出的要素')
      return
    }
    const path = await save({ filters: [{ name: 'GeoJSON', extensions: ['geojson'] }], defaultPath: 'export.geojson' })
    if (!path) return
    await projectBridge.exportGeojson(path, fc)
    toast.success(`已导出 ${fc.features.length} 个要素`)
  } catch (e) {
    toast.error(`导出失败: ${e}`)
  }
}
</script>

<template>
  <div class="flex h-11 shrink-0 items-center gap-2 border-b bg-card px-3">
    <span class="mr-1 shrink-0 text-sm font-medium">Maploom</span>

    <Button variant="ghost" size="default" class="task-title-btn shrink-0"
      :title="`当前任务：${project.name}（点击打开任务列表）`" @click="emit('open-tasks')">
      <ListTodo class="size-3.5" />
      <span class="max-w-[120px] truncate">{{ project.name }}</span>
    </Button>

    <div class="segmented shrink-0">
      <Tooltip v-for="m in modes" :key="m.mode">
        <TooltipTrigger as-child>
          <Button variant="ghost" size="icon"
            :class="['segmented-item', tool.mode === m.mode && 'segmented-item-active']"
            :aria-label="m.label" :aria-pressed="tool.mode === m.mode" @click="toggleMode(m.mode)">
            <component :is="m.icon" class="size-4" />
          </Button>
        </TooltipTrigger>
        <TooltipContent side="bottom">{{ m.label }}</TooltipContent>
      </Tooltip>
    </div>

    <div class="flex shrink-0 items-center">
      <Tooltip>
        <TooltipTrigger as-child>
          <Button variant="ghost" size="icon"
            :class="['measure-btn shrink-0', tool.isMeasure && 'measure-btn-active']"
            aria-label="量测" :aria-pressed="tool.isMeasure" @click="toggleMeasure">
            <component :is="measureIcon" class="size-4" />
          </Button>
        </TooltipTrigger>
        <TooltipContent side="bottom">{{ measureTip }}</TooltipContent>
      </Tooltip>
      <DropdownMenu>
        <Tooltip>
          <TooltipTrigger as-child>
            <DropdownMenuTrigger as-child>
              <Button variant="ghost" size="icon"
                class="measure-caret -ml-1 size-5 shrink-0 text-muted-foreground"
                aria-label="选择量测方式">
                <ChevronDown class="size-3" />
              </Button>
            </DropdownMenuTrigger>
          </TooltipTrigger>
          <TooltipContent side="bottom">选择量测方式：测距 / 测面积</TooltipContent>
        </Tooltip>
        <DropdownMenuContent align="start">
          <DropdownMenuItem @select="pickMeasure('measure-line')">
            <Ruler class="size-4" /> 测距
            <Check v-if="tool.mode === 'measure-line'" class="ml-auto size-3.5 text-muted-foreground" />
          </DropdownMenuItem>
          <DropdownMenuItem @select="pickMeasure('measure-polygon')">
            <AreaChart class="size-4" /> 测面积
            <Check v-if="tool.mode === 'measure-polygon'" class="ml-auto size-3.5 text-muted-foreground" />
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>

    <OverlayChips class="min-w-0" />

    <div class="ml-auto flex shrink-0 items-center gap-2">
      <span v-if="tasks.saving" class="text-xs text-muted-foreground">保存中…</span>
      <span v-else-if="project.dirty" class="text-xs text-amber-600">未保存</span>
      <span class="text-xs text-muted-foreground">{{ layers.layers.length }} 图层 / {{ layers.totalFeatures }} 要素</span>

      <DropdownMenu>
        <DropdownMenuTrigger as-child>
          <Button variant="secondary" size="default" class="h-8 px-3 text-xs">
            文件 <ChevronDown class="size-3" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" class="w-48">
          <DropdownMenuItem @select="() => doNewTask()">
            <Plus class="size-4" /> 新建任务
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem @select="() => doImportProject()">
            <FolderOpen class="size-4" /> 导入工程文件
          </DropdownMenuItem>
          <DropdownMenuItem @select="() => doSaveCopy()">
            <Save class="size-4" /> 另存工程副本
          </DropdownMenuItem>
          <DropdownMenuItem @select="() => doImport()">
            <Upload class="size-4" /> 批量导入数据
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem @select="() => emit('export-png')">
            <FileImage class="size-4" /> 导出 PNG
          </DropdownMenuItem>
          <DropdownMenuItem @select="() => doExportGeojson()">
            <FileJson class="size-4" /> 导出 GeoJSON
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem @select="() => { managerOpen = true }">
            <Database class="size-4" /> 管理图源
          </DropdownMenuItem>
          <DropdownMenuItem @select="() => tool.toggleFocus()">
            <Maximize2 class="size-4" /> {{ tool.focusMode ? '退出专注模式' : '专注模式' }}
          </DropdownMenuItem>
          <DropdownMenuItem @select="() => tool.toggleDark()">
            <Sun v-if="tool.darkMode" class="size-4" />
            <Moon v-else class="size-4" />
            {{ tool.darkMode ? '切换亮色' : '切换暗色' }}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>

    <SourceManagerDialog v-model:open="managerOpen" />
  </div>
</template>
