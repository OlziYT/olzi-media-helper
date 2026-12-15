use super::*;
use serde_json::{Value, json};

fn sample() -> Value {
    let vtt = "WEBVTT\n\n00:00:00.000 --> 00:00:00.500\nBonjour\n\n00:00:00.500 --> 00:00:01.000\nBonjour\n<i>le monde</i>\n";
    json!({
        "id":"demo","title":"demo","extractor":"youtube","extractor_key":"Youtube","language":"fr",
        "formats":[
            {"url":"https://example.invalid/video","format_id":"137","protocol":"https","width":320,"height":180,"ext":"mp4","vcodec":"avc1","acodec":"none"},
            {"url":"https://example.invalid/fr","format_id":"140-fr","protocol":"https","ext":"m4a","vcodec":"none","acodec":"aac","language":"fr","abr":150,"language_preference":10},
            {"url":"https://example.invalid/en","format_id":"140-en","protocol":"https","ext":"m4a","vcodec":"none","acodec":"aac","language":"en","abr":120}
        ],
        "subtitles":{"fr":[{"ext":"vtt","data":vtt}],"live_chat":[{"ext":"json","url":"https://example.invalid"}]},
        "automatic_captions":{
            "en-orig":[{"ext":"srt","data":"1\n00:00:00,000 --> 00:00:01,000\nHello!\n\n"}],
            "fr":[{"ext":"vtt","url":"https://example.invalid/fr"}],
            "es":[{"ext":"vtt","url":"https://example.invalid/foo?tlang=es"}],
            "de":[{"ext":"vtt","url":"file:///test"}]
        }
    })
}

fn inspect(manifest: &Value) -> Analysis {
    let metadata: Metadata = serde_json::from_value(manifest.clone()).unwrap();
    let tracks = Tracks::discover(&metadata, "YouTube");
    let mut profiles = profiles(metadata.formats.as_ref().unwrap(), "YouTube", true);
    tracks.add_transcripts(&mut profiles);
    Analysis {
        info: serde_json::to_vec(manifest).unwrap().into(),
        filename: "demo".into(),
        created: Instant::now(),
        tracks,
        profiles,
    }
}

#[test]
fn named_tracks_use_the_language_without_the_extractor_suffix() {
    let mut data = sample();
    data["subtitles"]["it-_0blXBczMBo"] =
        json!([{"ext":"vtt","url":"https://example.invalid/track?lang=it"}]);
    assert_eq!(
        json!(inspect(&data).tracks)["subtitles"][1]["language"],
        "it"
    );
}

#[test]
fn youtube_combined_audio_is_only_a_fallback_for_the_same_language() {
    let mut data = sample();
    data["language"] = json!("fr-FR");
    data["formats"][1]["language"] = json!("fr-FR");
    data["formats"][2]["language"] = json!("en-US");
    let mut combined = data["formats"][0].clone();
    combined["format_id"] = json!("18");
    combined["vcodec"] = json!("avc1.42001E");
    combined["acodec"] = json!("mp4a.40.2");
    combined["language"] = json!("fr");
    data["formats"].as_array_mut().unwrap().push(combined);
    let analysis = inspect(&data);
    assert_eq!(
        json!(analysis.tracks)["audio"],
        json!([{"language":"fr-fr"},{"language":"en-us"}])
    );
    assert_eq!(json!(analysis.tracks)["subtitles"][0]["language"], "fr");
    let mkv = analysis.profiles.iter().find(|p| p.kind == "mkv").unwrap();
    let all: Selection = serde_json::from_value(json!({"all":true})).unwrap();
    assert_eq!(
        analysis.tracks.resolve(mkv, &all).unwrap().audio_format(),
        Some("140-fr")
    );

    // Keep distinct regional dubs and standalone tracks, including generic French.
    let mut dub = data["formats"][1].clone();
    dub["language"] = json!("fr-CA");
    dub["format_id"] = json!("fr-ca");
    data["formats"].as_array_mut().unwrap().push(dub);
    let tracks = json!(inspect(&data).tracks);
    assert_eq!(tracks["audio"].as_array().unwrap().len(), 3);
    assert!(
        tracks["audio"]
            .as_array()
            .unwrap()
            .contains(&json!({"language":"fr-ca"}))
    );
    data["formats"][3]["language"] = json!("es");
    assert!(
        json!(inspect(&data).tracks)["audio"]
            .as_array()
            .unwrap()
            .contains(&json!({"language":"es"}))
    );
    data["formats"][3]["language"] = json!("fr");
    data["formats"][3]["vcodec"] = json!("none");
    assert!(
        json!(inspect(&data).tracks)["audio"]
            .as_array()
            .unwrap()
            .contains(&json!({"language":"fr"}))
    );
    data["formats"]
        .as_array_mut()
        .unwrap()
        .retain(|f| f["format_id"] == "18" || f["format_id"] == "137");
    data["formats"][1]["vcodec"] = json!("avc1");
    assert_eq!(
        json!(inspect(&data).tracks)["audio"],
        json!([{"language":"fr"}])
    );
}

