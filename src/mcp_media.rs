use super::{Job, Tool};
use crate::{
    media::{Destination, Engines, Output, Selection},
    source,
};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;
use tokio::time::timeout;

const URL: &str = "Canonical public HTTPS video URL. YouTube https://www.youtube.com/watch?v=VIDEO_ID, Instagram https://www.instagram.com/reel/ID/ or https://www.instagram.com/p/ID/, TikTok https://www.tiktok.com/@USER/video/ID, X https://x.com/i/status/ID or Vimeo https://vimeo.com/ID.";
const FORMATS: [&str; 7] = ["mp4", "mkv", "mp3", "wav", "flac", "txt", "srt"];

pub(super) static TOOLS: [Tool; 2] = [
    Tool {
        name: "media_inspect",
        description: "Check available formats, dimensions, audio and subtitle languages for one public video. Does not save a file.",
        schema: || {
            json!({"type":"object","additionalProperties":false,"required":["url"],"properties":{
                "url":{"type":"string","description":URL}
            }})
        },
        prepare: |args, preview| {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Inspect {
                url: String,
            }
            let request: Inspect = serde_json::from_value(args).ok()?;
            prepare(&request.url, None, preview)
        },
    },
    Tool {
        name: "media_download",
        description: "Save one public video, audio or caption transcript to the folder chosen in the helper settings. Ask for approval before saving. Returns the new filename. No overwrites.",
        schema: || {
            json!({"type":"object","additionalProperties":false,"required":["url"],"properties":{
                "url":{"type":"string","description":URL},
                "format":{"type":"string","enum":FORMATS,"default":"mp4"},
                "resolution":{"type":"integer","minimum":1,"description":"Exact shorter edge in pixels for video. Omit for best quality."},
                "all":{"type":"boolean","description":"MKV only. Include all available audio languages and captions. Do not combine with language lists."},
                "audio":{"type":"array","uniqueItems":true,"items":{"type":"string"},"description":"MKV audio language codes returned by media_inspect, or one language for MP3/WAV/FLAC."},
                "subtitles":{"type":"array","uniqueItems":true,"items":{"type":"string"},"description":"MKV subtitle codes, or one language for TXT/SRT. For transcripts omit to select the preferred available track."}
            }})
        },
        prepare: |args, preview| {
            let Download {
                url,
                format,
                resolution,
                all,
                audio,
                subtitles,
            } = serde_json::from_value(args).ok()?;
            let selection = Selection {
                all,
                audio,
                subtitles,
            };
            if !FORMATS.contains(&format.as_str())
                || resolution.is_some_and(|r| r == 0 || !matches!(format.as_str(), "mp4" | "mkv"))
                || !selection.valid_for(&format)
            {
                return None;
            }
            prepare(&url, Some((format, resolution, selection)), preview)
        },
    },
];

fn default_format() -> String {
    "mp4".into()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Download {
    url: String,
    #[serde(default = "default_format")]
    format: String,
    resolution: Option<u32>,
    #[serde(default)]
    all: bool,
    #[serde(default)]
    audio: Vec<String>,
    #[serde(default)]
    subtitles: Vec<String>,
}

fn prepare(
    url: &str,
    download: Option<(String, Option<u32>, Selection)>,
    preview: bool,
) -> Option<Job> {
    let source = source::parse(url)?;
    Some(Box::pin(async move {
        let engine = engines(preview).await?;
        let (analysis, _) = timeout(
            Duration::from_secs(90),
            engine.inspect(source, false, true, true),
        )
        .await
        .map_err(|_| "timeout")??;
        let Some((kind, resolution, selection)) = download else {
            let formats: Vec<_> = analysis
                .profiles
                .iter()
                .map(|p| {
                    json!({
                        "format":p.kind, "width":p.width, "height":p.height, "fps":p.fps
                    })
                })
                .collect();
            return Ok(json!({"formats":formats, "tracks":analysis.tracks}));
        };
        let profile = analysis
            .profiles
            .iter()
            .filter(|p| {
                p.kind == kind && resolution.is_none_or(|r| p.height.min(p.width) == Some(r))
            })
            .max_by_key(|p| (p.height.min(p.width), p.fps.unwrap_or_default() as u32))
            .ok_or(if matches!(kind.as_str(), "txt" | "srt") {
                "noTranscript"
            } else {
                "noFormats"
            })?;
        let output = timeout(
            Duration::from_secs(45 * 60),
            engine.download(&analysis, profile, &selection, false, async {}),
        )
        .await
        .map_err(|_| "timeout")??;
        match output {
            Output::Disk(name) => Ok(json!({"name":name})),
            Output::Browser(_) => Err("engine"),
        }
    }))
}

async fn engines(preview: bool) -> Result<Engines, &'static str> {
    let root = std::env::current_exe().map_err(|_| "engine")?;
    let path = root.parent().ok_or("engine")?.join("engines");
    #[cfg(unix)]
    let path = if preview {
        path
    } else {
        tokio::task::spawn_blocking(|| crate::unix_setup::prepare().map_err(|_| "engine"))
            .await
            .map_err(|_| "engine")??
    };
    Engines::new(path, Destination::Desktop { preview }).map_err(|_| "engine")
}
