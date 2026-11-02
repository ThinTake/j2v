//! Authentication: explicit modes, strict bearer parsing, RFC-compliant
//! challenges.
//!
//! Modes (`J2V_AUTH_MODE`):
//!   - `none`    — local development only, everything public.
//!   - `api_key` — shared secret via `x-api-key` header or
//!                 `Authorization: Bearer <key>`.
//!   - `oidc`    — JWT bearer tokens from an external OIDC provider
//!                 (Pocket ID, Keycloak, ...) plus dashboard sessions.
//!   - `hybrid`  — OIDC/session where available, API key as fallback.
//!
//! MCP (`/mcp`) accepts **bearer tokens and API keys only** — never session
//! cookies (CSRF). REST (`/api/*`, `/artifacts/*`) additionally accepts the
//! dashboard session cookie with CSRF protection on mutations.

use axum::{
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use subtle::ConstantTimeEq;

use crate::oidc::{OidcError, OidcValidator};
use crate::session::{DashboardRole, SessionClaims, SessionManager};

// ---------------------------------------------------------------------------
// Mode
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AuthMode {
    #[default]
    None,
    ApiKey,
    Oidc,
    Hybrid,
}

impl AuthMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "apikey" | "api_key" | "api-key" => AuthMode::ApiKey,
            "oidc" => AuthMode::Oidc,
            "hybrid" => AuthMode::Hybrid,
            _ => AuthMode::None,
        }
    }

    pub fn allows_api_key(&self) -> bool {
        matches!(self, AuthMode::ApiKey | AuthMode::Hybrid)
    }

    pub fn allows_oidc(&self) -> bool {
        matches!(self, AuthMode::Oidc | AuthMode::Hybrid)
    }
}

// ---------------------------------------------------------------------------
// Principal
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrincipalKind {
    ApiKey,
    Bearer,
    Session,
}

#[derive(Debug, Clone)]
pub struct Principal {
    pub kind: PrincipalKind,
    #[allow(dead_code)]
    pub subject: String,
    pub scopes: Vec<String>,
    /// True for legacy-audience tokens carrying no scopes: scope
    /// requirements are lifted (identity is still verified).
    pub legacy_unscoped: bool,
    #[allow(dead_code)]
    pub email: Option<String>,
    #[allow(dead_code)]
    pub name: Option<String>,
    pub role: Option<DashboardRole>,
    #[allow(dead_code)]
    pub client_id: Option<String>,
    /// True when authenticated via the session cookie (CSRF rules apply).
    #[allow(dead_code)]
    pub via_session: bool,
}

impl Principal {
    pub fn api_key() -> Self {
        Self {
            kind: PrincipalKind::ApiKey,
            subject: "api-key".into(),
            scopes: vec!["mcp".into()],
            legacy_unscoped: false,
            email: None,
            name: Some("API key".into()),
            role: Some(DashboardRole::Admin),
            client_id: None,
            via_session: false,
        }
    }

    pub fn has_scope(&self, required: &str) -> bool {
        crate::scopes::principal_has_scope(&self.scopes, required)
    }

    /// True when this principal satisfies a scope requirement: either it
    /// holds the scope, or it is a legacy allow-listed token carrying no
    /// scopes at all (identity verified, permissions unrequestable).
    pub fn satisfies(&self, required: &str) -> bool {
        self.has_scope(required) || self.legacy_unscoped
    }

    #[allow(dead_code)]
    pub fn is_admin(&self) -> bool {
        match self.kind {
            PrincipalKind::ApiKey | PrincipalKind::Bearer => {
                self.has_scope(crate::scopes::SCOPE_ADMIN)
            }
            PrincipalKind::Session => self.role == Some(DashboardRole::Admin),
        }
    }

    #[allow(dead_code)]
    pub fn can_write(&self) -> bool {
        match self.kind {
            PrincipalKind::ApiKey | PrincipalKind::Bearer => {
                self.has_scope(crate::scopes::SCOPE_WRITE)
            }
            PrincipalKind::Session => self.role == Some(DashboardRole::Admin),
        }
    }
}

