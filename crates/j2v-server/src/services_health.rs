use std::time::{Duration, Instant};
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServiceStatusKind {
    Connected,
    Unreachable,
    Unconfigured,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceProbeResult {
    pub name: String,
    pub status: ServiceStatusKind,
    pub endpoint: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConnectedServicesReport {
    pub aligner: ServiceProbeResult,
    pub supertonic: ServiceProbeResult,
    pub sarvam: ServiceProbeResult,
    pub all_critical_healthy: bool,
}

impl ConnectedServicesReport {
    #[allow(dead_code)]
    pub fn is_aligner_ready(&self) -> bool {
        self.aligner.status == ServiceStatusKind::Connected
    }

    #[allow(dead_code)]
    pub fn is_tts_ready(&self) -> bool {
        self.supertonic.status == ServiceStatusKind::Connected
            || self.sarvam.status == ServiceStatusKind::Connected
    }
}

impl Default for ServiceProbeResult {
    fn default() -> Self {
        Self {
            name: String::new(),
            status: ServiceStatusKind::Unconfigured,
            endpoint: String::new(),
            latency_ms: None,
            model: None,
            details: None,
            error: None,
        }
    }
}

const SERVICES_CACHE_TTL: Duration = Duration::from_secs(10);

static CACHED_SERVICES_REPORT: tokio::sync::RwLock<Option<(ConnectedServicesReport, Instant)>> =
    tokio::sync::RwLock::const_new(None);

pub struct ServicesHealthChecker {
    client: Client,
}

impl ServicesHealthChecker {
    pub fn new() -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(5))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_default();
        Self { client }
    }

    /// Resolves active configuration and probes all services concurrently with a 10s TTL cache.
    pub async fn check_all_cached(&self) -> ConnectedServicesReport {
        {
            let read = CACHED_SERVICES_REPORT.read().await;
            if let Some((ref report, ref updated_at)) = *read {
                if updated_at.elapsed() < SERVICES_CACHE_TTL {
                    return report.clone();
                }
            }
        }

        let mut write = CACHED_SERVICES_REPORT.write().await;
        if let Some((ref report, ref updated_at)) = *write {
            if updated_at.elapsed() < SERVICES_CACHE_TTL {
                return report.clone();
            }
        }

        let fresh = self.check_all().await;
        *write = Some((fresh.clone(), Instant::now()));
        fresh
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub async fn clear_cache() {
        let mut write = CACHED_SERVICES_REPORT.write().await;
        *write = None;
    }

    /// Resolves active configuration and probes all services concurrently.
    pub async fn check_all(&self) -> ConnectedServicesReport {
        let config = j2v_types::J2vConfig::load_resolved(None, None);

        let (aligner, supertonic, sarvam) = tokio::join!(
            self.probe_aligner(&config),
            self.probe_supertonic(&config),
            self.probe_sarvam(&config)
        );

        // System is fully healthy if aligner is connected (or intentionally not required)
        // and at least one TTS service is reachable
        let all_critical_healthy = aligner.status == ServiceStatusKind::Connected
            && (supertonic.status == ServiceStatusKind::Connected
                || sarvam.status == ServiceStatusKind::Connected);

        ConnectedServicesReport {
            aligner,
            supertonic,
            sarvam,
            all_critical_healthy,
        }
    }

    async fn probe_aligner(&self, config: &j2v_types::J2vConfig) -> ServiceProbeResult {
        // Resolve aligner endpoint: J2V_ALIGN_ENDPOINT -> config.align.endpoint -> default
        let explicit_env = std::env::var("J2V_ALIGN_ENDPOINT")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let config_ep = config.get_align_config().and_then(|c| c.endpoint.clone());
        let configured = explicit_env.is_some() || config_ep.is_some();

        let endpoint = explicit_env
            .or(config_ep)
            .unwrap_or_else(|| "http://127.0.0.1:7799/align".to_string());

        let start = Instant::now();

        // 1. First probe: check /health on the service base URL if available
        let health_url = if endpoint.ends_with("/align") {
            endpoint.trim_end_matches("/align").to_string() + "/health"
        } else {
            format!("{}/health", endpoint.trim_end_matches('/'))
        };

        if let Ok(res) = self.client.get(&health_url).send().await {
            let latency_ms = start.elapsed().as_millis() as u64;
            if res.status().is_success() {
                let mut model_id = None;
                if let Ok(text) = res.text().await {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
                        if let Some(m) = json.get("model").and_then(|v| v.as_str()) {
                            model_id = Some(m.to_string());
                        }
                    }
                }
                return ServiceProbeResult {
                    name: "MMS Forced Aligner".to_string(),
                    status: ServiceStatusKind::Connected,
                    endpoint,
                    latency_ms: Some(latency_ms),
                    model: model_id,
                    details: Some("HTTP aligner service is healthy and ready for word synchronization".to_string()),
                    error: None,
                };
            }
        }

        // 2. Second probe: test the endpoint directly with a GET or HEAD
        match self.client.get(&endpoint).send().await {
            Ok(res) => {
                let latency_ms = start.elapsed().as_millis() as u64;
                // HTTP 200, 400, 405, 422 indicate the HTTP server is alive and responding
                let status_code = res.status().as_u16();
                if status_code < 500 {
                    ServiceProbeResult {
                        name: "Forced Aligner".to_string(),
                        status: ServiceStatusKind::Connected,
                        endpoint,
                        latency_ms: Some(latency_ms),
                        model: None,
                        details: Some(format!("HTTP aligner endpoint responsive (status {})", status_code)),
                        error: None,
                    }
                } else {
                    ServiceProbeResult {
                        name: "Forced Aligner".to_string(),
                        status: ServiceStatusKind::Unreachable,
                        endpoint,
                        latency_ms: Some(latency_ms),
                        model: None,
                        details: None,
                        error: Some(format!("Aligner returned server error status: {}", status_code)),
                    }
                }
            }
            Err(e) => {
                let err_msg = if e.is_connect() {
                    "Connection refused — aligner service is not running".to_string()
                } else if e.is_timeout() {
                    "Connection timed out (5s limit reached)".to_string()
                } else {
                    format!("Connection error: {}", e)
                };

                ServiceProbeResult {
                    name: "Forced Aligner".to_string(),
                    status: if configured {
                        ServiceStatusKind::Unreachable
                    } else {
                        ServiceStatusKind::Unconfigured
                    },
                    endpoint,
                    latency_ms: None,
                    model: None,
                    details: if !configured {
                        Some("Default endpoint probed; run 'services/docker-compose.yaml' or configure 'align.endpoint'".to_string())
                    } else {
                        None
                    },
                    error: Some(err_msg),
                }
            }
        }
    }

    async fn probe_supertonic(&self, config: &j2v_types::J2vConfig) -> ServiceProbeResult {
        let explicit_env = std::env::var("SUPERTONIC_ENDPOINT")
            .ok()
            .or_else(|| std::env::var("SUPERTONIC_BASE_URL").ok())
            .filter(|s| !s.trim().is_empty());
        let config_ep = config
            .tts
            .as_ref()
            .and_then(|t| t.services.get("supertonic-local"))
            .and_then(|s| s.base_url.clone());
        let configured = explicit_env.is_some() || config_ep.is_some();

        let endpoint = explicit_env
            .or(config_ep)
            .unwrap_or_else(|| "http://127.0.0.1:7788/v1".to_string());

        let start = Instant::now();

        // 1. Try probing base URL /docs or /health
        let base_url = endpoint.trim_end_matches('/').to_string();

        let docs_url = format!("{}/docs", base_url);
        if let Ok(res) = self.client.get(&docs_url).send().await {
            let latency_ms = start.elapsed().as_millis() as u64;
            if res.status().is_success() {
                return ServiceProbeResult {
                    name: "Supertonic TTS".to_string(),
                    status: ServiceStatusKind::Connected,
                    endpoint,
                    latency_ms: Some(latency_ms),
                    model: Some("supertonic-3".to_string()),
                    details: Some("Supertonic neural TTS service is online".to_string()),
                    error: None,
                };
            }
        }

        // 2. Direct probe of the OpenAI-compatible speech endpoint path
        let speech_url = format!("{}/audio/speech", base_url);
        match self.client.get(&speech_url).send().await {
            Ok(res) => {
                let latency_ms = start.elapsed().as_millis() as u64;
                let status_code = res.status().as_u16();
                // 405 Method Not Allowed is expected for GET on a POST speech endpoint
                if status_code < 500 {
                    ServiceProbeResult {
                        name: "Supertonic TTS".to_string(),
                        status: ServiceStatusKind::Connected,
                        endpoint,
                        latency_ms: Some(latency_ms),
                        model: Some("supertonic-3".to_string()),
                        details: Some("Supertonic server is listening and ready".to_string()),
                        error: None,
                    }
                } else {
                    ServiceProbeResult {
                        name: "Supertonic TTS".to_string(),
                        status: ServiceStatusKind::Unreachable,
                        endpoint,
                        latency_ms: Some(latency_ms),
                        model: None,
                        details: None,
                        error: Some(format!("Supertonic returned server error status: {}", status_code)),
                    }
                }
            }
            Err(e) => {
                let err_msg = if e.is_connect() {
                    "Connection refused — Supertonic service is not running".to_string()
                } else if e.is_timeout() {
                    "Connection timed out (5s limit reached)".to_string()
                } else {
                    format!("Connection error: {}", e)
                };

                ServiceProbeResult {
                    name: "Supertonic TTS".to_string(),
                    status: if configured {
                        ServiceStatusKind::Unreachable
                    } else {
                        ServiceStatusKind::Unconfigured
                    },
                    endpoint,
                    latency_ms: None,
                    model: None,
                    details: if !configured {
                        Some("Default endpoint probed; run 'docker compose up supertonic' or configure 'tts.services.supertonic-local.baseUrl'".to_string())
                    } else {
                        None
                    },
                    error: Some(err_msg),
                }
            }
        }
    }

    async fn probe_sarvam(&self, config: &j2v_types::J2vConfig) -> ServiceProbeResult {
        let svc = config
            .tts
            .as_ref()
            .and_then(|t| t.services.get("sarvam"));
        let env_key = std::env::var("SARVAM_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let config_key = svc.and_then(|s| s.api_key.clone());

        let has_key = env_key.is_some() || config_key.is_some();

        let endpoint = std::env::var("SARVAM_BASE_URL")
            .ok()
            .or_else(|| svc.and_then(|s| s.base_url.clone()))
            .unwrap_or_else(|| "https://api.sarvam.ai".to_string());

        if !has_key {
            return ServiceProbeResult {
                name: "Sarvam AI (Indic TTS)".to_string(),
                status: ServiceStatusKind::Unconfigured,
                endpoint,
                latency_ms: None,
                model: None,
                details: Some("No SARVAM_API_KEY configured (optional for Indic languages)".to_string()),
                error: None,
            };
        }

        // Ping Sarvam AI API root
        let start = Instant::now();
        match self.client.get(&endpoint).send().await {
            Ok(res) => {
                let latency_ms = start.elapsed().as_millis() as u64;
                ServiceProbeResult {
                    name: "Sarvam AI (Indic TTS)".to_string(),
                    status: ServiceStatusKind::Connected,
                    endpoint,
                    latency_ms: Some(latency_ms),
                    model: Some("bulbul:v4-flash".to_string()),
                    details: Some(format!("API key configured, gateway reachable (status {})", res.status())),
                    error: None,
                }
            }
            Err(e) => ServiceProbeResult {
                name: "Sarvam AI (Indic TTS)".to_string(),
                status: ServiceStatusKind::Unreachable,
                endpoint,
                latency_ms: None,
                model: None,
                details: None,
                error: Some(format!("Gateway unreachable: {}", e)),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{routing::get, Json, Router};
    use serde_json::json;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn test_services_health_report_defaults() {
        let report = ConnectedServicesReport::default();
        assert!(!report.is_aligner_ready());
        assert!(!report.is_tts_ready());

        let json = serde_json::to_value(&report).expect("serialize report");
        assert_eq!(json["allCriticalHealthy"].as_bool(), Some(false));
        assert_eq!(json["aligner"]["status"].as_str(), Some("unconfigured"));
    }

    #[tokio::test]
    async fn test_probe_offline_endpoint_graceful() {
        let checker = ServicesHealthChecker::new();
        let fake_config = j2v_types::J2vConfig {
            align: Some(j2v_types::AlignConfig {
                endpoint: Some("http://127.0.0.1:59998/align".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };

        let result = checker.probe_aligner(&fake_config).await;
        assert_eq!(result.status, ServiceStatusKind::Unreachable);
        assert!(result.error.is_some());
    }

    #[tokio::test]
    async fn test_probe_mock_aligner_connected() {
        // Spin up a mock aligner server
        let app = Router::new().route("/health", get(|| async {
            Json(json!({
                "ok": true,
                "model": "mms-300m-mock-aligner"
            }))
        }));

        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind listener");
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let checker = ServicesHealthChecker::new();
        let config = j2v_types::J2vConfig {
            align: Some(j2v_types::AlignConfig {
                endpoint: Some(format!("http://127.0.0.1:{}/align", port)),
                ..Default::default()
            }),
            ..Default::default()
        };

        let result = checker.probe_aligner(&config).await;
        assert_eq!(result.status, ServiceStatusKind::Connected);
        assert_eq!(result.model.as_deref(), Some("mms-300m-mock-aligner"));
        assert!(result.latency_ms.is_some());
    }

    #[tokio::test]
    async fn test_probe_mock_supertonic_connected() {
        // Spin up a mock supertonic server (e.g. /docs)
        let app = Router::new().route("/docs", get(|| async {
            "FastAPI documentation"
        }));

        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind listener");
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let checker = ServicesHealthChecker::new();
        let config = j2v_types::J2vConfig {
            tts: Some(j2v_types::TtsConfig {
                services: [(
                    "supertonic-local".to_string(),
                    j2v_types::TtsServiceDefinition {
                        kind: Some(j2v_types::TtsServiceKind::OpenaiCompatible),
                        display_name: None,
                        enabled: true,
                        base_url: Some(format!("http://127.0.0.1:{}", port)),
                        api_key: None,
                        api_key_env: None,
                        timeout_ms: None,
                        default_model: Some("supertonic-3".to_string()),
                        models: Vec::new(),
                        ..Default::default()
                    },
                )]
                .into_iter()
                .collect(),
                ..Default::default()
            }),
            ..Default::default()
        };

        let result = checker.probe_supertonic(&config).await;
        assert_eq!(result.status, ServiceStatusKind::Connected);
        assert!(result.latency_ms.is_some());
    }
}
