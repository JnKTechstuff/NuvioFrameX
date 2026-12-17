//! Subtitle files as UTF-8. FFmpeg drops every line that isn't (its build
//! here has no iconv), and many files are in an older encoding, such as
//! Windows-1250 for Polish or Big5 for Traditional Chinese, or in UTF-16.

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::{Encoding, UTF_8};
use fp_core::ByteSource;
use fp_core::language::Tag;
use fp_core::source::MemorySource;
use std::sync::Arc;

/// The largest file read whole. An ASS file can carry its fonts as text.
const MAX_BYTES: usize = 64 << 20;

/// `src` with its text as UTF-8, or as it is when it isn't a text file
/// (Blu-ray pictures, a video) or can't be read, which FFmpeg then reports.
/// `language` is the file's tag, when it has one.
pub(crate) fn as_utf8(src: Arc<dyn ByteSource>, language: Option<&str>) -> Arc<dyn ByteSource> {
    let Some(bytes) = read_text(src.as_ref()) else {
        return src;
    };
    Arc::new(MemorySource(to_utf8(bytes, language)))
}

fn read_text(src: &dyn ByteSource) -> Option<Vec<u8>> {
    let size = src.size();
    if size.is_some_and(|s| s > MAX_BYTES as u64) {
        return None;
    }
    let mut bytes = Vec::new();
    let mut block = vec![0; 64 * 1024];
    while size.is_none_or(|s| (bytes.len() as u64) < s) {
        let n = src.read_at(bytes.len() as u64, &mut block).ok()?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&block[..n]);
        // A zero byte is only text in UTF-16.
        let binary = block[..n].contains(&0) && utf16(&bytes).is_none();
        if binary || bytes.len() > MAX_BYTES {
            return None;
        }
    }
    Some(bytes)
}

/// UTF-16 by its byte order mark.
fn utf16(bytes: &[u8]) -> Option<&'static Encoding> {
    Encoding::for_bom(bytes)
        .map(|(encoding, _)| encoding)
        .filter(|e| *e != UTF_8)
}

fn to_utf8(bytes: Vec<u8>, language: Option<&str>) -> Vec<u8> {
    let encoding = match utf16(&bytes) {
        Some(encoding) => encoding,
        None if std::str::from_utf8(&bytes).is_ok() => return bytes,
        None if damaged_utf8(&bytes) => UTF_8,
        None => detect(&bytes, language),
    };
    log::info!("subtitle file read as {}", encoding.name());
    encoding.decode(&bytes).0.into_owned().into_bytes()
}

/// Whether invalid UTF-8 is UTF-8 all the same, with bytes damaged or cut
/// off: it holds more characters past ASCII than breaks. Subtitles in the
/// encodings [`detect`] knows hold fewer than one for every break, and
/// UTF-8 with a byte in 2,000 damaged at least 16.
fn damaged_utf8(bytes: &[u8]) -> bool {
    let (mut characters, mut breaks) = (0usize, 0usize);
    for chunk in bytes.utf8_chunks() {
        characters += chunk.valid().chars().filter(|c| !c.is_ascii()).count();
        breaks += usize::from(!chunk.invalid().is_empty());
    }
    characters > breaks
}

