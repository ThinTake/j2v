//! Browser dashboard login via the external OIDC provider (BFF pattern).
//!
//! The browser never sees access/refresh tokens. After a standard
//! authorization-code + PKCE flow, the server mints its own short-lived,
//! HMAC-signed session JWT stored in an `HttpOnly` cookie. Mutations made
//! with the session cookie require a double-submit CSRF token.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response},
    Json,
};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::RwLock;
use tracing::warn;
use uuid::Uuid;

use crate::oidc::{AudClaim, OidcValidator};

pub const SESSION_COOKIE: &str = "j2v_session";
pub const OAUTH_STATE_COOKIE: &str = "j2v_oauth_state";
pub const CSRF_HEADER: &str = "x-csrf-token";

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct DashboardAuthConfig {
    pub enabled: bool,
    pub client_id: String,
    pub client_secret: Option<String>,
    pub redirect_uri: String,
    /// `client_secret_basic` (default) or `client_secret_post`.
    pub token_auth_method: String,
    pub allowed_groups: Vec<String>,
    pub admin_groups: Vec<String>,
    pub session_ttl: Duration,
    pub secure_cookies: bool,
}

impl DashboardAuthConfig {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            client_id: String::new(),
            client_secret: None,
            redirect_uri: String::new(),
            token_auth_method: "client_secret_basic".into(),
            allowed_groups: Vec::new(),
            admin_groups: Vec::new(),
            session_ttl: Duration::from_secs(8 * 3600),
            secure_cookies: true,
        }
    }

    pub fn parse_groups(list: &str) -> Vec<String> {
        list.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProviderMetadata {
    #[serde(default)]
    pub authorization_endpoint: Option<String>,
    #[serde(default)]
    pub token_endpoint: Option<String>,
    #[serde(default)]
    pub userinfo_endpoint: Option<String>,
    #[serde(default)]
    pub end_session_endpoint: Option<String>,
}

// ---------------------------------------------------------------------------
// Session claims
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DashboardRole {
    Viewer,
    Admin,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionClaims {
    pub sub: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub preferred_username: Option<String>,
    #[serde(default)]
    pub groups: Vec<String>,
    pub role: DashboardRole,
    pub csrf: String,
    pub exp: usize,
    pub iat: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StateClaims {
    state: String,
    nonce: String,
    verifier: String,
    exp: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct IdTokenClaims {
    sub: String,
    iss: String,
    aud: AudClaim,
    exp: usize,
    #[serde(default)]
    nonce: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub preferred_username: Option<String>,
    #[serde(default)]
    pub groups: Option<Vec<String>>,
    #[serde(default)]
    pub picture: Option<String>,
}

// ---------------------------------------------------------------------------
// Manager
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct SessionManager {
    config: DashboardAuthConfig,
    encoding_key: Arc<EncodingKey>,
    decoding_key: Arc<DecodingKey>,
    metadata: Arc<RwLock<Option<ProviderMetadata>>>,
    http: reqwest::Client,
    issuer: String,
    clock_skew_secs: u64,
}

impl SessionManager {
    pub fn new(
        config: DashboardAuthConfig,
        session_secret: &[u8],
        http: reqwest::Client,
        issuer: String,
        clock_skew: Duration,
    ) -> Self {
        Self {
            config,
            encoding_key: Arc::new(EncodingKey::from_secret(session_secret)),
            decoding_key: Arc::new(DecodingKey::from_secret(session_secret)),
            metadata: Arc::new(RwLock::new(None)),
            http,
            issuer,
            clock_skew_secs: clock_skew.as_secs(),
        }
    }

    pub fn config(&self) -> &DashboardAuthConfig {
        &self.config
    }

    pub fn with_cookie_security(mut self, secure: bool) -> Self {
        self.config.secure_cookies = secure;
        self
    }

    pub async fn discover(&self) {
        if !self.config.enabled {
            return;
        }
        let url = format!("{}/.well-known/openid-configuration", self.issuer);
        match self.http.get(&url).timeout(Duration::from_secs(10)).send().await {
            Ok(resp) => {
                if let Ok(meta) = resp.json::<ProviderMetadata>().await {
                    *self.metadata.write().await = Some(meta);
                }
            }
            Err(e) => {
                warn!(error = %e, "dashboard OIDC discovery failed; /auth/login will return 503 until the IdP is reachable");
            }
        }
    }

    async fn provider_metadata(&self) -> Option<ProviderMetadata> {
        if self.metadata.read().await.is_some() {
            return self.metadata.read().await.clone();
        }
        // Lazy retry on first use.
        self.discover().await;
        self.metadata.read().await.clone()
    }

    fn now_secs() -> usize {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as usize)
            .unwrap_or(0)
    }

    fn pkce_challenge(verifier: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(verifier.as_bytes());
        URL_SAFE_NO_PAD.encode(hasher.finalize())
    }

    fn random_token() -> String {
        URL_SAFE_NO_PAD.encode(
            Uuid::new_v4()
                .as_bytes()
                .iter()
                .chain(Uuid::new_v4().as_bytes().iter())
                .copied()
                .collect::<Vec<u8>>(),
        )
    }

    fn sign_state(&self, claims: &StateClaims) -> String {
        encode(&Header::new(Algorithm::HS256), claims, &self.encoding_key)
            .unwrap_or_default()
    }

    fn verify_state(&self, token: &str) -> Option<StateClaims> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.validate_exp = true;
        validation.set_required_spec_claims(&["exp"]);
        validation.leeway = self.clock_skew_secs;
        decode::<StateClaims>(token, &self.decoding_key, &validation)
            .ok()
            .map(|d| d.claims)
    }

    pub fn issue_session(
        &self,
        sub: String,
        email: Option<String>,
        name: Option<String>,
        preferred_username: Option<String>,
        groups: Vec<String>,
    ) -> Option<(String, String)> {
        let role = if self.config.admin_groups.is_empty() {
            // No admin groups configured: every allowed user is admin
            // (single-team default must be explicit, see routes).
            DashboardRole::Admin
        } else if groups
            .iter()
            .any(|g| self.config.admin_groups.iter().any(|a| a == g))
        {
            DashboardRole::Admin
        } else {
            DashboardRole::Viewer
        };
        let now = Self::now_secs();
        let csrf = Self::random_token();
        let claims = SessionClaims {
            sub,
            email,
            name,
            preferred_username,
            groups,
            role,
            csrf: csrf.clone(),
            exp: now + self.config.session_ttl.as_secs() as usize,
            iat: now,
        };
        let token = encode(&Header::new(Algorithm::HS256), &claims, &self.encoding_key).ok()?;
        Some((token, csrf))
    }

    pub fn validate_session(&self, token: &str) -> Option<SessionClaims> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.validate_exp = true;
        validation.set_required_spec_claims(&["exp"]);
        validation.leeway = self.clock_skew_secs;
        decode::<SessionClaims>(token, &self.decoding_key, &validation)
            .ok()
            .map(|d| d.claims)
    }

    fn session_cookie_value(&self, token: &str) -> String {
        let mut c = format!("{}={}; Path=/; HttpOnly; SameSite=Lax", SESSION_COOKIE, token);
        if self.config.secure_cookies {
            c.push_str("; Secure");
        }
        let max_age = self.config.session_ttl.as_secs();
        c.push_str(&format!("; Max-Age={}", max_age));
        c
    }

    fn clear_cookie_value(name: &str, secure: bool) -> String {
        let mut c = format!("{}=deleted; Path=/; HttpOnly; SameSite=Lax; Max-Age=0", name);
        if secure {
            c.push_str("; Secure");
        }
        c
    }

    // -- cookie helpers ----------------------------------------------------

    pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
        let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
        for part in cookie_header.split(';') {
            let part = part.trim();
            if let Some((k, v)) = part.split_once('=') {
                if k.trim() == name {
                    return Some(v.trim().to_string());
                }
            }
        }
        None
    }

    pub fn session_from_headers(&self, headers: &HeaderMap) -> Option<SessionClaims> {
        let token = Self::cookie_value(headers, SESSION_COOKIE)?;
        self.validate_session(&token)
    }

    /// CSRF check for cookie-authenticated mutations. Bearer/API-key
    /// requests skip this (no ambient credentials).
    pub fn check_csrf(&self, headers: &HeaderMap, session: &SessionClaims) -> bool {
        match headers
            .get(CSRF_HEADER)
            .and_then(|v| v.to_str().ok())
        {
            Some(token) => !token.is_empty() && token == session.csrf,
            None => false,
        }
    }

    // -- OIDC flow ----------------------------------------------------------

    pub async fn login_url(&self) -> Result<(String, String), String> {
        let meta = self.provider_metadata().await.ok_or_else(|| {
            "identity provider is unreachable; try again later".to_string()
        })?;
        let auth_endpoint = meta.authorization_endpoint.ok_or_else(|| {
            "identity provider has no authorization endpoint".to_string()
        })?;

        let state = Self::random_token();
        let nonce = Self::random_token();
        let verifier = format!("{}{}", Self::random_token(), Self::random_token());
        let challenge = Self::pkce_challenge(&verifier);
        let now = Self::now_secs();
        let state_jwt = self.sign_state(&StateClaims {
            state: state.clone(),
            nonce: nonce.clone(),
            verifier,
            exp: now + 300,
        });

        let url = format!(
            "{}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&nonce={}&code_challenge={}&code_challenge_method=S256",
            auth_endpoint,
            url_encode(&self.config.client_id),
            url_encode(&self.config.redirect_uri),
            url_encode("openid profile email groups"),
            url_encode(&state),
            url_encode(&nonce),
            url_encode(&challenge),
        );
        Ok((url, state_jwt))
    }

    pub async fn handle_callback(
        &self,
        oidc: &OidcValidator,
        code: &str,
        returned_state: &str,
        state_cookie: Option<&str>,
    ) -> Result<(SessionClaims, String), (StatusCode, String)> {
        let state_claims = state_cookie
            .and_then(|c| self.verify_state(c))
            .ok_or((StatusCode::BAD_REQUEST, "login session expired; please sign in again".into()))?;
        if state_claims.state != returned_state {
            return Err((StatusCode::BAD_REQUEST, "state mismatch; possible CSRF".into()));
        }

        let meta = self.provider_metadata().await.ok_or((
            StatusCode::SERVICE_UNAVAILABLE,
            "identity provider is unreachable".into(),
        ))?;
        let token_endpoint = meta.token_endpoint.ok_or((
            StatusCode::SERVICE_UNAVAILABLE,
            "identity provider has no token endpoint".into(),
        ))?;

        // Exchange code for tokens.
        let mut form: HashMap<&str, &str> = HashMap::new();
        form.insert("grant_type", "authorization_code");
        form.insert("code", code);
        form.insert("redirect_uri", &self.config.redirect_uri);
        form.insert("client_id", &self.config.client_id);
        form.insert("code_verifier", &state_claims.verifier);

        let mut req = self.http.post(&token_endpoint).form(&form);
        if self.config.token_auth_method == "client_secret_post" {
            if let Some(secret) = self.config.client_secret.as_deref() {
                req = req.query(&[("client_secret", secret)]);
            }
        } else if let Some(secret) = self.config.client_secret.as_deref() {
            req = req.basic_auth(&self.config.client_id, Some(secret));
        }
        let resp = req.timeout(Duration::from_secs(15)).send().await.map_err(|e| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                format!("token exchange failed: {}", e),
            )
        })?;
        if !resp.status().is_success() {
            return Err((
                StatusCode::BAD_GATEWAY,
                "identity provider rejected the login".into(),
            ));
        }
        let body: serde_json::Value = resp.json().await.map_err(|_| {
            (
                StatusCode::BAD_GATEWAY,
                "invalid token response from identity provider".into(),
            )
        })?;
        let id_token = body
            .get("id_token")
            .and_then(|v| v.as_str())
            .ok_or((StatusCode::BAD_GATEWAY, "no id_token in token response".into()))?;
        let access_token = body
            .get("access_token")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        // Validate the ID token: signature via provider JWKS, iss, aud ==
        // dashboard client, exp, and the nonce we sent.
        let id_claims = self.validate_id_token(oidc, id_token, &state_claims.nonce).await?;

        // Prefer userinfo for email/groups when available.
        let mut email = id_claims.email.clone();
        let mut name = id_claims.name.clone();
        let mut username = id_claims.preferred_username.clone();
        let mut groups = id_claims.groups.clone().unwrap_or_default();
        if let (Some(userinfo), Some(at)) = (meta.userinfo_endpoint, access_token) {
            if let Ok(info) = self
                .http
                .get(&userinfo)
                .bearer_auth(&at)
                .timeout(Duration::from_secs(10))
                .send()
                .await
            {
                if let Ok(info_json) = info.json::<serde_json::Value>().await {
                    if email.is_none() {
                        email = info_json
                            .get("email")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                    }
                    if name.is_none() {
                        name = info_json
                            .get("name")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                    }
                    if username.is_none() {
                        username = info_json
                            .get("preferred_username")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                    }
                    if groups.is_empty() {
                        if let Some(arr) = info_json.get("groups").and_then(|v| v.as_array()) {
                            groups = arr
                                .iter()
                                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                                .collect();
                        }
                    }
                }
            }
        }

        // Group gate.
        if !self.config.allowed_groups.is_empty()
            && !groups
                .iter()
                .any(|g| self.config.allowed_groups.iter().any(|a| a == g))
        {
            return Err((
                StatusCode::FORBIDDEN,
                "your account is not a member of an allowed group".into(),
            ));
        }

        let (token, _) = self
            .issue_session(
                id_claims.sub.clone(),
                email,
                name,
                username,
                groups,
            )
            .ok_or((
                StatusCode::INTERNAL_SERVER_ERROR,
                "failed to create session".into(),
            ))?;
        let session = self.validate_session(&token).expect("fresh session");
        Ok((session, token))
    }

    async fn validate_id_token(
        &self,
        oidc: &OidcValidator,
        id_token: &str,
        expected_nonce: &str,
    ) -> Result<IdTokenClaims, (StatusCode, String)> {
        let map_err = |m: &str| (StatusCode::UNAUTHORIZED, m.to_string());
        let header = jsonwebtoken::decode_header(id_token)
            .map_err(|_| map_err("malformed id_token"))?;
        if !oidc.config().allowed_algs.contains(&header.alg) {
            return Err(map_err("id_token uses a disallowed signing algorithm"));
        }
        let (key, _) = oidc.decoding_key_for(header.kid.as_deref()).await.map_err(|e| {
            if e.is_unavailable() {
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "identity provider is unreachable".to_string(),
                )
            } else {
                map_err("id_token signature verification failed")
            }
        })?;
        let mut validation = Validation::new(header.alg);
        validation.set_audience(&[self.config.client_id.as_str()]);
        validation.set_issuer(&[oidc.config().issuer.as_str()]);
        validation.leeway = self.clock_skew_secs;
        validation.validate_exp = true;
        let claims = decode::<IdTokenClaims>(id_token, &key, &validation)
            .map_err(|_| map_err("invalid id_token"))?
            .claims;
        if claims.sub.trim().is_empty() {
            return Err(map_err("id_token has no subject"));
        }
        match &claims.nonce {
            Some(n) if n == expected_nonce => {}
            _ => return Err(map_err("id_token nonce mismatch")),
        }
        Ok(claims)
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// HTTP handlers
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

