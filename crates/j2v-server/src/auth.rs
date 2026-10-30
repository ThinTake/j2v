use std::collections::HashMap;
use axum::{
    extract::{Extension, Request},
    http::{header, HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

use crate::oauth::OAuthManager;

#[derive(Debug, Clone, Default)]
pub struct AuthConfig {
    pub api_key: Option<String>,
    pub oauth: Option<OAuthManager>,
}

impl AuthConfig {
    pub fn new(api_key: Option<String>, oauth: Option<OAuthManager>) -> Self {
        Self {
            api_key: api_key.and_then(|k| {
                let trimmed = k.trim().to_string();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                }
            }),
            oauth,
        }
    }

    pub fn is_required(&self) -> bool {
        self.api_key.is_some()
    }

    pub fn is_valid_key(&self, key: &str) -> bool {
        if let Some(ref expected) = self.api_key {
            expected == key.trim()
        } else {
            true
        }
    }

    pub async fn is_valid(&self, query: &HashMap<String, String>, headers: &HeaderMap) -> bool {
        // 1. If neither API key nor OAuth is configured, allow public access
        if self.api_key.is_none() && self.oauth.is_none() {
            return true;
        }

        // 2. Check static master API key via query parameter: ?key=... or ?api_key=...
        if let Some(ref expected) = self.api_key {
            if let Some(val) = query.get("key").or_else(|| query.get("api_key")) {
                if val == expected {
                    return true;
                }
            }

            // 3. Check X-API-Key header
            if let Some(header_val) = headers.get("x-api-key").and_then(|h| h.to_str().ok()) {
                if header_val == expected {
                    return true;
                }
            }
        }

        // 4. Check Authorization header: Bearer <key_or_token>
        if let Some(auth_val) = headers.get(header::AUTHORIZATION).and_then(|h| h.to_str().ok()) {
            if let Some(token) = auth_val.strip_prefix("Bearer ").or_else(|| auth_val.strip_prefix("bearer ")) {
                let token = token.trim();

                // 4a. Check against static API key
                if let Some(ref expected) = self.api_key {
                    if token == expected {
                        return true;
                    }
                }

                // 4b. Check against active OAuth access tokens
                if let Some(ref oauth) = self.oauth {
                    if oauth.validate_access_token(token).await {
                        return true;
                    }
                }
            }
        }

        // If no static API key is set on the server, public access is permitted
        if self.api_key.is_none() {
            return true;
        }

        false
    }
}

pub async fn require_auth_middleware(
    Extension(auth): Extension<AuthConfig>,
    request: Request,
    next: Next,
) -> Response {
    let uri_path = request.uri().path();

    // Exempt health check, root UI, static media/assets, and OAuth endpoints from 401 blocks
    if uri_path == "/health"
        || uri_path == "/api/services"
        || uri_path == "/"
        || uri_path == "/ui"
        || uri_path.starts_with("/artifacts")
        || uri_path.starts_with("/assets")
        || uri_path.starts_with("/oauth")
        || uri_path.starts_with("/.well-known")
    {
        return next.run(request).await;
    }

    let mut query = HashMap::new();
    if let Some(q) = request.uri().query() {
        for pair in q.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                query.insert(k.to_string(), v.to_string());
            }
        }
    }

    if !auth.is_valid(&query, request.headers()).await {
        // Resolve base URL for RFC 9728 resource_metadata
        let resource_metadata_url = if let Some(ref oauth) = auth.oauth {
            format!("{}/.well-known/oauth-protected-resource", oauth.resolve_base_url(request.headers()))
        } else {
            let proto = request
                .headers()
                .get("x-forwarded-proto")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("http");

            let host = request
                .headers()
                .get("x-forwarded-host")
                .or_else(|| request.headers().get(header::HOST))
                .and_then(|v| v.to_str().ok())
                .unwrap_or("localhost:8080");

            format!("{}://{}/.well-known/oauth-protected-resource", proto, host)
        };

        let www_authenticate_val = format!(
            "Bearer realm=\"j2v\", resource_metadata=\"{}\"",
            resource_metadata_url
        );

        let mut res = (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "error": "unauthorized",
                "message": "Authentication required. Provide an OAuth 2.0 Bearer token or API key via ?key=<API_KEY>, 'x-api-key' header, or 'Authorization: Bearer <TOKEN>'."
            })),
        )
            .into_response();

        if let Ok(hv) = header::HeaderValue::from_str(&www_authenticate_val) {
            res.headers_mut().insert(header::WWW_AUTHENTICATE, hv);
        }

        return res;
    }

    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[tokio::test]
    async fn test_auth_not_required() {
        let auth = AuthConfig::new(None, None);
        assert!(!auth.is_required());
        let query = HashMap::new();
        let headers = HeaderMap::new();
        assert!(auth.is_valid(&query, &headers).await);
    }

    #[tokio::test]
    async fn test_auth_query_param() {
        let auth = AuthConfig::new(Some("secret123".into()), None);
        assert!(auth.is_required());

        let mut query = HashMap::new();
        let headers = HeaderMap::new();
        assert!(!auth.is_valid(&query, &headers).await);

        query.insert("key".into(), "secret123".into());
        assert!(auth.is_valid(&query, &headers).await);

        query.clear();
        query.insert("api_key".into(), "secret123".into());
        assert!(auth.is_valid(&query, &headers).await);
    }

    #[tokio::test]
    async fn test_auth_headers() {
        let auth = AuthConfig::new(Some("secret123".into()), None);
        let query = HashMap::new();

        let mut headers = HeaderMap::new();
        headers.insert("x-api-key", HeaderValue::from_static("secret123"));
        assert!(auth.is_valid(&query, &headers).await);

        let mut headers_bearer = HeaderMap::new();
        headers_bearer.insert("authorization", HeaderValue::from_static("Bearer secret123"));
        assert!(auth.is_valid(&query, &headers_bearer).await);

        let mut headers_wrong = HeaderMap::new();
        headers_wrong.insert("x-api-key", HeaderValue::from_static("wrong-key"));
        assert!(!auth.is_valid(&query, &headers_wrong).await);
    }

    #[tokio::test]
    async fn test_oauth_bearer_token() {
        let oauth = OAuthManager::new(None, None, 24, None);
        let token_resp = oauth.exchange_client_credentials("test-client", "mcp").await;

        let auth = AuthConfig::new(Some("admin-key".into()), Some(oauth));
        let query = HashMap::new();

        let mut headers = HeaderMap::new();
        let auth_hdr = format!("Bearer {}", token_resp.access_token);
        headers.insert("authorization", HeaderValue::from_str(&auth_hdr).unwrap());

        assert!(auth.is_valid(&query, &headers).await);
    }
}
