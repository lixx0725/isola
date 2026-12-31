//! 专属 API Host 边界。导入凭据和每次发送前使用同一规则。
/// 只允许服务商签发的专用域名。
const SUFFIX: &str = ".qweatherapi.com";

/// 只接受完整主机名。区域前缀可以有多级，每个标签分别检查长度和字符。
pub(super) fn validate(host: &str) -> Result<(), &'static str> {
    let valid = host.len() <= 253
        && host.strip_suffix(SUFFIX).is_some_and(|prefix| {
            prefix.split('.').all(|label| {
                (1..=63).contains(&label.len())
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
        });
    if valid {
        Ok(())
    } else {
        Err(
            "Invalid QWeather API Host. Copy the full hostname including any region, without scheme, port or path",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn dedicated_and_regional_hosts() {
        for host in [
            "example.qweatherapi.com",
            "demo123456.re.qweatherapi.com",
            "demo-01.xy.qweatherapi.com",
            "demo.region.zone.qweatherapi.com",
        ] {
            assert!(validate(host).is_ok());
        }
    }

    #[test]
    fn reject_urls_and_malformed_labels() {
        for host in [
            "qweatherapi.com",
            "example.com",
            "exampleqweatherapi.com",
            "x.qweatherapi.com.example.org",
            "https://x.re.qweatherapi.com",
            "x.re.qweatherapi.com:443",
            "x.re.qweatherapi.com/path",
            "a@b.qweatherapi.com",
            "a?b.qweatherapi.com",
            "a#b.qweatherapi.com",
            ".re.qweatherapi.com",
            "a..qweatherapi.com",
            "-a.re.qweatherapi.com",
            "a.re-.qweatherapi.com",
            "a_b.re.qweatherapi.com",
            "a.re.qweatherapi.com.",
        ] {
            assert!(validate(host).is_err());
        }
    }

    #[test]
    fn label_and_total_limits_are_independent() {
        let label = "x".repeat(63);
        let full = format!(
            "{label}.{label}.{label}.{}.qweatherapi.com",
            "y".repeat(253 - 192 - super::SUFFIX.len())
        );
        assert_eq!(full.len(), 253);
        assert!(validate(&full).is_ok());
        assert!(validate(&full.replacen(".y", ".yy", 1)).is_err());
        assert!(validate(&format!("{label}x.re.qweatherapi.com")).is_err());
    }
}
