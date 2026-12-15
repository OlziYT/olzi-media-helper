//! Public track descriptors carry language codes only. Formats and signed
//! subtitle URLs are resolved exclusively from the current inspection.
use super::{Analysis, Engines, Format, MediaResult, Metadata, Profile, Source, command, run};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use tokio::process::Command;

#[derive(Clone, Default, Serialize)]
pub struct Tracks {
    audio: Vec<Audio>,
    subtitles: Vec<Subtitle>,
}

#[derive(Clone, Serialize)]
struct Audio {
    language: String,
    #[serde(skip)]
    format: String,
}

#[derive(Clone, Serialize)]
struct Subtitle {
    language: String,
    automatic: bool,
    #[serde(skip)]
    entry: Value,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Selection {
    pub audio: Vec<String>,
    pub subtitles: Vec<String>,
    pub all: bool,
}

impl Selection {
    pub fn valid_for(&self, kind: &str) -> bool {
        if self.all {
            return kind == "mkv" && self.audio.is_empty() && self.subtitles.is_empty();
        }
        match kind {
            "mkv" => true,
            "txt" | "srt" => self.audio.is_empty() && self.subtitles.len() <= 1,
            "mp3" | "wav" | "flac" => self.audio.len() <= 1 && self.subtitles.is_empty(),
            _ => self.audio.is_empty() && self.subtitles.is_empty(),
        }
    }
}

#[derive(Default)]
pub(super) struct Plan<'a> {
    audio: Vec<&'a Audio>,
    subtitles: Vec<&'a Subtitle>,
}

fn language(code: &str) -> Option<String> {
    let code = code.strip_suffix("-orig").unwrap_or(code);
    let primary = code.split('-').next()?;
    ((2..=3).contains(&primary.len())
        && primary.bytes().all(|c| c.is_ascii_alphabetic())
        && code.len() <= 24
        && code.split('-').all(|part| {
            (1..=8).contains(&part.len()) && part.bytes().all(|c| c.is_ascii_alphanumeric())
        }))
    .then(|| code.to_ascii_lowercase())
}

fn supported(entry: &Value) -> bool {
    if !matches!(entry["ext"].as_str(), Some("vtt" | "srt")) {
        return false;
    }
    if let Some(data) = entry["data"].as_str() {
        return !data.is_empty() && data.len() <= MAX_BYTES;
    }
    entry["url"]
        .as_str()
        .and_then(|s| url::Url::parse(s).ok())
        .is_some_and(|url| {
            url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && !url.query_pairs().any(|(key, _)| key == "tlang")
                && entry["protocol"].as_str().is_none_or(|p| p == "https")
        })
}

