fn number(text: &str) -> Option<u32> {
    if (text.len() > 1 && text.starts_with('0')) || !text.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn components(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.split('.');
    let version = (
        number(parts.next()?)?,
        number(parts.next()?)?,
        number(parts.next()?)?,
    );
    parts.next().is_none().then_some(version)
}

pub(crate) fn newer<'a>(tag: &'a str, current: &str) -> Result<Option<&'a str>, &'static str> {
    let candidate = tag.strip_prefix('v').ok_or("Invalid release tag")?;
    let published = components(candidate).ok_or("Invalid release version")?;
    let installed = components(current).ok_or("Invalid installed version")?;
    Ok((published > installed).then_some(candidate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_release_components_numerically() {
        assert_eq!(newer("v0.2.0", "0.1.44"), Ok(Some("0.2.0")));
        assert_eq!(newer("v0.2.0", "0.2.0"), Ok(None));
        assert_eq!(newer("v0.2.0", "0.10.0"), Ok(None));
        assert_eq!(newer("v0.10.1", "0.9.9"), Ok(Some("0.10.1")));
        assert_eq!(newer("v1.0.0", "0.10.0"), Ok(Some("1.0.0")));
    }

    #[test]
    fn rejects_non_release_tags_and_invalid_components() {
        for tag in [
            "0.3.0",
            "v0.3",
            "v0.3.0-rc",
            "v0.3.0\n",
            "v0.3.0.0",
            "v0.030.1",
            "v+1.2.3",
            "v4294967296.3.0",
            "v0.3.0/elsewhere",
            "v0.3.",
        ] {
            assert!(newer(tag, "0.2.0").is_err(), "{tag}");
        }
        assert!(newer("v1.0.0", "unversioned").is_err());
    }
}
