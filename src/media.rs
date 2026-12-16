use crate::source;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::sync::Arc;
use std::{
    future::Future,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use unicode_segmentation::UnicodeSegmentation;

#[path = "tracks.rs"]
mod tracks;
#[cfg(test)]
#[path = "media_tests.rs"]
mod media_tests;
pub use tracks::{Selection, Tracks};

pub const AUDIO_FORMATS: [&str; 3] = ["mp3", "wav", "flac"];

const ANALYSIS_LIMIT: Duration = Duration::from_secs(5 * 60);
type MediaResult<T> = Result<T, &'static str>;

pub enum Destination {
    Desktop { preview: bool },
    Fixed(PathBuf),
}

impl Destination {
    fn resolve(&self) -> MediaResult<PathBuf> {
        let path = match self {
            Self::Desktop { preview } => crate::settings::download_dir(*preview).map_err(|_| "disk")?,
            Self::Fixed(path) => path.clone(),
        };
        path.canonicalize().map_err(|_| "disk")
    }
}

pub struct Engines {
    yt_dlp: PathBuf,
    deno: PathBuf,
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
    output: Destination,
}

pub struct ReadyFile {
    pub path: tempfile::TempPath,
    pub name: String,
    pub created: Instant,
}

pub enum Output {
    Browser(ReadyFile),
    Disk(String),
}

#[derive(Clone)]
pub struct Analysis {
    info: Arc<[u8]>,
    filename: String,
    created: Instant,
    pub profiles: Vec<Profile>,
    pub tracks: Tracks,
}

impl Analysis {
    pub fn expired(&self) -> bool {
        self.created.elapsed() > ANALYSIS_LIMIT
    }

    pub fn profile(&self, id: &str) -> Option<Profile> {
        if self.expired() {
            return None;
        }
        self.profiles
            .iter()
            .find(|profile| profile.id == id)
            .cloned()
    }
}

#[derive(Clone, Serialize)]
pub struct Profile {
    pub id: String,
    pub kind: &'static str,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    silent: bool,
    #[serde(skip)]
    source: Source,
}

#[derive(Clone)]
enum Source {
    Transcript,
    Audio(String),
    Combined(String),
    Progressive(String),
    Silent(String),
    Separate { video: String, audio: String },
}

#[derive(Deserialize)]
struct Metadata {
    language: Option<String>,
    #[serde(default)]
    subtitles: serde_json::Value,
    #[serde(default)]
    automatic_captions: serde_json::Value,
    #[serde(rename = "_type")]
    entry_type: Option<String>,
    id: Option<String>,
    extractor_key: Option<String>,
    formats: Option<Vec<Format>>,
    live_status: Option<String>,
    title: Option<String>,
    description: Option<String>,
    uploader: Option<String>,
    duration: Option<f64>,
}

#[derive(Serialize)]
pub struct Preview {
    title: Option<String>,
    uploader: Option<String>,
    duration: Option<u64>,
    thumbnail: Option<String>,
}

fn caption(text: Option<String>, max: usize) -> Option<String> {
    text.map(|s| s.chars().take(max).collect::<String>())
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty())
}

fn media_title(platform: &str, title: Option<String>, description: Option<String>) -> Option<String> {
    // Instagram often supplies the same generated title for every reel by a creator.
    if platform == "Instagram"
        && title.as_deref().is_none_or(|s| {
            let s = s.trim();
            s.is_empty()
                || ["Video by ", "Reel by ", "Post by "]
                    .iter()
                    .any(|prefix| s.starts_with(prefix))
        })
        && let Some(line) = description.as_deref().and_then(|text| {
            text.lines().map(str::trim).find(|line| !line.is_empty())
        })
    {
        return Some(line.to_owned());
    }
    title
}

