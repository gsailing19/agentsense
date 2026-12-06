// Lightweight locale resolution for backend checkup reports, BYOK prompts, and native menus.

use std::path::Path;
use std::process::Command;

use crate::db;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    En,
    Zh,
}

impl Locale {
    pub fn as_str(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Zh => "zh",
        }
    }

    pub fn is_zh(self) -> bool {
        matches!(self, Locale::Zh)
    }

    /// Parse explicit locale string ("en", "zh", "zh-CN", "en-US", etc.).
    /// Returns `None` for empty, `"system"`, or unknown values.
    pub fn parse_explicit(raw: &str) -> Option<Self> {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.is_empty() || lower == "system" {
            return None;
        }
        if lower == "zh" || lower.starts_with("zh-") || lower.starts_with("zh_") {
            return Some(Locale::Zh);
        }
        if lower == "en" || lower.starts_with("en-") || lower.starts_with("en_") {
            return Some(Locale::En);
        }
        None
    }

    /// Detect OS system language: Chinese environments -> Zh, all others -> En.
    pub fn detect_system() -> Self {
        #[cfg(target_os = "macos")]
        {
            if let Ok(output) = Command::new("defaults")
                .args(["read", "-g", "AppleLanguages"])
                .output()
            {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    for line in stdout.lines() {
                        let cleaned = line
                            .trim()
                            .trim_matches(|c| matches!(c, '(' | ')' | ',' | '"' | '\'' | ' '))
                            .to_ascii_lowercase();
                        if cleaned.is_empty() {
                            continue;
                        }
                        if cleaned.starts_with("zh") {
                            return Locale::Zh;
                        }
                        return Locale::En;
                    }
                }
            }
        }

        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(key) {
                let lower = val.trim().to_ascii_lowercase();
                if lower.is_empty() || lower == "c" || lower == "posix" {
                    continue;
                }
                if lower.starts_with("zh") {
                    return Locale::Zh;
                }
                return Locale::En;
            }
        }

        Locale::En
    }

    /// Resolve effective locale from explicit argument -> SQLite app_config["locale"] -> system locale.
    pub fn resolve(data_dir: &Path, explicit: Option<&str>) -> Self {
        if let Some(raw) = explicit {
            if let Some(loc) = Self::parse_explicit(raw) {
                return loc;
            }
            if raw.trim().eq_ignore_ascii_case("system") {
                return Self::detect_system();
            }
        }
        if let Ok(Some(stored)) = db::get_config(data_dir, "locale") {
            if let Some(loc) = Self::parse_explicit(&stored) {
                return loc;
            }
        }
        Self::detect_system()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_explicit_handles_variants() {
        assert_eq!(Locale::parse_explicit("en"), Some(Locale::En));
        assert_eq!(Locale::parse_explicit("en-US"), Some(Locale::En));
        assert_eq!(Locale::parse_explicit("EN_GB"), Some(Locale::En));
        assert_eq!(Locale::parse_explicit("zh"), Some(Locale::Zh));
        assert_eq!(Locale::parse_explicit("zh-Hans-CN"), Some(Locale::Zh));
        assert_eq!(Locale::parse_explicit("zh_TW"), Some(Locale::Zh));
        assert_eq!(Locale::parse_explicit("system"), None);
        assert_eq!(Locale::parse_explicit(""), None);
        assert_eq!(Locale::parse_explicit("fr"), None);
    }
}
