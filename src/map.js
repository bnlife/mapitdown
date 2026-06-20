// 地图工作台前端逻辑（阶段2：瓦片走 tile:// 协议 → invoke Rust → M1 缓存）
//
// 链路：MapLibre 发起瓦片请求 → addProtocol('tile', ...) 拦截 →
//       invoke('get_tile', {z,x,y}) → Rust 查缓存/拉源站 → 返回 ArrayBuffer 给 MapLibre
//
// 调试：所有日志带 [map] 前缀，devtools console 可见。

const { invoke } = window.__TAURI__.core;

// 拦截 tile:// 协议。MapLibre 遇到 tile:// 的瓦片 URL 会调到这里。
maplibregl.addProtocol('tile', async (params, abortController) => {
  // params.url 形如 "tile://6/10/23" 或 "tile://6/10/23.jpg" 等
  // 解析出 z/x/y
  const clean = params.url.replace('tile://', '').replace(/\.jpg$|.png$/, '');
  const parts = clean.split('/');
  if (parts.length < 3) {
    console.error('[map] tile URL 解析失败:', params.url);
    throw new Error('bad tile url: ' + params.url);
  }
  const z = parseInt(parts[0], 10);
  const x = parseInt(parts[1], 10);
  const y = parseInt(parts[2], 10);
  console.log('[map] 拦截瓦片请求 z=' + z + ' x=' + x + ' y=' + y);

  let bytes;
  try {
    const arr = await invoke('get_tile', { z, x, y });
    // invoke 返回 Vec<u8>，在 JS 端是普通数组（数字 0-255）
    if (!arr || arr.length === 0) {
      console.warn('[map] Rust 返回空瓦片 z=' + z + ' x=' + x + ' y=' + y);
      throw new Error('empty tile');
    }
    bytes = new Uint8Array(arr);
  } catch (e) {
    console.error('[map] get_tile 调用失败 z=' + z + ' x=' + x + ' y=' + y + ':', e);
    throw e;
  }
  console.log('[map] 瓦片返回 ' + bytes.length + ' 字节 z=' + z + ' x=' + x + ' y=' + y);
  // MapLibre addProtocol 期望返回 { data: ArrayBuffer }
  return { data: bytes.buffer };
});

// ---- 状态/错误提示 ----

function showStatus(msg) {
  var box = document.getElementById('status-box');
  if (box) {
    box.className = 'status-info';
    box.textContent = msg;
  }
  console.log('[map]', msg);
}

function showError(err) {
  var box = document.getElementById('status-box');
  if (box) {
    box.className = 'status-error';
    box.textContent = '错误: ' + err;
  }
  console.error('[map]', err);
}

function hideOverlay() {
  var overlay = document.getElementById('status-overlay');
  if (overlay) {
    overlay.style.display = 'none';
  }
}

// ---- 地图 ----

let mapInstance = null;

function buildMapStyle() {
  return {
    version: 8,
    sources: {
      'tiles': {
        type: 'raster',
        // 走 tile:// 协议，被 addProtocol 拦截
        tiles: ['tile://{z}/{x}/{y}'],
        tileSize: 256,
        attribution: 'ArcGIS World Shaded Relief'
      }
    },
    layers: [{
      id: 'tiles-layer',
      type: 'raster',
      source: 'tiles',
      minzoom: 0,
      maxzoom: 16
    }]
  };
}

function initMap() {
  showStatus('正在初始化地图...');
  try {
    mapInstance = new maplibregl.Map({
      container: 'map',
      style: buildMapStyle(),
      center: [0, 20],
      zoom: 2
    });

    mapInstance.on('load', function() {
      showStatus('地图加载完成（瓦片走 tile:// + Rust 缓存）');
      setTimeout(hideOverlay, 1000);
    });

    mapInstance.on('error', function(e) {
      var msg = e.error ? e.error.message : JSON.stringify(e);
      // 单张瓦片失败 MapLibre 也会触发 error，降级提示不打断
      showError('地图错误: ' + msg);
    });
  } catch (e) {
    showError('地图初始化失败: ' + (e.message || e));
  }
}

// ---- 图源切换 ----

async function switchSource() {
  // 先取当前值填到输入框
  let current = '';
  try {
    current = await invoke('get_tile_source');
  } catch (e) {
    console.error('[map] 读取当前图源失败:', e);
  }
  const input = window.prompt(
    '输入新图源 URL 模板（支持 {z}/{x}/{y} 或 {z}/{y}/{x} 占位符）',
    current
  );
  if (input === null) return; // 取消
  if (input.trim() === '') {
    showError('图源 URL 不能为空');
    return;
  }
  try {
    await invoke('set_tile_source', { url: input.trim() });
    showStatus('图源已切换，重载地图...');
    // 重载：销毁重建，强制 MapLibre 用新协议重新请求
    if (mapInstance) {
      mapInstance.remove();
    }
    initMap();
  } catch (e) {
    showError('切换图源失败: ' + e);
  }
}

// 绑定菜单按钮
function bindMenu() {
  const btn = document.getElementById('btn-switch-source');
  if (btn) {
    btn.addEventListener('click', switchSource);
  } else {
    console.error('[map] 未找到 #btn-switch-source 按钮');
  }
}

// 主入口
(function main() {
  showStatus('正在初始化...');

  if (typeof maplibregl === 'undefined') {
    showError('MapLibre GL 库未加载，请检查 maplibre-gl.js 是否存在');
    return;
  }
  if (!window.__TAURI__ || !window.__TAURI__.core || !window.__TAURI__.core.invoke) {
    showError('Tauri invoke 不可用，检查 tauri.conf.json withGlobalTauri');
    return;
  }
  showStatus('MapLibre + Tauri 就绪，正在加载地图...');
  bindMenu();
  initMap();
})();

