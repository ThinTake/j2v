use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::{
    extract::{Form, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    Json,
};
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::auth::AuthConfig;

#[derive(Debug, Clone)]
pub struct OAuthConfig {
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub token_ttl: Duration,
    pub base_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AuthCodeRecord {
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: String,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    pub expires_at: Instant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenRecord {
    pub token: String,
    pub client_id: String,
    pub scope: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct OAuthManager {
    config: OAuthConfig,
    auth_codes: Arc<RwLock<HashMap<String, AuthCodeRecord>>>,
    access_tokens: Arc<RwLock<HashMap<String, TokenRecord>>>,
    refresh_tokens: Arc<RwLock<HashMap<String, TokenRecord>>>,
}

impl OAuthManager {
    pub fn new(
        client_id: Option<String>,
        client_secret: Option<String>,
        token_ttl_hours: u64,
        base_url: Option<String>,
    ) -> Self {
        Self {
            config: OAuthConfig {
                client_id: client_id.and_then(|s| {
                    let t = s.trim().to_string();
                    if t.is_empty() { None } else { Some(t) }
                }),
                client_secret: client_secret.and_then(|s| {
                    let t = s.trim().to_string();
                    if t.is_empty() { None } else { Some(t) }
                }),
                token_ttl: Duration::from_secs(token_ttl_hours.max(1) * 3600),
                base_url: base_url.and_then(|s| {
                    let t = s.trim().to_string();
                    if t.is_empty() { None } else { Some(t.trim_end_matches('/').to_string()) }
                }),
            },
            auth_codes: Arc::new(RwLock::new(HashMap::new())),
            access_tokens: Arc::new(RwLock::new(HashMap::new())),
            refresh_tokens: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    #[allow(dead_code)]
    pub fn config(&self) -> &OAuthConfig {
        &self.config
    }

    /// Verifies client_id and client_secret if configured on the server
    pub fn verify_client_credentials(
        &self,
        provided_client_id: &str,
        provided_client_secret: Option<&str>,
        server_api_key: Option<&str>,
    ) -> bool {
        // 1. Verify Client ID if explicitly configured
        if let Some(ref expected_id) = self.config.client_id {
            if expected_id != provided_client_id {
                return false;
            }
        }

        // 2. Verify Client Secret if explicitly configured
        if let Some(ref expected_secret) = self.config.client_secret {
            return provided_client_secret == Some(expected_secret.as_str());
        }

        // 3. Fallback: If no explicit oauth client_secret is configured, but server has J2V_API_KEY,
        // allow the client_secret to match J2V_API_KEY
        if let Some(api_key) = server_api_key {
            if let Some(secret) = provided_client_secret {
                if secret == api_key {
                    return true;
                }
            }
        }

        // 4. If no client secret is set on the server, allow public clients (relying on PKCE or open server)
        true
    }

    /// Issues a one-time authorization code with a 10-minute lifetime
    pub async fn create_auth_code(
        &self,
        client_id: String,
        redirect_uri: String,
        scope: String,
        code_challenge: Option<String>,
        code_challenge_method: Option<String>,
    ) -> String {
        let code = format!("j2v_code_{}", Uuid::new_v4().simple());
        let record = AuthCodeRecord {
            client_id,
            redirect_uri,
            scope,
            code_challenge,
            code_challenge_method,
            expires_at: Instant::now() + Duration::from_secs(600), // 10 minutes
        };

        let mut lock = self.auth_codes.write().await;
        // Purge expired codes while holding lock
        let now = Instant::now();
        lock.retain(|_, v| v.expires_at > now);
        lock.insert(code.clone(), record);
        code
    }

    /// Exchanges an authorization code for an access token and refresh token
    pub async fn exchange_auth_code(
        &self,
        code: &str,
        redirect_uri: &str,
        client_id: &str,
        code_verifier: Option<&str>,
    ) -> Result<OAuthTokenResponse, OAuthError> {
        let mut lock = self.auth_codes.write().await;
        let record = lock.remove(code).ok_or_else(|| OAuthError {
            error: "invalid_grant".into(),
            error_description: "Authorization code is invalid, expired, or already used.".into(),
        })?;

        if record.expires_at <= Instant::now() {
            return Err(OAuthError {
                error: "invalid_grant".into(),
                error_description: "Authorization code has expired.".into(),
            });
        }

        if record.redirect_uri != redirect_uri {
            return Err(OAuthError {
                error: "invalid_grant".into(),
                error_description: "Redirect URI does not match the authorization request.".into(),
            });
        }

        if record.client_id != client_id {
            return Err(OAuthError {
                error: "invalid_grant".into(),
                error_description: "Client ID does not match the authorization request.".into(),
            });
        }

        // Verify PKCE if a code challenge was provided in the authorize step
        if let Some(ref challenge) = record.code_challenge {
            let verifier = code_verifier.ok_or_else(|| OAuthError {
                error: "invalid_request".into(),
                error_description: "Missing required code_verifier parameter for PKCE.".into(),
            })?;

            let method = record.code_challenge_method.as_deref().unwrap_or("S256");
            if !verify_pkce(verifier, challenge, method) {
                return Err(OAuthError {
                    error: "invalid_grant".into(),
                    error_description: "PKCE verification failed: code_verifier does not match code_challenge.".into(),
                });
            }
        }

        drop(lock);

        Ok(self.issue_tokens(client_id, &record.scope).await)
    }

    /// Exchanges client_credentials directly for an access token
    pub async fn exchange_client_credentials(
        &self,
        client_id: &str,
        scope: &str,
    ) -> OAuthTokenResponse {
        self.issue_tokens(client_id, scope).await
    }

    /// Refreshes an access token using a refresh token
    pub async fn exchange_refresh_token(
        &self,
        refresh_token: &str,
        client_id: &str,
    ) -> Result<OAuthTokenResponse, OAuthError> {
        let mut r_lock = self.refresh_tokens.write().await;
        let record = r_lock.get(refresh_token).cloned().ok_or_else(|| OAuthError {
            error: "invalid_grant".into(),
            error_description: "Invalid or expired refresh token.".into(),
        })?;

        if record.expires_at <= Utc::now() {
            r_lock.remove(refresh_token);
            return Err(OAuthError {
                error: "invalid_grant".into(),
                error_description: "Refresh token has expired.".into(),
            });
        }

        if record.client_id != client_id {
            return Err(OAuthError {
                error: "invalid_grant".into(),
                error_description: "Client ID does not match the refresh token.".into(),
            });
        }

        // Rotate refresh token: remove old one
        r_lock.remove(refresh_token);
        drop(r_lock);

        Ok(self.issue_tokens(client_id, &record.scope).await)
    }

    /// Validates an incoming Bearer access token
    pub async fn validate_access_token(&self, token: &str) -> bool {
        let lock = self.access_tokens.read().await;
        if let Some(record) = lock.get(token) {
            record.expires_at > Utc::now()
        } else {
            false
        }
    }

    /// Revokes an access token or refresh token
    pub async fn revoke_token(&self, token: &str) -> bool {
        let mut a_lock = self.access_tokens.write().await;
        let a_removed = a_lock.remove(token).is_some();
        drop(a_lock);

        let mut r_lock = self.refresh_tokens.write().await;
        let r_removed = r_lock.remove(token).is_some();
        drop(r_lock);

        a_removed || r_removed
    }

    async fn issue_tokens(&self, client_id: &str, scope: &str) -> OAuthTokenResponse {
        let access_token = format!("j2v_at_{}", Uuid::new_v4().simple());
        let refresh_token = format!("j2v_rt_{}", Uuid::new_v4().simple());

        let expires_in_secs = self.config.token_ttl.as_secs();
        let expires_at = Utc::now() + chrono::Duration::seconds(expires_in_secs as i64);

        let token_record = TokenRecord {
            token: access_token.clone(),
            client_id: client_id.to_string(),
            scope: scope.to_string(),
            expires_at,
        };

        // Refresh token valid for 30 days
        let refresh_record = TokenRecord {
            token: refresh_token.clone(),
            client_id: client_id.to_string(),
            scope: scope.to_string(),
            expires_at: Utc::now() + chrono::Duration::days(30),
        };

        {
            let mut a_lock = self.access_tokens.write().await;
            // Evict expired access tokens
            let now = Utc::now();
            a_lock.retain(|_, v| v.expires_at > now);
            a_lock.insert(access_token.clone(), token_record);
        }

        {
            let mut r_lock = self.refresh_tokens.write().await;
            let now = Utc::now();
            r_lock.retain(|_, v| v.expires_at > now);
            r_lock.insert(refresh_token.clone(), refresh_record);
        }

        OAuthTokenResponse {
            access_token,
            token_type: "Bearer".to_string(),
            expires_in: expires_in_secs,
            refresh_token: Some(refresh_token),
            scope: scope.to_string(),
        }
    }

    /// Resolves base URL dynamically from request headers or static config
    pub fn resolve_base_url(&self, headers: &HeaderMap) -> String {
        if let Some(ref explicit) = self.config.base_url {
            return explicit.clone();
        }

        let proto = headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("http");

        let host = headers
            .get("x-forwarded-host")
            .or_else(|| headers.get(header::HOST))
            .and_then(|v| v.to_str().ok())
            .unwrap_or("localhost:8080");

        format!("{}://{}", proto, host)
    }
}

/// PKCE verification helper
pub fn verify_pkce(verifier: &str, challenge: &str, method: &str) -> bool {
    match method.to_ascii_uppercase().as_str() {
        "S256" => {
            let mut hasher = Sha256::new();
            hasher.update(verifier.as_bytes());
            let result = hasher.finalize();
            let computed = URL_SAFE_NO_PAD.encode(result);
            computed == challenge
        }
        "PLAIN" => verifier == challenge,
        _ => false,
    }
}

// ==============================================================================
// Request / Response Data Transfer Objects
// ==============================================================================

#[derive(Debug, Deserialize)]
pub struct AuthorizeQuery {
    pub response_type: Option<String>,
    pub client_id: Option<String>,
    pub redirect_uri: Option<String>,
    pub scope: Option<String>,
    pub state: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    pub key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AuthorizeForm {
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: Option<String>,
    pub state: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    pub api_key: Option<String>,
    pub action: String, // "approve" or "deny"
}

#[derive(Debug, Serialize)]
pub struct OAuthTokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    pub scope: String,
}

#[derive(Debug, Serialize)]
pub struct OAuthError {
    pub error: String,
    pub error_description: String,
}

impl IntoResponse for OAuthError {
    fn into_response(self) -> Response {
        (StatusCode::BAD_REQUEST, Json(self)).into_response()
    }
}

// ==============================================================================
// HTTP Route Handlers
// ==============================================================================

/// RFC 9728: Protected Resource Metadata
pub async fn oauth_protected_resource_handler(
    headers: HeaderMap,
    State(oauth): State<OAuthManager>,
) -> impl IntoResponse {
    let base_url = oauth.resolve_base_url(&headers);
    Json(json!({
        "resource": format!("{}/mcp", base_url),
        "authorization_servers": [
            base_url
        ],
        "scopes_supported": ["mcp"],
        "bearer_methods_supported": ["header"]
    }))
}

/// RFC 8414: Authorization Server Metadata
pub async fn oauth_authorization_server_handler(
    headers: HeaderMap,
    State(oauth): State<OAuthManager>,
) -> impl IntoResponse {
    let base_url = oauth.resolve_base_url(&headers);
    Json(json!({
        "issuer": base_url,
        "authorization_endpoint": format!("{}/oauth/authorize", base_url),
        "token_endpoint": format!("{}/oauth/token", base_url),
        "revocation_endpoint": format!("{}/oauth/revoke", base_url),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "client_credentials", "refresh_token"],
        "code_challenge_methods_supported": ["S256", "plain"],
        "token_endpoint_auth_methods_supported": ["client_secret_post", "client_secret_basic", "none"],
        "scopes_supported": ["mcp"]
    }))
}

/// GET /oauth/authorize: Renders the consent UI
pub async fn oauth_authorize_get_handler(
    State(oauth): State<OAuthManager>,
    State(auth): State<AuthConfig>,
    _headers: HeaderMap,
    Query(query): Query<AuthorizeQuery>,
) -> Response {
    let redirect_uri = match query.redirect_uri.as_deref() {
        Some(uri) if !uri.is_empty() => uri,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                "Missing required 'redirect_uri' parameter.",
            )
                .into_response();
        }
    };

    let client_id = match query.client_id.as_deref() {
        Some(id) if !id.is_empty() => id,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                "Missing required 'client_id' parameter.",
            )
                .into_response();
        }
    };

    if query.response_type.as_deref() != Some("code") {
        return (
            StatusCode::BAD_REQUEST,
            "Unsupported response_type. Only 'code' is supported.",
        )
            .into_response();
    }

    // Auto-approve if no server API key is required, or if key matches query param
    let api_key_required = auth.is_required();
    let already_authenticated = if let Some(key) = &query.key {
        auth.is_valid_key(key)
    } else {
        !api_key_required
    };

    if already_authenticated {
        let code = oauth
            .create_auth_code(
                client_id.to_string(),
                redirect_uri.to_string(),
                query.scope.unwrap_or_else(|| "mcp".to_string()),
                query.code_challenge,
                query.code_challenge_method,
            )
            .await;

        let sep = if redirect_uri.contains('?') { "&" } else { "?" };
        let mut dest = format!("{}{}code={}", redirect_uri, sep, code);
        if let Some(ref st) = query.state {
            dest.push_str(&format!("&state={}", st));
        }
        return Redirect::to(&dest).into_response();
    }

    // Render Consent Screen
    let html = render_authorize_html(
        client_id,
        redirect_uri,
        query.scope.as_deref().unwrap_or("mcp"),
        query.state.as_deref().unwrap_or(""),
        query.code_challenge.as_deref().unwrap_or(""),
        query.code_challenge_method.as_deref().unwrap_or("S256"),
        api_key_required,
        false,
    );

    Html(html).into_response()
}

/// POST /oauth/authorize: Processes the user's consent choice
pub async fn oauth_authorize_post_handler(
    State(oauth): State<OAuthManager>,
    State(auth): State<AuthConfig>,
    Form(form): Form<AuthorizeForm>,
) -> Response {
    let sep = if form.redirect_uri.contains('?') { "&" } else { "?" };

    if form.action == "deny" {
        let mut dest = format!("{}{}error=access_denied&error_description=User+denied+access", form.redirect_uri, sep);
        if let Some(ref st) = form.state {
            dest.push_str(&format!("&state={}", st));
        }
        return Redirect::to(&dest).into_response();
    }

    // Validate Server API Key if required
    if auth.is_required() {
        let entered_key = form.api_key.as_deref().unwrap_or("");
        if !auth.is_valid_key(entered_key) {
            // Re-render consent screen with error message
            let html = render_authorize_html(
                &form.client_id,
                &form.redirect_uri,
                form.scope.as_deref().unwrap_or("mcp"),
                form.state.as_deref().unwrap_or(""),
                form.code_challenge.as_deref().unwrap_or(""),
                form.code_challenge_method.as_deref().unwrap_or("S256"),
                true,
                true,
            );
            return (StatusCode::UNAUTHORIZED, Html(html)).into_response();
        }
    }

    // Generate authorization code
    let code = oauth
        .create_auth_code(
            form.client_id,
            form.redirect_uri.clone(),
            form.scope.unwrap_or_else(|| "mcp".to_string()),
            form.code_challenge.filter(|s| !s.is_empty()),
            form.code_challenge_method.filter(|s| !s.is_empty()),
        )
        .await;

    let mut dest = format!("{}{}code={}", form.redirect_uri, sep, code);
    if let Some(ref st) = form.state {
        if !st.is_empty() {
            dest.push_str(&format!("&state={}", st));
        }
    }

    Redirect::to(&dest).into_response()
}

/// POST /oauth/token: Exchanges code or credentials for access token
pub async fn oauth_token_handler(
    State(oauth): State<OAuthManager>,
    State(auth): State<AuthConfig>,
    headers: HeaderMap,
    req_body: axum::body::Bytes,
) -> Response {
    // Parse form parameters or JSON payload
    let params: HashMap<String, String> = if let Ok(s) = std::str::from_utf8(&req_body) {
        if let Ok(form) = serde_urlencoded::from_str::<HashMap<String, String>>(s) {
            form
        } else if let Ok(json) = serde_json::from_str::<HashMap<String, String>>(s) {
            json
        } else {
            HashMap::new()
        }
    } else {
        HashMap::new()
    };

    // Extract client_id and client_secret from Basic Auth or request parameters
    let (client_id, client_secret) = extract_client_credentials(&headers, &params);

    let client_id = match client_id {
        Some(id) if !id.is_empty() => id,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": "invalid_client",
                    "error_description": "Missing required client_id."
                })),
            )
                .into_response();
        }
    };

    let grant_type = params.get("grant_type").map(|s| s.as_str()).unwrap_or("");

    match grant_type {
        "authorization_code" => {
            let code = match params.get("code") {
                Some(c) if !c.is_empty() => c,
                _ => {
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(json!({
                            "error": "invalid_request",
                            "error_description": "Missing required 'code' parameter."
                        })),
                    )
                        .into_response();
                }
            };

            let redirect_uri = match params.get("redirect_uri") {
                Some(r) if !r.is_empty() => r,
                _ => {
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(json!({
                            "error": "invalid_request",
                            "error_description": "Missing required 'redirect_uri' parameter."
                        })),
                    )
                        .into_response();
                }
            };

            // Verify client credentials if client secret was provided or configured
            if !oauth.verify_client_credentials(&client_id, client_secret.as_deref(), auth.api_key.as_deref()) {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({
                        "error": "invalid_client",
                        "error_description": "Client authentication failed (invalid client_secret)."
                    })),
                )
                    .into_response();
            }

            let code_verifier = params.get("code_verifier").map(|s| s.as_str());

            match oauth.exchange_auth_code(code, redirect_uri, &client_id, code_verifier).await {
                Ok(token_resp) => Json(token_resp).into_response(),
                Err(err) => err.into_response(),
            }
        }
        "client_credentials" => {
            if !oauth.verify_client_credentials(&client_id, client_secret.as_deref(), auth.api_key.as_deref()) {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({
                        "error": "invalid_client",
                        "error_description": "Client authentication failed (invalid client_secret)."
                    })),
                )
                    .into_response();
            }

            let scope = params.get("scope").map(|s| s.as_str()).unwrap_or("mcp");
            let token_resp = oauth.exchange_client_credentials(&client_id, scope).await;
            Json(token_resp).into_response()
        }
        "refresh_token" => {
            let refresh_token = match params.get("refresh_token") {
                Some(t) if !t.is_empty() => t,
                _ => {
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(json!({
                            "error": "invalid_request",
                            "error_description": "Missing required 'refresh_token' parameter."
                        })),
                    )
                        .into_response();
                }
            };

            if !oauth.verify_client_credentials(&client_id, client_secret.as_deref(), auth.api_key.as_deref()) {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({
                        "error": "invalid_client",
                        "error_description": "Client authentication failed (invalid client_secret)."
                    })),
                )
                    .into_response();
            }

            match oauth.exchange_refresh_token(refresh_token, &client_id).await {
                Ok(token_resp) => Json(token_resp).into_response(),
                Err(err) => err.into_response(),
            }
        }
        _ => (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "unsupported_grant_type",
                "error_description": "Supported grant types: authorization_code, client_credentials, refresh_token."
            })),
        )
            .into_response(),
    }
}