#[derive(Clone)]
pub struct SessionState {
    pub sessions: SessionManager,
    pub oidc: Option<OidcValidator>,
    pub base_url: String,
    pub api_key_login_enabled: bool,
    pub api_key: Option<String>,
}

pub async fn login_handler(State(state): State<SessionState>) -> Response {
    if !state.sessions.config().enabled {
        return (
            StatusCode::NOT_FOUND,
            "dashboard login is not configured on this server",
        )
            .into_response();
    }
    match state.sessions.login_url().await {
        Ok((url, state_jwt)) => {
            let mut resp = Redirect::to(&url).into_response();
            let cookie = format!(
                "{}={}; Path=/auth; HttpOnly; SameSite=Lax; Max-Age=300{}",
                OAUTH_STATE_COOKIE,
                state_jwt,
                if state.sessions.config().secure_cookies {
                    "; Secure"
                } else {
                    ""
                }
            );
            if let Ok(hv) = header::HeaderValue::from_str(&cookie) {
                resp.headers_mut().append(header::SET_COOKIE, hv);
            }
            resp
        }
        Err(e) => (StatusCode::SERVICE_UNAVAILABLE, e).into_response(),
    }
}

pub async fn callback_handler(
    State(state): State<SessionState>,
    headers: HeaderMap,
    Query(q): Query<CallbackQuery>,
) -> Response {
    if let Some(err) = q.error {
        let desc = q.error_description.unwrap_or_default();
        return (
            StatusCode::UNAUTHORIZED,
            format!("login failed ({}: {})", err, desc),
        )
            .into_response();
    }
    let (code, returned_state) = match (q.code, q.state) {
        (Some(c), Some(s)) => (c, s),
        _ => {
            return (StatusCode::BAD_REQUEST, "missing code or state".to_string())
                .into_response()
        }
    };
    let oidc = match state.oidc {
        Some(ref v) => v.clone(),
        None => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                "OIDC validation is not configured".to_string(),
            )
                .into_response()
        }
    };
    let state_cookie = SessionManager::cookie_value(&headers, OAUTH_STATE_COOKIE);
    match state
        .sessions
        .handle_callback(&oidc, &code, &returned_state, state_cookie.as_deref())
        .await
    {
        Ok((session, token)) => {
            let mut resp = Redirect::to("/ui").into_response();
            if let Ok(hv) = header::HeaderValue::from_str(
                &state.sessions.session_cookie_value(&token),
            ) {
                resp.headers_mut().append(header::SET_COOKIE, hv);
            }
            if let Ok(hv) = header::HeaderValue::from_str(
                &SessionManager::clear_cookie_value(
                    OAUTH_STATE_COOKIE,
                    state.sessions.config().secure_cookies,
                ),
            ) {
                resp.headers_mut().append(header::SET_COOKIE, hv);
            }
            // Expose the CSRF token to JS via a readable (non-HttpOnly)
            // cookie; the authoritative copy lives in the signed session.
            let csrf_cookie = format!(
                "j2v_csrf={}; Path=/; SameSite=Lax; Max-Age={}{}",
                session.csrf,
                state.sessions.config().session_ttl.as_secs(),
                if state.sessions.config().secure_cookies {
                    "; Secure"
                } else {
                    ""
                }
            );
            if let Ok(hv) = header::HeaderValue::from_str(&csrf_cookie) {
                resp.headers_mut().append(header::SET_COOKIE, hv);
            }
            resp
        }
        Err((status, msg)) => (status, msg).into_response(),
    }
}

