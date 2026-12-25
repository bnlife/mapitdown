// 统一错误类型：所有命令与领域模块共用，转成字符串传给前端。

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),

    #[error("配置解析失败: {0}")]
    Config(String),

    #[error("参数无效: {0}")]
    Invalid(String),

    #[error("网络请求失败: {0}")]
    Network(String),

    #[error("数据解析失败: {0}")]
    Parse(String),

    #[error("状态锁失败: {0}")]
    Lock(String),
}

pub type Result<T> = std::result::Result<T, AppError>;

/// Tauri 命令要求错误类型可序列化，这里统一序列化成错误文案字符串，
/// 前端 invoke 的 catch 直接拿到可读消息。
impl serde::Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl From<AppError> for String {
    fn from(e: AppError) -> Self {
        e.to_string()
    }
}
