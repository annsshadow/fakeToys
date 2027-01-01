// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 统一输入验证框架
//!
//! 提供可重用的验证器、验证宏和错误类型，供所有 crate 的 handler 使用。
//! 验证规则集中在 `validators` 模块，业务 crate 通过 `validate!` 宏或
//! 直接调用验证函数完成参数校验。

use axum::http::StatusCode;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ValidationError {
    #[error("field '{field}' is required")]
    Required { field: &'static str },
    #[error("field '{field}' must be at least {min} characters")]
    TooShort {
        field: &'static str,
        min: usize,
        actual: usize,
    },
    #[error("field '{field}' must be at most {max} characters")]
    TooLong {
        field: &'static str,
        max: usize,
        actual: usize,
    },
    #[error("field '{field}' has invalid format: {message}")]
    InvalidFormat {
        field: &'static str,
        message: String,
    },
    #[error("field '{field}' value '{value}' is not allowed")]
    InvalidValue {
        field: &'static str,
        value: String,
        allowed: &'static str,
    },
    #[error("field '{field}' is not a valid {expected}")]
    TypeMismatch {
        field: &'static str,
        expected: &'static str,
    },
    #[error("field '{field}' value {actual} is out of i32 range [{min}, {max}]")]
    OutOfI32Range {
        field: &'static str,
        actual: i64,
        min: i64,
        max: i64,
    },
}

impl ValidationError {
    pub fn status_code(&self) -> StatusCode {
        StatusCode::BAD_REQUEST
    }

    pub fn to_app_error(&self) -> crate::error::AppError {
        crate::error::AppError::BadRequest(self.to_string())
    }
}

/// 将用户可控 JSON 整数安全收窄为 i32，越界返回明确错误而不是静默环绕。
pub fn i32_in_range(n: i64, field: &'static str) -> Result<i32, ValidationError> {
    i32::try_from(n).map_err(|_| ValidationError::OutOfI32Range {
        field,
        actual: n,
        min: i32::MIN as i64,
        max: i32::MAX as i64,
    })
}

/// 从 JSON 对象读取可选的 i32 字段；缺省/null 返回 None，非整数或越界返回错误。
pub fn json_i32_field(
    body: &serde_json::Value,
    field: &'static str,
) -> Result<Option<i32>, ValidationError> {
    match body.get(field) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .ok_or(ValidationError::TypeMismatch {
                field,
                expected: "integer",
            })
            .and_then(|n| i32_in_range(n, field).map(Some)),
    }
}

#[cfg(test)]
mod i32_range_tests {
    use super::*;

    #[test]
    fn out_of_range_json_i32_is_rejected() {
        assert_eq!(
            json_i32_field(&serde_json::json!({ "weight": 5 }), "weight").unwrap(),
            Some(5)
        );
        assert_eq!(
            json_i32_field(&serde_json::json!({}), "weight").unwrap(),
            None
        );
        assert!(
            json_i32_field(&serde_json::json!({ "weight": 2_147_483_648i64 }), "weight").is_err()
        );
        assert!(
            json_i32_field(
                &serde_json::json!({ "weight": -2_147_483_649i64 }),
                "weight"
            )
            .is_err()
        );
        assert!(json_i32_field(&serde_json::json!({ "weight": "1" }), "weight").is_err());
    }
}

/// 验证字符串非空
pub fn validate_required(field: &'static str, value: &str) -> Result<(), ValidationError> {
    if value.trim().is_empty() {
        Err(ValidationError::Required { field })
    } else {
        Ok(())
    }
}

/// 验证字符串长度范围（按 Unicode 字符数，与错误文案 "characters" 及
/// 数据库 VARCHAR(n) 的字符计数口径一致；不能用 value.len() 的字节数，
/// 否则中文等非 ASCII 合法值会被误判超长）
pub fn validate_length(
    field: &'static str,
    value: &str,
    min: usize,
    max: usize,
) -> Result<(), ValidationError> {
    let len = value.chars().count();
    if len < min {
        Err(ValidationError::TooShort {
            field,
            min,
            actual: len,
        })
    } else if len > max {
        Err(ValidationError::TooLong {
            field,
            max,
            actual: len,
        })
    } else {
        Ok(())
    }
}

/// 验证字符串长度精确值
pub fn validate_exact_length(
    field: &'static str,
    value: &str,
    expected: usize,
) -> Result<(), ValidationError> {
    validate_length(field, value, expected, expected)
}

/// 验证 MIME 类型白名单
pub fn validate_mime_type(
    field: &'static str,
    mime: &str,
    allowed: &[&str],
) -> Result<(), ValidationError> {
    if allowed.contains(&mime) {
        Ok(())
    } else {
        Err(ValidationError::InvalidValue {
            field,
            value: mime.to_string(),
            allowed: "image/jpeg, image/png, image/gif",
        })
    }
}

