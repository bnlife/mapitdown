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
  /** 本次会话是否收到过数位板笔事件（pointerType === 'pen'）；用于「未检测到数位板」提示 */
  penSeen: boolean
  /** 作画模式下右键单击切到橡皮擦时记住的原画笔；橡皮擦中再右键返回它（空则回浏览） */
  eraseReturn: ToolMode | ''
}

/** 作画模式（右键可临时切橡皮擦的工具） */
export const DRAW_TOOLS: ToolMode[] = ['freehand', 'point', 'line', 'polygon']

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
    penSeen: false,
    eraseReturn: '',
  }),

  getters: {
    /** 逐点点击类绘制 / 量测（不含手绘与橡皮擦） */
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
    /** 作画模式下右键可切橡皮擦；橡皮擦中右键可切回 */
    canRightClickErase(state): boolean {
      return state.mode === 'erase' || DRAW_TOOLS.includes(state.mode)
    },
  },

  actions: {
    setMode(mode: ToolMode) {
      this.mode = mode
      this.eraseReturn = ''
      this.draft = []
      this.measureText = ''
      this.measureFinished = false
    },
    /** 右键单击：作画模式 → 橡皮擦（记住原画笔）；橡皮擦 → 回到原画笔（没有则浏览）。 */
    toggleEraseFromDraw() {
      if (this.mode === 'erase') {
        this.setMode(this.eraseReturn || 'pan')
        return
      }
      if (!DRAW_TOOLS.includes(this.mode)) return
      const back = this.mode
      this.setMode('erase')
      this.eraseReturn = back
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
    markPenSeen() {
      if (!this.penSeen) this.penSeen = true
    },
  },
})