impl From<SessionClaims> for Principal {
    fn from(s: SessionClaims) -> Self {
        Self {
            kind: PrincipalKind::Session,
            subject: s.sub,
            // REST authorization for sessions is role-based, not scope-based.
            scopes: Vec::new(),
            legacy_unscoped: false,
            email: s.email,
            name: s.name.or(s.preferred_username),
            role: Some(s.role),
            client_id: None,
            via_session: true,
        }
    }
}

// ---------------------------------------------------------------------------
// Errors → HTTP responses
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum AuthError {
    Missing,
    InvalidToken(String),
    InsufficientScope { required: Vec<String> },
    ProviderUnavailable(String),
    Forbidden(String),
}

impl std::fmt::Display for AuthError {
    // Safe to log: variants carry reason strings, never token material.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthError::Missing => write!(f, "missing credentials"),
            AuthError::InvalidToken(reason) => write!(f, "invalid token: {}", reason),
            AuthError::InsufficientScope { required } => {
                write!(f, "insufficient scope, requires: {}", required.join(" "))
            }
            AuthError::ProviderUnavailable(reason) => {
                write!(f, "identity provider unavailable: {}", reason)
            }
            AuthError::Forbidden(reason) => write!(f, "forbidden: {}", reason),
        }
    }
}

impl AuthError {
    /// 401 challenge for missing/invalid tokens (RFC 9728 §5.1).
    pub fn into_401(self, resource_metadata_url: &str, scope_hint: &str) -> Response {
        let (error, description) = match &self {
            AuthError::Missing => ("invalid_token", "authentication required"),
            AuthError::InvalidToken(d) => ("invalid_token", d.as_str()),
            AuthError::InsufficientScope { .. } => ("insufficient_scope", "scope upgrade required"),
            AuthError::ProviderUnavailable(d) => ("temporarily_unavailable", d.as_str()),
            AuthError::Forbidden(d) => ("forbidden", d.as_str()),
        };
        let status = match &self {
            AuthError::ProviderUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            AuthError::Forbidden(_) | AuthError::InsufficientScope { .. } => {
                StatusCode::FORBIDDEN
            }
            _ => StatusCode::UNAUTHORIZED,
        };
        let scope_part = match &self {
            AuthError::InsufficientScope { required } if !required.is_empty() => {
                format!(", scope=\"{}\"", required.join(" "))
            }
            _ if !scope_hint.is_empty() => format!(", scope=\"{}\"", scope_hint),
            _ => String::new(),
        };
        let mut res = (
            status,
            Json(json!({
                "error": error,
                "errorDescription": description,
                "message": "Authentication required. Provide an OAuth 2.0 Bearer token via 'Authorization: Bearer <TOKEN>'.",
            })),
        )
            .into_response();
        if let Ok(hv) = header::HeaderValue::from_str(&format!(
            "Bearer resource_metadata=\"{rm}\", error=\"{e}\", error_description=\"{d}\"{s}",
            rm = resource_metadata_url,
            e = error,
            d = description,
            s = scope_part
        )) {
            res.headers_mut().insert(header::WWW_AUTHENTICATE, hv);
        }
        // Tokens and challenges must not be cached.
        res.headers_mut().insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("no-store"),
        );
        res
    }
}

// ---------------------------------------------------------------------------
// Constant-time comparison
// ---------------------------------------------------------------------------

pub fn constant_time_eq(expected: &str, provided: &str) -> bool {
    if expected.is_empty() || provided.is_empty() {
        return false;
    }
    let a = expected.as_bytes();
    let b = provided.as_bytes();
    if a.len() != b.len() {
        // Still compare up to the shorter length to avoid early-exit timing,
        // then fail on length mismatch.
        let n = a.len().min(b.len()).max(1);
        let mut acc = 0u8;
        for i in 0..n {
            acc |= a[i % a.len()] ^ b[i % b.len()];
        }
        let _ = acc;
        return false;
    }
    a.ct_eq(b).unwrap_u8() == 1
}

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
pub struct AuthConfig {
    pub mode: AuthMode,
    pub api_key: Option<String>,
    pub oidc: Option<OidcValidator>,
    pub sessions: Option<SessionManager>,
    /// Canonical public base URL, e.g. `https://video.example.com`.
    pub base_url: Option<String>,
}