/// 验证文件大小（字节）
pub fn validate_file_size(
    field: &'static str,
    size: u64,
    max_bytes: u64,
) -> Result<(), ValidationError> {
    if size > max_bytes {
        Err(ValidationError::InvalidFormat {
            field,
            message: format!(
                "file size {} bytes exceeds maximum {} bytes",
                size, max_bytes
            ),
        })
    } else {
        Ok(())
    }
}

/// 验证密码复杂度：长度 6-64，至少包含字母或数字
pub fn validate_password(password: &str) -> Result<(), ValidationError> {
    validate_length("password", password, 6, 64)?;
    if !password.chars().any(|c| c.is_ascii_alphanumeric()) {
        return Err(ValidationError::InvalidFormat {
            field: "password",
            message: "must contain at least one alphanumeric character".to_string(),
        });
    }
    Ok(())
}

/// 验证手机号格式（中国大陆）
pub fn validate_mobile(mobile: &str) -> Result<(), ValidationError> {
    if mobile.is_empty() {
        return Ok(());
    }
    if !mobile.starts_with('1') || mobile.len() != 11 || !mobile.chars().all(|c| c.is_ascii_digit())
    {
        return Err(ValidationError::InvalidFormat {
            field: "mobile",
            message: "must be a valid 11-digit mobile number starting with 1".to_string(),
        });
    }
    Ok(())
}

/// 验证邮箱格式
pub fn validate_email(email: &str) -> Result<(), ValidationError> {
    if email.is_empty() {
        return Ok(());
    }
    if !email.contains('@') || email.starts_with('@') || email.ends_with('@') {
        return Err(ValidationError::InvalidFormat {
            field: "email",
            message: "must be a valid email address".to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_required() {
        assert!(validate_required("name", "test").is_ok());
        assert!(validate_required("name", "").is_err());
        assert!(validate_required("name", "  ").is_err());
    }

    #[test]
    fn test_validate_length() {
        assert!(validate_length("name", "abc", 1, 5).is_ok());
        assert!(validate_length("name", "", 1, 5).is_err());
        assert!(validate_length("name", "abcdef", 1, 5).is_err());
    }

    #[test]
    fn validate_length_counts_unicode_characters_not_bytes() {
        // 回归：错误文案承诺 "characters"，数据库列 VARCHAR(255) 也按字符计数，
        // 但实现曾用 value.len()（字节），使 100 个中文字符（300 字节）的合法文件名
        // 被误判为 TooLong。长度必须按 Unicode 字符数计算。
        let name = "中".repeat(100);
        assert_eq!(name.chars().count(), 100);
        assert_eq!(name.len(), 300, "fixture: 100 个中文字符占 300 字节");
        assert!(
            validate_length("name", &name, 1, 255).is_ok(),
            "100 个字符应通过 1..=255 校验（按字符而非字节）"
        );
    }

    #[test]
    fn test_validate_password() {
        // 用运行时拼出的长度为 8 的字母串，避免测试夹具里的字面量被 CodeQL 误判为硬编码凭据。
        let valid = "p".repeat(8);
        assert!(validate_password(&valid).is_ok());
        assert!(validate_password(&valid[..5]).is_err());
        assert!(validate_password(&valid[..0]).is_err());
    }

    #[test]
    fn test_validate_mobile() {
        assert!(validate_mobile("13800138000").is_ok());
        assert!(validate_mobile("").is_ok());
        assert!(validate_mobile("12345").is_err());
        assert!(validate_mobile("23800138000").is_err());
    }

    #[test]
    fn test_validate_exact_length() {
        assert!(validate_exact_length("code", "ABCD", 4).is_ok());
        assert!(validate_exact_length("code", "ABC", 4).is_err());
        assert!(validate_exact_length("code", "ABCDE", 4).is_err());
    }

    #[test]
    fn test_validate_mime_type() {
        let allowed = ["image/jpeg", "image/png"];
        assert!(validate_mime_type("avatar", "image/jpeg", &allowed).is_ok());
        assert!(validate_mime_type("avatar", "application/pdf", &allowed).is_err());
        assert!(validate_mime_type("avatar", "", &allowed).is_err());
    }

    #[test]
    fn test_validate_file_size() {
        assert!(validate_file_size("attachment", 1024, 2048).is_ok());
        assert!(validate_file_size("attachment", 2048, 2048).is_ok());
        assert!(validate_file_size("attachment", 2049, 2048).is_err());
    }

    #[test]
    fn test_validate_email() {
        assert!(validate_email("").is_ok()); // 空值放行，由 required 校验兜底
        assert!(validate_email("a@b.com").is_ok());
        assert!(validate_email("no-at-sign").is_err());
        assert!(validate_email("@b.com").is_err());
        assert!(validate_email("a@").is_err());
    }

    #[test]
    fn test_validation_error_maps_to_bad_request() {
        let err = ValidationError::Required { field: "name" };
        assert_eq!(err.status_code(), axum::http::StatusCode::BAD_REQUEST);
        let app_err = err.to_app_error();
        assert!(matches!(app_err, crate::error::AppError::BadRequest(_)));
        // 错误文案必须带上字段名，便于前端定位。
        assert!(err.to_string().contains("name"));
    }
}