impl Tracks {
    pub(super) fn discover(metadata: &Metadata, platform: &str) -> Self {
        let mut result = Self::default();
        // Keep one directly usable stream per language, preferring the original
        // language, audio-only downloads and higher bitrate. TikTok's music
        // track can be unrelated to the clip.
        let mut audio: Vec<&Format> = metadata
            .formats
            .iter()
            .flatten()
            .rev()
            .filter(|f| {
                f.usable()
                    && (f.aac() || f.acodec.as_deref() == Some("opus"))
                    && (platform != "TikTok" || !f.audio_only())
            })
            .collect();
        // YouTube's progressive streams (e.g. format 18) may label the
        // original audio "fr" while the dedicated stream says "fr-FR".
        // Only drop that fallback. Separate tracks and regional variants
        // may represent genuinely different recordings.
        if platform == "YouTube" {
            let dedicated: std::collections::HashSet<_> = audio
                .iter()
                .filter(|f| f.audio_only())
                .filter_map(|f| f.language.as_deref().and_then(language))
                .collect();
            audio.retain(|f| {
                if f.audio_only() {
                    return true;
                }
                let Some(code) = f.language.as_deref().and_then(language) else {
                    return true;
                };
                !dedicated.contains(&code)
                    && (code.contains('-')
                        || !dedicated
                            .iter()
                            .any(|tag| tag.split_once('-').is_some_and(|(base, _)| base == code)))
            });
        }
        audio.sort_by(|a, b| {
            b.language_preference
                .cmp(&a.language_preference)
                .then_with(|| {
                    (b.language == metadata.language).cmp(&(a.language == metadata.language))
                })
                .then_with(|| b.audio_only().cmp(&a.audio_only()))
                .then_with(|| {
                    b.abr
                        .or(b.tbr)
                        .unwrap_or_default()
                        .total_cmp(&a.abr.or(a.tbr).unwrap_or_default())
                })
        });
        for f in audio {
            let Some(code) = f.language.as_deref().and_then(language) else {
                continue;
            };
            if !result.audio.iter().any(|a| a.language == code) {
                result.audio.push(Audio {
                    language: code,
                    format: f.format_id.clone(),
                });
            }
        }
        // Prefer human captions over ASR. YouTube translation variants are
        // generated on demand, so they are not part of "include everything".
        for (tracks, automatic) in [
            (&metadata.subtitles, false),
            (&metadata.automatic_captions, true),
        ] {
            let Some(entries) = tracks.as_object() else {
                continue;
            };
            for (key, variants) in entries {
                if key == "live_chat" {
                    continue;
                }
                let Some(entry) = variants
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|e| supported(e))
                else {
                    continue;
                };
                // Named YouTube tracks have a random suffix in their dictionary key.
                // The signed caption URL carries the actual BCP 47 language tag.
                let code = entry["url"]
                    .as_str()
                    .and_then(|s| url::Url::parse(s).ok())
                    .and_then(|url| {
                        url.query_pairs()
                            .find(|(k, _)| k == "lang")
                            .and_then(|(_, value)| language(&value))
                    })
                    .or_else(|| language(key));
                let Some(code) = code else { continue };
                if result.subtitles.iter().any(|s| s.language == code) {
                    continue;
                }
                let mut selected = json!({"ext":entry["ext"]});
                let field = if entry["data"].is_string() {
                    "data"
                } else {
                    "url"
                };
                selected[field] = entry[field].clone();
                result.subtitles.push(Subtitle {
                    language: code,
                    automatic,
                    entry: selected,
                });
            }
        }
        let preferred = metadata
            .language
            .as_deref()
            .and_then(language)
            .or_else(|| result.audio.first().map(|a| a.language.clone()));
        result
            .subtitles
            .sort_by_key(|s| (Some(&s.language) != preferred.as_ref(), s.automatic));
        result
    }

    pub(super) fn add_transcripts(&self, profiles: &mut Vec<Profile>) {
        if self.subtitles.is_empty() {
            return;
        }
        for kind in ["txt", "srt"] {
            profiles.push(Profile {
                id: format!("transcript-{kind}"),
                kind,
                silent: true,
                source: Source::Transcript,
                width: None,
                height: None,
                fps: None,
            });
        }
    }

    pub(super) fn resolve(
        &self,
        profile: &Profile,
        selection: &Selection,
    ) -> MediaResult<Plan<'_>> {
        let mut plan = Plan::default();
        let transcript = matches!(profile.source, Source::Transcript);
        if !selection.valid_for(profile.kind) {
            return Err("invalidTracks");
        }
        plan.audio.extend(
            self.audio
                .iter()
                .filter(|a| selection.all || selection.audio.contains(&a.language)),
        );
        plan.subtitles.extend(
            self.subtitles
                .iter()
                .filter(|s| selection.all || selection.subtitles.contains(&s.language)),
        );
        if !selection.all
            && (plan.audio.len() != selection.audio.len()
                || plan.subtitles.len() != selection.subtitles.len())
        {
            return Err("invalidTracks");
        }
        if transcript && plan.subtitles.is_empty() {
            plan.subtitles
                .push(self.subtitles.first().ok_or("noTranscript")?);
        }
        Ok(plan)
    }
}

const MAX_BYTES: usize = 8 * 1024 * 1024;