/// POST /oauth/revoke: RFC 7009 Token Revocation
pub async fn oauth_revoke_handler(
    State(oauth): State<OAuthManager>,
    req_body: axum::body::Bytes,
) -> impl IntoResponse {
    let params: HashMap<String, String> = if let Ok(s) = std::str::from_utf8(&req_body) {
        serde_urlencoded::from_str::<HashMap<String, String>>(s)
            .or_else(|_| serde_json::from_str::<HashMap<String, String>>(s))
            .unwrap_or_default()
    } else {
        HashMap::new()
    };

    if let Some(token) = params.get("token") {
        oauth.revoke_token(token).await;
    }

    StatusCode::OK
}

/// Helper to parse client_id and client_secret from Basic Auth header or parameters
fn extract_client_credentials(
    headers: &HeaderMap,
    params: &HashMap<String, String>,
) -> (Option<String>, Option<String>) {
    if let Some(auth_val) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(b64) = auth_val.strip_prefix("Basic ").or_else(|| auth_val.strip_prefix("basic ")) {
            if let Ok(decoded) = URL_SAFE.decode(b64.trim()).or_else(|_| base64::engine::general_purpose::STANDARD.decode(b64.trim())) {
                if let Ok(pair) = String::from_utf8(decoded) {
                    if let Some((id, secret)) = pair.split_once(':') {
                        return (Some(id.to_string()), Some(secret.to_string()));
                    }
                }
            }
        }
    }

    let client_id = params.get("client_id").cloned();
    let client_secret = params.get("client_secret").cloned();
    (client_id, client_secret)
}

