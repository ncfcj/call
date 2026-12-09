use serde::{Deserialize, Serialize};

/// Resposta de `GET /health`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: HealthStatus,
    pub version: String,
    /// `true` quando o servidor conseguiu falar com o Postgres.
    pub database: bool,
    /// `true` quando o servidor conseguiu falar com o LiveKit (a voz). Servidores antigos não
    /// mandam o campo, e o client o lê como `false`.
    #[serde(default)]
    pub livekit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Ok,
    Degraded,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_wire_format() {
        let json = r#"{"status":"degraded","version":"0.1.0","database":true,"livekit":false}"#;
        let h: HealthResponse = serde_json::from_str(json).unwrap();
        assert_eq!(h.status, HealthStatus::Degraded);
        assert!(h.database && !h.livekit);
        assert_eq!(serde_json::to_string(&h).unwrap(), json);

        // Servidor antigo, sem o campo do LiveKit.
        let old = r#"{"status":"ok","version":"0.1.0","database":true}"#;
        assert!(!serde_json::from_str::<HealthResponse>(old).unwrap().livekit);
    }
}
