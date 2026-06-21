import * as logger from './logger.js';

// 用户图层上传模块

import { state } from './map.js';
import { LAYER_TYPE_MAP, PAINT_DEFAULTS, LAYER_GEOMETRY_MAP, GEOM_TYPE_REVERSE, layerState, fetchLayerStyle, styleToPaint, addLabelLayer } from './map-layers.js';
import { toggleLayer } from './map-layer-panel.js';

// ============================================
// GeoJSON 几何类型检测
// ============================================

/**
 * 检测GeoJSON数据的主要几何类型
 * @param {object} geojson - FeatureCollection对象
 * @returns {string} 'circle' | 'line' | 'fill'
 */
function detectGeoJsonType(geojson) {
  if (!geojson || !geojson.features || geojson.features.length === 0) {
    return 'fill';  // 默认返回fill
  }
  
  const typeCount = { point: 0, line: 0, polygon: 0 };
  
  for (const feature of geojson.features) {
    if (!feature.geometry) continue;
    const geomType = feature.geometry.type;
    if (geomType === 'Point' || geomType === 'MultiPoint') {
      typeCount.point++;
    } else if (geomType === 'LineString' || geomType === 'MultiLineString') {
      typeCount.line++;
    } else if (geomType === 'Polygon' || geomType === 'MultiPolygon') {
      typeCount.polygon++;
    }
  }
  
  // 返回数量最多的类型
  if (typeCount.point >= typeCount.line && typeCount.point >= typeCount.polygon) {
    return 'circle';
  } else if (typeCount.line >= typeCount.polygon) {
    return 'line';
  }
  return 'fill';
}

// ============================================
// 用户图层地图叠加
// ============================================

/**
 * 向地图添加用户图层（使用缓存的GeoJSON数据）
 * @param {string} layerId - 图层ID（如 "user:0 爱琴海沿岸城邦"）
 * @param {object} geojson - FeatureCollection对象
 */
export async function addUserMapLayer(layerId, geojson) {
  // 检测几何类型
  const layerType = detectGeoJsonType(geojson);
  
  // 从后端获取用户图层样式（带缓存，fallback 到 PAINT_DEFAULTS）
  let style;
  try {
    const geometryType = LAYER_GEOMETRY_MAP[layerType];
    // 用户图层的 category 是 layerId 中冒号后的部分
    const category = layerId.split(':').slice(1).join(':');
    style = await fetchLayerStyle('user', category, geometryType);
  } catch (e) {
    logger.warn('[map] 获取用户图层样式失败，使用默认样式:', layerId, e);
    style = null;
  }

  const paint = style ? styleToPaint(style, layerType) : PAINT_DEFAULTS[layerType];

  state.mapInstance.addSource(layerId, { type: 'geojson', data: geojson });
  state.mapInstance.addLayer({
    id: layerId,
    type: layerType,
    source: layerId,
    paint: paint,
  });
  
  // fill-opacity=0 时整个 fill 图层不渲染，额外加 line 图层描边以显示多边形边界
  if (layerType === 'fill') {
    const outlinePaint = (style && style.fill)
      ? {
          'line-color': style.fill.outline_color,
          'line-width': style.fill.outline_width,
        }
      : PAINT_DEFAULTS.line;
    state.mapInstance.addLayer({
      id: layerId + ':outline',
      type: 'line',
      source: layerId,
      paint: outlinePaint,
    });
  }

  // 叠加文本标签图层（用户图层优先 name 字段）
  if (style) {
    addLabelLayer(layerId, 'user', layerId.split(':').slice(1).join(':'), style);
  }
}

// ============================================
// 用户图层列表渲染
// ============================================

/**
 * 渲染用户图层列表
 */
