//! Background job registry (tool downloads / installs) polled by the dashboard.

use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
pub struct Job {
    pub id: String,
    pub tool_id: String,
    pub version: String,
    pub title: String,
    pub progress: f64,
    pub state: JobState,
    pub message: String,
    pub started_at: u64,
}

#[derive(Clone, Default)]
pub struct JobRegistry {
    inner: Arc<Mutex<HashMap<String, Job>>>,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl JobRegistry {
    fn with<T>(&self, f: impl FnOnce(&mut HashMap<String, Job>) -> T) -> T {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    /// Returns the running job for this tool/version, if any.
    pub fn running_for(&self, tool_id: &str, version: &str) -> Option<Job> {
        self.with(|m| {
            m.values()
                .find(|j| {
                    j.state == JobState::Running && j.tool_id == tool_id && j.version == version
                })
                .cloned()
        })
    }

    pub fn start(&self, tool_id: &str, version: &str, title: &str) -> Job {
        let job = Job {
            id: uuid::Uuid::new_v4().to_string(),
            tool_id: tool_id.to_string(),
            version: version.to_string(),
            title: title.to_string(),
            progress: 0.0,
            state: JobState::Running,
            message: "Starting...".into(),
            started_at: now(),
        };
        self.with(|m| {
            // Forget finished jobs older than 10 minutes.
            let cutoff = now().saturating_sub(600);
            m.retain(|_, j| j.state == JobState::Running || j.started_at > cutoff);
            m.insert(job.id.clone(), job.clone());
        });
        job
    }

    pub fn progress(&self, id: &str, pct: f64) {
        self.with(|m| {
            if let Some(j) = m.get_mut(id) {
                j.progress = pct.clamp(0.0, 100.0);
                j.message = if pct < 70.0 {
                    "Downloading...".into()
                } else if pct < 90.0 {
                    "Extracting...".into()
                } else {
                    "Configuring...".into()
                };
            }
        });
    }

    pub fn finish(&self, id: &str, result: Result<String, String>) {
        self.with(|m| {
            if let Some(j) = m.get_mut(id) {
                match result {
                    Ok(msg) => {
                        j.state = JobState::Done;
                        j.progress = 100.0;
                        j.message = msg;
                    }
                    Err(e) => {
                        j.state = JobState::Failed;
                        j.message = e;
                    }
                }
            }
        });
    }

    pub fn list(&self) -> Vec<Job> {
        let mut v: Vec<Job> = self.with(|m| m.values().cloned().collect());
        v.sort_by_key(|j| std::cmp::Reverse(j.started_at));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_lifecycle() {
        let reg = JobRegistry::default();
        let job = reg.start("node", "22.1.0", "Node 22.1.0");
        assert!(reg.running_for("node", "22.1.0").is_some());
        reg.progress(&job.id, 50.0);
        assert_eq!(reg.list()[0].progress, 50.0);
        reg.finish(&job.id, Err("boom".into()));
        assert_eq!(reg.list()[0].state, JobState::Failed);
        assert!(reg.running_for("node", "22.1.0").is_none());
    }
}
