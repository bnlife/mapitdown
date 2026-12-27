<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Toaster, toast } from 'vue-sonner'
import { save } from '@tauri-apps/plugin-dialog'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Layers, X, Minimize2 } from 'lucide-vue-next'
import { projectBridge } from '@/bridge/project'
import { log } from '@/bridge/log'
import { TooltipProvider } from '@/components/ui/tooltip'
import { Button } from '@/components/ui/button'
import Toolbar from '@/components/app/Toolbar.vue'
import BasemapPicker from '@/components/map/BasemapPicker.vue'
import BasemapFab from '@/components/map/BasemapFab.vue'
import MapControls from '@/components/map/MapControls.vue'
import MapCanvas from '@/components/map/MapCanvas.vue'
import AddMenu from '@/components/map/AddMenu.vue'
import LayersPanel from '@/components/map/LayersPanel.vue'
import StylePanel from '@/components/map/StylePanel.vue'
import { useToolStore } from '@/stores/toolStore'
import { useLayerStore } from '@/stores/layerStore'
import { useProjectStore } from '@/stores/projectStore'
import { useTaskStore } from '@/stores/taskStore'

type PanelKey = 'layers' | 'styles'

const tool = useToolStore()
const layers = useLayerStore()
const project = useProjectStore()
const tasks = useTaskStore()
/** 默认收起侧栏，画布占满；点画布左上角「图层」或进入绘制模式时再展开。 */
const sidebarOpen = ref(false)
const panelTab = ref<PanelKey>('layers')
const basemapOpen = ref(false)
const canvas = ref<InstanceType<typeof MapCanvas> | null>(null)
const fab = ref<InstanceType<typeof BasemapFab> | null>(null)

let stopDirtyWatch: (() => void) | undefined
let unlistenClose: (() => void) | undefined

async function exportPng() {
  const dataUrl = canvas.value?.exportPng()
  if (!dataUrl) {
    toast.error('画布未就绪')
    return
  }
  try {
    const path = await save({ filters: [{ name: 'PNG 图片', extensions: ['png'] }], defaultPath: 'map.png' })
    if (!path) return
    await projectBridge.exportPng(path, dataUrl)
    toast.success('PNG 已导出')
  } catch (e) {
    toast.error(`导出失败: ${e}`)
  }
}

function fitBbox(bbox: [number, number, number, number]) {
  canvas.value?.fitBbox(bbox)
}

function flushOnLeave() {
  void tasks.flush()
}

function onVisibility() {
  if (document.visibilityState === 'hidden') flushOnLeave()
}

watch(() => tool.mode, (m) => {
  // 量测与橡皮擦不需要图层面板，不自动展开侧栏，把画布留给它们；
  // 已有活动图层时也不自动展开，避免侧栏盖住右侧画布（需要时点「图层」或按需展开）
  if (m !== 'pan' && m !== 'erase' && !tool.isMeasure && !tool.focusMode && !layers.active) {
    panelTab.value = 'layers'
    sidebarOpen.value = true
  }
})

onMounted(async () => {
  // 文档内容变化 → 任务防抖自动保存（具体防抖在 taskStore）
  stopDirtyWatch = watch(() => project.dirty, (d) => {
    if (d) tasks.scheduleSave()
  })
  window.addEventListener('blur', flushOnLeave)
  document.addEventListener('visibilitychange', onVisibility)
  // 关窗前落盘：handler 完成后 API 才会销毁窗口
  try {
    unlistenClose = await getCurrentWindow().onCloseRequested(async () => {
      await tasks.flush()
    })
  } catch (e) {
    await log('warn', `FE::app | close hook failed: ${e}`)
  }
})

onBeforeUnmount(() => {
  stopDirtyWatch?.()
  unlistenClose?.()
  window.removeEventListener('blur', flushOnLeave)
  document.removeEventListener('visibilitychange', onVisibility)
})
</script>

<template>
  <TooltipProvider>
    <Toaster position="bottom-center" rich-colors />
    <div class="flex h-screen w-screen overflow-hidden bg-muted text-foreground">
      <div class="flex min-w-0 flex-1 flex-col">
        <Toolbar v-if="!tool.focusMode" @export-png="exportPng" />

        <div class="flex min-h-0 flex-1">
          <div :class="['canvas-pane', sidebarOpen && !tool.focusMode && 'sidebar-open']">
            <MapCanvas ref="canvas" @interact="fab?.collapse()" />
            <Transition name="sidebar">
              <aside v-if="sidebarOpen && !tool.focusMode" class="sidebar-dock">
                <div class="sidebar-head">
                  <Button variant="ghost" size="default"
                    :class="['panel-tab', panelTab === 'layers' && 'panel-tab-active']"
                    @click="panelTab = 'layers'">图层</Button>
                  <Button variant="ghost" size="default"
                    :class="['panel-tab', panelTab === 'styles' && 'panel-tab-active']"
                    @click="panelTab = 'styles'">样式</Button>
                  <div class="ml-auto flex items-center gap-0.5">
                    <AddMenu v-if="panelTab === 'layers'" />
                    <Button variant="ghost" size="icon" class="size-7" title="收起侧栏"
                      @click="sidebarOpen = false">
                      <X class="size-3.5" />
                    </Button>
                  </div>
                </div>
                <div class="min-h-0 flex-1">
                  <LayersPanel v-if="panelTab === 'layers'" @fit="fitBbox" />
                  <StylePanel v-else />
                </div>
              </aside>
            </Transition>
            <Button v-if="tool.focusMode" variant="secondary" size="default" class="canvas-corner-btn"
              @click="tool.toggleFocus()">
              <Minimize2 class="size-3.5" /> 退出专注
            </Button>
            <Button v-else-if="!sidebarOpen" variant="secondary" size="default"
              class="canvas-corner-btn canvas-corner-btn-dock"
              title="展开图层" @click="sidebarOpen = true">
              <Layers class="size-3.5" /> 图层
            </Button>
            <MapControls v-if="!tool.focusMode" />
            <BasemapFab v-if="!tool.focusMode" ref="fab" @open="basemapOpen = true" />
          </div>
        </div>
      </div>
    </div>
    <BasemapPicker v-model:open="basemapOpen" />
  </TooltipProvider>
</template>
