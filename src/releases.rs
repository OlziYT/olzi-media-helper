//! Version ordering shared by the signed Windows updater and the release page.
pub fn version(raw: &str) -> Option<([u32; 3], bool, u32)> {
    fn number(value: &str) -> Option<u32> {
        let n = value.parse::<u32>().ok()?;
        (value == n.to_string()).then_some(n)
    }
    let (base, stable, serial) = match raw.split_once("-beta.") {
        Some((base, serial)) => (base, false, number(serial).filter(|n| *n > 0)?),
        None => (raw, true, 0),
    };
    let mut parts = base.split('.');
    let result = [
        number(parts.next()?)?,
        number(parts.next()?)?,
        number(parts.next()?)?,
    ];
    parts.next().is_none().then_some((result, stable, serial))
}

pub fn page(available: &str) -> Option<String> {
    version(available)?;
    Some(format!(
        "https://github.com/OlziYT/olzi-media-helper/releases/tag/v{available}"
    ))
}

#[cfg(any(not(windows), test))]
fn latest(data: &[u8], beta: bool) -> Result<Option<String>, ()> {
    #[derive(serde::Deserialize)]
    struct Item {
        tag_name: String,
        draft: bool,
        prerelease: bool,
        #[serde(default)]
        immutable: bool,
    }
    let items: Vec<Item> = serde_json::from_slice(data).map_err(|_| ())?;
    let best = items
        .iter()
        .filter(|item| !item.draft && item.immutable && (!item.prerelease || beta))
        .filter_map(|item| {
            let name = item.tag_name.strip_prefix('v')?;
            let number = version(name)?;
            (number.1 != item.prerelease).then_some((number, name))
        })
        .max()
        .ok_or(())?;
    Ok((best.0 > version(env!("CARGO_PKG_VERSION")).ok_or(())?).then(|| best.1.to_owned()))
}

#[cfg(not(windows))]
pub fn check(beta: bool) -> Result<Option<String>, ()> {
    let output = std::process::Command::new("/usr/bin/curl")
        .args([
            "-q",
            "-fsS",
            "--proto",
            "=https",
            "--max-time",
            "12",
            "--max-filesize",
            "2097152",
            "https://api.github.com/repos/OlziYT/olzi-media-helper/releases?per_page=30",
        ])
        .output()
        .map_err(|_| ())?;
    if !output.status.success() || output.stdout.len() > 2 * 1024 * 1024 {
        return Err(());
    }
    latest(&output.stdout, beta)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_page_requires_a_real_release_on_the_selected_channel() {
        let data = br#"[
            {"tag_name":"v99.1.1","draft":false,"prerelease":false,"immutable":true},
            {"tag_name":"v99.1.2-beta.2","draft":false,"prerelease":true,"immutable":true},
            {"tag_name":"v99.1.3","draft":true,"prerelease":false,"immutable":true},
            {"tag_name":"v99.1.4","draft":false,"prerelease":false,"immutable":false},
            {"tag_name":"v99.1.5-beta.1","draft":false,"prerelease":false,"immutable":true}
        ]"#;
        assert_eq!(latest(data, false).unwrap().as_deref(), Some("99.1.1"));
        assert_eq!(
            latest(data, true).unwrap().as_deref(),
            Some("99.1.2-beta.2")
        );
        assert!(latest(b"[]", false).is_err());
        assert!(page("1.0.0?redirect").is_none());
    }
}
