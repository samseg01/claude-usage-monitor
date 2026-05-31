//! claude-usage-core — nucleo reutilizavel para ler o uso da assinatura Claude.
//!
//! Resolucao de credencial HIBRIDA (nesta ordem):
//!   1. `.credentials.json` do Claude Code (se existir)         -> Model A
//!   2. token proprio salvo no keyring do SO                     -> Model B (ja logado)
//!   3. login OAuth PKCE via navegador -> salva no keyring        -> Model B (1o login)
//!
//! O login replica o fluxo do Claude Code: authorize em claude.ai, redirect
//! automatico para http://localhost:<porta>/callback, scope `user:inference`.
//!
//! AVISO: o endpoint `/api/oauth/usage` e nao-oficial / nao documentado.

use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEFAULT_USAGE_ENDPOINT: &str = "https://api.anthropic.com/api/oauth/usage";
const DEFAULT_TOKEN_URL: &str = "https://console.anthropic.com/v1/oauth/token";
const DEFAULT_AUTHORIZE_URL: &str = "https://claude.ai/oauth/authorize";
const DEFAULT_CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
// Conjunto de scopes do login normal do Claude Code (claude.ai). So `user:inference`
// loga mas da 403 no endpoint de uso; `user:profile` (e cia) liberam o acesso.
// (org:create_api_key NAO entra — e de console/API e causa "Invalid request format".)
const SCOPES: &str = "user:inference user:profile user:mcp_servers user:file_upload user:sessions:claude_code";
const SUCCESS_REDIRECT: &str = "https://platform.claude.com/oauth/code/success?app=claude-code";
const REFRESH_SKEW_MS: u64 = 5 * 60 * 1000;
const KEYRING_SERVICE: &str = "claude-usage";
const KEYRING_USER: &str = "oauth";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("nenhuma credencial: sem .credentials.json e sem token salvo (login desabilitado)")]
    NoCredentials,
    #[error("credenciais invalidas: {0}")]
    InvalidCredentials(String),
    #[error("falha no login OAuth: {0}")]
    Login(String),
    #[error("erro de keyring: {0}")]
    Keyring(#[from] keyring::Error),
    #[error("erro de IO: {0}")]
    Io(#[from] std::io::Error),
    #[error("erro de JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("erro HTTP: {0}")]
    Http(#[from] reqwest::Error),
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Window {
    pub utilization: Option<f64>,
    pub resets_at: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Usage {
    pub five_hour: Option<Window>,
    pub seven_day: Option<Window>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub subscription: Option<String>,
    /// De onde veio a credencial: "claude-code" ou "keyring".
    pub source: String,
    pub usage: Usage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: String,
    expires_at: u64,
    #[serde(default)]
    subscription: Option<String>,
}

enum Source {
    ClaudeCode,
    Keyring,
}
impl Source {
    fn label(&self) -> &'static str {
        match self {
            Source::ClaudeCode => "claude-code",
            Source::Keyring => "keyring",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub usage_endpoint: String,
    pub token_url: String,
    pub authorize_url: String,
    pub client_id: String,
    pub config_dir: PathBuf,
    /// Se true e nao houver credencial, dispara o login OAuth via navegador.
    pub allow_login: bool,
}

impl Default for Config {
    fn default() -> Self {
        let config_dir = std::env::var_os("CLAUDE_CONFIG_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".claude"));
        Config {
            usage_endpoint: env_or("CLAUDE_USAGE_ENDPOINT", DEFAULT_USAGE_ENDPOINT),
            token_url: env_or("CLAUDE_TOKEN_URL", DEFAULT_TOKEN_URL),
            authorize_url: env_or("CLAUDE_AUTHORIZE_URL", DEFAULT_AUTHORIZE_URL),
            client_id: env_or("CLAUDE_OAUTH_CLIENT_ID", DEFAULT_CLIENT_ID),
            config_dir,
            allow_login: true,
        }
    }
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}
fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}
fn b64url(b: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}
fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
fn urldecode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                Ok(v) => {
                    out.push(v);
                    i += 3;
                }
                Err(_) => {
                    out.push(b[i]);
                    i += 1;
                }
            },
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ----------------------------------------------------------------------------
// Provedor 1: .credentials.json do Claude Code
// ----------------------------------------------------------------------------
fn cred_path(cfg: &Config) -> PathBuf {
    cfg.config_dir.join(".credentials.json")
}

fn load_from_file(cfg: &Config) -> Result<Option<Tokens>> {
    let path = cred_path(cfg);
    if !path.exists() {
        return Ok(None);
    }
    let doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    let o = &doc["claudeAiOauth"];
    let access = match o["accessToken"].as_str() {
        Some(s) => s.to_string(),
        None => return Ok(None),
    };
    Ok(Some(Tokens {
        access_token: access,
        refresh_token: o["refreshToken"].as_str().unwrap_or_default().to_string(),
        expires_at: o["expiresAt"].as_u64().unwrap_or(0),
        subscription: o["subscriptionType"].as_str().map(|s| s.to_string()),
    }))
}

fn save_to_file(cfg: &Config, t: &Tokens) -> Result<()> {
    let path = cred_path(cfg);
    let mut doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    let o = doc["claudeAiOauth"]
        .as_object_mut()
        .ok_or_else(|| Error::InvalidCredentials("claudeAiOauth nao e objeto".into()))?;
    o.insert("accessToken".into(), t.access_token.clone().into());
    o.insert("refreshToken".into(), t.refresh_token.clone().into());
    o.insert("expiresAt".into(), t.expires_at.into());
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&doc)?)?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

// ----------------------------------------------------------------------------
// Provedor 2: keyring do SO (token proprio)
// ----------------------------------------------------------------------------
fn keyring_entry() -> Result<keyring::Entry> {
    Ok(keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)?)
}
fn load_from_keyring() -> Result<Option<Tokens>> {
    match keyring_entry()?.get_password() {
        Ok(json) => Ok(Some(serde_json::from_str(&json)?)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(Error::Keyring(e)),
    }
}
fn save_to_keyring(t: &Tokens) -> Result<()> {
    keyring_entry()?.set_password(&serde_json::to_string(t)?)?;
    Ok(())
}

// ----------------------------------------------------------------------------
// Provedor 3: login OAuth PKCE (fluxo localhost automatico, igual ao Claude Code)
// ----------------------------------------------------------------------------
fn login_browser(cfg: &Config) -> Result<Tokens> {
    // PKCE
    let mut vb = [0u8; 32];
    getrandom::getrandom(&mut vb).map_err(|e| Error::Login(format!("rng: {e}")))?;
    let verifier = b64url(&vb);
    let challenge = b64url(&Sha256::digest(verifier.as_bytes()));
    // state de 32 bytes (43 chars b64url) — igual ao Claude Code; valores mais
    // curtos foram rejeitados pela Anthropic com "Invalid request format".
    let mut sb = [0u8; 32];
    getrandom::getrandom(&mut sb).map_err(|e| Error::Login(format!("rng: {e}")))?;
    let state = b64url(&sb);

    // porta efemera no loopback (como o Claude Code)
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| Error::Login(format!("nao consegui abrir porta local: {e}")))?;
    let port = listener.local_addr()?.port();
    let redirect = format!("http://localhost:{port}/callback");

    let auth_url = format!(
        "{}?code=true&client_id={}&response_type=code&redirect_uri={}&scope={}&code_challenge={}&code_challenge_method=S256&state={}",
        cfg.authorize_url, urlencode(&cfg.client_id), urlencode(&redirect), urlencode(SCOPES), challenge, state,
    );

    eprintln!("[login] abrindo o navegador para autenticar...");
    eprintln!("[login] se nao abrir, acesse:\n{auth_url}\n");
    let _ = open::that(&auth_url);

    let (code, got_state) = wait_for_callback(&listener)?;
    if got_state != state {
        return Err(Error::Login("state divergente (possivel CSRF)".into()));
    }

    let body = serde_json::json!({
        "grant_type": "authorization_code",
        "code": code,
        "state": state,
        "client_id": cfg.client_id,
        "redirect_uri": redirect,
        "code_verifier": verifier,
    });
    let resp: serde_json::Value = reqwest::blocking::Client::new()
        .post(&cfg.token_url)
        .json(&body)
        .send()?
        .error_for_status()?
        .json()?;

    Ok(Tokens {
        access_token: resp["access_token"].as_str().unwrap_or_default().to_string(),
        refresh_token: resp["refresh_token"].as_str().unwrap_or_default().to_string(),
        expires_at: now_ms() + resp["expires_in"].as_u64().unwrap_or(0) * 1000,
        subscription: None,
    })
}

/// Aceita a redirecao do navegador e extrai (code, state) da query.
fn wait_for_callback(listener: &TcpListener) -> Result<(String, String)> {
    let (mut stream, _) = listener
        .accept()
        .map_err(|e| Error::Login(format!("callback nao chegou: {e}")))?;
    stream.set_read_timeout(Some(Duration::from_secs(180))).ok();

    let mut buf = [0u8; 8192];
    let n = stream.read(&mut buf).unwrap_or(0);
    let req = String::from_utf8_lossy(&buf[..n]);
    let first = req.lines().next().unwrap_or("");
    let path = first.split_whitespace().nth(1).unwrap_or("");
    let query = path.split_once('?').map(|x| x.1).unwrap_or("");

    let mut code = None;
    let mut state = None;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            match k {
                "code" => code = Some(urldecode(v)),
                "state" => state = Some(urldecode(v)),
                _ => {}
            }
        }
    }

    // redireciona o navegador para a pagina de sucesso oficial
    let _ = write!(
        stream,
        "HTTP/1.1 302 Found\r\nLocation: {SUCCESS_REDIRECT}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );

    match (code, state) {
        (Some(c), Some(s)) => Ok((c, s)),
        _ => Err(Error::Login("callback sem code/state".into())),
    }
}

// ----------------------------------------------------------------------------
// Resolucao + refresh + fetch
// ----------------------------------------------------------------------------
fn resolve(cfg: &Config) -> Result<(Tokens, Source)> {
    if let Some(t) = load_from_file(cfg)? {
        return Ok((t, Source::ClaudeCode));
    }
    if let Some(t) = load_from_keyring()? {
        return Ok((t, Source::Keyring));
    }
    if cfg.allow_login {
        let t = login_browser(cfg)?;
        save_to_keyring(&t)?;
        return Ok((t, Source::Keyring));
    }
    Err(Error::NoCredentials)
}

fn refresh(cfg: &Config, t: &Tokens) -> Result<Tokens> {
    let body = serde_json::json!({
        "grant_type": "refresh_token",
        "refresh_token": t.refresh_token,
        "client_id": cfg.client_id,
    });
    let resp: serde_json::Value = reqwest::blocking::Client::new()
        .post(&cfg.token_url)
        .json(&body)
        .send()?
        .error_for_status()?
        .json()?;
    Ok(Tokens {
        access_token: resp["access_token"].as_str().unwrap_or(&t.access_token).to_string(),
        refresh_token: resp["refresh_token"].as_str().unwrap_or(&t.refresh_token).to_string(),
        expires_at: resp["expires_in"].as_u64().map(|s| now_ms() + s * 1000).unwrap_or(t.expires_at),
        subscription: t.subscription.clone(),
    })
}

fn persist(cfg: &Config, t: &Tokens, source: &Source) -> Result<()> {
    match source {
        Source::ClaudeCode => save_to_file(cfg, t),
        Source::Keyring => save_to_keyring(t),
    }
}

/// Consulta o endpoint de uso com um token ja valido.
pub fn fetch_usage(cfg: &Config, token: &str) -> Result<Usage> {
    let usage = reqwest::blocking::Client::new()
        .get(&cfg.usage_endpoint)
        .bearer_auth(token)
        .header("anthropic-beta", "oauth-2025-04-20")
        .header("anthropic-version", "2023-06-01")
        .header("User-Agent", "claude-usage-core/0.1")
        .send()?
        .error_for_status()?
        .json::<Usage>()?;
    Ok(usage)
}

/// API principal. Resolve a credencial (file -> keyring -> login), renova se
/// necessario e consulta o uso.
pub fn get_usage_with(cfg: &Config, force_refresh: bool) -> Result<Report> {
    let (mut tokens, source) = resolve(cfg)?;
    if force_refresh || tokens.expires_at.saturating_sub(REFRESH_SKEW_MS) < now_ms() {
        if !tokens.refresh_token.is_empty() {
            tokens = refresh(cfg, &tokens)?;
            persist(cfg, &tokens, &source)?;
        }
    }
    let usage = fetch_usage(cfg, &tokens.access_token)?;
    Ok(Report {
        subscription: tokens.subscription,
        source: source.label().to_string(),
        usage,
    })
}

/// Atalho com a configuracao padrao.
pub fn get_usage() -> Result<Report> {
    get_usage_with(&Config::default(), false)
}

/// True se ja existe credencial (Claude Code ou keyring) — sem disparar login.
pub fn has_credentials(cfg: &Config) -> bool {
    matches!(load_from_file(cfg), Ok(Some(_))) || matches!(load_from_keyring(), Ok(Some(_)))
}

/// Forca o login OAuth via navegador e salva no keyring (ignora credenciais
/// existentes). Bloqueante ate o callback chegar.
pub fn force_login(cfg: &Config) -> Result<()> {
    let t = login_browser(cfg)?;
    save_to_keyring(&t)
}
