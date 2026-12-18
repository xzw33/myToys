use serde::{Serialize, Serializer};

/// 所有 command 统一返回的错误类型，序列化为 { code, message, detail? }
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct ApiError {
    pub code: &'static str,
    pub message: String,
    pub source: Option<anyhow::Error>,
}

impl ApiError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), source: None }
    }

    pub fn with_source(code: &'static str, message: impl Into<String>, source: impl Into<anyhow::Error>) -> Self {
        Self { code, message: message.into(), source: Some(source.into()) }
    }
}

impl Serialize for ApiError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let n = 2 + usize::from(self.source.is_some());
        let mut s = serializer.serialize_struct("ApiError", n)?;
        s.serialize_field("code", &self.code)?;
        s.serialize_field("message", &self.message)?;
        if let Some(e) = &self.source {
            s.serialize_field("detail", &e.to_string())?;
        }
        s.end()
    }
}
