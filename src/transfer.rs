use crate::{ApiError, ApiResult, JobStatus, Shared};
use axum::{
    Json,
    body::Body,
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;

const FILE_LIMIT: Duration = Duration::from_secs(10 * 60);
const TICKET_LIMIT: Duration = Duration::from_secs(30);

// A browser download cannot carry our Authorization header. Issue a single-use,
// short-lived capability only to the authenticated page, never a filesystem path.
pub async fn ticket(State(app): State<Shared>) -> ApiResult<serde_json::Value> {
    let mut work = app.work.lock().await;
    if work
        .file
        .as_ref()
        .is_none_or(|file| file.created.elapsed() >= FILE_LIMIT)
    {
        return Err(ApiError(StatusCode::GONE, "analysisExpired"));
    }
    let JobStatus::Ready { file_id, .. } = &work.status else {
        return Err(ApiError(StatusCode::GONE, "analysisExpired"));
    };
    let file_id = file_id.clone();
    let mut random = [0; 32];
    getrandom::fill(&mut random)
        .map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "engine"))?;
    let key = hex::encode(random);
    work.ticket = Some((key.clone(), Instant::now()));
    work.last_activity = Some(Instant::now());
    Ok(Json(serde_json::json!({ "ticket": key, "fileId": file_id })))
}

fn attachment(name: &str) -> Result<HeaderValue, header::InvalidHeaderValue> {
    // WebKit can use only the quoted UTF-8 bytes. Also provide the RFC 6266
    // extended parameter for clients that support it.
    let fallback = name.replace(|c: char| c.is_control() || matches!(c, '"' | '\\'), "_");
    let encoded = utf8_percent_encode(name, NON_ALPHANUMERIC);
    let value = format!("attachment; filename=\"{fallback}\"; filename*=UTF-8''{encoded}");
    HeaderValue::from_bytes(value.as_bytes())
}

pub async fn stream(State(app): State<Shared>, Path(key): Path<String>) -> Response {
    let (file, stream) = {
        let mut work = app.work.lock().await;
        if work.stopping {
            return StatusCode::GONE.into_response();
        }
        if !work
            .ticket
            .as_ref()
            .is_some_and(|(valid, at)| *valid == key && at.elapsed() < TICKET_LIMIT)
        {
            return StatusCode::NOT_FOUND.into_response();
        }
        work.ticket = None;
        let Some(file) = work.file.clone() else {
            return StatusCode::GONE.into_response();
        };
        (file, work.streams.clone())
    };
    let Ok(input) = tokio::fs::File::open(&file.path).await else {
        return StatusCode::GONE.into_response();
    };
    let Ok(meta) = input.metadata().await else {
        return StatusCode::GONE.into_response();
    };
    let Ok(disposition) = attachment(&file.name) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    // Keep the TempPath alive during the transfer, even if a new analysis starts.
    let chunks = futures_util::stream::try_unfold(
        (input, file, stream),
        |(mut input, file, stream)| async move {
            let mut buffer = vec![0u8; 128 * 1024];
            let size = input.read(&mut buffer).await?;
            buffer.truncate(size);
            Ok::<_, std::io::Error>((size != 0).then_some((buffer, (input, file, stream))))
        },
    );
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream")),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CONTENT_LENGTH, HeaderValue::from(meta.len())),
            (header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
        ],
        Body::from_stream(chunks),
    )
        .into_response()
}

fn idle(work: &crate::Work, started: Instant, limit: Duration) -> bool {
    work.can_exit()
        && work.file.is_none()
        && work.last_activity.unwrap_or(started).elapsed() >= limit
}

pub async fn expire(app: &Shared, limit: Duration) {
    let started = Instant::now();
    loop {
        tokio::time::sleep(Duration::from_secs(15)).await;
        let mut work = app.work.lock().await;
        if work
            .analysis
            .as_ref()
            .is_some_and(|analysis| analysis.expired())
        {
            work.analysis = None;
        }
        if work
            .file
            .as_ref()
            .is_some_and(|file| file.created.elapsed() >= FILE_LIMIT)
        {
            work.file = None;
            work.ticket = None;
            work.status = JobStatus::Idle;
        }
        if !app.resident && idle(&work, started, limit) {
            work.stopping = true;
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachment_round_trips_unicode_without_header_escapes() {
        let name = "L'été à 東京 🎬 100% + %20.mp4";
        let header = attachment(name).unwrap();
        let value = std::str::from_utf8(header.as_bytes()).unwrap();
        let (fallback, utf8) = value.split_once("; filename*=UTF-8''").unwrap();
        assert_eq!(fallback, format!("attachment; filename=\"{name}\""));
        assert_eq!(percent_encoding::percent_decode_str(utf8).decode_utf8().unwrap(), name);
        let header = attachment("a\"\r\nb.mp4").unwrap();
        assert!(!std::str::from_utf8(header.as_bytes()).unwrap().contains(['\r', '\n']));
    }

    #[test]
    fn idle_limit_counts_from_last_job_and_preserves_active_work() {
        let started = Instant::now() - Duration::from_secs(3600);
        let mut work = crate::Work::default();
        assert!(idle(&work, started, crate::IDLE_LIMIT));
        let response = work.streams.clone();
        assert!(!work.can_update());
        assert!(!idle(&work, started, crate::IDLE_LIMIT));
        drop(response);
        assert!(work.can_update());
        work.last_activity = Some(Instant::now());
        assert!(!idle(&work, started, crate::IDLE_LIMIT));
        work.last_activity = Some(started);
        for state in [
            JobStatus::Analyzing,
            JobStatus::Downloading,
            JobStatus::Processing,
        ] {
            work.status = state;
            assert!(!work.can_update());
            assert!(!idle(&work, started, crate::IDLE_LIMIT));
        }
        work.status = JobStatus::Idle;
        work.file = Some(std::sync::Arc::new(crate::media::ReadyFile {
            path: tempfile::NamedTempFile::new().unwrap().into_temp_path(),
            name: "test.mp4".into(),
            created: Instant::now(),
        }));
        assert!(!work.can_update());
        assert!(!idle(&work, started, crate::IDLE_LIMIT));
    }
}
