//! `ProxmoxApi` over HTTPS with an API token (`reqwest` + rustls).

use std::{fmt, time::Duration};

use async_trait::async_trait;
use reqwest::{StatusCode, header};
use secrecy::{ExposeSecret, SecretString};
use serde::de::DeserializeOwned;

use super::{
    api::{ProxmoxApi, valid_node_name},
    power::{PowerApi, ProxmoxTask, SHUTDOWN_TIMEOUT_SECS, encode_segment, valid_upid},
    raw,
};
use crate::{
    domain::{InstanceType, PowerAction},
    error::{ApiErrorCode, AppError, AppResult},
};

pub struct ClientOptions {
    /// e.g. `https://10.10.0.11:8006/api2/json`
    pub api_url: String,
    /// `user@realm!tokenid`
    pub token_id: String,
    pub token_secret: SecretString,
    /// PEM bundle that replaces the system roots for this client (self-signed clusters).
    pub ca_pem: Option<Vec<u8>>,
    pub verify_tls: bool,
    pub timeout: Duration,
}

pub struct HttpProxmox {
    http: reqwest::Client,
    base: String,
    /// Shown in messages and logs: scheme + host + port only.
    host: String,
    timeout: Duration,
}

impl fmt::Debug for HttpProxmox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpProxmox")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

/// `user@realm!tokenid`: realm and token name are required.
pub fn valid_token_id(id: &str) -> bool {
    let Some((user, token)) = id.split_once('!') else {
        return false;
    };
    let Some((name, realm)) = user.rsplit_once('@') else {
        return false;
    };
    let ok = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    !name.is_empty() && ok(realm) && ok(token)
}

impl HttpProxmox {
    /// Fails with a message fit for the logs and `/connection` (no secret in it).
    pub fn new(opts: ClientOptions) -> Result<Self, String> {
        if !valid_token_id(&opts.token_id) {
            return Err(
                "PROXMOX_TOKEN_ID must look like user@realm!tokenname (e.g. calm@pve!dashboard)."
                    .into(),
            );
        }
        let secret = opts.token_secret.expose_secret();
        if secret.trim().is_empty() || secret.chars().any(|c| c.is_control() || c == ' ') {
            return Err("PROXMOX_TOKEN_SECRET is empty or contains spaces.".into());
        }
        let base = opts.api_url.trim_end_matches('/').to_owned();
        let url = reqwest::Url::parse(&base)
            .map_err(|_| "PROXMOX_API_URL is not a valid URL.".to_owned())?;
        let host = format!(
            "{}://{}:{}",
            url.scheme(),
            url.host_str().unwrap_or_default(),
            url.port_or_known_default().unwrap_or(8006)
        );

        let mut auth =
            header::HeaderValue::from_str(&format!("PVEAPIToken={}={}", opts.token_id, secret))
                .map_err(|_| {
                    "The Proxmox token contains characters that cannot be sent in a header."
                        .to_owned()
                })?;
        auth.set_sensitive(true);
        let mut headers = header::HeaderMap::new();
        headers.insert(header::AUTHORIZATION, auth);

        let mut builder = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(opts.timeout)
            .connect_timeout(opts.timeout.min(Duration::from_secs(5)))
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("calm-infrastructure/", env!("CARGO_PKG_VERSION")));
        if let Some(pem) = &opts.ca_pem {
            let certs = reqwest::Certificate::from_pem_bundle(pem)
                .map_err(|_| "PROXMOX_CA_CERT is not a valid PEM certificate bundle.".to_owned())?;
            if certs.is_empty() {
                return Err("PROXMOX_CA_CERT contains no certificates.".into());
            }
            builder = builder.tls_certs_only(certs);
        }
        if !opts.verify_tls {
            builder = builder.tls_danger_accept_invalid_certs(true);
        }
        let http = builder
            .build()
            .map_err(|e| format!("Could not set up the HTTPS client: {e}"))?;
        Ok(Self {
            http,
            base,
            host,
            timeout: opts.timeout,
        })
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> AppResult<T> {
        let res = self
            .http
            .get(format!("{}{path}", self.base))
            .send()
            .await
            .map_err(|e| self.transport_error(&e))?;
        let status = res.status();
        if !status.is_success() {
            // Proxmox puts the reason in the status line and sometimes `{"message": …}`.
            let body: serde_json::Value = res.json().await.unwrap_or_default();
            let detail = body
                .get("message")
                .and_then(|m| m.as_str())
                .map(|m| m.trim().to_owned());
            return Err(self.status_error(status, path, detail));
        }
        let bytes = res.bytes().await.map_err(|e| self.transport_error(&e))?;
        serde_json::from_slice::<raw::Envelope<T>>(&bytes)
            .map(|e| e.data)
            .map_err(|e| {
                tracing::warn!(path, error = %e, "unexpected Proxmox response shape");
                AppError::new(
                    ApiErrorCode::Unknown,
                    format!("Proxmox sent a response for {path} that could not be read."),
                )
            })
    }