// Only the final export uses the title. Engine paths and the extension stay under
// our control, even when the extractor returns a path or a Windows device name.
fn filename_stem(title: Option<&str>, platform: &str, id: &str) -> String {
    let clean = title.unwrap_or_default().replace(
        |c: char| {
            c.is_control()
                || r#"<>:"/\|?*"#.contains(c)
                || matches!(c, '\u{061c}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
                    | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
        },
        " ",
    );
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches([' ', '.']);
    // Leave room for the extension and duplicate suffix without splitting emoji.
    let mut stem = String::new();
    for cluster in clean.graphemes(true) {
        if stem.len() + cluster.len() > 180 {
            break;
        }
        stem.push_str(cluster);
    }
    let stem = stem.trim_end_matches([' ', '.']);
    if stem.is_empty() {
        return format!("{platform}-{id}");
    }
    let base = stem.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let device = base.strip_prefix("COM").or_else(|| base.strip_prefix("LPT"));
    if matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || device.is_some_and(|s| matches!(s.as_bytes(), [b'1'..=b'9']) || matches!(s, "¹" | "²" | "³"))
    {
        return format!("_{stem}");
    }
    stem.to_owned()
}

fn image_data(bytes: &[u8]) -> Option<String> {
    let kind = if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "jpeg"
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "webp"
    } else {
        return None;
    };
    Some(format!("data:image/{kind};base64,{}", STANDARD.encode(bytes)))
}

#[derive(Deserialize)]
struct Format {
    language: Option<String>,
    language_preference: Option<i32>,
    format_id: String,
    protocol: Option<String>,
    ext: Option<String>,
    vcodec: Option<String>,
    acodec: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    fps: Option<f64>,
    abr: Option<f64>,
    tbr: Option<f64>,
    has_drm: Option<serde_json::Value>,
}

impl Format {
    fn usable(&self) -> bool {
        self.protocol.as_deref() == Some("https")
            && self
                .has_drm
                .as_ref()
                .is_none_or(|value| value.as_bool() == Some(false))
            && !self.format_id.is_empty()
            && self
                .format_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    }

    fn audio_only(&self) -> bool {
        self.vcodec.as_deref() == Some("none")
            && self.acodec.as_deref().is_some_and(|codec| codec != "none")
    }

    fn aac(&self) -> bool {
        self.acodec
            .as_deref()
            .is_some_and(|codec| codec.starts_with("mp4a") || codec == "aac")
    }
}

impl Engines {
    pub fn new(engines: PathBuf, output: Destination) -> std::io::Result<Self> {
        let engines = engines.canonicalize()?;
        let binary = |name| -> std::io::Result<PathBuf> {
            let path = engines.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
            if !path.is_file() {
                return Err(std::io::Error::other(format!("Missing engine: {name}")));
            }
            Ok(path)
        };
        Ok(Self {
            yt_dlp: binary("yt-dlp")?,
            deno: binary("deno")?,
            ffmpeg: binary("ffmpeg")?,
            ffprobe: binary("ffprobe")?,
            output,
        })
    }

    fn yt_dlp(&self) -> Command {
        let mut command = command(&self.yt_dlp);
        command
            .args([
                "--ignore-config",
                "--no-playlist",
                "--no-plugin-dirs",
                "--no-remote-components",
                "--no-js-runtimes",
                "--no-cache-dir",
                "--no-warnings",
                "--socket-timeout",
                "15",
                "--retries",
                "2",
                "--use-extractors",
                "youtube$,instagram$,tiktok$,tiktokvm$,twitter$,vimeo$",
                "--js-runtimes",
            ])
            .arg(format!("deno:{}", self.deno.display()));
        command
    }

