use url::Url;

// Only accept the canonical forms produced by the web client. Never pass an
// untrusted URL, output name, option or extractor name through to a subprocess.
#[derive(Debug, PartialEq)]
pub struct Source {
    pub url: String,
    pub platform: &'static str,
}

pub fn parse(input: &str) -> Option<Source> {
    let url = Url::parse(input).ok()?;
    let path: Vec<_> = url.path().split('/').skip(1).collect();
    let (platform, canonical) = match (url.host_str()?, path.as_slice()) {
        ("www.youtube.com", ["watch"]) => {
            let id = url.query()?.strip_prefix("v=")?;
            if id.len() != 11 || !valid_id(id) {
                return None;
            }
            ("YouTube", format!("https://www.youtube.com/watch?v={id}"))
        }
        ("www.instagram.com", [kind @ ("reel" | "p" | "tv"), id, ""]) => {
            if !(5..=20).contains(&id.len()) || !valid_id(id) {
                return None;
            }
            (
                "Instagram",
                format!("https://www.instagram.com/{kind}/{id}/"),
            )
        }
        ("www.tiktok.com", [user, "video", id]) => {
            let user = user.strip_prefix('@')?;
            if !(1..=80).contains(&user.len())
                || !user
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_.".contains(&c))
                || !(10..=22).contains(&id.len())
                || !id.bytes().all(|c| c.is_ascii_digit())
            {
                return None;
            }
            (
                "TikTok",
                format!("https://www.tiktok.com/@{user}/video/{id}"),
            )
        }
        ("www.tiktok.com", ["t", id, ""]) if short_code(id) => {
            ("TikTok", format!("https://www.tiktok.com/t/{id}/"))
        }
        (host @ ("vm.tiktok.com" | "vt.tiktok.com"), [id, ""]) if short_code(id) => {
            ("TikTok", format!("https://{host}/{id}/"))
        }
        _ => return None,
    };
    (canonical == input).then_some(Source {
        url: canonical,
        platform,
    })
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
}

fn short_code(id: &str) -> bool {
    (5..=32).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accepts_canonical_public_video_routes() {
        for input in [
            "https://www.youtube.com/watch?v=YE7VzlLtp-4",
            "https://www.instagram.com/reel/CDUMkliABpa/",
            "https://www.instagram.com/p/Chunk8-jurw/",
            "https://www.tiktok.com/@example.test/video/6742501081818877190",
            "https://www.tiktok.com/t/ABCDE123/",
            "https://vm.tiktok.com/ABCDE123/",
        ] {
            assert_eq!(parse(input).unwrap().url, input);
        }
        for input in [
            "https://www.youtube.com.example/watch?v=YE7VzlLtp-4",
            "https://www.youtube.com/watch?v=YE7VzlLtp-4&list=example",
            "https://www.youtube.com@127.0.0.1/watch?v=YE7VzlLtp-4",
            "https://www.instagram.com/stories/example/123/",
            "https://www.instagram.com/reel/ABCDE%2F123/",
            "https://www.instagram.com:8888/reel/CDUMkliABpa/",
            "https://www.instagram.com/reel/CDUMkliABpa/?next=evil",
            "http://www.tiktok.com/@a/video/6742501081818877190",
            "https://vm.tiktok.com/ABCDE123/extra",
            "https://www.tiktok.com/@a/video/not_a_video",
        ] {
            assert_eq!(parse(input), None);
        }
    }
}
