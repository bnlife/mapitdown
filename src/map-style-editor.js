// map-style-editor.js — 样式编辑器（阶段6）
// 职责：顶部工具条样式编辑器 UI 交互 + 图层右键菜单 + TAB切换
// 后端接口：get_layer_style(source, layer_name, geometry_type) / set_layer_style(source, layer_name, style)

const { invoke } = window.__TAURI__.core;
import { fetchLayerStyle, updateLayerStyle, LAYER_GEOMETRY_MAP } from './map-layers.js';

const styleEditor = {
  // 当前编辑的图层 { source, layerName, geometryType }
  currentTarget: null,

  // 颜色选择器状态
  _colorPickerTarget: null,     // 当前选色的目标 input id
  _colorPickerOriginal: null,   // 打开面板前的原色值（取消时回滚用）

  init() {
    this.bindTabs();
    this.bindContextMenu();
    this.bindControlInputs();
    this.bindColorSwatches();
    this.bindColorPicker();
    this.bindIconClick();
    this.bindLayerCheckboxChanges();
    this.bindGearClick();
  },

  // 当前缓存的 LayerStyle（供控件变化时更新）
  _currentStyle: null,

  // TAB 切换：按几何类型显示对应 TAB
  // geometryType: "Point" / "LineString" / "Polygon"
  async activateForLayer(source, layerName, geometryType) {
    this.currentTarget = { source, layerName, geometryType };
    const editor = document.getElementById('style-editor');
    editor.classList.remove('disabled');
    editor.classList.add('expanded');
    // 显示目标图层名
    document.getElementById('style-target-name').textContent = layerName;
    // 3. 按几何类型显示 TAB
    const tabs = document.querySelectorAll('.style-tab');
    tabs.forEach(t => t.classList.add('hidden'));
    if (geometryType === 'Point') {
      this.showTab('point');
      this.showTab('text');  // 点有文本标签
      this.activateTab('point');
    } else if (geometryType === 'LineString') {
      this.showTab('line');
      this.activateTab('line');  // 线无文本标签
    } else if (geometryType === 'Polygon') {
      this.showTab('fill');
      this.showTab('text');  // 面有文本标签
      this.activateTab('fill');
    }
    // 4. 调后端拿样式填充控件
    try {
      const style = await fetchLayerStyle(source, layerName, geometryType);
      this._currentStyle = style;
      this.fillControls(style);
    } catch (e) {
      console.error('[style-editor] 获取样式失败:', e);
    }
  },

  fillControls(style) {
    // 点
    if (style.point) {
      document.getElementById('style-point-color').value = style.point.color;
      document.getElementById('swatch-point-color').style.background = style.point.color;
      document.getElementById('style-point-radius').value = style.point.radius;
    }
    // 线
    if (style.line) {
      document.getElementById('style-line-color').value = style.line.color;
      document.getElementById('swatch-line-color').style.background = style.line.color;
      document.getElementById('style-line-width').value = style.line.width;
    }
    // 面
    if (style.fill) {
      document.getElementById('style-fill-color').value = style.fill.fill_color;
      document.getElementById('swatch-fill-color').style.background = style.fill.fill_color;
      document.getElementById('style-fill-outline').value = style.fill.outline_color;
      document.getElementById('swatch-fill-outline').style.background = style.fill.outline_color;
      document.getElementById('style-fill-width').value = style.fill.outline_width;
    }
    // 文本
    if (style.text) {
      document.getElementById('style-text-color').value = style.text.color;
      document.getElementById('swatch-text-color').style.background = style.text.color;
      document.getElementById('style-text-size').value = style.text.font_size;
      document.getElementById('style-text-enabled').checked = style.text.enabled;
    }
  },

  showTab(tabName) {
    const tab = document.querySelector(`.style-tab[data-tab="${tabName}"]`);
    if (tab) tab.classList.remove('hidden');
  },

  activateTab(tabName) {
    document.querySelectorAll('.style-tab').forEach(t => t.classList.remove('active'));
    document.querySelectorAll('.style-panel').forEach(p => p.classList.remove('active'));
    const tab = document.querySelector(`.style-tab[data-tab="${tabName}"]`);
    const panel = document.querySelector(`.style-panel[data-panel="${tabName}"]`);
    if (tab) tab.classList.add('active');
    if (panel) panel.classList.add('active');
  },

  bindTabs() {
    document.querySelectorAll('.style-tab').forEach(tab => {
      tab.addEventListener('click', () => {
        if (document.getElementById('style-editor').classList.contains('disabled')) return;
        const tabName = tab.dataset.tab;
        this.activateTab(tabName);
      });
    });
  },

  bindContextMenu() {
    const menu = document.getElementById('layer-context-menu');
    // 图层名右键 → 显示菜单
    document.addEventListener('contextmenu', (e) => {
      // 检测右键的是不是图层项（.layer-item）
      const layerItem = e.target.closest('.layer-item');
      if (!layerItem) return;
      e.preventDefault();
      // 记录当前图层信息（data-source, data-layer, data-geometry）
      this._pendingContextLayer = {
        source: layerItem.dataset.source,
        layerName: layerItem.dataset.layer,
        geometryType: layerItem.dataset.geometry,
      };
      menu.style.display = 'block';
      // 边界处理
      const menuWidth = menu.offsetWidth || 140;
      const menuHeight = menu.offsetHeight || 40;
      let left = e.clientX;
      let top = e.clientY;
      if (left + menuWidth > window.innerWidth) left = window.innerWidth - menuWidth - 8;
      if (top + menuHeight > window.innerHeight) top = window.innerHeight - menuHeight - 8;
      menu.style.left = left + 'px';
      menu.style.top = top + 'px';
    });
    // 点击菜单项
    menu.querySelector('[data-action="edit-style"]').addEventListener('click', () => {
      menu.style.display = 'none';
      if (this._pendingContextLayer) {
        const { source, layerName, geometryType } = this._pendingContextLayer;
        // 自动勾选该图层（如果没勾选）
        const layerItem = document.querySelector(`.layer-item[data-source="${source}"][data-layer="${layerName}"]`);
        if (layerItem) {
          const checkbox = layerItem.querySelector('input[type="checkbox"]');
          if (checkbox && !checkbox.checked) {
            checkbox.checked = true;
            checkbox.dispatchEvent(new Event('change', { bubbles: true }));
          }
        }
        this.activateForLayer(source, layerName, geometryType);
      }
    });
    // 点击其他地方关闭菜单
    document.addEventListener('click', () => { menu.style.display = 'none'; });
  },

  bindControlInputs() {
    // 非颜色 input（number）：实时生效实时存
    document.querySelectorAll('.style-panel input[type="number"]').forEach(input => {
      input.addEventListener('change', () => {
        if (!this.currentTarget || !this._currentStyle) return;
        this.applyControlsToStyle(true);
      });
    });
    // checkbox：实时生效实时存
    const textEnabled = document.getElementById('style-text-enabled');
    if (textEnabled) {
      textEnabled.addEventListener('change', () => {
        if (!this.currentTarget || !this._currentStyle) return;
        this.applyControlsToStyle(true);
      });
    }
  },

  // 收集控件值 → 更新 _currentStyle → 实时更新画布 + 可选存后端
  async applyControlsToStyle(persist = true) {
    const style = this._currentStyle;
    // 点
    if (style.point) {
      style.point.color = document.getElementById('style-point-color').value;
      style.point.radius = parseFloat(document.getElementById('style-point-radius').value);
    }
    // 线
    if (style.line) {
      style.line.color = document.getElementById('style-line-color').value;
      style.line.width = parseFloat(document.getElementById('style-line-width').value);
    }
    // 面
    if (style.fill) {
      style.fill.fill_color = document.getElementById('style-fill-color').value;
      style.fill.outline_color = document.getElementById('style-fill-outline').value;
      style.fill.outline_width = parseFloat(document.getElementById('style-fill-width').value);
    }
    // 文本
    if (style.text) {
      style.text.color = document.getElementById('style-text-color').value;
      style.text.font_size = parseFloat(document.getElementById('style-text-size').value);
      style.text.enabled = document.getElementById('style-text-enabled').checked;
    }
    // 验证：clamp 到 MapLibre 最小值
    if (style.point) style.point.radius = Math.max(0.5, style.point.radius);
    if (style.line) style.line.width = Math.max(0.5, style.line.width);
    if (style.fill) style.fill.outline_width = Math.max(0.5, style.fill.outline_width);
    if (style.text) style.text.font_size = Math.max(8, style.text.font_size);
    // 实时更新画布（总是执行）
    const { source, layerName, geometryType } = this.currentTarget;
    const layerType = { Point: 'circle', LineString: 'line', Polygon: 'fill' }[geometryType];
    updateLayerStyle(source, layerName, layerType, style);
    // 存后端（仅 persist=true 时）
    if (persist) {
      try {
        await invoke('set_layer_style', { source, layerName, style });
      } catch (e) {
        console.error('[style-editor] 保存样式失败:', e);
      }
    }
  },

  // 点击色块 → 弹出颜色选择器面板
  bindColorSwatches() {
    document.querySelectorAll('.color-swatch').forEach(swatch => {
      swatch.addEventListener('click', (e) => {
        if (document.getElementById('style-editor').classList.contains('disabled')) return;
        e.preventDefault();      // 阻止默认行为（防止激活 label 内的隐藏 input）
        e.stopPropagation();
        const targetInputId = swatch.dataset.target;
        const input = document.getElementById(targetInputId);
        this._colorPickerTarget = targetInputId;
        this._colorPickerOriginal = input.value;  // 记录原值供取消回滚
        // 同步当前颜色到面板
        document.getElementById('color-picker-hex').value = input.value;
        this.highlightPreset(input.value);
        // 显示面板（固定定位在工具条下方）
        const panel = document.getElementById('color-picker-panel');
        const toolbar = document.getElementById('style-toolbar');
        const toolbarRect = toolbar.getBoundingClientRect();
        panel.style.display = 'block';
        panel.style.left = (toolbarRect.left + 20) + 'px';
        panel.style.top = (toolbarRect.bottom + 4) + 'px';
      });
    });
  },

  highlightPreset(color) {
    document.querySelectorAll('.preset-color').forEach(p => {
      p.classList.toggle('selected', p.dataset.color.toLowerCase() === color.toLowerCase());
    });
  },

  bindColorPicker() {
    const panel = document.getElementById('color-picker-panel');
    const hexInput = document.getElementById('color-picker-hex');
    const confirmBtn = document.getElementById('color-picker-confirm');
    const cancelBtn = document.getElementById('color-picker-cancel');

    // 预设色点击 → 同步到 hex 输入 + 实时预览
    panel.querySelectorAll('.preset-color').forEach(preset => {
      preset.addEventListener('click', () => {
        const color = preset.dataset.color;
        hexInput.value = color;
        this.highlightPreset(color);
        this.previewColor(color);
      });
    });

    // hex 输入实时预览
    hexInput.addEventListener('input', () => {
      let val = hexInput.value;
      if (!val.startsWith('#')) val = '#' + val;
      if (/^#[0-9a-fA-F]{6}$/.test(val)) {
        this.highlightPreset(val);
        this.previewColor(val);
      }
    });

    // 确定按钮 → 写回目标 input + 存后端 + 关闭
    confirmBtn.addEventListener('click', () => {
      if (!this._colorPickerTarget) return;
      const color = hexInput.value;
      if (!/^#[0-9a-fA-F]{6}$/.test(color)) return;  // 非法色值不确认
      const targetInput = document.getElementById(this._colorPickerTarget);
      targetInput.value = color;
      // 更新色块显示
      const swatch = document.querySelector(`.color-swatch[data-target="${this._colorPickerTarget}"]`);
      if (swatch) swatch.style.background = color;
      // 存后端（persist=true）
      this.applyControlsToStyle(true);
      panel.style.display = 'none';
      this._colorPickerTarget = null;
      this._colorPickerOriginal = null;
    });

    // 取消按钮 → 回滚到原值 + 关闭
    cancelBtn.addEventListener('click', () => {
      if (this._colorPickerOriginal !== null) {
        this.previewColor(this._colorPickerOriginal);
      }
      panel.style.display = 'none';
      this._colorPickerTarget = null;
      this._colorPickerOriginal = null;
    });

    // 点击面板外关闭（等同取消）
    document.addEventListener('click', (e) => {
      if (panel.style.display === 'none') return;
      if (!panel.contains(e.target) && !e.target.classList.contains('color-swatch')) {
        // 等同取消
        if (this._colorPickerOriginal !== null) {
          this.previewColor(this._colorPickerOriginal);
        }
        panel.style.display = 'none';
        this._colorPickerTarget = null;
        this._colorPickerOriginal = null;
      }
    });
  },

  // 实时预览颜色到画布（不存后端）
  previewColor(color) {
    if (!this.currentTarget || !this._currentStyle || !this._colorPickerTarget) return;
    // 把颜色写到 _currentStyle 对应字段
    const targetId = this._colorPickerTarget;
    if (targetId === 'style-point-color' && this._currentStyle.point) {
      this._currentStyle.point.color = color;
    } else if (targetId === 'style-line-color' && this._currentStyle.line) {
      this._currentStyle.line.color = color;
    } else if (targetId === 'style-fill-color' && this._currentStyle.fill) {
      this._currentStyle.fill.fill_color = color;
    } else if (targetId === 'style-fill-outline' && this._currentStyle.fill) {
      this._currentStyle.fill.outline_color = color;
    } else if (targetId === 'style-text-color' && this._currentStyle.text) {
      this._currentStyle.text.color = color;
    }
    // 更新画布（persist=false）
    const { source, layerName, geometryType } = this.currentTarget;
    const layerType = { Point: 'circle', LineString: 'line', Polygon: 'fill' }[geometryType];
    updateLayerStyle(source, layerName, layerType, this._currentStyle);
  },

  // 收起编辑器（回到图标状态）
  collapse() {
    const editor = document.getElementById('style-editor');
    editor.classList.add('disabled');
    editor.classList.remove('expanded');
    this.currentTarget = null;
    this._currentStyle = null;
    document.getElementById('style-target-name').textContent = '未选中图层';
    // 关闭颜色选择器面板（如果开着）
    const panel = document.getElementById('color-picker-panel');
    if (panel) panel.style.display = 'none';
  },

  // 图标按钮点击：有编辑目标则展开，没有则不展开
  bindIconClick() {
    document.getElementById('style-editor-icon').addEventListener('click', () => {
      if (this.currentTarget) {
        document.getElementById('style-editor').classList.add('expanded');
      }
    });
  },

  // 图层取消勾选后收回编辑器
  bindLayerCheckboxChanges() {
    document.addEventListener('change', (e) => {
      if (e.target.type !== 'checkbox') return;
      const layerItem = e.target.closest('.layer-item');
      if (!layerItem) return;
      if (this.currentTarget && !e.target.checked) {
        const source = layerItem.dataset.source;
        const layerName = layerItem.dataset.layer;
        if (this.currentTarget.source === source && this.currentTarget.layerName === layerName) {
          this.collapse();
        }
      }
    });
  },

  // 齿轮图标点击：自动勾选 + 进入编辑
  bindGearClick() {
    document.addEventListener('layer-gear-click', (e) => {
      const { source, layerName, geometryType } = e.detail;
      // 自动勾选该图层（如果没勾选）
      const layerItem = document.querySelector(`.layer-item[data-source="${source}"][data-layer="${layerName}"]`);
      if (layerItem) {
        const checkbox = layerItem.querySelector('input[type="checkbox"]');
        if (checkbox && !checkbox.checked) {
          checkbox.checked = true;
          checkbox.dispatchEvent(new Event('change', { bubbles: true }));
        }
      }
      this.activateForLayer(source, layerName, geometryType);
    });
  },
};

export default styleEditor;