pub async fn logout_handler(State(state): State<SessionState>) -> Response {
    let end_session = state
        .sessions
        .metadata
        .read()
        .await
        .clone()
        .and_then(|m| m.end_session_endpoint);
    let mut resp = if let Some(url) = end_session {
        Redirect::to(&url).into_response()
    } else {
        Redirect::to("/auth/login").into_response()
    };
    for name in [SESSION_COOKIE, OAUTH_STATE_COOKIE, "j2v_csrf"] {
        if let Ok(hv) = header::HeaderValue::from_str(
            &SessionManager::clear_cookie_value(name, state.sessions.config().secure_cookies),
        ) {
            resp.headers_mut().append(header::SET_COOKIE, hv);
        }
    }
    resp
}

pub async fn me_handler(
    State(state): State<SessionState>,
    headers: HeaderMap,
) -> Response {
    match state.sessions.session_from_headers(&headers) {
        Some(s) => Json(serde_json::json!({
            "sub": s.sub,
            "email": s.email,
            "name": s.name,
            "preferredUsername": s.preferred_username,
            "groups": s.groups,
            "role": match s.role { DashboardRole::Admin => "admin", DashboardRole::Viewer => "viewer" },
            "csrf": s.csrf,
        }))
        .into_response(),
        None => (StatusCode::UNAUTHORIZED, Json(serde_json::json!({
            "error": "unauthorized",
            "loginUrl": "/auth/login",
        })))
        .into_response(),
    }
}