    fn transport_error(&self, e: &reqwest::Error) -> AppError {
        if e.is_timeout() {
            return AppError::new(
                ApiErrorCode::Timeout,
                format!(
                    "Proxmox at {} did not answer within {} seconds.",
                    self.host,
                    self.timeout.as_secs()
                ),
            );
        }
        let chain = error_chain(e);
        let lower = chain.to_lowercase();
        let message = if lower.contains("certificate")
            || lower.contains("invalidcertificate")
            || lower.contains("unknownissuer")
        {
            format!(
                "The TLS certificate of {} is not trusted. Set PROXMOX_CA_CERT to the cluster's CA \
                 (/etc/pve/pve-root-ca.pem on a node), or PROXMOX_VERIFY_TLS=false for a lab.",
                self.host
            )
        } else if lower.contains("connection refused") {
            format!(
                "{} refused the connection. Is the API URL and port (usually 8006) right?",
                self.host
            )
        } else if lower.contains("dns") || lower.contains("failed to lookup") {
            format!("Could not resolve the host in {}.", self.host)
        } else {
            format!("Can't reach Proxmox at {}.", self.host)
        };
        tracing::debug!(host = %self.host, error = %chain, "Proxmox transport error");
        AppError::new(ApiErrorCode::ConnectionFailed, message)
    }

    fn status_error(&self, status: StatusCode, path: &str, detail: Option<String>) -> AppError {
        let detail = detail
            .filter(|d| !d.is_empty())
            .map(|d| format!(" ({d})"))
            .unwrap_or_default();
        match status.as_u16() {
            401 => AppError::new(
                ApiErrorCode::PermissionDenied,
                "Proxmox rejected the API token. Check PROXMOX_TOKEN_ID and the token secret.",
            ),
            403 => AppError::new(
                ApiErrorCode::PermissionDenied,
                format!(
                    "The API token is not allowed to read {path}{detail}. It needs Sys.Audit, VM.Audit and \
                     Datastore.Audit (and privilege separation set up for the token)."
                ),
            ),
            404 => AppError::not_found(format!("Proxmox has nothing at {path}.")),
            // 595/596: the node we asked could not reach the node that owns the resource.
            595 | 596 => AppError::new(
                ApiErrorCode::ConnectionFailed,
                format!("Proxmox could not reach the node for {path}{detail}."),
            ),
            code => AppError::new(
                ApiErrorCode::Unknown,
                format!("Proxmox answered HTTP {code} for {path}{detail}."),
            ),
        }
    }
}