impl AuthConfig {
    pub fn new(api_key: Option<String>) -> Self {
        let key = api_key.and_then(|k| {
            let t = k.trim().to_string();
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        });
        let mode = if key.is_some() {
            AuthMode::ApiKey
        } else {
            AuthMode::None
        };
        Self {
            mode,
            api_key: key,
            oidc: None,
            sessions: None,
            base_url: None,
        }
    }

    pub fn is_required(&self) -> bool {
        !matches!(self.mode, AuthMode::None)
    }

    pub fn is_valid_key(&self, key: &str) -> bool {
        match self.api_key.as_deref() {
            Some(expected) => constant_time_eq(expected, key.trim()),
            None => false,
        }
    }

    pub fn scope_hint(&self) -> String {
        self.oidc
            .as_ref()
            .map(|v| v.config().scope_hint.clone())
            .unwrap_or_else(|| "mcp".to_string())
    }

    /// Canonical RFC 9728 resource-metadata URL for challenges.
    pub fn resource_metadata_url(&self, headers: &HeaderMap) -> String {
        let base = self
            .base_url
            .clone()
            .unwrap_or_else(|| fallback_base_from_headers(headers));
        format!("{}/.well-known/oauth-protected-resource", base)
    }

    /// Extract a bearer token with strict scheme parsing. Returns
    /// `None` when no Authorization header is present.
    fn extract_bearer(headers: &HeaderMap) -> Option<Option<String>> {
        let raw = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())?;
        if raw.len() < 8 || !raw.as_bytes()[..7].eq_ignore_ascii_case(b"bearer ") {
            return Some(None);
        }
        let token = raw[7..].trim();
        if token.is_empty() || token.chars().any(|c| c.is_whitespace()) {
            return Some(None);
        }
        Some(Some(token.to_string()))
    }

    fn check_api_key(&self, token: &str) -> bool {
        match self.api_key.as_deref() {
            Some(expected) => constant_time_eq(expected, token.trim()),
            None => false,
        }
    }

    /// Authenticate for `/mcp`: bearer JWT or API key. Never sessions.
    pub async fn authenticate_mcp(&self, headers: &HeaderMap) -> Result<Principal, AuthError> {
        if matches!(self.mode, AuthMode::None) {
            return Ok(Principal::api_key());
        }
        let token = match Self::extract_bearer(headers) {
            Some(Some(t)) => t,
            _ => return Err(AuthError::Missing),
        };
        // API key via Authorization header (break-glass / local CLI).
        if self.mode.allows_api_key() && self.check_api_key(&token) {
            return Ok(Principal::api_key());
        }
        // OIDC bearer JWT.
        if self.mode.allows_oidc() {
            if let Some(ref oidc) = self.oidc {
                match oidc.validate(&token).await {
                    Ok(p) => {
                        return Ok(Principal {
                            kind: PrincipalKind::Bearer,
                            subject: p.subject,
                            scopes: p.scopes,
                            legacy_unscoped: p.legacy_unscoped,
                            email: p.email,
                            name: p.name.or(p.preferred_username),
                            role: None,
                            client_id: p.client_id,
                            via_session: false,
                        })
                    }
                    Err(OidcError::ProviderUnavailable(msg)) => {
                        return Err(AuthError::ProviderUnavailable(msg))
                    }
                    Err(OidcError::InvalidToken(_)) => {
                        // Fall through to a generic invalid-token error so we
                        // don't leak which check failed.
                    }
                }
            }
        }
        Err(AuthError::InvalidToken("invalid bearer token".into()))
    }

    /// Authenticate for REST: session cookie, bearer JWT, or API key.
    /// Returns the principal and whether CSRF enforcement applies.
    pub async fn authenticate_api(
        &self,
        headers: &HeaderMap,
    ) -> Result<(Principal, Option<SessionClaims>), AuthError> {
        if matches!(self.mode, AuthMode::None) {
            return Ok((Principal::api_key(), None));
        }
        // 1. Dashboard session cookie.
        if let Some(ref sessions) = self.sessions {
            if let Some(claims) = sessions.session_from_headers(headers) {
                return Ok((Principal::from(claims.clone()), Some(claims)));
            }
        }
        // 2. `x-api-key` header.
        if self.mode.allows_api_key() {
            if let Some(header_val) = headers.get("x-api-key").and_then(|h| h.to_str().ok()) {
                if self.check_api_key(header_val) {
                    return Ok((Principal::api_key(), None));
                } else {
                    return Err(AuthError::InvalidToken("invalid API key".into()));
                }
            }
        }
        // 3. Bearer (API key or OIDC JWT).
        match Self::extract_bearer(headers) {
            Some(Some(token)) => {
                if self.mode.allows_api_key() && self.check_api_key(&token) {
                    return Ok((Principal::api_key(), None));
                }
                if self.mode.allows_oidc() {
                    if let Some(ref oidc) = self.oidc {
                        match oidc.validate(&token).await {
                            Ok(p) => {
                                return Ok((
                                    Principal {
                                        kind: PrincipalKind::Bearer,
                                        subject: p.subject,
                                        scopes: p.scopes,
                                        legacy_unscoped: p.legacy_unscoped,
                                        email: p.email,
                                        name: p.name.or(p.preferred_username),
                                        role: None,
                                        client_id: p.client_id,
                                        via_session: false,
                                    },
                                    None,
                                ))
                            }
                            Err(OidcError::ProviderUnavailable(msg)) => {
                                return Err(AuthError::ProviderUnavailable(msg))
                            }
                            Err(OidcError::InvalidToken(_)) => {}
                        }
                    }
                }
                Err(AuthError::InvalidToken("invalid bearer token".into()))
            }
            _ => Err(AuthError::Missing),
        }
    }
}