#[test]
fn only_inspected_languages_can_be_requested() {
    let mut data = sample();
    let mut duplicate = data["formats"][1].clone();
    duplicate["format_id"] = json!("low");
    duplicate["abr"] = json!(32);
    data["formats"].as_array_mut().unwrap().push(duplicate);
    let analysis = inspect(&data);
    assert_eq!(
        json!(analysis.tracks),
        json!({
            "audio":[{"language":"fr"},{"language":"en"}],
            "subtitles":[{"language":"fr","automatic":false},{"language":"en","automatic":true}]
        })
    );
    let p = |kind| analysis.profiles.iter().find(|p| p.kind == kind).unwrap();
    for (kind, request) in [
        ("txt", json!({"subtitles":["fr","en"]})),
        ("txt", json!({"subtitles":["wrong"]})),
        ("mkv", json!({"audio":["fr","fr"]})),
        ("mp4", json!({"all":true})),
        ("mp3", json!({"audio":["fr","en"]})),
        ("mkv", json!({"all":true,"subtitles":["fr"]})),
        ("mkv", json!({"subtitles":["../../test"]})),
    ] {
        let selection = serde_json::from_value(request).unwrap();
        assert!(analysis.tracks.resolve(p(kind), &selection).is_err());
    }
    let audio = serde_json::from_value(json!({"audio":["en"]})).unwrap();
    assert_eq!(
        analysis
            .tracks
            .resolve(p("mp3"), &audio)
            .unwrap()
            .audio_format(),
        Some("140-en")
    );
    data["subtitles"] = Value::Null;
    data["automatic_captions"] = Value::Null;
    assert!(
        !inspect(&data)
            .profiles
            .iter()
            .any(|p| matches!(p.kind, "txt" | "srt"))
    );
}

// Opt-in offline integration with the pinned binaries. Only synthetic streams
// are served, only on an ephemeral loopback port, and never played.
#[tokio::test]
#[ignore = "set OLZI_TEST_ENGINES to a verified directory with yt-dlp, Deno, FFmpeg and ffprobe"]
async fn real_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let mut engines = Engines::new(
        std::env::var_os("OLZI_TEST_ENGINES").unwrap().into(),
        Destination::Fixed(dir.path().into()),
    )
    .unwrap();
    let mut router = axum::Router::new();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mut manifest = sample();
    let mut analysis = inspect(&manifest);
    for (i, format) in manifest["formats"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        let name = format!("{i}.mp4");
        let path = dir.path().join(&name);
        let mut ffmpeg = command(&engines.ffmpeg);
        ffmpeg.args(["-nostdin", "-v", "error", "-f", "lavfi", "-i"]);
        if i == 0 {
            ffmpeg.args(["color=size=320x180:duration=1", "-c:v", "libx264"]);
        } else {
            ffmpeg
                .arg(format!("sine=frequency={}:duration=1", i * 220))
                .args(["-c:a", "aac"]);
        }
        run(ffmpeg.arg(&path)).await.unwrap();
        let data = std::fs::read(path).unwrap();
        router = router.route(&format!("/{name}"), axum::routing::get(async move || data));
        format["url"] = json!(format!("http://{addr}/{name}"));
        format["protocol"] = json!("http");
    }
    analysis.info = serde_json::to_vec(&manifest).unwrap().into();
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    for (kind, selection) in [
        ("txt", json!({})),
        ("srt", json!({"subtitles":["en"]})),
        ("mkv", json!({"all":true})),
        ("mkv", json!({"audio":["en"],"subtitles":["fr"]})),
        ("mp4", json!({})),
        ("flac", json!({"audio":["en"]})),
    ] {
        let p = analysis.profiles.iter().find(|p| p.kind == kind).unwrap();
        let selection: Selection = serde_json::from_value(selection).unwrap();
        let output = engines
            .download(&analysis, p, &selection, false, async {})
            .await
            .unwrap();
        let Output::Disk(name) = output else { panic!() };
        let path = dir.path().join(name);
        match kind {
            "txt" => assert_eq!(
                std::fs::read_to_string(path).unwrap(),
                "Bonjour\nle monde\n"
            ),
            "srt" => assert!(std::fs::read_to_string(path).unwrap().contains("Hello!")),
            "mkv" => {
                let probe: Value = json(
                    command(&engines.ffprobe)
                        .args(["-v", "error", "-show_streams", "-of", "json"])
                        .arg(path),
                )
                .await
                .unwrap();
                assert_eq!(
                    probe["streams"].as_array().unwrap().len(),
                    if selection.all { 5 } else { 3 }
                );
                assert_eq!(
                    probe["streams"][1]["tags"]["language"],
                    if selection.all { "fr" } else { "en" }
                );
            }
            _ => assert!(path.exists()),
        }
    }
    engines.output = Destination::Fixed(dir.path().join("unavailable"));
    let txt = analysis.profiles.iter().find(|p| p.kind == "txt").unwrap();
    let selection: Selection = serde_json::from_value(json!({})).unwrap();
    assert!(matches!(
        engines
            .download(&analysis, txt, &selection, false, async {})
            .await,
        Err("disk")
    ));
    let browser = engines
        .download(&analysis, txt, &selection, true, async {})
        .await
        .unwrap();
    let Output::Browser(file) = browser else {
        panic!()
    };
    assert_eq!(
        std::fs::read_to_string(&file.path).unwrap(),
        "Bonjour\nle monde\n"
    );
    server.abort();
}