fn detect(bytes: &[u8], language: Option<&str>) -> &'static Encoding {
    // ISO-2022-JP is all ASCII bytes, so it never gets here.
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    detector.feed(bytes, true);
    // The detector takes a country's domain as a hint. A third of short
    // files (forced subtitles) in Hungarian, and some in Portuguese, are
    // misread without one. Only languages whose code is also their
    // country's: "uk" is Ukrainian, but Britain's domain.
    let hint = language
        .and_then(|l| Tag::parse(l).code)
        .filter(|code| ["es", "fr", "hr", "hu", "it", "pt"].contains(code));
    detector.guess(hint.map(str::as_bytes), Utf8Detection::Deny)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subtitle::load_file;
    use encoding_rs::{
        BIG5, EUC_KR, GBK, ISO_8859_2, SHIFT_JIS, UTF_16BE, UTF_16LE, WINDOWS_1250, WINDOWS_1251,
        WINDOWS_1252,
    };

    fn srt(lines: &[&str]) -> String {
        lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let n = i + 1;
                format!("{n}\r\n00:00:{n:02},000 --> 00:00:{n:02},900\r\n{l}\r\n\r\n")
            })
            .collect()
    }

    fn read(bytes: Vec<u8>, name: &str, language: Option<&str>) -> Vec<String> {
        load_file(Arc::new(MemorySource(bytes)), name, language)
            .unwrap()
            .cues
            .into_iter()
            .map(|c| c.text)
            .collect()
    }

    #[test]
    fn older_encodings_keep_every_line() {
        let polish = [
            "Dobranoc, śpij dobrze.",
            "Gdzie jest żółta łódź?",
            "No tak.",
        ];
        let hungarian = ["Jó éjszakát!", "Hol van a sárga hajó?", "Ő is eljött."];
        for (encoding, language, lines) in [
            (WINDOWS_1250, Some("pl"), polish),
            (ISO_8859_2, None, polish),
            (WINDOWS_1250, Some("hu.forced"), hungarian),
            (
                WINDOWS_1252,
                None,
                ["Où êtes-vous ?", "Ça va très bien.", "Non."],
            ),
            (
                WINDOWS_1251,
                None,
                ["Где ты был вчера?", "Я не знаю.", "OK"],
            ),
            (BIG5, None, ["你好，世界", "這是一段繁體中文字幕", "OK"]),
            (GBK, None, ["你好，世界", "这是一段简体中文字幕", "OK"]),
            (
                SHIFT_JIS,
                None,
                ["おはようございます。", "これは字幕です。", "OK"],
            ),
            (EUC_KR, None, ["안녕하세요.", "이것은 자막입니다.", "OK"]),
        ] {
            let bytes = encoding.encode(&srt(&lines)).0.into_owned();
            assert_eq!(
                read(bytes, "film.srt", language),
                lines,
                "{}",
                encoding.name()
            );
        }
    }

    #[test]
    fn utf16_is_read_by_its_mark() {
        let lines = ["Gdzie jest żółta łódź?", "這是一段繁體中文字幕"];
        for (encoding, mark) in [(UTF_16LE, [0xFF, 0xFE]), (UTF_16BE, [0xFE, 0xFF])] {
            let mut bytes = mark.to_vec();
            for unit in srt(&lines).encode_utf16() {
                bytes.extend(if encoding == UTF_16LE {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                });
            }
            assert_eq!(read(bytes, "film.srt", None), lines, "{}", encoding.name());
        }
    }

    #[test]
    fn a_damaged_byte_costs_one_character() {
        let mut bytes = srt(&["Gdzie jest żółta łódź?", "Dobranoc, śpij dobrze."]).into_bytes();
        let z = bytes.iter().position(|b| *b == 0xC5).unwrap();
        bytes[z] = 0xFF;
        let read = read(bytes, "film.srt", Some("pl"));
        assert!(read[0].ends_with("ółta łódź?"), "{read:?}");
        assert_eq!(read[1], "Dobranoc, śpij dobrze.");
    }

    #[test]
    fn styled_subtitles_keep_their_styles() {
        let ass = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\n\
                   Format: Name, Fontname, Fontsize\nStyle: Default,Arial,20\n\n[Events]\n\
                   Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
                   Dialogue: 0,0:00:00.20,0:00:01.00,Default,,0,0,0,,這是一段繁體中文字幕\n";
        let bytes = BIG5.encode(ass).0.into_owned();
        let subs = load_file(Arc::new(MemorySource(bytes)), "film.ass", None).unwrap();
        assert_eq!(subs.cues[0].text, "這是一段繁體中文字幕");
        assert!(
            subs.ass_header
                .is_some_and(|h| h.contains("Style: Default"))
        );
    }

    #[test]
    fn only_text_is_read_whole() {
        let text = |bytes: &[u8]| read_text(&MemorySource(bytes.to_vec()));
        assert_eq!(text(b"1\r\n").as_deref(), Some(b"1\r\n".as_slice()));
        assert_eq!(text(b"").as_deref(), Some(b"".as_slice()));
        assert!(text(b"PG\x00\x00\x12\x34\x00\x00\x00\x00\x16").is_none());
    }
}