fn fallback_base_from_headers(headers: &HeaderMap) -> String {
    // Last-resort base URL when J2V_BASE_URL is unset. Only the Host header
    // is used here (never X-Forwarded-Host); callers should configure
    // J2V_BASE_URL in production.
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost:8080");
    format!("http://{}", host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn test_mode_defaults() {
        let open = AuthConfig::new(None);
        assert!(!open.is_required());
        let locked = AuthConfig::new(Some("secret123".into()));
        assert!(locked.is_required());
        assert!(locked.is_valid_key("secret123"));
        assert!(!locked.is_valid_key("wrong"));
        assert!(!locked.is_valid_key("secret1234"));
    }

    #[test]
    fn test_constant_time_eq() {
        assert!(constant_time_eq("abc", "abc"));
        assert!(!constant_time_eq("abc", "abd"));
        assert!(!constant_time_eq("abc", "abcd"));
        assert!(!constant_time_eq("", ""));
    }

    #[tokio::test]
    async fn test_mcp_rejects_session_only_world() {
        // In api_key mode, garbage bearer is rejected (no silent public).
        let auth = AuthConfig {
            mode: AuthMode::ApiKey,
            ..AuthConfig::new(Some("admin-key".into()))
        };
        let mut headers = HeaderMap::new();
        headers.insert("authorization", HeaderValue::from_static("Bearer wrong"));
        assert!(auth.authenticate_mcp(&headers).await.is_err());

        let mut good = HeaderMap::new();
        good.insert("authorization", HeaderValue::from_static("Bearer admin-key"));
        assert!(auth.authenticate_mcp(&good).await.is_ok());
    }

    #[tokio::test]
    async fn test_open_mode_allows_mcp() {
        let auth = AuthConfig::new(None);
        let headers = HeaderMap::new();
        assert!(auth.authenticate_mcp(&headers).await.is_ok());
    }

    #[tokio::test]
    async fn test_malformed_bearer_rejected() {
        let auth = AuthConfig {
            mode: AuthMode::Hybrid,
            ..AuthConfig::new(Some("k".into()))
        };
        for bad in ["Bearer ", "Bearer a b", "Basic abc", "Bearer"] {
            let mut h = HeaderMap::new();
            h.insert("authorization", HeaderValue::from_str(bad).unwrap());
            assert!(
                auth.authenticate_mcp(&h).await.is_err(),
                "should reject {:?}",
                bad
            );
        }
    }
}
