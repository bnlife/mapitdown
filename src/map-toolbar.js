import * as logger from './logger.js';

// 工具栏UI + 工具切换

import { state } from './map.js';
import { clearAllAnnotations } from './map-annotate.js';
import { clearMeasureDist } from './map-measure-dist.js';
import { clearMeasureArea, clearMeasureCircle } from './map-measure-area.js';

// ============================================
// 右侧工具栏
// ============================================

export function setTool(tool) {
  // 切换工具时清除测距临时显示
  if (state.currentTool === 'measure_dist' && tool !== 'measure_dist') {
    clearMeasureDist();
  }
  // 切换工具时清除测面积临时显示
  if (state.currentTool === 'measure_area' && tool !== 'measure_area') {
    clearMeasureArea();
  }
  // 切换工具时清除测圆临时显示
  if (state.currentTool === 'circle' && tool !== 'circle') {
    clearMeasureCircle();
  }
  state.currentTool = tool;
  document.querySelectorAll('.tool-btn').forEach(function(btn) {
    btn.classList.toggle('active', btn.getAttribute('data-tool') === tool);
  });
  // 标注模式下显示清空按钮
  var clearBtn = document.getElementById('btn-clear-annotations');
  if (clearBtn) clearBtn.style.display = (tool === 'annotate') ? '' : 'none';
}

export function initToolbar() {
  document.querySelectorAll('.tool-btn').forEach(function(btn) {
    btn.addEventListener('click', function() {
      setTool(this.getAttribute('data-tool'));
    });
  });
  // 清空标注按钮
  var clearBtn = document.getElementById('btn-clear-annotations');
  if (clearBtn) {
    clearBtn.addEventListener('click', function() {
      if (state.annotations.length === 0) return;
      if (confirm('确定清空所有标注？')) {
        clearAllAnnotations();
      }
    });
  }
}
