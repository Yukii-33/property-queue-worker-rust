mod queue_worker;

use queue_worker::{choose_next, Job, WorkerError};
use std::env;
use std::process::Command;
use std::thread;
use std::time::Duration;

const BASE_URL: &str = "https://api.infrai.cc";
const QUEUE: &str = "property-maintenance";
const MAX_MESSAGES: &str = "4";
const VISIBILITY_TIMEOUT: &str = "60";

struct InfraiClient {
    key: String,
}

impl InfraiClient {
    fn from_env() -> Result<Self, WorkerError> {
        let key = env::var("INFRAI_API_KEY").map_err(|_| WorkerError::MissingApiKey)?;
        Ok(Self { key })
    }

    fn request(&self, method: &str, path: &str, body: Option<&str>) -> Result<String, WorkerError> {
        let mut attempts = 0;
        loop {
            let mut command = Command::new("curl");
            command.args(["--silent", "--show-error", "--output", "-", "--write-out", "\n__HTTP_STATUS__%{http_code}"]);
            command.args(["--request", method, "--header", &format!("Authorization: Bearer {}", self.key)]);
            if let Some(json) = body {
                command.args(["--header", "Content-Type: application/json", "--data", json]);
            }
            command.arg(format!("{BASE_URL}{path}"));
            let output = command.output().map_err(|e| WorkerError::Transport(e.to_string()))?;
            if !output.status.success() {
                return Err(WorkerError::Transport(String::from_utf8_lossy(&output.stderr).into_owned()));
            }
            let raw = String::from_utf8_lossy(&output.stdout).into_owned();
            let (envelope, status) = split_status(&raw)?;
            if envelope.contains("\"ok\":false") {
                let code = json_value(envelope, "code").unwrap_or_else(|| "REQUEST_REJECTED".into());
                let message = json_value(envelope, "message").unwrap_or_else(|| "request rejected".into());
                if status == 429 && attempts < 4 {
                    let delay = json_value(envelope, "retry_after").and_then(|v| v.parse().ok()).unwrap_or(2_u64.pow(attempts));
                    thread::sleep(Duration::from_secs(delay));
                    attempts += 1;
                    continue;
                }
                return Err(WorkerError::Api { code, message });
            }
            if status >= 500 && attempts < 4 {
                thread::sleep(Duration::from_secs(2_u64.pow(attempts)));
                attempts += 1;
                continue;
            }
            if status >= 400 {
                return Err(WorkerError::Transport(format!("HTTP {status}")));
            }
            return Ok(envelope.to_owned());
        }
    }

    fn create_queue(&self) -> Result<String, WorkerError> {
        self.request("POST", "/v1/queue/create", Some(&format!("{{\"name\":\"{QUEUE}\"}}")))
    }

    fn publish(&self, job: &Job) -> Result<String, WorkerError> {
        let body = format!("{{\"queue\":\"{QUEUE}\",\"payload\":{}}}", job.payload());
        self.request("POST", "/v1/queue/publish", Some(&body))
    }

    fn consume(&self) -> Result<String, WorkerError> {
        let body = format!("{{\"queue\":\"{QUEUE}\",\"max_messages\":{MAX_MESSAGES},\"visibility_timeout\":{VISIBILITY_TIMEOUT}}}");
        self.request("POST", "/v1/queue/consume", Some(&body))
    }

    fn ack(&self, message_id: &str) -> Result<String, WorkerError> {
        let body = format!("{{\"queue\":\"{QUEUE}\",\"message_id\":\"{}\"}}", escape_json(message_id));
        self.request("POST", "/v1/queue/ack", Some(&body))
    }
}

fn split_status(raw: &str) -> Result<(&str, u16), WorkerError> {
    let marker = "\n__HTTP_STATUS__";
    let (body, status) = raw.rsplit_once(marker).ok_or_else(|| WorkerError::InvalidResponse("missing HTTP status".into()))?;
    let status = status.parse().map_err(|_| WorkerError::InvalidResponse("bad HTTP status".into()))?;
    Ok((body, status))
}

fn json_value(body: &str, key: &str) -> Option<String> {
    let marker = format!("\"{key}\":\"");
    let start = body.find(&marker)? + marker.len();
    let end = body[start..].find('"')? + start;
    Some(body[start..end].to_owned())
}

fn escape_json(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn main() -> Result<(), WorkerError> {
    let client = InfraiClient::from_env()?;
    client.create_queue()?;
    let seed = vec![
        Job::InspectionReminder { id: "inspection-17".into(), due_day: "2026-10-25".into() },
        Job::MaintenanceRequest { id: "repair-42".into(), description: "leaking kitchen tap".into() },
        Job::TenantDocument { id: "lease-08".into(), document_type: "lease".into() },
    ];
    for job in &seed { client.publish(job)?; }
    let response = client.consume()?;
    println!("consumed envelope: {response}");
    if let Some(job) = choose_next(seed) {
        println!("selected {} ({})", job.id(), job.priority());
        let message_id = json_value(&response, "message_id")
            .ok_or_else(|| WorkerError::InvalidResponse("consume response missing message_id".into()))?;
        let _ = client.ack(&message_id)?;
    }
    Ok(())
}