function renderUserLayers() {
  const container = document.getElementById('user-layers');
  if (!container) return;
  container.innerHTML = '';

  const layers = layerState.categories.user;
  if (!layers || layers.length === 0) return;

  layers.forEach(function(layer) {
    const layerId = layer.source + ':' + layer.id;
    const div = document.createElement('div');
    div.className = 'layer-item';
    div.dataset.source = layer.source;
    div.dataset.layer = layer.id;
    div.dataset.geometry = layer.geometryType || 'Point';

    const checkbox = document.createElement('input');
    checkbox.type = 'checkbox';
    checkbox.id = 'chk-' + layerId;
    checkbox.checked = layerState.checked.has(layerId);
    checkbox.addEventListener('change', function() {
      toggleLayer(layer, checkbox.checked);
    });

    const label = document.createElement('label');
    label.htmlFor = 'chk-' + layerId;
    label.textContent = layer.label;
    label.title = layer.label;

    div.appendChild(checkbox);
    div.appendChild(label);

    // 齿轮图标按钮（hover 时显示，点击进样式编辑器）
    const gearBtn = document.createElement('button');
    gearBtn.className = 'layer-gear-btn';
    gearBtn.type = 'button';
    gearBtn.title = '编辑样式';
    gearBtn.dataset.source = layer.source;
    gearBtn.dataset.layer = layer.id;
    gearBtn.dataset.geometry = layer.geometryType || 'Point';
    gearBtn.innerHTML = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"></circle><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"></path></svg>';
    gearBtn.addEventListener('click', function(e) {
      e.preventDefault();
      e.stopPropagation();
      const event = new CustomEvent('layer-gear-click', {
        bubbles: true,
        detail: { source: layer.source, layerName: layer.id, geometryType: layer.geometryType || 'Point' }
      });
      div.dispatchEvent(event);
    });
    div.appendChild(gearBtn);

    container.appendChild(div);
  });
}

// ============================================
// 文件处理
// ============================================

/**
 * 读取文件内容为文本
 * @param {File} file - 文件对象
 * @returns {Promise<string>}
 */
function readFileAsText(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = () => reject(new Error('文件读取失败'));
    reader.readAsText(file);
  });
}

/**
 * 处理用户选择的文件
 * @param {FileList} files - 用户选择的文件列表
 */
async function handleUserLayerFileLoad(files) {
  if (!files || files.length === 0) return;
  
  // 按文件名排序
  const fileArray = Array.from(files).sort((a, b) => a.name.localeCompare(b.name));
  
  let successCount = 0;
  let failCount = 0;
  const failedFiles = [];
  
  for (const file of fileArray) {
    // 生成图层ID（文件名去扩展名）
    const layerName = file.name.replace(/\.(json|geo\.json)$/i, '');
    const layerId = 'user:' + layerName;
    
    // 检查是否已加载（按文件名判重）
    if (layerState.categories.user.some(l => l.id === layerName)) {
      logger.info('[map] 用户图层已存在，跳过:', layerName);
      continue;
    }
    
    try {
      // 读取文件内容
      const content = await readFileAsText(file);
      const geojson = JSON.parse(content);
      
      // 验证GeoJSON格式
      if (!geojson.type || geojson.type !== 'FeatureCollection') {
        throw new Error('不是有效的FeatureCollection');
      }
      
      // 缓存GeoJSON数据
      layerState.userGeoJsonCache.set(layerId, geojson);
      
      // 检测几何类型并存储
      const detectedType = detectGeoJsonType(geojson);
      
      // 添加到图层列表
      layerState.categories.user.push({
        source: 'user',
        id: layerName,
        label: layerName,
        filtered: false,
        geometryType: GEOM_TYPE_REVERSE[detectedType] || 'Point',
      });
      
      successCount++;
      logger.info('[map] 用户图层加载成功:', layerName);
    } catch (e) {
      failCount++;
      failedFiles.push(file.name);
      logger.error('[map] 用户图层加载失败:', file.name, e);
    }
  }
  
  // 刷新用户图层列表
  renderUserLayers();
  
  // 显示结果提示
  if (failCount > 0) {
    const msg = successCount > 0 
      ? `${successCount}个加载成功，${failCount}个失败：${failedFiles.join(', ')}`
      : `${failCount}个加载失败：${failedFiles.join(', ')}`;
    alert(msg);
  } else if (successCount > 0) {
    logger.info(`[map] 成功加载${successCount}个用户图层`);
  }
}

// ============================================
// 用户图层控制按钮绑定
// ============================================

/**
 * 绑定用户图层控制按钮事件
 */
export function bindUserLayerControls() {
  const btn = document.getElementById('btn-load-user-layer');
  const fileInput = document.getElementById('user-layer-file-input');
  
  if (btn && fileInput) {
    btn.addEventListener('click', () => {
      fileInput.click();
    });
    
    fileInput.addEventListener('change', (e) => {
      handleUserLayerFileLoad(e.target.files);
      // 清空input以便再次选择相同文件
      fileInput.value = '';
    });
  }
}
