use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ToolResult {
    pub success: bool,
    pub title: String,
    pub output: String,
    pub duration_ms: u64,
}

impl ToolResult {
    pub fn ok(title: impl Into<String>, output: impl Into<String>, duration_ms: u64) -> Self {
        Self {
            success: true,
            title: title.into(),
            output: output.into(),
            duration_ms,
        }
    }
}