    pub async fn inspect(
        &self,
        source: source::Source,
        preview: bool,
        matroska: bool,
        include_tracks: bool,
    ) -> MediaResult<(Analysis, Option<Preview>)> {
        let info = run(self.yt_dlp().args([
            "--dump-single-json",
            "--playlist-end",
            "1",
            "--",
            &source.url,
        ]))
        .await?;
        let metadata: Metadata = serde_json::from_slice(&info).map_err(|_| "engine")?;
        if metadata
            .entry_type
            .as_deref()
            .is_some_and(|kind| kind != "video")
            || matches!(
                metadata.live_status.as_deref(),
                Some("is_live" | "is_upcoming" | "post_live")
            )
        {
            return Err("unavailable");
        }
        let tracks = if include_tracks {
            Tracks::discover(&metadata, source.platform)
        } else {
            Tracks::default()
        };
        let id = metadata
            .id
            .filter(|id| source::valid_id(id))
            .ok_or("unavailable")?;
        let extractor = if source.platform == "X" { "Twitter" } else { source.platform };
        if !metadata
            .extractor_key
            .is_some_and(|key| key.eq_ignore_ascii_case(extractor))
        {
            return Err("unavailable");
        }
        let mut profiles = profiles(metadata.formats.as_deref().unwrap_or_default(), source.platform, matroska);
        tracks.add_transcripts(&mut profiles);
        if include_tracks {
            // Track selections from a stale browser tab must never apply to a different video.
            let mut nonce = [0; 12];
            getrandom::fill(&mut nonce).map_err(|_| "engine")?;
            for profile in &mut profiles {
                profile.id = format!("{}-{}", hex::encode(nonce), profile.id);
            }
        }
        if profiles.is_empty() {
            return Err("noFormats");
        }
        let title = media_title(source.platform, metadata.title, metadata.description);
        let filename = filename_stem(title.as_deref(), source.platform, &id);
        let preview = if preview {
            Some(Preview {
                title: caption(title, 180),
                uploader: caption(metadata.uploader, 80),
                duration: metadata.duration
                    .filter(|n| *n > 0.0 && *n < 864000.0)
                    .map(|n| n.round() as u64),
                thumbnail: tokio::time::timeout(Duration::from_secs(6), self.thumbnail(&info))
                    .await
                    .ok()
                    .flatten(),
            })
        } else {
            None
        };
        let analysis = Analysis {
            info: info.into(),
            filename,
            profiles,
            tracks,
            created: Instant::now(),
        };
        Ok((analysis, preview))
    }

    // Keep signed image URLs inside the companion. Missing artwork never blocks a download.
    async fn thumbnail(&self, info: &[u8]) -> Option<String> {
        use tokio::io::AsyncReadExt;
        const LIMIT: u64 = 512 * 1024;
        let temp = tempfile::tempdir().ok()?;
        let mut command = self.yt_dlp();
        command.current_dir(temp.path()).args([
            "--quiet", "--skip-download", "--write-thumbnail", "--retries", "0",
            "--socket-timeout", "4",
            "--output", "thumbnail:preview.%(ext)s",
        ]);
        Self::from_manifest(command, info).await.ok()?;
        let mut entries = tokio::fs::read_dir(temp.path()).await.ok()?;
        while let Some(entry) = entries.next_entry().await.ok()? {
            if !entry.file_name().to_str()?.starts_with("preview.")
                || !entry.file_type().await.ok()?.is_file()
            {
                continue;
            }
            let file = tokio::fs::File::open(entry.path()).await.ok()?;
            let mut bytes = Vec::new();
            file.take(LIMIT + 1).read_to_end(&mut bytes).await.ok()?;
            if bytes.len() as u64 <= LIMIT {
                return image_data(&bytes);
            }
        }
        None
    }

    async fn fetch(&self, analysis: &Analysis, format: &str, path: &Path) -> MediaResult<()> {
        // Reuse the inspected manifest via stdin. No signed CDN URLs in files or process arguments.
        let mut command = self.yt_dlp();
        command
            .args([
                "--quiet",
                "--no-progress",
                "--fixup",
                "never",
                "--format",
                format,
                "-o",
            ])
            .arg(path);
        Self::from_manifest(command, &analysis.info).await
    }

