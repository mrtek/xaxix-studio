use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersistentQueueJob {
    pub id: String,
    pub title: String,
    /// "image" | "video"
    pub kind: String,
    #[serde(default)]
    pub priority: i32,
    /// "queued" | "running" | "completed" | "failed" | "cancelled"
    pub status: String,
    pub created_at_ms: u64,
    pub payload: serde_json::Value,
    #[serde(default)]
    pub output_path: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

fn queue_dir(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path).join("queue")
}

fn sanitize_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn job_file_path(workspace_path: &str, job_id: &str) -> PathBuf {
    queue_dir(workspace_path).join(format!("job_{}.json", sanitize_id(job_id)))
}

fn write_job_atomic(workspace_path: &str, job: &PersistentQueueJob) -> Result<(), String> {
    let dir = queue_dir(workspace_path);
    fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку queue: {e}"))?;
    let path = job_file_path(workspace_path, &job.id);
    let tmp = path.with_extension(format!("tmp.{}", Uuid::new_v4().simple()));
    let json = serde_json::to_string_pretty(job)
        .map_err(|e| format!("Ошибка сериализации задачи очереди: {e}"))?;
    if let Err(e) = fs::write(&tmp, json.as_bytes()) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Ошибка записи временного job.json: {e}"));
    }
    if let Err(e) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Ошибка сохранения job.json: {e}"));
    }
    Ok(())
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn enqueue_job(
    workspace_path: &str,
    mut job: PersistentQueueJob,
) -> Result<PersistentQueueJob, String> {
    if job.id.trim().is_empty() {
        job.id = Uuid::new_v4().to_string();
    }
    if job.created_at_ms == 0 {
        job.created_at_ms = now_ms();
    }
    if job.status.trim().is_empty() {
        job.status = "queued".to_string();
    }
    write_job_atomic(workspace_path, &job)?;
    Ok(job)
}

fn sort_jobs(jobs: &mut [PersistentQueueJob]) {
    jobs.sort_by(|a, b| {
        let rank = |s: &str| -> u8 {
            match s {
                "running" => 0,
                "queued" => 1,
                _ => 2,
            }
        };
        let ra = rank(a.status.as_str());
        let rb = rank(b.status.as_str());
        if ra != rb {
            return ra.cmp(&rb);
        }
        if ra == 1 {
            // Higher priority first, then oldest first
            b.priority
                .cmp(&a.priority)
                .then_with(|| a.created_at_ms.cmp(&b.created_at_ms))
        } else {
            // Finished/running: newest first
            b.created_at_ms.cmp(&a.created_at_ms)
        }
    });
}

pub fn list_jobs(workspace_path: &str) -> Result<Vec<PersistentQueueJob>, String> {
    let dir = queue_dir(workspace_path);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut jobs = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|e| format!("Не удалось прочитать папку queue: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if !name.starts_with("job_") || !name.ends_with(".json") {
            continue;
        }
        if let Ok(bytes) = fs::read(&path) {
            if let Ok(job) = serde_json::from_slice::<PersistentQueueJob>(&bytes) {
                jobs.push(job);
            }
        }
    }
    sort_jobs(&mut jobs);
    Ok(jobs)
}

pub fn promote_job_to_front(
    workspace_path: &str,
    job_id: &str,
) -> Result<PersistentQueueJob, String> {
    let all = list_jobs(workspace_path)?;
    let max_priority = all
        .iter()
        .filter(|j| j.status == "queued")
        .map(|j| j.priority)
        .max()
        .unwrap_or(0);
    let mut target = all
        .into_iter()
        .find(|j| j.id == job_id)
        .ok_or_else(|| format!("Задача очереди не найдена: {job_id}"))?;
    target.priority = max_priority + 10;
    write_job_atomic(workspace_path, &target)?;
    Ok(target)
}

pub fn update_job_status(
    workspace_path: &str,
    job_id: &str,
    status: &str,
    output_path: Option<String>,
    error: Option<String>,
) -> Result<PersistentQueueJob, String> {
    let path = job_file_path(workspace_path, job_id);
    let bytes =
        fs::read(&path).map_err(|e| format!("Не удалось прочитать задачу {job_id}: {e}"))?;
    let mut job: PersistentQueueJob =
        serde_json::from_slice(&bytes).map_err(|e| format!("Повреждён job.json: {e}"))?;
    job.status = status.to_string();
    if output_path.is_some() {
        job.output_path = output_path;
    }
    if error.is_some() {
        job.error = error;
    } else if status == "running" || status == "queued" || status == "completed" {
        job.error = None;
    }
    write_job_atomic(workspace_path, &job)?;
    Ok(job)
}

