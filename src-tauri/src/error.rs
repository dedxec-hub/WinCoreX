use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub detail: Option<String>,
    pub admin_required: Option<bool>,
}

impl ApiError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
            detail: None,
            admin_required: None,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn admin(message: impl Into<String>) -> Self {
        Self {
            code: "admin_required".to_string(),
            message: message.into(),
            detail: None,
            admin_required: Some(true),
        }
    }

    pub fn command(message: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "command_failed".to_string(),
            message: message.into(),
            detail: Some(trim_detail(&detail.into())),
            admin_required: None,
        }
    }

    pub fn io(detail: impl Into<String>) -> Self {
        Self::new("io_error", "Dosya işlemi tamamlanamadı.").with_detail(detail)
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new("invalid_input", message)
    }

    pub fn busy() -> Self {
        Self::new(
            "busy",
            "Başka bir sistem işlemi sürüyor. Lütfen tamamlanmasını bekleyin.",
        )
    }

    pub fn uac_cancelled() -> Self {
        Self {
            code: "uac_cancelled".to_string(),
            message: "Yönetici izni reddedildi. İşlem yapılmadı.".to_string(),
            detail: None,
            admin_required: Some(true),
        }
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new("unsupported", message)
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

fn trim_detail(value: &str) -> String {
    let cleaned = value
        .replace("\u{feff}", "")
        .replace("\r\n", "\n")
        .trim()
        .to_string();
    if cleaned.chars().count() > 2800 {
        cleaned.chars().take(2800).collect::<String>() + "\n…"
    } else {
        cleaned
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
