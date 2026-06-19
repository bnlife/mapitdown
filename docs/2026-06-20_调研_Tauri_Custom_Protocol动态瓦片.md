# 调研：Tauri Custom Protocol 动态返回瓦片字节

> **日期**：2026-06-20
> **调研背景**：阶段2卡在混合内容问题（https webview请求http本地server被WebView2阻止）。lib-1（librarian）之前结论"Tauri custom protocol不支持动态生成响应"被质疑，换子代理重新调研。
> **结论**：lib-1的结论是**错的**。Tauri custom protocol完全支持动态返回瓦片字节，且有同步+异步两种API。

---

## 一、问题回顾

### 阶段2卡点
- Tauri v2的webview页面源是 `https://tauri.localhost`（HTTPS）
- 本地tile server用axum跑在 `http://127.0.0.1:动态端口`（HTTP）
- HTTPS页面请求HTTP资源 = 混合内容，被WebView2浏览器内置机制阻止
- 改CSP（tauri.conf.json的security.csp）无效，已验证两次
- 证据：终端日志显示tile server启动成功，但没有任何瓦片请求日志（请求被拦在webview层）

### 之前lib-1的错误结论
lib-1（librarian, ses_11f5715d8ffeOhghiNxpa5VZwG）调研后说"Tauri custom protocol不支持动态生成响应"。这个结论是错的。

---

## 二、Tauri Custom Protocol API 详情

### 2.1 两个核心API

Tauri v2提供了两个API来注册自定义协议：

#### API 1：`register_uri_scheme_protocol`（同步）

```rust
pub fn register_uri_scheme_protocol<
    N: Into<String>,
    T: Into<Cow<'static, [u8]>>,
    H: Fn(UriSchemeContext<'_, R>, http::Request<Vec<u8>>) -> http::Response<T>
        + Send
        + Sync
        + 'static,
>(
    self,
    uri_scheme: N,
    protocol_handler: H,
) -> Self
```

- **参数**：URI scheme名称（如`"tile"`）+ 闭包
- **闭包签名**：接收`UriSchemeContext`和`http::Request<Vec<u8>>`，返回`http::Response<Cow<'static, [u8]>>`
- **特点**：同步，闭包内直接返回响应体（字节）
- **适用场景**：快速响应，不需要网络/磁盘IO

**官方示例**：
```rust
tauri::Builder::default()
    .register_uri_scheme_protocol("app-files", |_ctx, request| {
        // 跳过前导 `/`
        if let Ok(data) = std::fs::read(&request.uri().path()[1..]) {
            http::Response::builder()
                .body(data)
                .unwrap()
        } else {
            http::Response::builder()
                .status(http::StatusCode::BAD_REQUEST)
                .header(http::header::CONTENT_TYPE, mime::TEXT_PLAIN.essence_str())
                .body("failed to read file".as_bytes().to_vec())
                .unwrap()
        }
    });
```

#### API 2：`register_asynchronous_uri_scheme_protocol`（异步）⭐ 推荐用这个

```rust
pub fn register_asynchronous_uri_scheme_protocol<
    N: Into<String>,
    H: Fn(UriSchemeContext<'_, R>, http::Request<Vec<u8>>, UriSchemeResponder)
        + Send
        + Sync
        + 'static,
>(
    self,
    uri_scheme: N,
    protocol_handler: H,
) -> Self
```

- **参数**：URI scheme名称 + 闭包
- **闭包签名**：接收`UriSchemeContext`、`http::Request<Vec<u8>>`和`UriSchemeResponder`
- **特点**：异步，可以在闭包内spawn线程做网络/磁盘IO，完成后调`responder.respond()`
- **适用场景**：需要查缓存、拉源站等耗时操作

**官方示例**：
```rust
tauri::Builder::default()
    .register_asynchronous_uri_scheme_protocol("app-files", |_ctx, request, responder| {
        let path = request.uri().path()[1..].to_string();
        std::thread::spawn(move || {
            if let Ok(data) = std::fs::read(path) {
                responder.respond(
                    http::Response::builder()
                        .body(data)
                        .unwrap()
                );
            } else {
                responder.respond(
                    http::Response::builder()
                        .status(http::StatusCode::BAD_REQUEST)
                        .header(http::header::CONTENT_TYPE, mime::TEXT_PLAIN.essence_str())
                        .body("failed to read file".as_bytes().to_vec())
                        .unwrap()
                );
            }
        });
    });
```

### 2.2 UriSchemeContext

Tauri 2.x中，协议处理函数的第一个参数从`AppHandle`改为`UriSchemeContext`：

```rust
pub struct UriSchemeContext<'a, R: Runtime> {
    app_handle: &'a AppHandle<R>,
    webview_label: &'a str,
}
```

- `ctx.app_handle()` — 获取AppHandle
- `ctx.webview_label()` — 获取发起请求的webview标签