impl Engines {
    async fn subtitles(
        &self,
        analysis: &Analysis,
        plan: &Plan<'_>,
        dir: &Path,
    ) -> MediaResult<Vec<PathBuf>> {
        if plan.subtitles.is_empty() {
            return Ok(Vec::new());
        }
        tokio::fs::create_dir(dir).await.map_err(|_| "disk")?;
        let mut manifest: Value = serde_json::from_slice(&analysis.info).map_err(|_| "engine")?;
        // One yt-dlp process for the entire selection. Synthetic keys keep paths
        // independent of source metadata, even on case-insensitive filesystems.
        manifest["subtitles"] = json!({});
        for (i, track) in plan.subtitles.iter().enumerate() {
            manifest["subtitles"][format!("track{i}")] = json!([track.entry]);
        }
        manifest["automatic_captions"] = json!({});
        manifest["requested_subtitles"] = Value::Null;
        let mut yt = self.yt_dlp();
        yt.current_dir(dir).args([
            "--quiet",
            "--skip-download",
            "--write-subs",
            "--sub-langs",
            "all",
            "--output",
            "caption.%(ext)s",
        ]);
        Self::from_manifest(yt, &serde_json::to_vec(&manifest).map_err(|_| "engine")?).await?;
        let mut files = Vec::new();
        for (i, track) in plan.subtitles.iter().enumerate() {
            files.push(self.normalize_subtitle(dir, track, i).await?);
        }
        Ok(files)
    }

    async fn normalize_subtitle(
        &self,
        dir: &Path,
        track: &Subtitle,
        i: usize,
    ) -> MediaResult<PathBuf> {
        let vtt = track.entry["ext"] == "vtt";
        let input = dir.join(format!(
            "caption.track{i}.{}",
            if vtt { "vtt" } else { "srt" }
        ));
        let result = dir.join(format!("normalized-{i}.srt"));
        let size = tokio::fs::metadata(&input)
            .await
            .map_err(|_| "noTranscript")?
            .len();
        if size == 0 || size > MAX_BYTES as u64 {
            return Err("noTranscript");
        }
        run(command(&self.ffmpeg)
            .args([
                "-nostdin",
                "-v",
                "error",
                "-n",
                "-protocol_whitelist",
                "file",
                "-f",
                if vtt { "webvtt" } else { "srt" },
                "-i",
            ])
            .arg(input)
            .args(["-map", "0:s:0", "-c:s", "srt"])
            .arg(&result))
        .await
        .map_err(|_| "noTranscript")?;
        let data = tokio::fs::read_to_string(&result)
            .await
            .map_err(|_| "noTranscript")?;
        if data.len() > MAX_BYTES || plain_text(&data, track.automatic).is_empty() {
            return Err("noTranscript");
        }
        Ok(result)
    }

    pub(super) async fn transcript(
        &self,
        analysis: &Analysis,
        plan: &Plan<'_>,
        kind: &str,
        dir: &Path,
        result: &Path,
    ) -> MediaResult<()> {
        let srt = self
            .subtitles(analysis, plan, &dir.join("sub"))
            .await?
            .pop()
            .ok_or("noTranscript")?;
        if kind == "txt" {
            let data = tokio::fs::read_to_string(srt).await.map_err(|_| "disk")?;
            tokio::fs::write(result, plain_text(&data, plan.subtitles[0].automatic))
                .await
                .map_err(|_| "disk")
        } else {
            tokio::fs::rename(srt, result).await.map_err(|_| "disk")
        }
    }

    pub(super) async fn matroska(
        &self,
        analysis: &Analysis,
        profile: &Profile,
        plan: &Plan<'_>,
        dir: &Path,
        ffmpeg: &mut Command,
    ) -> MediaResult<()> {
        let (video, fallback) = match &profile.source {
            Source::Separate { video, audio } => (video, Some(audio)),
            Source::Combined(id) | Source::Progressive(id) | Source::Silent(id) => (id, None),
            _ => return Err("noFormats"),
        };
        // Verify all captions before transferring the larger video.
        let subtitles = self.subtitles(analysis, plan, &dir.join("sub")).await?;
        self.fetch(analysis, video, &dir.join("source")).await?;
        let mut inputs = 1;
        let mut maps = vec!["0:v:0".to_owned()];
        let mut metadata = vec![];
        if plan.audio.is_empty() {
            if let Some(audio) = fallback {
                let path = dir.join("audio");
                self.fetch(analysis, audio, &path).await?;
                ffmpeg.arg("-i").arg(path);
                maps.push("1:a:0".into());
                inputs += 1;
            } else if !profile.silent {
                maps.push(
                    if matches!(profile.source, Source::Progressive(_)) {
                        "0:a:0?"
                    } else {
                        "0:a:0"
                    }
                    .into(),
                );
            }
        }
        for (i, track) in plan.audio.iter().enumerate() {
            let index = if track.format == *video {
                0
            } else {
                let path = dir.join(format!("audio-{i}"));
                self.fetch(analysis, &track.format, &path).await?;
                ffmpeg.arg("-i").arg(path);
                inputs += 1;
                inputs - 1
            };
            maps.push(format!("{index}:a:0"));
            metadata.push((format!("a:{i}"), &track.language));
        }
        for (i, (track, path)) in plan.subtitles.iter().zip(subtitles).enumerate() {
            ffmpeg.args(["-f", "srt", "-i"]).arg(path);
            maps.push(format!("{inputs}:s:0"));
            inputs += 1;
            metadata.push((format!("s:{i}"), &track.language));
        }
        for map in maps {
            ffmpeg.arg("-map").arg(map);
        }
        ffmpeg.args(["-c", "copy", "-map_metadata", "-1", "-map_chapters", "-1"]);
        for (stream, code) in metadata {
            ffmpeg
                .arg(format!("-metadata:s:{stream}"))
                .arg(format!("language={code}"))
                .arg(format!("-metadata:s:{stream}"))
                .arg(format!("title={code}"))
                .arg(format!("-disposition:{stream}"))
                .arg(if stream == "a:0" { "default" } else { "0" });
        }
        Ok(())
    }
}