    async fn from_manifest(mut command: Command, info: &[u8]) -> MediaResult<()> {
        let mut child = command
            .args(["--load-info-json", "-"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|_| "engine")?;
        let mut input = child.stdin.take().ok_or("engine")?;
        input.write_all(info).await.map_err(|_| "engine")?;
        drop(input);
        check_output(child.wait_with_output().await.map_err(|_| "engine")?).map(|_| ())
    }

    pub async fn download(
        &self,
        analysis: &Analysis,
        profile: &Profile,
        selection: &Selection,
        browser: bool,
        processing: impl Future<Output = ()>,
    ) -> MediaResult<Output> {
        let plan = analysis.tracks.resolve(profile, selection)?;
        let mut builder = tempfile::Builder::new();
        builder.prefix(".olzi-media-");
        // Read settings once per job so a change cannot move an in-flight download.
        let output = (!browser).then(|| self.output.resolve()).transpose()?;
        let staging = match &output {
            Some(path) => builder.tempdir_in(path),
            None => builder.tempdir(),
        }.map_err(|_| "disk")?;
        let first = staging.path().join("source");
        let second = staging.path().join("audio");
        let result = staging.path().join(format!("result.{}", profile.kind));
        let mut ffmpeg = command(&self.ffmpeg);
        ffmpeg
            .args(["-nostdin", "-v", "error", "-n", "-i"])
            .arg(&first);
        match &profile.source {
            Source::Transcript => {
                self.transcript(analysis, &plan, profile.kind, staging.path(), &result).await?;
            }
            _ if profile.kind == "mkv" => {
                self.matroska(analysis, profile, &plan, staging.path(), &mut ffmpeg).await?;
            }
            Source::Audio(format) => {
                self.fetch(analysis, plan.audio_format().unwrap_or(format), &first).await?;
                ffmpeg.args(["-map", "0:a:0", "-vn", "-map_metadata", "-1", "-map_chapters", "-1"]);
                // Encode directly from the selected source. Keep its sample rate and channels.
                match profile.kind {
                    "mp3" => ffmpeg.args(["-c:a", "libmp3lame", "-q:a", "2"]),
                    "wav" => ffmpeg.args(["-c:a", "pcm_s24le", "-rf64", "auto"]),
                    "flac" => ffmpeg.args(["-c:a", "flac", "-sample_fmt", "s32", "-bits_per_raw_sample", "24"]),
                    _ => return Err("noFormats"),
                };
            }
            Source::Silent(format) => {
                self.fetch(analysis, format, &first).await?;
                ffmpeg.args([
                    "-map",
                    "0:v:0",
                    "-an",
                    "-c:v",
                    "copy",
                ]);
            }
            Source::Combined(format) | Source::Progressive(format) => {
                self.fetch(analysis, format, &first).await?;
                let audio = if matches!(profile.source, Source::Progressive(_)) { "0:a:0?" } else { "0:a:0" };
                ffmpeg.args([
                    "-map",
                    "0:v:0",
                    "-map",
                    audio,
                    "-c",
                    "copy",
                ]);
            }
            Source::Separate { video, audio } => {
                self.fetch(analysis, video, &first).await?;
                self.fetch(analysis, audio, &second).await?;
                ffmpeg.arg("-i").arg(&second).args([
                    "-map",
                    "0:v:0",
                    "-map",
                    "1:a:0",
                    "-c",
                    "copy",
                ]);
            }
        }
        if profile.kind == "mp4" {
            ffmpeg.args(["-movflags", "+faststart"]);
        }
        processing.await;
        if !matches!(profile.source, Source::Transcript) {
            run(ffmpeg.arg(&result)).await.map_err(|_| "encode")?;
            self.verify(profile, &plan, &result).await?;
        }
        if let Some(output) = output {
            publish(&output, result, &analysis.filename, profile.kind).map(Output::Disk)
        } else {
            let path = tempfile::NamedTempFile::new().map_err(|_| "disk")?.into_temp_path();
            std::fs::rename(result, &path).map_err(|_| "disk")?;
            Ok(Output::Browser(ReadyFile {
                path,
                name: format!("{}.{}", analysis.filename, profile.kind),
                created: Instant::now(),
            }))
        }
    }

    async fn verify(&self, profile: &Profile, plan: &tracks::Plan<'_>, path: &Path) -> MediaResult<()> {
        #[derive(Deserialize)]
        struct Probe {
            streams: Vec<Stream>,
            format: Container,
        }
        #[derive(Deserialize)]
        struct Container {
            format_name: String,
        }
        #[derive(Deserialize)]
        struct Stream {
            tags: Option<Tags>,
            codec_name: String,
            codec_type: String,
            bits_per_raw_sample: Option<String>,
            width: Option<u32>,
            height: Option<u32>,
        }
        #[derive(Deserialize)]
        struct Tags {
            language: Option<String>,
        }
        let probe: Probe = json(
            command(&self.ffprobe)
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "format=format_name:stream=codec_name,codec_type,width,height,bits_per_raw_sample:stream_tags=language",
                    "-of",
                    "json",
                ])
                .arg(path),
        )
        .await
        .map_err(|_| "verify")?;
        let audio = probe
            .streams
            .iter()
            .find(|stream| stream.codec_type == "audio")
            .map(|stream| stream.codec_name.as_str());
        let video = probe
            .streams
            .iter()
            .find(|stream| stream.codec_type == "video");
        let expected_audio = if profile.silent { None } else { Some("aac") };
        let mkv = profile.kind == "mkv";
        if mkv {
            let streams = |kind: &str| probe.streams.iter().filter(|s| s.codec_type == kind)
                .map(|s| (s.codec_name.clone(), s.tags.as_ref().and_then(|t| t.language.clone())))
                .collect::<Vec<_>>();
            if !plan.verify(&streams("audio"), &streams("subtitle")) { return Err("verify"); }
        }
        let audio_matches = audio == expected_audio
            || (mkv && !profile.silent && audio == Some("opus"))
            || (matches!(profile.source, Source::Progressive(_)) && audio.is_none());
        match (profile.kind, video) {
            ("mp3", None) if audio == Some("mp3") => Ok(()),
            ("wav", None) if audio == Some("pcm_s24le") => Ok(()),
            ("flac", None) if audio == Some("flac") && probe.streams.iter().any(|s| {
                s.codec_type == "audio" && s.bits_per_raw_sample.as_deref() == Some("24")
            }) => Ok(()),
            ("mp4" | "mkv", Some(video))
                if audio_matches
                    && probe.format.format_name.split(',').any(|f| f == if mkv { "matroska" } else { "mp4" })
                    && (video.codec_name == "h264" || (mkv && matches!(video.codec_name.as_str(), "vp9" | "av1")))
                    && video.width.is_some_and(|w| {
                        w > 0 && profile.width.is_none_or(|expected| w == expected)
                    })
                    && video.height.is_some_and(|h| {
                        h > 0 && profile.height.is_none_or(|expected| h == expected)
                    }) =>
            {
                Ok(())
            }
            _ => Err("verify"),
        }
    }
}