### 2.3 UriSchemeResponder

```rust
pub struct UriSchemeResponder(...);

impl UriSchemeResponder {
    pub fn respond(self, response: http::Response<Cow<'static, [u8]>>) { ... }
}
```

- 在spawn的线程中调用`responder.respond(response)`返回响应
- 响应体类型：`Cow<'static, [u8]>`，可以是`Vec<u8>`或`&'static [u8]`

### 2.4 响应体要求

```rust
http::Response::builder()
    .status(http::StatusCode::OK)  // 可选，默认200
    .header(http::header::CONTENT_TYPE, "image/jpeg")  // 瓦片用image/jpeg
    .body(tile_bytes)  // Vec<u8> 或 Cow::Borrowed
    .unwrap()
```

- 响应体必须是`Cow<'static, [u8]>`
- 对于动态生成的字节，用`Cow::Owned(vec)`或直接传`Vec<u8>`（因为`Vec<u8>`实现了`Into<Cow<'static, [u8]>>`）
- 可以设置status code、headers等

---

## 三、MapLibre GL 如何使用自定义协议

### 3.1 方案A：Tauri原生协议拦截（⭐ 推荐）

**原理**：Tauri在webview层面拦截所有对`tile://`的请求，直接路由到Rust处理函数。MapLibre发fetch请求时，Tauri自动拦截并转发到Rust。

**JS侧**（map.js）：
```javascript
// MapLibre直接用tile://协议URL
map.addSource('tiles', {
    'type': 'raster',
    'tiles': ['tile://{z}/{x}/{y}'],
    'tileSize': 256,
    'minzoom': 0,
    'maxzoom': 16
});
```

**Rust侧**（lib.rs）：
```rust
tauri::Builder::default()
    .register_asynchronous_uri_scheme_protocol("tile", |ctx, request, responder| {
        let uri = request.uri().to_string();
        // 解析 z/x/y：tile://localhost/6/10/23 或 tile://localhost/6/10/23.jpg
        // 查缓存 → 拉源站 → 返回字节
        std::thread::spawn(move || {
            let tile_data = fetch_tile(&uri); // 自定义函数
            responder.respond(
                http::Response::builder()
                    .header("Content-Type", "image/jpeg")
                    .body(tile_data)
                    .unwrap()
            );
        });
    })
```

**优点**：
- 无需JS层中转，性能最好
- MapLibre直接fetch，自动处理缓存、重试、并发
- 无混合内容问题（tile://是原生协议，不经过http）

**注意**：
- Windows上URL实际格式：`http://tile.localhost/{z}/{x}/{y}`
- macOS/Linux上：`tile://localhost/{z}/{x}/{y}`
- Tauri自动处理差异，对MapLibre透明

### 3.2 方案B：MapLibre addProtocol + Tauri invoke

**原理**：MapLibre不直接fetch tile://，而是通过JS层的`addProtocol`拦截，然后用Tauri IPC（invoke）调Rust命令。

**JS侧**（map.js）：
```javascript
// 注册自定义协议处理函数
maplibregl.addProtocol('tile', async (params, abortController) => {
    // params.url = "tile://6/10/23"
    const parts = params.url.replace('tile://', '').split('/');
    const z = parseInt(parts[0]);
    const x = parseInt(parts[1]);
    const y = parseInt(parts[2]);

    // 调Tauri Rust命令
    const buffer = await invoke('get_tile', { z, x, y });
    return { data: buffer };
});

// MapLibre使用tile://协议
map.addSource('tiles', {
    'type': 'raster',
    'tiles': ['tile://{z}/{x}/{y}'],
    'tileSize': 256
});
```

**Rust侧**（lib.rs）：
```rust
#[tauri::command]
async fn get_tile(z: u32, x: u32, y: u32, state: State<'_, TileState>) -> Result<Vec<u8>, String> {
    // 查缓存 → 拉源站 → 返回字节
    let tile = state.fetch_tile(z, x, y).await.map_err(|e| e.to_string())?;
    Ok(tile)
}
```

**优点**：
- 使用Tauri官方IPC机制，类型安全
- 可以复用Tauri的state管理

**缺点**：
- 每个瓦片多一次IPC序列化/反序列化开销（JSON序列化Vec<u8>）
- 需要额外的JS层代码
- 并发瓦片请求时IPC可能成为瓶颈

### 3.3 推荐方案

**推荐方案A（Tauri原生协议拦截）**，原因：
1. 性能更好（无IPC开销）
2. 代码更简单（不需要JS层addProtocol）
3. MapLibre自动处理瓦片请求的并发、缓存、重试
4. 完全绕过混合内容问题

---

## 四、混合内容问题如何被解决

### 为什么方案A能解决

