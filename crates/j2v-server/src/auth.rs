use std::collections::HashMap;
use axum::{
    extract::{Extension, Request},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug, Clone, Default)]
pub struct AuthConfig {
    pub api_key: Option<String>,
}

impl AuthConfig {
    pub fn new(api_key: Option<String>) -> Self {
        Self {
            api_key: api_key.and_then(|k| {
                let trimmed = k.trim().to_string();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                }
            }),
        }
    }

    pub fn is_required(&self) -> bool {
        self.api_key.is_some()
    }

    pub fn is_valid(&self, query: &HashMap<String, String>, headers: &HeaderMap) -> bool {
        let Some(ref expected) = self.api_key else {
            return true;
        };

        // 1. Check query parameters: ?key=... or ?api_key=...
        if let Some(val) = query.get("key").or_else(|| query.get("api_key")) {
            if val == expected {
                return true;
            }
        }

        // 2. Check X-API-Key header
        if let Some(header_val) = headers.get("x-api-key").and_then(|h| h.to_str().ok()) {
            if header_val == expected {
                return true;
            }
        }

        // 3. Check Authorization header: Bearer <key>
        if let Some(auth_val) = headers.get("authorization").and_then(|h| h.to_str().ok()) {
            if let Some(token) = auth_val.strip_prefix("Bearer ").or_else(|| auth_val.strip_prefix("bearer ")) {
                if token.trim() == expected {
                    return true;
                }
            }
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

    // Exempt health check, root UI, and static media/assets from hard 401 blocks so browser UI loads and displays media
    if uri_path == "/health" || uri_path == "/" || uri_path == "/ui" || uri_path.starts_with("/artifacts") || uri_path.starts_with("/assets") {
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

    if !auth.is_valid(&query, request.headers()) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "error": "Unauthorized: Invalid or missing API key. Provide via ?key=<API_KEY> query parameter, 'x-api-key' header, or 'Authorization: Bearer <API_KEY>' header."
            })),
        )
            .into_response();
    }

    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn test_auth_not_required() {
        let auth = AuthConfig::new(None);
        assert!(!auth.is_required());
        let query = HashMap::new();
        let headers = HeaderMap::new();
        assert!(auth.is_valid(&query, &headers));
    }

    #[test]
    fn test_auth_query_param() {
        let auth = AuthConfig::new(Some("secret123".into()));
        assert!(auth.is_required());

        let mut query = HashMap::new();
        let headers = HeaderMap::new();
        assert!(!auth.is_valid(&query, &headers));

        query.insert("key".into(), "secret123".into());
        assert!(auth.is_valid(&query, &headers));

        query.clear();
        query.insert("api_key".into(), "secret123".into());
        assert!(auth.is_valid(&query, &headers));
    }

    #[test]
    fn test_auth_headers() {
        let auth = AuthConfig::new(Some("secret123".into()));
        let query = HashMap::new();

        let mut headers = HeaderMap::new();
        headers.insert("x-api-key", HeaderValue::from_static("secret123"));
        assert!(auth.is_valid(&query, &headers));

        let mut headers_bearer = HeaderMap::new();
        headers_bearer.insert("authorization", HeaderValue::from_static("Bearer secret123"));
        assert!(auth.is_valid(&query, &headers_bearer));

        let mut headers_wrong = HeaderMap::new();
        headers_wrong.insert("x-api-key", HeaderValue::from_static("wrong-key"));
        assert!(!auth.is_valid(&query, &headers_wrong));
    }
}