fn profiles(formats: &[Format], platform: &str, matroska: bool) -> Vec<Profile> {
    // TikTok can report the cover dimensions instead of the video dimensions.
    // Its separate music track can be a different length from the actual clip.
    let tiktok = platform == "TikTok";
    // X and Vimeo may omit codecs on progressive HTTPS files. Only try their
    // direct MP4 variants. The final file must still pass ffprobe verification.
    let progressive = |f: &Format| {
        matches!(platform, "X" | "Vimeo")
            && f.usable()
            && f.format_id.starts_with("http-")
            && f.ext.as_deref() == Some("mp4")
            && f.vcodec.as_deref().is_none_or(|c| c.starts_with("avc1") || c == "h264")
            && (f.acodec.is_none() || f.aac() || f.acodec.as_deref() == Some("none"))
    };
    let mut result = Vec::new();
    let audio = formats.iter().filter(|f| f.usable() && f.audio_only());
    let best_audio = audio.clone().max_by(|a, b| {
        a.abr
            .or(a.tbr)
            .unwrap_or_default()
            .total_cmp(&b.abr.or(b.tbr).unwrap_or_default())
    });
    let best_audio_for = |mkv: bool| audio.clone().filter(|f| f.aac() || (mkv && f.acodec.as_deref() == Some("opus"))).max_by(|a, b| {
        a.abr
            .or(a.tbr)
            .unwrap_or_default()
            .total_cmp(&b.abr.or(b.tbr).unwrap_or_default())
    });
    let combined = formats
        .iter()
        .rev()
        .find(|f| f.usable() && f.aac() && !f.audio_only());
    let has_audio = formats
        .iter()
        .any(|f| f.acodec.as_deref().is_some_and(|c| c != "none"));
    // Keep MP4 IDs stable and only return extra profiles to clients that requested them.
    for kind in ["mp4", "mkv"] {
        let mkv = kind == "mkv";
        if mkv && !matroska { break; }
        let separate_audio = best_audio_for(mkv);
        for format in formats.iter().rev().filter(|f| {
            f.usable()
                && (f.ext.as_deref() == Some("mp4") || (mkv && f.ext.as_deref() == Some("webm")))
                && (progressive(f) || (f.vcodec
                    .as_deref()
                    .is_some_and(|codec| codec.starts_with("avc1") || codec == "h264"
                        || (mkv && (codec == "vp9" || codec.starts_with("vp09") || codec.starts_with("av01") || codec == "av1")))
                    && f.width.is_some()
                    && f.height.is_some()))
        }) {
            let (width, height, fps) = if tiktok {
                (None, None, None)
            } else {
                (format.width, format.height, format.fps)
            };
            if result.iter().any(|profile: &Profile| {
                profile.kind == kind && (profile.width, profile.height, profile.fps) == (width, height, fps)
            }) {
                continue;
            }
            let source = if progressive(format) && format.acodec.is_none() {
                Source::Progressive(format.format_id.clone())
            } else if format.aac() || (mkv && format.acodec.as_deref() == Some("opus")) {
                Source::Combined(format.format_id.clone())
            } else if let Some(audio) = separate_audio {
                Source::Separate {
                    video: format.format_id.clone(),
                    audio: audio.format_id.clone(),
                }
            } else if !has_audio && format.acodec.as_deref() == Some("none") {
                Source::Silent(format.format_id.clone())
            } else {
                continue;
            };
            result.push(Profile {
                id: format!("video-{}", result.len()),
                kind,
                width,
                height,
                fps,
                silent: matches!(source, Source::Silent(_)),
                source,
            });
        }
    }
    result.sort_by_key(|profile| std::cmp::Reverse(profile.height.min(profile.width)));
    let audio_track = if tiktok {
        combined
    } else {
        best_audio.or(combined).or_else(|| formats.iter().rev().find(|f| progressive(f) && f.acodec.is_none()))
    };
    if let Some(format) = audio_track {
        result.extend(AUDIO_FORMATS.map(|kind| Profile {
            // Older clients still select the MP3 profile by its original ID.
            id: if kind == "mp3" { "audio".into() } else { format!("audio-{kind}") },
            kind,
            width: None,
            height: None,
            fps: None,
            silent: false,
            source: Source::Audio(format.format_id.clone()),
        }));
    }
    result
}

