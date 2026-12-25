import { defineStore } from 'pinia'
import type { ToolMode } from '@/types'

interface State {
  mode: ToolMode
  darkMode: boolean
  /** 专注模式：收起工具条与侧栏，只留画布，便于导出干净画幅。 */
  focusMode: boolean
  cursor: [number, number] | null
  measureText: string
  /** 当前绘制中的坐标串 */
  draft: [number, number][]
  /** 量测是否已完成（完成后结果留在画布上，可拖拽节点微调） */
  measureFinished: boolean
  /** 图钉：锁定视野（地图不可拖动/缩放/倾斜，但绘制、样式、量测照常），仅本次会话有效 */
  viewLocked: boolean
  /** 参照磁吸：手绘时笔尖贴近可见矢量线自动吸附（默认关），仅本次会话有效 */
  refSnap: boolean
  /** 本次会话是否收到过数位板笔事件（pointerType === 'pen'）；用于「未检测到数位板」提示 */
  penSeen: boolean
  /** 临时诊断：显示笔 / 手指 / 鼠标原始事件读数 */
  pointerDebug: boolean
  pointerInfo: string
}

export const useToolStore = defineStore('tool', {
  state: (): State => ({
    mode: 'pan',
    darkMode: false,
    focusMode: false,
    cursor: null,
    measureText: '',
    draft: [],
    measureFinished: false,
    viewLocked: false,
    refSnap: false,
    penSeen: false,
    pointerDebug: false,
    pointerInfo: '',
  }),

  getters: {
    /** 逐点点击类绘制 / 量测（不含手绘） */
    isDrawing(state): boolean {
      return ['point', 'line', 'polygon', 'measure-line', 'measure-polygon'].includes(state.mode)
    },
    isFreehand(state): boolean {
      return state.mode === 'freehand'
    },
    /** 任何会落图/量测的模式：用来自动展开侧栏、关闭双击缩放等 */
    isDrawMode(state): boolean {
      return state.mode !== 'pan'
    },
    isMeasure(state): boolean {
      return state.mode === 'measure-line' || state.mode === 'measure-polygon'
    },
  },

  actions: {
    setMode(mode: ToolMode) {
      this.mode = mode
      this.draft = []
      this.measureText = ''
      this.measureFinished = false
    },
    setCursor(c: [number, number] | null) {
      this.cursor = c
    },
    pushDraft(c: [number, number]) {
      this.draft.push(c)
    },
    /** 拖拽节点微调：更新某个顶点坐标。 */
    moveDraftPoint(idx: number, c: [number, number]) {
      if (idx >= 0 && idx < this.draft.length) this.draft[idx] = c
    },
    clearDraft() {
      this.draft = []
      this.measureText = ''
      this.measureFinished = false
    },
    finishMeasure() {
      this.measureFinished = true
    },
    setMeasure(text: string) {
      this.measureText = text
    },
    toggleDark() {
      this.darkMode = !this.darkMode
      const el = document.documentElement
      if (this.darkMode) el.classList.add('dark')
      else el.classList.remove('dark')
    },
    toggleFocus() {
      this.focusMode = !this.focusMode
    },
    toggleViewLock() {
      this.viewLocked = !this.viewLocked
    },
    toggleRefSnap() {
      this.refSnap = !this.refSnap
    },
    markPenSeen() {
      if (!this.penSeen) this.penSeen = true
    },
    togglePointerDebug() {
      this.pointerDebug = !this.pointerDebug
      if (!this.pointerDebug) this.pointerInfo = ''
    },
    setPointerInfo(text: string) {
      this.pointerInfo = text
    },
  },
})
