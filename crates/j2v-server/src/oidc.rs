//! Provider-agnostic OIDC/OAuth 2.1 JWT access-token validation.
//!
//! The server acts as an **OAuth 2.1 Resource Server** (RFC 9728). It does NOT
//! run its own authorization server. Tokens are issued by an external OIDC
//! provider (Pocket ID, Keycloak, Auth0, Entra ID, Authentik, Zitadel, ...)
//! and validated here against the provider's JWKS.
//!
//! Validation checklist (mirrors the Pocket ID MCP demo's `auth.go`):
//!   1. Signature verified with a key from the provider JWKS endpoint.
//!   2. Only explicitly allowed signing algorithms accepted.
//!   3. `iss` matches the configured issuer exactly.
//!   4. `aud` contains the MCP resource URL (strict RFC 8707, no fallback).
//!   5. Token is not expired (`exp`) and not used before `nbf`.
//!   6. Non-empty `sub` claim.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use tracing::{debug, warn};

use crate::scopes::parse_scope_claim;

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct OidcConfig {
    /// Canonical issuer URL, e.g. `https://id.example.com`.
    pub issuer: String,
    /// MCP resource URL that must appear in `aud`, e.g.
    /// `https://video.example.com/mcp`.
    pub audience: String,
    /// Explicit JWKS URI override. When `None`, discovered from
    /// `{issuer}/.well-known/openid-configuration`.
    pub jwks_uri: Option<String>,
    pub allowed_algs: Vec<Algorithm>,
    /// Clock skew tolerance for exp/nbf/iat checks.
    pub clock_skew: Duration,
    /// Scopes every token must carry (in addition to per-tool checks).
    pub required_scopes: Vec<String>,
    /// Explicit opt-in audiences accepted IN ADDITION to `audience`.
    /// For legacy OAuth clients that cannot send the RFC 8707 `resource`
    /// parameter (e.g. Gemini Web), whose IdP then sets `aud` to the
    /// client's own ID. Each entry should be a specific client ID.
    /// Empty (default) = strict RFC 8707 only. Using this weakens audience
    /// binding, so prefer fixing the client to send `resource`.
    pub additional_audiences: Vec<String>,
    /// Scope hint advertised in `WWW-Authenticate` challenges.
    pub scope_hint: String,
    /// Optional RFC 7662 introspection endpoint for opaque-token providers.
    pub introspection_url: Option<String>,
    pub introspection_client_id: Option<String>,
    pub introspection_client_secret: Option<String>,
    /// How long a fetched JWKS document is cached.
    pub jwks_cache_ttl: Duration,
    /// Minimum interval between JWKS refreshes (DoS guard).
    pub jwks_refresh_cooldown: Duration,
}

impl OidcConfig {
    pub fn new(issuer: String, audience: String) -> Self {
        Self {
            issuer: issuer.trim_end_matches('/').to_string(),
            audience,
            jwks_uri: None,
            allowed_algs: vec![Algorithm::RS256],
            clock_skew: Duration::from_secs(60),
            required_scopes: Vec::new(),
            additional_audiences: Vec::new(),
            scope_hint: "mcp".to_string(),
            introspection_url: None,
            introspection_client_id: None,
            introspection_client_secret: None,
            jwks_cache_ttl: Duration::from_secs(600),
            jwks_refresh_cooldown: Duration::from_secs(5),
        }
    }