pub fn remove_job(workspace_path: &str, job_id: &str) -> Result<(), String> {
    let path = job_file_path(workspace_path, job_id);
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("Не удалось удалить задачу {job_id}: {e}"))?;
    }
    Ok(())
}

pub fn clear_finished_jobs(workspace_path: &str) -> Result<usize, String> {
    let jobs = list_jobs(workspace_path)?;
    let mut removed = 0;
    for job in jobs {
        if matches!(
            job.status.as_str(),
            "completed" | "failed" | "cancelled"
        ) && remove_job(workspace_path, &job.id).is_ok()
        {
            removed += 1;
        }
    }
    Ok(removed)
}

pub fn recover_interrupted_jobs(workspace_path: &str) -> Result<Vec<PersistentQueueJob>, String> {
    let mut jobs = list_jobs(workspace_path)?;
    for job in jobs.iter_mut() {
        if job.status == "running" {
            job.status = "queued".to_string();
            write_job_atomic(workspace_path, job)?;
        }
    }
    sort_jobs(&mut jobs);
    Ok(jobs.into_iter().filter(|j| j.status == "queued").collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_ws(tag: &str) -> String {
        let dir = std::env::temp_dir().join(format!("xaxix_qtest_{}_{}", tag, Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        dir.to_string_lossy().to_string()
    }

    fn make_job(id: &str, status: &str, priority: i32, ts: u64) -> PersistentQueueJob {
        PersistentQueueJob {
            id: id.to_string(),
            title: format!("Job {id}"),
            kind: "image".to_string(),
            priority,
            status: status.to_string(),
            created_at_ms: ts,
            payload: serde_json::json!({"prompt": "test"}),
            output_path: None,
            error: None,
        }
    }

    #[test]
    fn test_enqueue_and_priority_sort() {
        let ws = temp_ws("sort");
        enqueue_job(&ws, make_job("a", "queued", 0, 100)).unwrap();
        enqueue_job(&ws, make_job("b", "queued", 5, 200)).unwrap();
        enqueue_job(&ws, make_job("c", "completed", 0, 300)).unwrap();
        enqueue_job(&ws, make_job("d", "running", 0, 150)).unwrap();

        let list = list_jobs(&ws).unwrap();
        let ids: Vec<&str> = list.iter().map(|j| j.id.as_str()).collect();
        assert_eq!(ids, vec!["d", "b", "a", "c"]);
        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_promote_job_to_front() {
        let ws = temp_ws("promote");
        enqueue_job(&ws, make_job("a", "queued", 0, 100)).unwrap();
        enqueue_job(&ws, make_job("b", "queued", 10, 200)).unwrap();
        let promoted = promote_job_to_front(&ws, "a").unwrap();
        assert_eq!(promoted.priority, 20);
        let list = list_jobs(&ws).unwrap();
        assert_eq!(list[0].id, "a");
        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_recover_interrupted_jobs() {
        let ws = temp_ws("recover");
        enqueue_job(&ws, make_job("r1", "running", 0, 100)).unwrap();
        enqueue_job(&ws, make_job("q1", "queued", 5, 200)).unwrap();
        enqueue_job(&ws, make_job("done", "completed", 0, 300)).unwrap();

        let recovered = recover_interrupted_jobs(&ws).unwrap();
        assert_eq!(recovered.len(), 2);
        assert!(recovered.iter().all(|j| j.status == "queued"));
        assert_eq!(recovered[0].id, "q1");
        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_clear_finished_jobs() {
        let ws = temp_ws("clear");
        enqueue_job(&ws, make_job("q1", "queued", 0, 100)).unwrap();
        enqueue_job(&ws, make_job("c1", "completed", 0, 200)).unwrap();
        enqueue_job(&ws, make_job("f1", "failed", 0, 300)).unwrap();

        let removed = clear_finished_jobs(&ws).unwrap();
        assert_eq!(removed, 2);
        let left = list_jobs(&ws).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, "q1");
        let _ = fs::remove_dir_all(&ws);
    }
}