impl Plan<'_> {
    pub(super) fn audio_format(&self) -> Option<&str> {
        self.audio.first().map(|track| track.format.as_str())
    }

    pub(super) fn verify(
        &self,
        audio: &[(String, Option<String>)],
        subtitles: &[(String, Option<String>)],
    ) -> bool {
        (self.audio.is_empty()
            || (self.audio.len() == audio.len()
                && self.audio.iter().zip(audio).all(|(track, (codec, lang))| {
                    matches!(codec.as_str(), "aac" | "opus")
                        && lang.as_ref() == Some(&track.language)
                })))
            && self.subtitles.len() == subtitles.len()
            && self
                .subtitles
                .iter()
                .zip(subtitles)
                .all(|(track, (codec, lang))| {
                    codec == "subrip" && lang.as_ref() == Some(&track.language)
                })
    }
}

// Input is FFmpeg's normalized SRT. Rolling captions often repeat the previous
// line as the first line of the next cue. Preserve repetitions within a cue.
fn plain_text(srt: &str, automatic: bool) -> String {
    let mut result = String::new();
    let mut previous = Vec::new();
    for cue in srt.replace("\r\n", "\n").split("\n\n") {
        let mut lines = cue.trim().lines();
        if !lines.next().is_some_and(|s| s.parse::<u32>().is_ok())
            || !lines.next().is_some_and(|s| s.contains(" --> "))
        {
            continue;
        }
        let mut current = Vec::new();
        for line in lines {
            let mut text = String::new();
            let mut rest = line;
            while let Some((before, after)) = rest.split_once('<') {
                text.push_str(before);
                if let Some(end) = after.bytes().take(96).position(|ch| ch == b'>')
                    && matches!(
                        after[..end].split(' ').next(),
                        Some("i" | "/i" | "u" | "/u" | "b" | "/b" | "font" | "/font")
                    )
                {
                    rest = &after[end + 1..];
                } else {
                    text.push('<');
                    rest = after;
                }
            }
            text.push_str(rest);
            let text = text
                .trim()
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&");
            if !text.is_empty() {
                current.push(text);
            }
        }
        let max_overlap = if automatic || previous != current {
            previous.len().min(current.len()).min(8)
        } else {
            0
        };
        let overlap = (1..=max_overlap)
            .rev()
            .find(|&n| previous.ends_with(&current[..n]))
            .unwrap_or(0);
        for line in &current[overlap..] {
            result.push_str(line);
            result.push('\n');
        }
        previous = current;
    }
    result
}

#[test]
fn repeated_dialogue_survives_but_rolling_automatic_cues_are_deduplicated() {
    let srt = "1\r\n00:00:00,000 --> 00:00:01,000\r\n<i>Yes</i>\r\n\r\n2\r\n00:00:01,000 --> 00:00:02,000\r\nYes\r\n";
    assert_eq!(plain_text(srt, false), "Yes\nYes\n");
    assert_eq!(plain_text(srt, true), "Yes\n");
    assert_eq!(plain_text("invalid", true), "");
}
