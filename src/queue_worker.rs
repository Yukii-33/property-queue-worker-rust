use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    MaintenanceRequest { id: String, description: String },
    TenantDocument { id: String, document_type: String },
    InspectionReminder { id: String, due_day: String },
}

impl Job {
    pub fn id(&self) -> &str {
        match self {
            Self::MaintenanceRequest { id, .. }
            | Self::TenantDocument { id, .. }
            | Self::InspectionReminder { id, .. } => id,
        }
    }

    pub fn priority(&self) -> u8 {
        match self {
            Self::MaintenanceRequest { .. } => 0,
            Self::TenantDocument { .. } => 1,
            Self::InspectionReminder { .. } => 2,
        }
    }

    pub fn payload(&self) -> String {
        match self {
            Self::MaintenanceRequest { id, description } => format!(
                "{{\"kind\":\"maintenance\",\"id\":\"{}\",\"description\":\"{}\"}}",
                escape(id),
                escape(description)
            ),
            Self::TenantDocument { id, document_type } => format!(
                "{{\"kind\":\"tenant_document\",\"id\":\"{}\",\"document_type\":\"{}\"}}",
                escape(id),
                escape(document_type)
            ),
            Self::InspectionReminder { id, due_day } => format!(
                "{{\"kind\":\"inspection_reminder\",\"id\":\"{}\",\"due_day\":\"{}\"}}",
                escape(id),
                escape(due_day)
            ),
        }
    }
}

fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn choose_next(mut jobs: Vec<Job>) -> Option<Job> {
    jobs.sort_by_key(|job| (job.priority(), job.id().to_owned()));
    jobs.into_iter().next()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerError {
    MissingApiKey,
    Transport(String),
    Api { code: String, message: String },
    InvalidResponse(String),
}

impl fmt::Display for WorkerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingApiKey => write!(f, "INFRAI_API_KEY is required"),
            Self::Transport(message) => write!(f, "transport: {message}"),
            Self::Api { code, message } => write!(f, "Infrai {code}: {message}"),
            Self::InvalidResponse(message) => write!(f, "invalid response: {message}"),
        }
    }
}

impl std::error::Error for WorkerError {}

#[cfg(test)]
mod tests {
    use super::{choose_next, Job};

    #[test]
    fn maintenance_is_selected_before_documents_and_reminders() {
        let jobs = vec![
            Job::InspectionReminder { id: "inspection-1".into(), due_day: "Friday".into() },
            Job::TenantDocument { id: "document-1".into(), document_type: "lease".into() },
            Job::MaintenanceRequest { id: "repair-1".into(), description: "broken lock".into() },
        ];

        assert_eq!(choose_next(jobs).unwrap().id(), "repair-1");
    }
}