#[derive(Debug, Deserialize)]
pub struct ApiKeyLoginRequest {
    pub api_key: Option<String>,
}

pub async fn api_key_login_handler(
    State(state): State<SessionState>,
    Json(body): Json<ApiKeyLoginRequest>,
) -> Response {
    if !state.api_key_login_enabled {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "API key login is disabled" })),
        )
            .into_response();
    }
    let expected = match state.api_key {
        Some(ref k) => k.clone(),
        None => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({ "error": "no API key configured" })),
            )
                .into_response()
        }
    };
    let provided = body.api_key.unwrap_or_default();
    if !crate::auth::constant_time_eq(&expected, &provided) {
        // Generic delay + message to avoid user enumeration timing.
        tokio::time::sleep(Duration::from_millis(250)).await;
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "invalid API key" })),
        )
            .into_response();
    }
    let (token, _) = match state.sessions.issue_session(
        "api-key".into(),
        None,
        Some("API key".into()),
        Some("api-key".into()),
        state.sessions.config().admin_groups.clone(),
    ) {
        Some(v) => v,
        None => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "failed to create session" })),
            )
                .into_response()
        }
    };
    // Break-glass sessions are always admin.
    let mut resp = Json(serde_json::json!({ "success": true })).into_response();
    if let Ok(hv) =
        header::HeaderValue::from_str(&state.sessions.session_cookie_value(&token))
    {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_manager() -> SessionManager {
        let config = DashboardAuthConfig {
            enabled: true,
            client_id: "j2v-dashboard".into(),
            client_secret: Some("secret".into()),
            redirect_uri: "https://video.example.com/auth/callback".into(),
            token_auth_method: "client_secret_basic".into(),
            allowed_groups: vec!["j2v-users".into()],
            admin_groups: vec!["j2v-admins".into()],
            session_ttl: Duration::from_secs(3600),
            secure_cookies: true,
        };
        SessionManager::new(
            config,
            b"test-session-secret-that-is-long-enough-32b",
            reqwest::Client::new(),
            "https://id.example.com".into(),
            Duration::from_secs(60),
        )
    }

    #[test]
    fn test_session_round_trip_and_roles() {
        let m = test_manager();
        let (token, csrf) = m
            .issue_session(
                "user-1".into(),
                Some("u@example.com".into()),
                None,
                None,
                vec!["j2v-users".into(), "j2v-admins".into()],
            )
            .unwrap();
        let claims = m.validate_session(&token).unwrap();
        assert_eq!(claims.sub, "user-1");
        assert_eq!(claims.role, DashboardRole::Admin);
        assert_eq!(claims.csrf, csrf);

        let (viewer_token, _) = m
            .issue_session("user-2".into(), None, None, None, vec!["j2v-users".into()])
            .unwrap();
        assert_eq!(
            m.validate_session(&viewer_token).unwrap().role,
            DashboardRole::Viewer
        );
    }

    #[test]
    fn test_tampered_session_rejected() {
        let m = test_manager();
        let (token, _) = m
            .issue_session("user-1".into(), None, None, None, vec!["j2v-users".into()])
            .unwrap();
        let mut tampered = token.clone();
        tampered.push('x');
        assert!(m.validate_session(&tampered).is_none());
    }
}
