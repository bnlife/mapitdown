import { defineStore } from 'pinia'
import { tasksBridge } from '@/bridge/tasks'
import { projectBridge } from '@/bridge/project'
import { log } from '@/bridge/log'
import { useProjectStore } from './projectStore'
import { useLayerStore } from './layerStore'
import { useOverlayStore } from './overlayStore'
import { useSourceStore } from './sourceStore'
import { hydrateBuiltinLayers, stripBuiltinLayer } from '@/lib/builtin'
import type { MapProject, TaskMeta } from '@/types'

/** 任务列表按最近更新排序（后端已排，本地 upsert 后仍保持有序）。 */
function sorted(list: TaskMeta[]): TaskMeta[] {
  return list
    .slice()
    .sort((a, b) => b.updated_at - a.updated_at || a.id.localeCompare(b.id))
}

/** 用当前 store 状态构造工程文件内容；任务保存与「另存副本」共用。 */
export function buildProjectPayload(): MapProject {
  const project = useProjectStore()
  const layers = useLayerStore()
  const overlays = useOverlayStore()
  const sources = useSourceStore()
  return project.build({
    // 内置专题层只写引用（builtinId）与样式，素材数据随应用分发，不进任务文件
    layers: layers.layers.map(stripBuiltinLayer),
    basemapId: sources.activeId,
    overlays: overlays.overlays,
    stack: project.stack,
  })
}

/** 内容改动后自动落盘的防抖间隔 */
const AUTOSAVE_DELAY = 900
let autosaveTimer: number | undefined

interface State {
  tasks: TaskMeta[]
  currentId: string
  saving: boolean
  /** 切换/新建/导入任务后递增，画布据此应用新视口并同步图层。 */
  applyRevision: number
  lastSavedAt: number
}

