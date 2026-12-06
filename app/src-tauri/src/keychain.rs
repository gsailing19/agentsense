// Phase 3 Step 3.3: macOS Keychain storage for BYOK API keys via in-process Security.framework.
// Never passes secrets on command-line argv, never logs secrets, and never stores plaintext in SQLite.

const KEYCHAIN_SERVICE: &str = "dev.agentsense.byok";

#[cfg(target_os = "macos")]
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;

/// Produce a non-secret redacted display hint (at most first 4 characters + "****").
pub fn mask_key_hint(raw: &str) -> String {
    let trimmed = raw.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 6 {
        return "****".to_string();
    }
    let prefix: String = chars.into_iter().take(4).collect();
    format!("{}****", prefix)
}

/// Normalize and validate the Keychain account name for a BYOK provider.
pub fn normalize_provider_account(provider: &str) -> Result<String, String> {
    let trimmed = provider.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.len() > 32 {
        return Err("无效的模型厂商标识".to_string());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err("模型厂商标识仅支持字母、数字、短横线或下划线".to_string());
    }
    Ok(trimmed)
}

/// Save a BYOK API key into macOS Keychain and return its safe redacted hint.
#[cfg(target_os = "macos")]
pub fn save_secret(provider: &str, api_key: &str) -> Result<String, String> {
    let account = normalize_provider_account(provider)?;
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return Err("API Key 不能为空".to_string());
    }
    security_framework::passwords::set_generic_password(
        KEYCHAIN_SERVICE,
        &account,
        trimmed.as_bytes(),
    )
    .map_err(|e| format!("写入 macOS 钥匙串失败 (code {})", e.code()))?;
    Ok(mask_key_hint(trimmed))
}

/// Load a BYOK API key from macOS Keychain. Returns Ok(None) when absent.
#[cfg(target_os = "macos")]
pub fn load_secret(provider: &str) -> Result<Option<String>, String> {
    let account = normalize_provider_account(provider)?;
    let options =
        security_framework::passwords::PasswordOptions::new_generic_password(KEYCHAIN_SERVICE, &account);
    match security_framework::passwords::generic_password(options) {
        Ok(bytes) => {
            let secret = String::from_utf8(bytes)
                .map_err(|_| "钥匙串中的 API Key 不是有效 UTF-8 文本".to_string())?;
            let trimmed = secret.trim().to_string();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                Ok(Some(trimmed))
            }
        }
        Err(err) if err.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
        Err(err) => Err(format!("读取 macOS 钥匙串失败 (code {})", err.code())),
    }
}

/// Delete a BYOK API key from macOS Keychain. Idempotent if the item does not exist.
#[cfg(target_os = "macos")]
pub fn delete_secret(provider: &str) -> Result<(), String> {
    let account = normalize_provider_account(provider)?;
    match security_framework::passwords::delete_generic_password(KEYCHAIN_SERVICE, &account) {
        Ok(()) => Ok(()),
        Err(err) if err.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(()),
        Err(err) => Err(format!("删除 macOS 钥匙串项失败 (code {})", err.code())),
    }
}

#[cfg(not(target_os = "macos"))]
pub fn save_secret(provider: &str, api_key: &str) -> Result<String, String> {
    let _ = (normalize_provider_account(provider)?, api_key);
    Err("当前操作系统暂未接入原生钥匙串存储".to_string())
}

#[cfg(not(target_os = "macos"))]
pub fn load_secret(provider: &str) -> Result<Option<String>, String> {
    let _ = normalize_provider_account(provider)?;
    Ok(None)
}

#[cfg(not(target_os = "macos"))]
pub fn delete_secret(provider: &str) -> Result<(), String> {
    let _ = normalize_provider_account(provider)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_key_hint_redacts_safely() {
        assert_eq!(mask_key_hint(concat!("xai", "-1234567890abcdef")), "xai-****");
        assert_eq!(mask_key_hint(concat!("sk-proj", "-abcdef123456")), "sk-p****");
        assert_eq!(mask_key_hint("short"), "****");
        assert_eq!(mask_key_hint("123456"), "****");
        assert_eq!(mask_key_hint("1234567"), "1234****");
    }

    #[test]
    fn normalize_provider_validates_chars() {
        assert_eq!(normalize_provider_account("  XAI ").unwrap(), "xai");
        assert_eq!(normalize_provider_account("ollama").unwrap(), "ollama");
        assert!(normalize_provider_account("").is_err());
        assert!(normalize_provider_account("bad/provider").is_err());
        assert!(normalize_provider_account("a".repeat(40).as_str()).is_err());
    }
}
