//! Select a matching audio track while preserving explicit and saved choices.

use fp_core::language::Tag;
use fp_media::MediaInfo;
use fp_sources::PlaybackTrack;

/// Choose a playable source using advertised audio, resolution and size.
pub fn source_version<'a>(
    versions: &'a [fp_sources::CatalogVersion],
    preferred: &str,
) -> Option<&'a str> {
    versions
        .iter()
        .filter(|version| !version.unavailable)
        .max_by_key(|version| {
            (
                version
                    .audio_languages
                    .iter()
                    .any(|language| language == preferred),
                version.height,
                version.range.is_some(),
                version.size,
            )
        })
        .map(|version| version.id.as_str())
}

fn rank(
    language: Option<&str>,
    title: Option<&str>,
    default: bool,
    preferred: &str,
) -> Option<bool> {
    let title = title.unwrap_or_default();
    let code = language
        .and_then(|s| Tag::parse(s).code)
        .or_else(|| Tag::parse(title).code);
    if code != Some(preferred) {
        return None;
    }
    let title = title.to_ascii_lowercase();
    let alternate = [
        "commentary",
        "audio description",
        "descriptive",
        "visually impaired",
    ]
    .iter()
    .any(|label| title.contains(label));
    (!alternate).then_some(!default)
}

pub fn media_track(info: &MediaInfo, preferred: &str) -> Option<usize> {
    info.audio_streams()
        .filter_map(|track| {
            rank(
                track.language.as_deref(),
                track.title.as_deref(),
                track.default,
                preferred,
            )
            .map(|rank| (rank, track.index))
        })
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, index)| index)
}

pub fn source_track(tracks: &[PlaybackTrack], preferred: &str) -> Option<String> {
    tracks
        .iter()
        .filter(|track| !track.subtitle)
        .filter_map(|track| {
            rank(
                track.language.as_deref(),
                Some(&track.title),
                track.selected,
                preferred,
            )
            .map(|rank| (rank, &track.id))
        })
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, id)| id.clone())
}

#[cfg(test)]
mod tests {
    use super::{rank, source_track, source_version};
    use fp_sources::CatalogVersion;
    use fp_sources::PlaybackTrack;

    #[test]
    fn source_selection_prefers_language_then_resolution_and_skips_unavailable() {
        let version = |id: &str, height, language: &str, unavailable| CatalogVersion {
            id: id.into(),
            height: Some(height),
            audio_languages: vec![language.into()],
            unavailable,
            ..Default::default()
        };
        let versions = [
            version("4k-ja", 2160, "ja", false),
            version("1080-en", 1080, "en", false),
            version("4k-en", 2160, "en", false),
            version("8k-en", 4320, "en", true),
        ];
        assert_eq!(source_version(&versions, "en"), Some("4k-en"));
        assert_eq!(source_version(&versions, "ja"), Some("4k-ja"));
        assert_eq!(source_version(&versions[..2], "fr"), Some("4k-ja"));
        assert_eq!(source_version(&versions[3..], "en"), None);
    }

    #[test]
    fn matches_iso_codes_and_prefers_regular_audio() {
        assert_eq!(rank(Some("jpn"), None, true, "ja"), Some(false));
        assert_eq!(
            rank(Some("eng"), Some("English Commentary"), true, "en"),
            None
        );
        assert_eq!(rank(None, Some("French"), false, "fr"), Some(true));
        assert_eq!(rank(Some("deu"), None, true, "en"), None);
    }

    #[test]
    fn selects_matching_audio_without_picking_subtitles_or_commentary() {
        let track = |id: &str, title: &str, subtitle: bool| PlaybackTrack {
            id: id.into(),
            index: None,
            location: None,
            subtitle,
            language: Some("fra".into()),
            title: title.into(),
            codec: String::new(),
            selected: false,
        };
        let tracks = [
            track("1", "French Commentary", false),
            track("2", "French", true),
            track("3", "French", false),
        ];
        assert_eq!(source_track(&tracks, "fr").as_deref(), Some("3"));
        assert_eq!(source_track(&tracks, "en"), None);
    }
}
