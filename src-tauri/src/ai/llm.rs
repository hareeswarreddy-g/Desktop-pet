use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmProviderConfig {
    pub mode: String, // "offline" | "ollama" | "openai"
    pub endpoint: String,
    pub model: String,
    pub api_key: String,
    pub awareness_enabled: bool,
}

impl Default for LlmProviderConfig {
    fn default() -> Self {
        Self {
            mode: "offline".to_string(),
            endpoint: "http://127.0.0.1:11434".to_string(),
            model: "llama3.2".to_string(),
            api_key: String::new(),
            awareness_enabled: true,
        }
    }
}

pub fn call_external_llm(
    cfg: &LlmProviderConfig,
    system_prompt: &str,
    user_prompt: &str,
) -> Result<(String, &'static str), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout_read(Duration::from_secs(24))
        .build();

    if cfg.mode == "ollama" {
        let base = cfg.endpoint.trim().trim_end_matches('/');
        let url = format!("{base}/api/chat");
        let model = if cfg.model.trim().is_empty() {
            "llama3.2"
        } else {
            cfg.model.trim()
        };
        let payload = serde_json::json!({
            "model": model,
            "stream": false,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_prompt }
            ]
        });
        let resp = agent
            .post(&url)
            .set("Content-Type", "application/json")
            .send_json(payload)
            .map_err(|e| format!("Ollama unreachable at {url}: {e}"))?;
        let body: serde_json::Value = resp
            .into_json()
            .map_err(|e| format!("Invalid Ollama response: {e}"))?;
        let text = body
            .pointer("/message/content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Ollama reply missing message content".to_string())?;
        return Ok((text.trim().to_string(), "ollama"));
    }

    if cfg.mode == "openai" {
        let base = if cfg.endpoint.trim().is_empty() {
            "https://api.openai.com/v1"
        } else {
            cfg.endpoint.trim().trim_end_matches('/')
        };
        let url = if base.ends_with("/chat/completions") {
            base.to_string()
        } else {
            format!("{base}/chat/completions")
        };
        if cfg.api_key.trim().is_empty() {
            return Err("OpenAI-compatible mode requires an API key in AI Settings.".to_string());
        }
        let model = if cfg.model.trim().is_empty() {
            "gpt-4o-mini"
        } else {
            cfg.model.trim()
        };
        let payload = serde_json::json!({
            "model": model,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_prompt }
            ],
            "temperature": 0.6,
            "max_tokens": 350
        });
        let resp = agent
            .post(&url)
            .set("Content-Type", "application/json")
            .set("Authorization", &format!("Bearer {}", cfg.api_key.trim()))
            .send_json(payload)
            .map_err(|e| format!("LLM API error: {e}"))?;
        let body: serde_json::Value = resp
            .into_json()
            .map_err(|e| format!("Invalid JSON response from API: {e}"))?;
        let text = body
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "API reply missing choices[0].message.content".to_string())?;
        return Ok((text.trim().to_string(), "openai-compatible"));
    }

    Err("External LLM disabled".to_string())
}
