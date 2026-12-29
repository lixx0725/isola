//! 和风 HTTPS 边界。认证仅发往绑定的 API Host，所有错误去除请求上下文。
use super::{data, reserve};
use crate::settings;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ed25519_dalek::{Signer, SigningKey, pkcs8::DecodePrivateKey};
use isola_platform::vault;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig, TlsProvider},
};

/// 配置之外的即时动作。
#[derive(clap::Subcommand)]
pub enum Operation {
    /// 绑定和风 API Host，推荐 JWT。
    #[command(about = "Store a QWeather JWT credential (or use --api-key for legacy access)")]
    Auth {
        /// 显式选择 API Key 时隐藏输入。
        #[arg(long, conflicts_with = "jwt")]
        api_key: bool,
        /// 控制台分配的主机名，不带协议和路径。
        host: String,
        /// 使用 Ed25519 PKCS#8 PEM 私钥文件。
        #[arg(long,requires_all=["kid","issuer","project"],required_unless_present="api_key")]
        jwt: Option<PathBuf>,
        /// 凭据编号。
        #[arg(long, requires = "jwt")]
        kid: Option<String>,
        /// 开发者编号。
        #[arg(long, requires = "jwt")]
        issuer: Option<String>,
        /// 项目编号。
        #[arg(long, requires = "jwt")]
        project: Option<String>,
    },
    /// 请求主进程立即刷新。
    Refresh,
    /// 移除系统凭据。
    Forget,
}
/// 系统保管的身份，禁止派生 Debug。
#[derive(Serialize, Deserialize)]
struct Identity {
    /// 限定的请求域名。
    host: String,
    /// API Key 或私钥。
    secret: String,
    /// 凭据、开发者、项目编号。
    jwt: Option<[String; 3]>,
}
impl Identity {
    /// 每次请求签发短期令牌，允许少量时钟偏移。
    fn header(&self) -> Result<(&'static str, String), String> {
        super::host::validate(&self.host)?;
        let Some([kid, issuer, project]) = &self.jwt else {
            if self.secret.is_empty() || !self.secret.bytes().all(|b| b.is_ascii_graphic()) {
                return Err("Invalid API key".into());
            }
            return Ok(("X-QW-Api-Key", self.secret.clone()));
        };
        if [kid, issuer, project]
            .iter()
            .any(|id| id.is_empty() || id.chars().any(char::is_whitespace))
        {
            return Err("Invalid JWT identifiers. Check --kid, --issuer and --project".into());
        }
        let key =
            SigningKey::from_pkcs8_pem(&self.secret).map_err(|_| "Invalid PKCS#8 Ed25519 key")?;
        let t = jiff::Timestamp::now().as_second() - 30;
        let h = B64.encode(json!({"alg":"EdDSA","kid":kid}).to_string());
        let p = B64.encode(json!({"iss":issuer,"sub":project,"iat":t,"exp":t+900}).to_string());
        let msg = format!("{h}.{p}");
        let sig = B64.encode(key.sign(msg.as_bytes()).to_bytes());
        Ok(("Authorization", format!("Bearer {msg}.{sig}")))
    }
}
/// 网络错误只携带安全的类别，调度器不用解析英语报错文本。
#[derive(Debug, thiserror::Error)]
pub(super) enum Failure {
    /// 同一主机暂停所有后台请求。
    #[error("Weather service rate limited")]
    Limited,
    /// 已脱敏的输入或响应错误。
    #[error("{0}")]
    Message(String),
}
impl From<String> for Failure {
    fn from(s: String) -> Self {
        Self::Message(s)
    }
}
impl From<&str> for Failure {
    fn from(s: &str) -> Self {
        Self::Message(s.into())
    }
}
/// CLI 和常驻任务共用同一请求边界。
pub(super) struct Client {
    /// 复用单轮连接。
    agent: Agent,
    /// 预算目录。
    dir: PathBuf,
    /// 本机请求上限。
    limit: u32,
    /// 每日请求上限。
    daily: u32,
}
impl Client {
    /// 创建限时、禁止重定向的 HTTPS 客户端。
    pub fn new(dir: &Path, p: &super::WeatherSettings) -> Self {
        let agent = Agent::config_builder()
            .tls_config(
                TlsConfig::builder()
                    .provider(TlsProvider::NativeTls)
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .timeout_global(Some(Duration::from_secs(8)))
            .max_redirects(0)
            .build()
            .into();
        Self {
            dir: dir.into(),
            limit: p.monthly_limit,
            daily: p.daily_limit,
            agent,
        }
    }
    /// 每次重新读取凭据，让删除操作及时生效。
    pub fn get(&self, path: &str, query: Option<&str>) -> Result<Value, Failure> {
        let id: Identity = vault::read()
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .ok_or("Run isola weather auth <HOST> first")?;
        let (key, value) = id.header()?;
        let mut request = self
            .agent
            .get(format!("https://{}/{path}", id.host))
            .header(key, value);
        if let Some(q) = query {
            request = request.query("location", q)
        }
        let date = jiff::ZonedDateTime::now();
        reserve(
            &self.dir,
            self.limit,
            self.daily,
            i32::from(date.year()) * 10000 + i32::from(date.month()) * 100 + i32::from(date.day()),
        )
        .map_err(|_| "Local weather request budget unavailable or exhausted")?;
        let mut response = request.call().map_err(|e| match e {
            ureq::Error::StatusCode(401) => "QWeather authentication failed (HTTP 401). Check the API Host, credentials and system clock".into(),
            ureq::Error::StatusCode(403) => "QWeather access denied (HTTP 403). Check project permissions and account status".into(),
            ureq::Error::StatusCode(429) => Failure::Limited,
            ureq::Error::StatusCode(c) => {
                Failure::Message(format!("Weather service returned HTTP {c}"))
            }
            _ => "Weather connection failed".into(),
        })?;
        if response.status() != 200 {
            return Err("Unexpected weather response".into());
        }
        let bytes = response
            .body_mut()
            .with_config()
            .limit(1048576)
            .read_to_vec()
            .map_err(|_| "Weather read failed")?;
        serde_json::from_slice(&bytes).map_err(|_| "Invalid weather response".into())
    }
    /// 地名查询仅在配置变化或地点缓存丢失时执行。
    pub fn lookup(&self, q: &str) -> Result<data::Place, String> {
        let raw = self
            .get("geo/v2/city/lookup?lang=zh&number=20", q.rsplit('/').next())
            .map_err(|e| e.to_string())?;
        data::resolve(q, &raw)
    }
}
/// 先消歧，再写配置。旧缓存不能跨地点使用。
pub fn prepare(path: &Path, q: &str) -> Result<(), String> {
    if q.trim() != q
        || q.chars().count() > 64
        || q.chars().any(char::is_control)
        || q.split('/').any(str::is_empty)
    {
        return Err("Invalid location".into());
    }
    let dir = path.parent().unwrap().join("data/weather");
    let prefs = settings::load(path).map_err(|_| "Invalid preferences")?;
    let raw = Client::new(&dir, &prefs.weather)
        .get("geo/v2/city/lookup?lang=zh&number=20", q.rsplit('/').next())
        .map_err(|e| e.to_string())?;
    let p = data::select(q, &raw, crate::cli::choose)?;
    settings::write(
        &dir.join("location.json"),
        &serde_json::to_string(&p).unwrap(),
        false,
    )
    .map_err(|_| "Cannot save weather location".into())
}
/// 仅认证命令读取密钥，命令行和标准输出不包含密钥。
pub fn run(root: &Path, action: Operation) -> Result<String, String> {
    match action {
        Operation::Auth {
            api_key: _,
            host,
            jwt,
            kid,
            issuer,
            project,
        } => {
            let host = host.to_ascii_lowercase();
            super::host::validate(&host)?;
            let (secret, jwt) = match jwt {
                Some(file) => (
                    fs::read_to_string(file).map_err(|_| "Cannot read private key")?,
                    Some([
                        kid.ok_or("Missing credential ID")?,
                        issuer.ok_or("Missing developer ID")?,
                        project.ok_or("Missing project ID")?,
                    ]),
                ),
                None => (
                    rpassword::prompt_password("QWeather API Key: ")
                        .map_err(|_| "Cannot read key")?,
                    None,
                ),
            };
            let id = Identity { host, secret, jwt };
            id.header()?;
            vault::save(&serde_json::to_vec(&id).unwrap())
                .map_err(|_| "Cannot store weather credential")?;
        }
        Operation::Forget => vault::remove().map_err(|_| "Cannot remove weather credential")?,
        Operation::Refresh => {
            let p = settings::load(&root.join("config.toml")).map_err(|_| "Invalid preferences")?;
            if !p.weather.enabled || p.weather.location.is_empty() {
                return Err("Configure and enable weather first".into());
            }
        }
    }
    settings::write(&root.join("data/weather/refresh"), "", false)
        .map_err(|_| "Cannot queue refresh")?;
    isola_platform::notify_preferences();
    Ok("Updated".into())
}

/// 读取已保存凭据后仍须检查域名，不能只依靠首次导入的校验。
#[test]
fn host_boundary() {
    let mut id = Identity {
        host: "example.re.qweatherapi.com".into(),
        secret: "example".into(),
        jwt: None,
    };
    assert!(id.header().is_ok());
    id.host = "example.re.qweatherapi.com/path".into();
    assert!(id.header().is_err());
}
