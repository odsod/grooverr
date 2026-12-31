//! The tags of the file, such as `#BPM:140;`.

/// Such as `#SINGLE:BASIC:3:8000;`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Tag {
    /// In capitals.
    pub(crate) name: String,
    /// What is between the `:`, without the spaces around it.
    params: Vec<String>,
}

impl Tag {
    /// Empty if the tag does not have so many.
    pub(crate) fn param(&self, place: usize) -> &str {
        self.params.get(place).map_or("", String::as_str)
    }

    /// All of them, such as the minutes and seconds of `0:05.23`.
    pub(crate) fn params(&self) -> &[String] {
        &self.params
    }
}

/// The format does not name an encoding. A text that is not UTF-8 is read as that of Windows in the west, as DeadSync does.
pub(crate) fn decode(bytes: &[u8]) -> String {
    // What Windows-1252 has at 0x80 to 0x9F.
    const WINDOWS: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    if let Ok(text) = str::from_utf8(bytes) {
        return text.to_owned();
    }
    let characters = bytes.iter().map(|byte| match byte {
        0x80..=0x9F => WINDOWS
            .chars()
            .nth(usize::from(byte - 0x80))
            .expect("there are 32"),
        byte => char::from(*byte),
    });
    characters.collect()
}

/// A tag ends at its `;`. If that is missing, it ends at the next line that starts with a `#`.
pub(crate) fn read(text: &str) -> Vec<Tag> {
    let mut tags = Vec::new();
    // The text of the tag that is open.
    let mut open: Option<String> = None;
    for line in text.split(['\n', '\r']) {
        let line = line.split("//").next().unwrap_or_default();
        let mut rest = line;
        if line.trim_start().starts_with('#') {
            tags.extend(open.take().map(|text| tag(&text)));
        }
        loop {
            if let Some(text) = &mut open {
                let Some((end, after)) = rest.split_once(';') else {
                    text.push_str(rest);
                    text.push('\n');
                    break;
                };
                text.push_str(end);
                tags.extend(open.take().map(|text| tag(&text)));
                rest = after;
            } else if let Some((_, start)) = rest.split_once('#') {
                open = Some(String::new());
                rest = start;
            } else {
                break;
            }
        }
    }
    tags.extend(open.map(|text| tag(&text)));
    tags
}

fn tag(text: &str) -> Tag {
    let mut parts = text.split(':').map(str::trim);
    Tag {
        name: parts.next().unwrap_or_default().to_uppercase(),
        params: parts.map(ToOwned::to_owned).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(String, Vec<String>)> {
        let tags = read(text).into_iter();
        tags.map(|tag| (tag.name, tag.params)).collect()
    }

    #[test]
    fn tags_are_read() {
        let text = "junk #title: A # B ;#Gap:1; // #BPM:2;\r\n#BPM:3\r\n  #SINGLE:BASIC:1:\r\n80\r\n40;\r\n#END";
        let tag = |name: &str, params: &[&str]| {
            let params = params.iter().map(ToString::to_string);
            (name.to_owned(), params.collect::<Vec<_>>())
        };
        assert_eq!(
            found(text),
            [
                tag("TITLE", &["A # B"]),
                tag("GAP", &["1"]),
                tag("BPM", &["3"]),
                tag("SINGLE", &["BASIC", "1", "80\n\n40"]),
                tag("END", &[]),
            ]
        );
    }

    #[test]
    fn a_text_that_is_not_utf_8_is_that_of_windows() {
        assert_eq!(decode(b"\xef\xbb\xbfCaf\xc3\xa9"), "Café");
        assert_eq!(decode(b"Caf\xe9 \x80 \x9f"), "Café € Ÿ");
    }
}