/// "error sending request: client error (Connect): invalid peer certificate: UnknownIssuer"
fn error_chain(e: &(dyn std::error::Error + 'static)) -> String {
    let mut out = e.to_string();
    let mut src = e.source();
    while let Some(s) = src {
        out.push_str(": ");
        out.push_str(&s.to_string());
        src = s.source();
    }
    out
}

fn node_path(node: &str) -> AppResult<&str> {
    if valid_node_name(node) {
        Ok(node)
    } else {
        Err(AppError::not_found(format!("Node {node} does not exist.")))
    }
}

#[async_trait]
impl ProxmoxApi for HttpProxmox {
    fn endpoint(&self) -> String {
        self.base.clone()
    }

    async fn version(&self) -> AppResult<raw::Version> {
        self.get("/version").await
    }

    async fn cluster_resources(&self) -> AppResult<Vec<raw::Resource>> {
        self.get("/cluster/resources").await
    }

    async fn cluster_status(&self) -> AppResult<Vec<raw::ClusterStatusEntry>> {
        self.get("/cluster/status").await
    }

    async fn node_status(&self, node: &str) -> AppResult<raw::NodeStatus> {
        self.get(&format!("/nodes/{}/status", node_path(node)?))
            .await
    }

    async fn node_network(&self, node: &str) -> AppResult<Vec<raw::NetIface>> {
        self.get(&format!("/nodes/{}/network", node_path(node)?))
            .await
    }

    async fn guest_config(
        &self,
        node: &str,
        kind: InstanceType,
        vmid: u32,
    ) -> AppResult<raw::GuestConfig> {
        self.get(&format!(
            "/nodes/{}/{}/{vmid}/config",
            node_path(node)?,
            kind.as_str()
        ))
        .await
    }

    async fn qemu_status(&self, node: &str, vmid: u32) -> AppResult<raw::QemuStatus> {
        self.get(&format!(
            "/nodes/{}/qemu/{vmid}/status/current",
            node_path(node)?
        ))
        .await
    }

    async fn lxc_interfaces(&self, node: &str, vmid: u32) -> AppResult<Vec<raw::LxcIface>> {
        self.get(&format!(
            "/nodes/{}/lxc/{vmid}/interfaces",
            node_path(node)?
        ))
        .await
    }

    async fn agent_network(&self, node: &str, vmid: u32) -> AppResult<Vec<raw::AgentIface>> {
        let r: raw::AgentResult<Vec<raw::AgentIface>> = self
            .get(&format!(
                "/nodes/{}/qemu/{vmid}/agent/network-get-interfaces",
                node_path(node)?
            ))
            .await?;
        Ok(r.result)
    }

    async fn agent_osinfo(&self, node: &str, vmid: u32) -> AppResult<raw::AgentOsInfo> {
        let r: raw::AgentResult<raw::AgentOsInfo> = self
            .get(&format!(
                "/nodes/{}/qemu/{vmid}/agent/get-osinfo",
                node_path(node)?
            ))
            .await?;
        Ok(r.result)
    }

    async fn node_rrd(&self, node: &str, timeframe: &str) -> AppResult<Vec<raw::RrdPoint>> {
        let path = format!(
            "/nodes/{}/rrddata?timeframe={}&cf=AVERAGE",
            node_path(node)?,
            timeframe_param(timeframe)?
        );
        self.get(&path).await
    }

    async fn guest_rrd(
        &self,
        node: &str,
        kind: InstanceType,
        vmid: u32,
        timeframe: &str,
    ) -> AppResult<Vec<raw::RrdPoint>> {
        let path = format!(
            "/nodes/{}/{}/{vmid}/rrddata?timeframe={}&cf=AVERAGE",
            node_path(node)?,
            kind.as_str(),
            timeframe_param(timeframe)?
        );
        self.get(&path).await
    }
}

fn timeframe_param(t: &str) -> AppResult<&str> {
    match t {
        "hour" | "day" | "week" | "month" | "year" => Ok(t),
        _ => Err(AppError::internal(format!("bad RRD timeframe {t}"))),
    }
}

fn kind_label(kind: InstanceType) -> &'static str {
    match kind {
        InstanceType::Qemu => "VM",
        InstanceType::Lxc => "Container",
    }
}

#[async_trait]
impl PowerApi for HttpProxmox {
    async fn power(
        &self,
        node: &str,
        kind: InstanceType,
        vmid: u32,
        action: PowerAction,
    ) -> AppResult<String> {
        if !valid_node_name(node) {
            return Err(AppError::not_found(format!("Node {node} does not exist.")));
        }
        let kind_path = match kind {
            InstanceType::Qemu => "qemu",
            InstanceType::Lxc => "lxc",
        };
        // The four allowed endpoints, spelled out; nothing else can be reached from here.
        let verb = match action {
            PowerAction::Start => "start",
            PowerAction::Shutdown => "shutdown",
            PowerAction::Reboot => "reboot",
            PowerAction::Stop => "stop",
        };
        let path = format!("/nodes/{node}/{kind_path}/{vmid}/status/{verb}");
        let body = match action {
            PowerAction::Shutdown => format!("timeout={SHUTDOWN_TIMEOUT_SECS}"),
            _ => String::new(),
        };
        let res = self
            .http
            .post(format!("{}{path}", self.base))
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await
            .map_err(|e| self.transport_error(&e))?;
        let status = res.status();
        let json: serde_json::Value = res.json().await.unwrap_or_default();
        let what = format!("{} {vmid}", kind_label(kind));
        if !status.is_success() {
            let detail = json
                .get("message")
                .and_then(|m| m.as_str())
                .map(|m| m.trim().to_owned())
                .filter(|m| !m.is_empty());
            return Err(match status.as_u16() {
                401 => self.status_error(status, &path, detail),
                403 => AppError::new(
                    ApiErrorCode::PermissionDenied,
                    format!(
                        "The API token may not {verb} {what}: it needs VM.PowerMgmt on /vms/{vmid}."
                    ),
                ),
                595 | 596 => AppError::new(
                    ApiErrorCode::ConnectionFailed,
                    format!("Proxmox could not reach {node} to {verb} {what}."),
                ),
                code => AppError::new(
                    ApiErrorCode::OperationFailed,
                    format!(
                        "Proxmox refused to {verb} {what}: {}",
                        detail.unwrap_or_else(|| format!("HTTP {code}"))
                    ),
                ),
            });
        }
        match json.get("data").and_then(|d| d.as_str()) {
            Some(upid) if valid_upid(upid, node) => Ok(upid.to_owned()),
            _ => {
                tracing::warn!(%path, "power action answered without a task id");
                Err(AppError::new(
                    ApiErrorCode::Unknown,
                    format!(
                        "Proxmox accepted the {verb} request for {what} but returned no task id."
                    ),
                ))
            }
        }
    }