fn publish(output: &Path, result: PathBuf, stem: &str, extension: &str) -> MediaResult<String> {
    let mut temporary = tempfile::TempPath::try_from_path(result).map_err(|_| "disk")?;
    for index in 0..100 {
        let suffix = if index == 0 {
            String::new()
        } else {
            format!(" ({index})")
        };
        let name = format!("{stem}{suffix}.{extension}");
        match temporary.persist_noclobber(output.join(&name)) {
            Ok(()) => return Ok(name),
            Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {
                temporary = error.path
            }
            Err(_) => return Err("disk"),
        }
    }
    Err("disk")
}

fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW for console-based encoders
    command
        .kill_on_drop(true)
        .stdin(std::process::Stdio::null());
    command
}

async fn run(command: &mut Command) -> MediaResult<Vec<u8>> {
    let output = command.output().await.map_err(|_| "engine")?;
    check_output(output)
}

fn check_output(output: std::process::Output) -> MediaResult<Vec<u8>> {
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(classify_error(&String::from_utf8_lossy(&output.stderr)))
}

fn classify_error(error: &str) -> &'static str {
    if error.contains("HTTP Error 403")
        || error.contains("HTTP Error 429")
        || error.contains("429 Too Many Requests")
        || error.contains("not a bot")
        || error.contains("IP address is blocked")
        || error.contains("rate-limit")
    {
        "limited"
    } else if error.contains("Requested format is not available") {
        "analysisExpired"
    } else if error.contains("Video unavailable")
        || error.contains("video is unavailable")
        || error.contains("Private video")
        || error.contains("login")
        || error.contains("not available")
        || error.contains("private")
        || error.contains("no video")
    {
        "unavailable"
    } else {
        "engine"
    }
}