| 维度 | 旧方案（axum HTTP） | 新方案（Tauri custom protocol） |
|---|---|---|
| webview页面源 | `https://tauri.localhost` | `https://tauri.localhost` |
| 瓦片请求地址 | `http://127.0.0.1:端口/z/x/y` | `tile://localhost/z/x/y` |
| 协议 | HTTP（被HTTPS页面拦截） | 自定义原生协议（Tauri拦截） |
| 混合内容 | ✅ 被WebView2阻止 | ❌ 不存在（不经过http） |

关键区别：
- axum方案：https页面 → http请求 = 混合内容 ❌
- custom protocol方案：https页面 → tile://原生协议 = Tauri自动拦截 ✅

### CSP不需要改

custom protocol方案不需要修改tauri.conf.json的CSP设置，因为：
1. tile://是Tauri注册的原生协议，不是http/https
2. WebView2不会对自定义协议做混合内容检查
3. 请求在webview层面就被拦截，不会发到网络层

---

## 五、需要的Cargo依赖

### 保留
- `tauri` 2.x（已有）
- `serde` + `serde_json`（config读写）
- `reqwest`（拉源站瓦片）
- `tokio`（异步运行时）

### 不再需要
- `axum`（不再需要HTTP server）
- `tower-http`（不再需要CORS中间件）

### 可能需要
- `http` crate（如果需要手动构造Request/Response类型）

---

## 六、实现要点

### 6.1 URL解析

瓦片URL格式：`tile://localhost/{z}/{x}/{y}` 或 `tile://localhost/{z}/{x}/{y}.jpg`

解析逻辑：
```rust
fn parse_tile_url(uri: &str) -> Option<(u32, u32, u32)> {
    // uri = "tile://localhost/6/10/23" 或 "http://tile.localhost/6/10/23"
    let path = uri.split("localhost").last()?;
    let parts: Vec<&str> = path.trim_start_matches('/').trim_end_matches(".jpg").split('/').collect();
    if parts.len() >= 3 {
        let z: u32 = parts[0].parse().ok()?;
        let x: u32 = parts[1].parse().ok()?;
        let y: u32 = parts[2].parse().ok()?;
        Some((z, x, y))
    } else {
        None
    }
}
```

### 6.2 缓存逻辑（M1保留）

```rust
async fn fetch_tile_with_cache(z: u32, x: u32, y: u32, source_url: &str) -> Vec<u8> {
    let cache_path = format!("cache/tiles/{}/{}/{}.jpg", z, x, y);

    // 1. 查本地缓存
    if let Ok(data) = std::fs::read(&cache_path) {
        return data;
    }

    // 2. 拉源站
    if let Ok(data) = reqwest::get(&format!("{}/{}/{}/{}", source_url, z, y, x)).await {
        let bytes = data.bytes().await.unwrap_or_default().to_vec();
        // 3. 写缓存（忽略错误）
        let _ = std::fs::create_dir_all(std::path::Path::new(&cache_path).parent().unwrap());
        let _ = std::fs::write(&cache_path, &bytes);
        return bytes;
    }

    // 4. 返回空（MapLibre会显示空白瓦片）
    vec![]
}
```

注意：ArcGIS源站URL格式是 `{base}/{z}/{y}/{x}`（y在x前面），不是 `{base}/{z}/{x}/{y}`。

### 6.3 图源切换

保留config.rs的图源配置，切换图源时：
1. 调`set_tile_source` Tauri command更新配置
2. MapLibre清空瓦片缓存（`map.getSource('tiles').setUrl(...)` 或重新addSource）
3. 下次请求瓦片时，custom protocol handler用新源站URL

---

## 七、风险评估

| 风险 | 等级 | 说明 |
|---|---|---|
| Custom protocol能否动态返回字节 | ⭐ 已排除 | 官方API + 示例代码证实可行 |
| MapLibre能否用tile://URL | ⭐ 低 | addProtocol或原生协议拦截均可 |
| Windows平台兼容性 | ⭐ 低 | Tauri自动处理http://tile.localhost差异 |
| 缓存文件IO性能 | ⭐ 低 | 异步线程不阻塞主线程 |
| reqwest拉源站超时 | ⭐⭐ 中 | 需要设置合理超时（5-10秒） |

---

## 八、结论

**lib-1的结论"Tauri custom protocol不支持动态生成响应"是错误的。**

Tauri v2提供了两个API：
1. `register_uri_scheme_protocol` — 同步，直接返回`Response<Vec<u8>>`
2. `register_asynchronous_uri_scheme_protocol` — 异步，spawn线程后调`responder.respond()`

两个API都支持动态生成响应体（读文件、拉网络、查缓存后返回字节）。

**阶段2可以用custom protocol方案继续**，比axum HTTP server方案更干净：
- 不需要axum/tower-http依赖
- 不需要动态端口
- 没有混合内容问题
- 缓存逻辑保留在Rust侧，对前端完全透明