// ==============================================================================
// Consent Screen HTML Template
// ==============================================================================

fn render_authorize_html(
    client_id: &str,
    redirect_uri: &str,
    scope: &str,
    state: &str,
    code_challenge: &str,
    code_challenge_method: &str,
    api_key_required: bool,
    has_error: bool,
) -> String {
    let error_banner = if has_error {
        r#"<div style="background:#451a1a;border:1px solid #f87171;color:#fca5a5;padding:12px;border-radius:6px;margin-bottom:18px;font-size:13px;line-height:1.4;">
            <strong>Authentication Failed</strong><br>The server key you entered is incorrect. Please verify your J2V_API_KEY and try again.
        </div>"#
    } else {
        ""
    };

    let password_section = if api_key_required {
        r#"<div style="margin-bottom:18px;">
            <label style="display:block;font-size:12px;font-weight:600;text-transform:uppercase;color:#94a3b8;margin-bottom:6px;">
                J2V Server Master Key (J2V_API_KEY)
            </label>
            <input type="password" name="api_key" placeholder="Enter your server API key" required autofocus
                style="width:100%;box-sizing:border-box;background:#0f172a;border:1px solid #334155;color:#f8fafc;padding:10px 12px;border-radius:6px;font-size:14px;outline:none;transition:border-color 0.2s;" />
        </div>"#
    } else {
        r#"<input type="hidden" name="api_key" value="" />"#
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>Authorize MCP Connection — J2V Video Engine</title>
    <style>
        body {{
            background: #090d16;
            color: #f1f5f9;
            font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
            margin: 0;
            padding: 0;
            display: flex;
            align-items: center;
            justify-content: center;
            min-height: 100vh;
        }}
        .card {{
            background: #1e293b;
            border: 1px solid #334155;
            border-radius: 12px;
            width: 100%;
            max-width: 480px;
            padding: 32px;
            box-shadow: 0 10px 25px rgba(0,0,0,0.5);
        }}
        .badge {{
            display: inline-block;
            background: #0284c7;
            color: #ffffff;
            font-size: 11px;
            font-weight: 700;
            text-transform: uppercase;
            padding: 4px 8px;
            border-radius: 4px;
            letter-spacing: 0.5px;
            margin-bottom: 12px;
        }}
        .client-info {{
            background: #0f172a;
            border: 1px solid #334155;
            border-radius: 8px;
            padding: 14px;
            margin-bottom: 20px;
            font-size: 13px;
        }}
        .btn {{
            cursor: pointer;
            border: none;
            border-radius: 6px;
            font-size: 14px;
            font-weight: 600;
            padding: 10px 18px;
            transition: all 0.2s;
        }}
        .btn-primary {{
            background: #38bdf8;
            color: #0f172a;
            flex: 1;
        }}
        .btn-primary:hover {{
            background: #7dd3fc;
        }}
        .btn-secondary {{
            background: transparent;
            color: #94a3b8;
            border: 1px solid #334155;
        }}
        .btn-secondary:hover {{
            background: #334155;
            color: #f8fafc;
        }}
    </style>
</head>
<body>
    <div class="card">
        <div class="badge">Model Context Protocol (MCP) OAuth 2.1</div>
        <h2 style="margin:0 0 8px 0;font-size:22px;">Authorize Application</h2>
        <p style="color:#94a3b8;font-size:14px;line-height:1.5;margin:0 0 20px 0;">
            An AI assistant or external application is requesting permission to control your J2V Video Rendering Engine over MCP.
        </p>

        {error_banner}

        <div class="client-info">
            <div style="margin-bottom:6px;"><strong>Client ID:</strong> <code style="color:#38bdf8;">{client_id}</code></div>
            <div style="margin-bottom:6px;"><strong>Redirect URI:</strong> <code style="word-break:break-all;color:#94a3b8;">{redirect_uri}</code></div>
            <div><strong>Requested Scope:</strong> <code style="color:#a78bfa;">{scope}</code> (Full Render, Assets, Timeline, MCP Tools)</div>
        </div>

        <form method="POST" action="/oauth/authorize">
            <input type="hidden" name="client_id" value="{client_id}" />
            <input type="hidden" name="redirect_uri" value="{redirect_uri}" />
            <input type="hidden" name="scope" value="{scope}" />
            <input type="hidden" name="state" value="{state}" />
            <input type="hidden" name="code_challenge" value="{code_challenge}" />
            <input type="hidden" name="code_challenge_method" value="{code_challenge_method}" />

            {password_section}

            <div style="display:flex;gap:12px;margin-top:24px;">
                <button type="submit" name="action" value="deny" class="btn btn-secondary">Deny</button>
                <button type="submit" name="action" value="approve" class="btn btn-primary">Authorize Access</button>
            </div>
        </form>
    </div>
</body>
</html>"#,
        client_id = client_id,
        redirect_uri = redirect_uri,
        scope = scope,
        state = state,
        code_challenge = code_challenge,
        code_challenge_method = code_challenge_method,
        error_banner = error_banner,
        password_section = password_section
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pkce_verification_s256() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let mut hasher = Sha256::new();
        hasher.update(verifier.as_bytes());
        let challenge = URL_SAFE_NO_PAD.encode(hasher.finalize());

        assert!(verify_pkce(verifier, &challenge, "S256"));
        assert!(!verify_pkce("wrong_verifier", &challenge, "S256"));
    }

    #[test]
    fn test_pkce_verification_plain() {
        assert!(verify_pkce("my_secret", "my_secret", "plain"));
        assert!(!verify_pkce("wrong", "my_secret", "plain"));
    }

    #[tokio::test]
    async fn test_auth_code_lifecycle() {
        let mgr = OAuthManager::new(
            Some("test-client".into()),
            Some("test-secret".into()),
            24,
            None,
        );

        let code = mgr
            .create_auth_code(
                "test-client".into(),
                "https://example.com/cb".into(),
                "mcp".into(),
                None,
                None,
            )
            .await;

        assert!(code.starts_with("j2v_code_"));

        // Exchange code successfully
        let token_resp = mgr
            .exchange_auth_code(&code, "https://example.com/cb", "test-client", None)
            .await
            .expect("should exchange code");

        assert!(token_resp.access_token.starts_with("j2v_at_"));
        assert!(mgr.validate_access_token(&token_resp.access_token).await);

        // One-time code cannot be reused
        let reuse_err = mgr
            .exchange_auth_code(&code, "https://example.com/cb", "test-client", None)
            .await;
        assert!(reuse_err.is_err());
    }

    #[tokio::test]
    async fn test_client_credentials_grant() {
        let mgr = OAuthManager::new(
            Some("gemini-client".into()),
            Some("gemini-secret".into()),
            12,
            None,
        );

        assert!(mgr.verify_client_credentials("gemini-client", Some("gemini-secret"), None));
        assert!(!mgr.verify_client_credentials("gemini-client", Some("wrong-secret"), None));

        let token_resp = mgr.exchange_client_credentials("gemini-client", "mcp").await;
        assert!(mgr.validate_access_token(&token_resp.access_token).await);
    }
}