async fn json<T: DeserializeOwned>(command: &mut Command) -> MediaResult<T> {
    serde_json::from_slice(&run(command).await?).map_err(|_| "engine")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_videos_are_distinct_from_expired_formats_and_throttling() {
        assert_eq!(classify_error("ERROR: [youtube] This video is unavailable"), "unavailable");
        assert_eq!(classify_error("Requested format is not available"), "analysisExpired");
        assert_eq!(classify_error("This video is unavailable: HTTP Error 429"), "limited");
    }

    #[test]
    fn preview_accepts_only_raster_data_and_short_plain_captions() {
        assert!(image_data(b"<svg onload='alert()'/>").is_none());
        assert!(image_data(b"https://example.org").is_none());
        assert!(image_data(b"RIFF....WEBP").unwrap().starts_with("data:image/webp;base64,"));
        assert_eq!(caption(Some("  A\n  B  C".into()), 7).as_deref(), Some("A B"));
        assert_eq!(caption(Some("  ".into()), 10), None);
    }

    #[test]
    fn only_known_progressive_extractors_may_omit_codecs() {
        let formats: Vec<Format> = serde_json::from_str(r#"[
            {"format_id":"http-832","protocol":"https","ext":"mp4","width":640,"height":360},
            {"format_id":"http-1000","protocol":"https","ext":"mp4","has_drm":true},
            {"format_id":"http-123","protocol":"http","ext":"mp4"},
            {"format_id":"http-1234","protocol":"https","ext":"mp4","vcodec":"vp9"}
        ]"#).unwrap();
        for platform in ["Vimeo", "X"] {
            let options = profiles(&formats, platform, false);
            assert_eq!(options.len(), 4);
            assert!(matches!(&options[0].source, Source::Progressive(id) if id == "http-832"));
            assert!(matches!(&options[1].source, Source::Audio(id) if id == "http-832"));
        }
        assert!(profiles(&formats, "Instagram", false).is_empty());
    }

    #[test]
    fn vimeo_connection_error_is_distinct_from_a_codec_error() {
        assert_eq!(classify_error("Got HTTP Error 403"), "limited");
        assert_eq!(classify_error("HTTP Error 429"), "limited");
        assert_eq!(classify_error("Private video"), "unavailable");
    }

    #[test]
    fn silent_reels_never_offer_an_audio_track() {
        let formats: Vec<Format> = serde_json::from_str(r#"[{"format_id":"dash-1v","protocol":"https","ext":"mp4","width":720,"height":1280,"vcodec":"avc1.4d401f","acodec":"none"}]"#).unwrap();
        let choices = profiles(&formats, "Instagram", false);
        assert_eq!(choices.len(), 1);
        assert!(choices[0].silent);
    }

    #[test]
    fn tiktok_audio_exports_share_the_original_combined_stream() {
        let formats: Vec<Format> = serde_json::from_str(r#"[
            {"format_id":"audio","protocol":"https","ext":"m4a","vcodec":"none","acodec":"aac"},
            {"format_id":"h264_540p_1-0","protocol":"https","ext":"mp4","width":576,"height":1024,"vcodec":"h264","acodec":"aac"}
        ]"#).unwrap();
        let choices = profiles(&formats, "TikTok", false);
        assert_eq!(choices.len(), 4);
        assert!(matches!(choices[0].source, Source::Combined(_)));
        assert_eq!(choices[0].width, None);
        for (profile, (kind, id)) in choices[1..].iter().zip([
            ("mp3", "audio"), ("wav", "audio-wav"), ("flac", "audio-flac")
        ]) {
            assert_eq!(profile.kind, kind);
            assert_eq!(profile.id, id);
            assert!(matches!(&profile.source, Source::Audio(src) if src == "h264_540p_1-0"));
        }
    }

    #[test]
    fn selects_only_compatible_video_and_separate_audio() {
        let data = r#"[
            {"format_id":"140","protocol":"https","ext":"m4a","vcodec":"none","acodec":"mp4a.40.2","abr":120},
            {"format_id":"251","protocol":"https","ext":"webm","vcodec":"none","acodec":"opus","abr":130},
            {"format_id":"137","protocol":"https","ext":"mp4","width":1920,"height":1080,"vcodec":"avc1.640028","acodec":"none"},
            {"format_id":"271","protocol":"https","ext":"webm","width":2560,"height":1440,"vcodec":"vp9","acodec":"none"},
            {"format_id":"drm","protocol":"https","ext":"mp4","width":2560,"height":1440,"vcodec":"avc1","acodec":"none","has_drm":"maybe"}
        ]"#;
        let formats: Vec<Format> = serde_json::from_str(data).unwrap();
        let extended = profiles(&formats, "YouTube", true);
        let mkv: Vec<_> = extended.iter().filter(|p| p.kind == "mkv").collect();
        assert_eq!(mkv.len(), 2);
        assert_eq!(mkv[0].height, Some(1440));
        assert!(matches!(&mkv[0].source, Source::Separate { video, audio } if video == "271" && audio == "251"));
        assert_ne!(mkv[1].id, extended.iter().find(|p| p.kind == "mp4").unwrap().id);
        let choices = profiles(&formats, "YouTube", false);
        assert_eq!(choices.len(), 4);
        assert_eq!(choices[0].height, Some(1080));
        assert!(
            matches!(&choices[0].source, Source::Separate { video, audio } if video == "137" && audio == "140")
        );
        assert!(choices[1..].iter().all(|p| matches!(&p.source, Source::Audio(format) if format == "251")));
    }
}