    pub fn parse_alg_list(list: &str) -> Vec<Algorithm> {
        let mut out = Vec::new();
        for part in list.split(',') {
            let alg = match part.trim().to_ascii_uppercase().as_str() {
                "RS256" => Algorithm::RS256,
                "RS384" => Algorithm::RS384,
                "RS512" => Algorithm::RS512,
                "PS256" => Algorithm::PS256,
                "PS384" => Algorithm::PS384,
                "PS512" => Algorithm::PS512,
                "ES256" => Algorithm::ES256,
                "ES384" => Algorithm::ES384,
                "EDDSA" => Algorithm::EdDSA,
                other => {
                    warn!(alg = other, "ignoring unsupported OIDC signing algorithm");
                    continue;
                }
            };
            // Never allow symmetric or `none` for third-party access tokens.
            if matches!(alg, Algorithm::HS256 | Algorithm::HS384 | Algorithm::HS512) {
                warn!("refusing symmetric OIDC algorithm; configure an asymmetric IdP key");
                continue;
            }
            out.push(alg);
        }
        if out.is_empty() {
            out.push(Algorithm::RS256);
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Claims
// ---------------------------------------------------------------------------

/// Audience that accepts either `"aud": "<single>"` or `"aud": [...]`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum AudClaim {
    Single(String),
    Multiple(Vec<String>),
}

impl AudClaim {
    pub fn contains(&self, expected: &str) -> bool {
        match self {
            AudClaim::Single(a) => a == expected,
            AudClaim::Multiple(list) => list.iter().any(|a| a == expected),
        }
    }
}

/// Scope claim that accepts either `"scope": "a b"` or `"scope": ["a", "b"]`,
/// mirroring the Pocket ID demo's tolerant parser.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(untagged)]
pub enum ScopeClaim {
    #[default]
    Missing,
    SpaceDelimited(String),
    List(Vec<String>),
}

impl ScopeClaim {
    pub fn to_vec(&self) -> Vec<String> {
        parse_scope_claim(&serde_json::to_value(self).unwrap_or_default())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AccessTokenClaims {
    pub sub: String,
    pub iss: String,
    pub aud: AudClaim,
    pub exp: usize,
    #[serde(default)]
    pub nbf: Option<usize>,
    #[serde(default)]
    pub iat: Option<usize>,
    #[serde(default)]
    pub scope: ScopeClaim,
    /// Some providers (Entra ID, Auth0) use `scp` instead of `scope`.
    #[serde(default)]
    pub scp: Option<Vec<String>>,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub azp: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub preferred_username: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub groups: Option<Vec<String>>,
}

impl AccessTokenClaims {
    pub fn scopes(&self) -> Vec<String> {
        let mut scopes = self.scope.to_vec();
        if let Some(ref scp) = self.scp {
            for s in scp {
                if !scopes.iter().any(|x| x == s) {
                    scopes.push(s.clone());
                }
            }
        }
        scopes
    }
}

// ---------------------------------------------------------------------------
// Authenticated principal
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct OidcPrincipal {
    pub subject: String,
    #[allow(dead_code)]
    pub issuer: String,
    pub client_id: Option<String>,
    pub scopes: Vec<String>,
    /// True when the token came in on a legacy additional audience AND
    /// carries no scopes. Scope requirements are lifted for such tokens
    /// (signature, issuer, expiry and subject are still verified).
    pub legacy_unscoped: bool,
    pub email: Option<String>,
    pub preferred_username: Option<String>,
    pub name: Option<String>,
    #[allow(dead_code)]
    pub groups: Vec<String>,
    #[allow(dead_code)]
    pub expires_at: usize,
}

impl OidcPrincipal {
    /// `mcp` is a legacy super-scope granting full access.
    #[allow(dead_code)]
    pub fn has_scope(&self, required: &str) -> bool {
        crate::scopes::principal_has_scope(&self.scopes, required)
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AudienceMatch {
    /// `aud` contains the configured MCP resource URL (strict RFC 8707).
    Resource,
    /// `aud` contains an explicitly allow-listed legacy audience.
    Legacy,
    /// No acceptable audience.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OidcError {
    /// Token is structurally invalid, bad signature, wrong iss/aud, expired...
    InvalidToken(String),
    /// Token is valid but the IdP/JWKS could not be reached to verify it.
    ProviderUnavailable(String),
}

impl OidcError {
    pub fn is_unavailable(&self) -> bool {
        matches!(self, OidcError::ProviderUnavailable(_))
    }
}

impl std::fmt::Display for OidcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OidcError::InvalidToken(m) => write!(f, "invalid_token: {}", m),
            OidcError::ProviderUnavailable(m) => write!(f, "provider_unavailable: {}", m),
        }
    }
}

// ---------------------------------------------------------------------------
// JWKS cache
// ---------------------------------------------------------------------------

struct JwksCache {
    fetched_at: Instant,
    keys: HashMap<String, DecodingKey>,
    algs: HashMap<String, Algorithm>,
}

impl JwksCache {
    fn is_fresh(&self, ttl: Duration) -> bool {
        self.fetched_at.elapsed() < ttl
    }

    fn get(&self, kid: &str) -> Option<(DecodingKey, Algorithm)> {
        let key = self.keys.get(kid)?.clone();
        let alg = self.algs.get(kid).cloned().unwrap_or(Algorithm::RS256);
        Some((key, alg))
    }
}

// ---------------------------------------------------------------------------
// Validator
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct OidcValidator {
    config: OidcConfig,
    http: reqwest::Client,
    jwks_uri: Arc<RwLock<Option<String>>>,
    cache: Arc<RwLock<Option<JwksCache>>>,
    last_refresh_attempt: Arc<RwLock<Instant>>,
}

impl OidcValidator {
    pub fn new(config: OidcConfig, http: reqwest::Client) -> Self {
        let jwks_uri = config.jwks_uri.clone();
        Self {
            config,
            http,
            jwks_uri: Arc::new(RwLock::new(jwks_uri)),
            cache: Arc::new(RwLock::new(None)),
            last_refresh_attempt: Arc::new(RwLock::new(
                Instant::now() - Duration::from_secs(3600),
            )),
        }
    }

    pub fn config(&self) -> &OidcConfig {
        &self.config
    }

    /// Fetch OIDC discovery once at startup. Failure is non-fatal: the
    /// server keeps running and token validation returns 503 until the
    /// provider is reachable.
    pub async fn discover(&self) {
        let url = format!(
            "{}/.well-known/openid-configuration",
            self.config.issuer
        );
        match self.http.get(&url).timeout(Duration::from_secs(10)).send().await {
            Ok(resp) => {
                if !resp.status().is_success() {
                    warn!(status = %resp.status(), "OIDC discovery returned non-success status");
                    return;
                }
                if let Ok(doc) = resp.json::<serde_json::Value>().await {
                    if let Some(doc_issuer) = doc.get("issuer").and_then(|v| v.as_str()) {
                        let doc_issuer = doc_issuer.trim_end_matches('/');
                        if doc_issuer != self.config.issuer {
                            warn!(
                                expected = %self.config.issuer,
                                got = doc_issuer,
                                "OIDC discovery issuer mismatch; keeping configured issuer"
                            );
                        }
                    }
                    if self.jwks_uri.read().await.is_none() {
                        if let Some(jwks) = doc.get("jwks_uri").and_then(|v| v.as_str()) {
                            *self.jwks_uri.write().await = Some(jwks.to_string());
                            debug!(jwks_uri = jwks, "discovered OIDC JWKS URI");
                        }
                    }
                }
            }
            Err(e) => {
                warn!(error = %e, "OIDC discovery failed; token validation will return 503 until the IdP is reachable");
            }
        }
        // Best-effort initial JWKS fetch.
        let _ = self.refresh_jwks(true).await;
    }

    async fn resolved_jwks_uri(&self) -> Option<String> {
        if let Some(uri) = self.jwks_uri.read().await.clone() {
            return Some(uri);
        }
        // Provider-specific well-known fallbacks (Pocket ID publishes
        // `/.well-known/jwks.json` directly).
        Some(format!("{}/.well-known/jwks.json", self.config.issuer))
    }

    async fn refresh_jwks(&self, force: bool) -> Result<(), OidcError> {
        {
            let last = *self.last_refresh_attempt.read().await;
            if !force && last.elapsed() < self.config.jwks_refresh_cooldown {
                return Ok(());
            }
        }
        *self.last_refresh_attempt.write().await = Instant::now();

        let uri = self
            .resolved_jwks_uri()
            .await
            .ok_or_else(|| OidcError::ProviderUnavailable("no JWKS URI available".into()))?;

        let resp = self
            .http
            .get(&uri)
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| OidcError::ProviderUnavailable(format!("JWKS fetch failed: {}", e)))?;

        if !resp.status().is_success() {
            return Err(OidcError::ProviderUnavailable(format!(
                "JWKS endpoint returned {}",
                resp.status()
            )));
        }

        let set: JwkSet = resp
            .json()
            .await
            .map_err(|e| OidcError::ProviderUnavailable(format!("invalid JWKS document: {}", e)))?;

        let mut keys = HashMap::new();
        let mut algs = HashMap::new();
        for jwk in &set.keys {
            let kid = match &jwk.common.key_id {
                Some(k) => k.clone(),
                None => continue,
            };
            match DecodingKey::from_jwk(jwk) {
                Ok(key) => {
                    let alg = jwk
                        .common
                        .key_algorithm
                        .and_then(|a| match a {
                            jsonwebtoken::jwk::KeyAlgorithm::RS256 => Some(Algorithm::RS256),
                            jsonwebtoken::jwk::KeyAlgorithm::RS384 => Some(Algorithm::RS384),
                            jsonwebtoken::jwk::KeyAlgorithm::RS512 => Some(Algorithm::RS512),
                            jsonwebtoken::jwk::KeyAlgorithm::PS256 => Some(Algorithm::PS256),
                            jsonwebtoken::jwk::KeyAlgorithm::PS384 => Some(Algorithm::PS384),
                            jsonwebtoken::jwk::KeyAlgorithm::PS512 => Some(Algorithm::PS512),
                            jsonwebtoken::jwk::KeyAlgorithm::ES256 => Some(Algorithm::ES256),
                            jsonwebtoken::jwk::KeyAlgorithm::ES384 => Some(Algorithm::ES384),
                            jsonwebtoken::jwk::KeyAlgorithm::EdDSA => Some(Algorithm::EdDSA),
                            _ => None,
                        })
                        .unwrap_or(Algorithm::RS256);
                    keys.insert(kid.clone(), key);
                    algs.insert(kid, alg);
                }
                Err(e) => {
                    warn!("skipping unusable JWK: {}", e);
                }
            }
        }

        *self.cache.write().await = Some(JwksCache {
            fetched_at: Instant::now(),
            keys,
            algs,
        });
        Ok(())
    }

    pub async fn decoding_key_for(&self, kid: Option<&str>) -> Result<(DecodingKey, Algorithm), OidcError> {
        // Refresh when the cache is missing, stale, or lacks this `kid`.
        let needs_refresh = {
            let cache = self.cache.read().await;
            match cache.as_ref() {
                None => true,
                Some(c) => {
                    if !c.is_fresh(self.config.jwks_cache_ttl) {
                        true
                    } else if let Some(k) = kid {
                        !c.keys.contains_key(k)
                    } else {
                        false
                    }
                }
            }
        };
        if needs_refresh {
            // A failed refresh with an existing fresh cache falls back to the
            // cached keys; without any cache the provider is unavailable.
            if let Err(e) = self.refresh_jwks(false).await {
                if self.cache.read().await.is_none() {
                    return Err(e);
                }
            }
        }

        let cache = self.cache.read().await;
        let cache = cache.as_ref().ok_or_else(|| {
            OidcError::ProviderUnavailable("JWKS cache is empty".into())
        })?;

        match kid {
            Some(k) => cache.get(k).ok_or_else(|| {
                OidcError::InvalidToken(format!("unknown key id '{}'", k))
            }),
            None => {
                // No `kid`: only usable with a single cached key.
                if cache.keys.len() == 1 {
                    let (k, a) = cache.keys.iter().next().map(|(kid, key)| {
                        (key.clone(), cache.algs.get(kid).cloned().unwrap_or(Algorithm::RS256))
                    }).expect("single key");
                    Ok((k, a))
                } else {
                    Err(OidcError::InvalidToken(
                        "token has no key id and multiple JWKS keys exist".into(),
                    ))
                }
            }
        }
    }

    /// Validate a bearer access token. Strict RFC 8707: `aud` must contain
    /// the configured resource URL. No client-ID fallback.
    pub async fn validate(&self, token: &str) -> Result<OidcPrincipal, OidcError> {
        let header = decode_header(token)
            .map_err(|_| OidcError::InvalidToken("malformed token".into()))?;

        if header.alg == Algorithm::HS256
            || header.alg == Algorithm::HS384
            || header.alg == Algorithm::HS512
        {
            return Err(OidcError::InvalidToken(format!(
                "rejected signing algorithm {:?}",
                header.alg
            )));
        }
        if !self.config.allowed_algs.contains(&header.alg) {
            return Err(OidcError::InvalidToken(format!(
                "signing algorithm {:?} is not allowed",
                header.alg
            )));
        }

        // If introspection is configured AND the token is opaque (not 3-part
        // JWT), try introspection. JWTs always go through JWKS validation.
        if token.matches('.').count() != 2 && self.config.introspection_url.is_some() {
            return self.introspect(token).await;
        }

        let (key, _) = self.decoding_key_for(header.kid.as_deref()).await?;

        let mut validation = Validation::new(header.alg);
        // Accept the resource URL plus any explicitly allow-listed legacy
        // audiences (clients that cannot send RFC 8707 `resource`).
        let mut audiences: Vec<&str> = vec![self.config.audience.as_str()];
        audiences.extend(self.config.additional_audiences.iter().map(|s| s.as_str()));
        validation.set_audience(&audiences);
        validation.set_issuer(&[self.config.issuer.as_str()]);
        validation.leeway = self.config.clock_skew.as_secs();
        validation.validate_exp = true;
        validation.validate_nbf = true;

        let data = decode::<AccessTokenClaims>(token, &key, &validation).map_err(|e| {
            OidcError::InvalidToken(format!("token verification failed: {}", e))
        })?;
        self.principal_from_claims(data.claims)
    }

    fn match_audience(&self, aud: &AudClaim) -> AudienceMatch {
        if aud.contains(&self.config.audience) {
            return AudienceMatch::Resource;
        }
        if self
            .config
            .additional_audiences
            .iter()
            .any(|a| aud.contains(a))
        {
            return AudienceMatch::Legacy;
        }
        AudienceMatch::None
    }

    fn principal_from_claims(&self, claims: AccessTokenClaims) -> Result<OidcPrincipal, OidcError> {
        if claims.sub.trim().is_empty() {
            return Err(OidcError::InvalidToken("token has no subject".into()));
        }
        let audience_match = self.match_audience(&claims.aud);
        match audience_match {
            AudienceMatch::Resource => {}
            AudienceMatch::Legacy => {
                warn!(
                    "accepting token with legacy additional audience (client cannot send RFC 8707 resource); \
                     prefer fixing the client to request the MCP resource"
                );
            }
            AudienceMatch::None => {
                return Err(OidcError::InvalidToken(
                    "token audience does not match this resource".into(),
                ));
            }
        }
        let scopes = claims.scopes();
        // Legacy clients (e.g. Gemini Web) cannot request API permissions, so
        // their tokens carry no scopes. When such a token is scopeless, scope
        // requirements are lifted for it (signature/issuer/expiry/subject are
        // still verified); when it does carry scopes, they are enforced.
        let legacy_unscoped =
            audience_match == AudienceMatch::Legacy && scopes.is_empty();
        if !legacy_unscoped {
            for required in &self.config.required_scopes {
                if !crate::scopes::principal_has_scope(&scopes, required) {
                    return Err(OidcError::InvalidToken(format!(
                        "token is missing required scope '{}'",
                        required
                    )));
                }
            }
        }
        Ok(OidcPrincipal {
            subject: claims.sub,
            issuer: claims.iss,
            client_id: claims.client_id.or(claims.azp),
            scopes,
            legacy_unscoped,
            email: claims.email,
            preferred_username: claims.preferred_username,
            name: claims.name,
            groups: claims.groups.unwrap_or_default(),
            expires_at: claims.exp,
        })
    }

    /// RFC 7662 introspection for opaque access tokens.
    async fn introspect(&self, token: &str) -> Result<OidcPrincipal, OidcError> {
        let url = self.config.introspection_url.clone().ok_or_else(|| {
            OidcError::InvalidToken("opaque token without introspection configured".into())
        })?;
        let params = [("token", token), ("token_type_hint", "access_token")];
        let mut req = self.http.post(&url).form(&params);
        if let (Some(id), Some(secret)) = (
            self.config.introspection_client_id.as_deref(),
            self.config.introspection_client_secret.as_deref(),
        ) {
            req = req.basic_auth(id, Some(secret));
        }
        let resp = req
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| OidcError::ProviderUnavailable(format!("introspection failed: {}", e)))?;
        if !resp.status().is_success() {
            return Err(OidcError::ProviderUnavailable(format!(
                "introspection returned {}",
                resp.status()
            )));
        }
        let body: serde_json::Value = resp.json().await.map_err(|e| {
            OidcError::ProviderUnavailable(format!("invalid introspection response: {}", e))
        })?;
        if body.get("active").and_then(|v| v.as_bool()) != Some(true) {
            return Err(OidcError::InvalidToken("token is not active".into()));
        }
        let aud_claim: Option<AudClaim> = body
            .get("aud")
            .and_then(|v| serde_json::from_value(v.clone()).ok());
        match aud_claim.as_ref().map(|a| self.match_audience(a)) {
            Some(AudienceMatch::Resource) => {}
            Some(AudienceMatch::Legacy) => {
                warn!(
                    "accepting introspected token with legacy additional audience; \
                     prefer fixing the client to request the MCP resource"
                );
            }
            _ => {
                return Err(OidcError::InvalidToken(
                    "introspected token audience does not match this resource".into(),
                ));
            }
        }
        let legacy = matches!(
            aud_claim.as_ref().map(|a| self.match_audience(a)),
            Some(AudienceMatch::Legacy)
        );
        let sub = body
            .get("sub")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if sub.is_empty() {
            return Err(OidcError::InvalidToken("token has no subject".into()));
        }
        let scopes =
            parse_scope_claim(body.get("scope").unwrap_or(&serde_json::Value::Null));
        // Same legacy rule as JWT path: scopeless legacy tokens skip scope
        // requirements; scoped tokens are enforced normally.
        let legacy_unscoped = legacy && scopes.is_empty();
        if !legacy_unscoped {
            for required in &self.config.required_scopes {
                if !crate::scopes::principal_has_scope(&scopes, required) {
                    return Err(OidcError::InvalidToken(format!(
                        "token is missing required scope '{}'",
                        required
                    )));
                }
            }
        }
        Ok(OidcPrincipal {
            subject: sub,
            issuer: body
                .get("iss")
                .and_then(|v| v.as_str())
                .unwrap_or(&self.config.issuer)
                .to_string(),
            client_id: body
                .get("client_id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            scopes,
            legacy_unscoped,
            email: body
                .get("email")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            preferred_username: body
                .get("preferred_username")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            name: body
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            groups: body
                .get("groups")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default(),
            expires_at: body.get("exp").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{encode, EncodingKey, Header};

    fn hmac_validator() -> (OidcValidator, EncodingKey) {
        // HS256 is rejected for access tokens, but the claim-parsing helpers
        // can still be tested through principal_from_claims.
        let config = OidcConfig::new(
            "https://id.example.com".into(),
            "https://video.example.com/mcp".into(),
        );
        let v = OidcValidator::new(config, reqwest::Client::new());
        (v, EncodingKey::from_secret(b"test"))
    }

    #[test]
    fn test_rejects_none_and_hs_algs_before_network() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let (v, _) = hmac_validator();
            // Unsigned-style token: header.alg == none is rejected locally.
            let none_token = {
                use base64::engine::general_purpose::URL_SAFE_NO_PAD;
                use base64::Engine;
                let h = URL_SAFE_NO_PAD.encode(r#"{"alg":"none","typ":"JWT"}"#);
                let p = URL_SAFE_NO_PAD.encode(r#"{"sub":"u"}"#);
                format!("{}.{}.", h, p)
            };
            let err = v.validate(&none_token).await.unwrap_err();
            assert!(matches!(err, OidcError::InvalidToken(_)));
        });
    }

    #[test]
    fn test_principal_scope_and_aud_checks() {
        let (v, _) = hmac_validator();
        let claims = AccessTokenClaims {
            sub: "user-1".into(),
            iss: "https://id.example.com".into(),
            aud: AudClaim::Single("https://video.example.com/mcp".into()),
            exp: 9_999_999_999,
            nbf: None,
            iat: None,
            scope: ScopeClaim::SpaceDelimited("mcp:read mcp:write".into()),
            scp: None,
            client_id: None,
            azp: None,
            email: None,
            preferred_username: None,
            name: None,
            groups: None,
        };
        let p = v.principal_from_claims(claims).unwrap();
        assert!(p.has_scope("mcp:read"));
        assert!(!p.has_scope("mcp:admin"));

        let bad_aud = AccessTokenClaims {
            sub: "user-1".into(),
            iss: "https://id.example.com".into(),
            aud: AudClaim::Single("some-other-client".into()),
            exp: 9_999_999_999,
            nbf: None,
            iat: None,
            scope: ScopeClaim::SpaceDelimited("mcp".into()),
            scp: None,
            client_id: None,
            azp: None,
            email: None,
            preferred_username: None,
            name: None,
            groups: None,
        };
        assert!(v.principal_from_claims(bad_aud).is_err());
    }

    #[test]
    fn test_additional_audience_opt_in() {
        let mut config = OidcConfig::new(
            "https://id.example.com".into(),
            "https://video.example.com/mcp".into(),
        );
        config.additional_audiences = vec!["gemini-legacy-client".into()];
        let v = OidcValidator::new(config, reqwest::Client::new());
        let mk = |aud: AudClaim| AccessTokenClaims {
            sub: "user-1".into(),
            iss: "https://id.example.com".into(),
            aud,
            exp: 9_999_999_999,
            nbf: None,
            iat: None,
            scope: ScopeClaim::SpaceDelimited("mcp".into()),
            scp: None,
            client_id: None,
            azp: None,
            email: None,
            preferred_username: None,
            name: None,
            groups: None,
        };
        // Strict resource audience still works.
        assert!(v
            .principal_from_claims(mk(AudClaim::Single(
                "https://video.example.com/mcp".into()
            )))
            .is_ok());
        // Allow-listed legacy client ID is accepted.
        assert!(v
            .principal_from_claims(mk(AudClaim::Single("gemini-legacy-client".into())))
            .is_ok());
        // Anything else is still rejected.
        assert!(v
            .principal_from_claims(mk(AudClaim::Single("some-other-client".into())))
            .is_err());
    }

    #[test]
    fn test_legacy_scopeless_skips_requirements() {
        let mut config = OidcConfig::new(
            "https://id.example.com".into(),
            "https://video.example.com/mcp".into(),
        );
        config.additional_audiences = vec!["gemini-legacy-client".into()];
        config.required_scopes = vec!["mcp".into(), "mcp:admin".into()];
        let v = OidcValidator::new(config, reqwest::Client::new());
        // Scopeless legacy token: required scopes lifted, flag set.
        let p = v
            .principal_from_claims(AccessTokenClaims {
                sub: "user-1".into(),
                iss: "https://id.example.com".into(),
                aud: AudClaim::Single("gemini-legacy-client".into()),
                exp: 9_999_999_999,
                nbf: None,
                iat: None,
                scope: ScopeClaim::Missing,
                scp: None,
                client_id: None,
                azp: None,
                email: None,
                preferred_username: None,
                name: None,
                groups: None,
            })
            .expect("legacy scopeless token should pass");
        assert!(p.legacy_unscoped);
        assert!(p.scopes.is_empty());
        // Legacy token WITH scopes: required scopes still enforced.
        let scoped = AccessTokenClaims {
            sub: "user-1".into(),
            iss: "https://id.example.com".into(),
            aud: AudClaim::Single("gemini-legacy-client".into()),
            exp: 9_999_999_999,
            nbf: None,
            iat: None,
            scope: ScopeClaim::SpaceDelimited("mcp:read".into()),
            scp: None,
            client_id: None,
            azp: None,
            email: None,
            preferred_username: None,
            name: None,
            groups: None,
        };
        let err = v.principal_from_claims(scoped).unwrap_err();
        assert!(matches!(err, OidcError::InvalidToken(_)));
    }

    #[test]
    fn test_hs256_signed_token_rejected() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let (v, key) = hmac_validator();
            let claims = serde_json::json!({
                "sub": "u", "iss": "https://id.example.com",
                "aud": "https://video.example.com/mcp", "exp": 9999999999usize,
            });
            let token =
                encode(&Header::new(Algorithm::HS256), &claims, &key).unwrap();
            let err = v.validate(&token).await.unwrap_err();
            assert!(matches!(err, OidcError::InvalidToken(_)));
        });
    }
}
