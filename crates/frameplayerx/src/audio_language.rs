//! Select a matching audio track while preserving explicit and saved choices.

use fp_core::language::Tag;
use fp_media::MediaInfo;
use fp_sources::PlaybackTrack;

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
    use super::{rank, source_track};
    use fp_sources::PlaybackTrack;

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