export const useTaskStore = defineStore('task', {
  state: (): State => ({
    tasks: [],
    currentId: '',
    saving: false,
    applyRevision: 0,
    lastSavedAt: 0,
  }),

  getters: {
    current(state): TaskMeta | undefined {
      return state.tasks.find((t) => t.id === state.currentId)
    },
  },

  actions: {
    upsert(meta: TaskMeta) {
      const rest = this.tasks.filter((t) => t.id !== meta.id)
      this.tasks = sorted([meta, ...rest])
    },

    /** 启动：读取任务索引并打开上次任务；首次启动把当前工程存成第一个任务。 */
    async init() {
      try {
        const list = await tasksBridge.list()
        this.tasks = sorted(list.tasks)
        const target = list.last_task_id || this.tasks[0]?.id
        if (!target) {
          const meta = await tasksBridge.create(undefined, buildProjectPayload())
          this.tasks = [meta]
          await this.applyTask(meta.id)
          await tasksBridge.setLast(meta.id).catch(() => {})
          return
        }
        await this.applyTask(target)
      } catch (e) {
        await log('error', `FE::taskStore | init failed: ${e}`)
      }
    },

    /** 从任务文件恢复底图、叠加层、图层栈、视口与名称（不负责保存当前任务）。 */
    async applyTask(id: string) {
      const p = await tasksBridge.load(id)
      const project = useProjectStore()
      const layers = useLayerStore()
      const overlays = useOverlayStore()
      const sources = useSourceStore()

      const restored = await hydrateBuiltinLayers(p.layers ?? [])
      if (restored.missing.length) {
        await log('warn', `FE::taskStore | unknown builtin datasets: ${restored.missing.join(', ')}`)
      }
      layers.restore(restored.layers)
      overlays.restore(p.overlays ?? [])
      project.setStack(p.stack ?? [])
      project.reconcileStack(
        layers.layers.map((l) => l.id),
        overlays.overlays.map((o) => o.id),
      )
      project.name = p.name || this.tasks.find((t) => t.id === id)?.name || '未命名地图'
      project.path = null
      project.project = p
      if (p.viewport) project.viewport = p.viewport
      project.dirty = false
      this.currentId = id

      const basemap = p.basemap_id ?? p.source_id
      if (basemap && basemap !== sources.activeId) {
        try {
          await sources.setActive(basemap)
        } catch (e) {
          await log('warn', `FE::taskStore | basemap restore failed: ${e}`)
        }
      }
      this.applyRevision++
    },

    /** 取当前工程快照写入任务文件；先清 dirty，保存期间的新改动会重新置脏。 */
    async saveCurrent() {
      const id = this.currentId
      if (!id || this.saving) return
      const project = useProjectStore()
      const payload = buildProjectPayload()
      project.dirty = false
      this.saving = true
      let ok = false
      try {
        const meta = await tasksBridge.save(id, payload)
        ok = true
        this.upsert(meta)
        this.lastSavedAt = Date.now()
      } catch (e) {
        if (this.currentId === id) project.dirty = true
        await log('error', `FE::taskStore | save failed: ${e}`)
      } finally {
        this.saving = false
      }
      // 保存期间又有改动（dirty 被重新置 true）→ 再来一轮
      if (ok && this.currentId === id && useProjectStore().dirty) this.scheduleSave()
    },

    /** 防抖自动保存（内容改动后调用）。 */
    scheduleSave() {
      if (!this.currentId) return
      if (autosaveTimer) window.clearTimeout(autosaveTimer)
      autosaveTimer = window.setTimeout(() => {
        autosaveTimer = undefined
        void this.saveCurrent()
      }, AUTOSAVE_DELAY)
    },

    /** 立即落盘（切换任务、窗口失焦/关闭前调用）。 */
    async flush() {
      if (autosaveTimer) {
        window.clearTimeout(autosaveTimer)
        autosaveTimer = undefined
      }
      if (!this.currentId) return
      // 等正在进行的保存结束，避免刚改的内容被跳过（最多等 1.2s）
      for (let i = 0; i < 60 && this.saving; i++) {
        await new Promise((r) => setTimeout(r, 20))
      }
      if (!this.currentId || !useProjectStore().dirty) return
      await this.saveCurrent()
    },

    async switchTask(id: string) {
      if (!id || id === this.currentId) return
      await this.flush()
      await this.applyTask(id)
      await tasksBridge.setLast(id).catch(() => {})
    },

    async createTask(name?: string) {
      await this.flush()
      try {
        const meta = await tasksBridge.create(name, undefined)
        this.upsert(meta)
        await this.applyTask(meta.id)
        await tasksBridge.setLast(meta.id).catch(() => {})
        return meta
      } catch (e) {
        await log('error', `FE::taskStore | create failed: ${e}`)
        throw e
      }
    },

    /** 打开 .maploom.json 作为新任务导入（不覆盖当前任务）。 */
    async importProject(path: string) {
      const p = await projectBridge.open(path)
      await this.flush()
      const meta = await tasksBridge.create(undefined, p)
      this.upsert(meta)
      await this.applyTask(meta.id)
      await tasksBridge.setLast(meta.id).catch(() => {})
      return meta
    },

    async renameTask(id: string, name: string) {
      const meta = await tasksBridge.rename(id, name.trim())
      this.upsert(meta)
      if (id === this.currentId) useProjectStore().name = meta.name
      return meta
    },

    async deleteTask(id: string) {
      const wasCurrent = id === this.currentId
      const res = await tasksBridge.remove(id)
      this.tasks = sorted(res.tasks)
      if (!wasCurrent) return

      let nextId = res.tasks[0]?.id ?? ''
      if (!nextId) {
        // 删空后补一个空白任务，避免工作区没有当前任务
        const meta = await tasksBridge.create(undefined, undefined)
        this.upsert(meta)
        nextId = meta.id
      }
      await this.applyTask(nextId)
      await tasksBridge.setLast(nextId).catch(() => {})
    },
  },
})