    async fn task_status(&self, node: &str, upid: &str) -> AppResult<ProxmoxTask> {
        if !valid_upid(upid, node) {
            return Err(AppError::not_found(format!("Task {upid} does not exist.")));
        }
        let s: raw::TaskStatus = self
            .get(&format!(
                "/nodes/{node}/tasks/{}/status",
                encode_segment(upid)
            ))
            .await?;
        Ok(match s.status.as_str() {
            "stopped" => ProxmoxTask::Stopped {
                exitstatus: s.exitstatus.unwrap_or_else(|| "unknown".into()),
            },
            _ => ProxmoxTask::Running,
        })
    }

    async fn task_log_tail(&self, node: &str, upid: &str, lines: usize) -> AppResult<Vec<String>> {
        if !valid_upid(upid, node) {
            return Ok(Vec::new());
        }
        let log: Vec<raw::TaskLogLine> = self
            .get(&format!(
                "/nodes/{node}/tasks/{}/log?start=0&limit=1000",
                encode_segment(upid)
            ))
            .await?;
        let all: Vec<String> = log
            .into_iter()
            .map(|l| l.t)
            .filter(|t| !t.trim().is_empty())
            .collect();
        Ok(all[all.len().saturating_sub(lines)..].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_id_format() {
        assert!(valid_token_id("calm@pve!dashboard"));
        assert!(valid_token_id("monitor@pam!ro-1"));
        assert!(!valid_token_id("calm@pve"));
        assert!(!valid_token_id("calm!dashboard"));
        assert!(!valid_token_id("calm@pve!"));
        assert!(!valid_token_id("@pve!x"));
    }

    #[test]
    fn debug_never_shows_the_secret() {
        let c = HttpProxmox::new(ClientOptions {
            api_url: "https://10.10.0.11:8006/api2/json".into(),
            token_id: "calm@pve!dashboard".into(),
            token_secret: SecretString::from("00000000-aaaa-bbbb-cccc-000000000000"),
            ca_pem: None,
            verify_tls: true,
            timeout: Duration::from_secs(10),
        })
        .unwrap();
        assert!(!format!("{c:?}").contains("aaaa"));
        assert_eq!(c.host, "https://10.10.0.11:8006");
    }

    #[test]
    fn bad_settings_are_explained() {
        let opts = |id: &str, secret: &str, ca: Option<&[u8]>| ClientOptions {
            api_url: "https://10.10.0.11:8006/api2/json".into(),
            token_id: id.into(),
            token_secret: SecretString::from(secret.to_owned()),
            ca_pem: ca.map(<[u8]>::to_vec),
            verify_tls: true,
            timeout: Duration::from_secs(10),
        };
        assert!(
            HttpProxmox::new(opts("calm@pve", "x", None))
                .unwrap_err()
                .contains("PROXMOX_TOKEN_ID")
        );
        assert!(
            HttpProxmox::new(opts("calm@pve!d", " ", None))
                .unwrap_err()
                .contains("PROXMOX_TOKEN_SECRET")
        );
        let err = HttpProxmox::new(opts("calm@pve!d", "s3cr3t", Some(b"not a pem"))).unwrap_err();
        assert!(err.contains("PROXMOX_CA_CERT") && !err.contains("s3cr3t"));
    }
}
