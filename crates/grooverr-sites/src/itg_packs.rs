//! The community spreadsheet with events and the authors and tags of packs.

use std::collections::HashMap;

use async_trait::async_trait;
use grooverr_core::id::from_name_alone;
use serde::{Deserialize, Serialize};

use crate::{Failure, Http, Info, Provides, SiteReader};

/// The ID of the spreadsheet, which is also the name of its source.
pub(crate) const ID: &str = "itg-packs";
/// The address of the spreadsheet for requests.
const BASE: &str =
    "https://docs.google.com/spreadsheets/d/1F1IURV1UAYiICTLhAOKIJfwUN1iG12ZOufHZuDKiP48";
/// The address of the spreadsheet for a person.
const SITE: &str =
    "https://docs.google.com/spreadsheets/d/1F1IURV1UAYiICTLhAOKIJfwUN1iG12ZOufHZuDKiP48/edit";
/// The saved query of the sheet.
pub const QUERY: &str = "sheet";

pub(crate) static INFO: Info = Info {
    id: ID,
    display_name: "ITG Packs",
    page_url: SITE,
    base_url: BASE,
    provides: &[Provides::TAGS, Provides::EVENTS, Provides::STEP_ARTISTS],
};

pub(crate) struct ItgPacks(Http);

pub(crate) fn new(http: Http) -> Box<dyn SiteReader> {
    Box::new(ItgPacks(http))
}
const EVENTS_GID: &str = "363173862";
const INDEX_GID: &str = "424051864";
const MAX_BYTES: usize = 8 * 1024 * 1024;
const EVENTS_HEADER: &[&str] = &[
    "Date",
    "Pack",
    "Songs",
    "Organizer",
    "Location",
    "Minmax lvl (target)",
    "Minmax lvl (total)",
    "BPM",
    "Difficulties",
    "Comments",
    "Type",
    "Type",
];

/// What both tabs say, saved as one answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sheet {
    /// The events of the events tab.
    #[serde(default)]
    pub events: Vec<SheetEvent>,
    /// The packs of the index tab.
    #[serde(default)]
    pub packs: Vec<SheetPack>,
}

/// One event of the events tab.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetEvent {
    /// The name of the event.
    pub display_name: String,
    /// The year of its last heading.
    pub year: Option<i32>,
    /// The first day, as `YYYY-MM-DD`.
    pub start_date: Option<String>,
    /// The last day, as `YYYY-MM-DD`.
    pub end_date: Option<String>,
    /// Who organizes it.
    pub organizer: Option<String>,
    /// Where it is.
    pub location: Option<String>,
}

/// One pack of the index tab, with its authors and content types.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetPack {
    /// The name of the pack.
    pub pack: String,
    /// The authors, split and without names of nobody.
    pub authors: Vec<String>,
    /// The values of its `Content Type` cell.
    pub tags: Vec<String>,
}

#[async_trait]
impl SiteReader for ItgPacks {
    fn info(&self) -> &'static Info {
        &INFO
    }

    async fn test(&self) -> Result<(), Failure> {
        self.sheet().await.map(|_| ())
    }

    async fn sheet(&self) -> Result<Sheet, Failure> {
        let http = &self.0;
        let events = http
            .get_text(&format!("/export?format=csv&gid={EVENTS_GID}"), MAX_BYTES)
            .await?;
        let index = http
            .get_text(&format!("/export?format=csv&gid={INDEX_GID}"), MAX_BYTES)
            .await?;
        parse(&events, &index).map_err(Failure::Changed)
    }
}

fn parse(events: &str, index: &str) -> Result<Sheet, String> {
    Ok(Sheet {
        events: parse_events(events)?,
        ..parse_index(index)?
    })
}

fn parse_events(text: &str) -> Result<Vec<SheetEvent>, String> {
    let rows = csv(text);
    let mut rows = rows
        .into_iter()
        .skip_while(|row| row.iter().all(|cell| cell.trim().is_empty()));
    let mut header = rows
        .next()
        .ok_or_else(|| "the events tab is empty".to_owned())?;
    if let Some(first) = header.first_mut() {
        *first = first.trim_start_matches('\u{feff}').to_owned();
    }
    while header.last().is_some_and(|cell| cell.trim().is_empty()) {
        header.pop();
    }
    let names = header.iter().map(|cell| cell.trim()).collect::<Vec<_>>();
    if names != EVENTS_HEADER {
        return Err("the events tab has another header than expected".to_owned());
    }
    let column = |name: &str| {
        EVENTS_HEADER
            .iter()
            .position(|expected| *expected == name)
            .expect("the header has every column")
    };
    let (date_at, pack_at, org_at, place_at) = (
        column("Date"),
        column("Pack"),
        column("Organizer"),
        column("Location"),
    );
    let mut year = None;
    let mut events = Vec::new();
    for row in rows {
        let cell = |at: usize| row.get(at).map_or("", |value| value.trim());
        if row.iter().skip(1).all(|value| value.trim().is_empty()) {
            let heading = cell(0).trim();
            if heading.is_empty() {
                continue;
            }
            year = heading
                .parse::<i32>()
                .ok()
                .filter(|year| (1000..10_000).contains(year));
            continue;
        }
        // What is in `( )` is about the row: `(Base pack only)`, `(r3 final)`.
        let display_name = cell(pack_at).split(" (").next().unwrap_or_default().trim();
        if display_name.is_empty() {
            continue;
        }
        let (start_date, end_date) = dates(cell(date_at), year);
        let organizer = cell(org_at).trim();
        let organizer = (!organizer.is_empty() && !organizer.eq_ignore_ascii_case("various"))
            .then(|| organizer.to_owned());
        let location = cell(place_at).trim();
        let location = (!location.is_empty()).then(|| location.to_owned());
        events.push(SheetEvent {
            display_name: display_name.to_owned(),
            year,
            start_date,
            end_date,
            organizer,
            location,
        });
    }
    Ok(events)
}

fn dates(text: &str, year: Option<i32>) -> (Option<String>, Option<String>) {
    let Some(year) = year else {
        return (None, None);
    };
    let text = text.trim();
    let parts = text.split(['-', '–']).map(str::trim).collect::<Vec<_>>();
    let Some((start_month, start_day)) = month_day(parts[0], None) else {
        return (None, None);
    };
    let Some(start) = make_date(year, start_month, start_day) else {
        return (None, None);
    };
    let Some(end_part) = parts.get(1) else {
        return (Some(start.clone()), Some(start));
    };
    if parts.len() > 2 {
        return (None, None);
    }
    let Some((end_month, end_day)) = month_day(end_part, Some(start_month)) else {
        return (None, None);
    };
    let end_year = if (end_month, end_day) < (start_month, start_day) {
        year + 1
    } else {
        year
    };
    let Some(end) = make_date(end_year, end_month, end_day) else {
        return (None, None);
    };
    (Some(start), Some(end))
}

fn month_day(text: &str, default_month: Option<u8>) -> Option<(u8, u8)> {
    let words = text.split_whitespace().collect::<Vec<_>>();
    let (month, day) = match words.as_slice() {
        [month, day] => (*month, *day),
        [day] if default_month.is_some() => ("", *day),
        _ => return None,
    };
    let month = if month.is_empty() {
        default_month?
    } else {
        let name = month
            .get(..3)
            .or_else(|| month.get(..month.len()))?
            .to_ascii_lowercase();
        match name.as_str() {
            "jan" => 1,
            "feb" => 2,
            "mar" => 3,
            "apr" => 4,
            "may" => 5,
            "jun" => 6,
            "jul" => 7,
            "aug" => 8,
            "sep" => 9,
            "oct" => 10,
            "nov" => 11,
            "dec" => 12,
            _ => return None,
        }
    };
    let day = day.parse::<u8>().ok()?;
    Some((month, day))
}

fn make_date(year: i32, month: u8, day: u8) -> Option<String> {
    let year = i16::try_from(year).ok()?;
    let month = i8::try_from(month).ok()?;
    let day = i8::try_from(day).ok()?;
    jiff::civil::Date::new(year, month, day).ok()?;
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

fn parse_index(text: &str) -> Result<Sheet, String> {
    let mut rows = csv(text)
        .into_iter()
        .skip_while(|row| row.iter().all(|cell| cell.trim().is_empty()));
    let mut header = rows
        .next()
        .ok_or_else(|| "the index tab is empty".to_owned())?;
    if let Some(first) = header.first_mut() {
        *first = first.trim_start_matches('\u{feff}').to_owned();
    }
    let names = header
        .iter()
        .map(|cell| cell.trim().to_ascii_lowercase())
        .collect::<Vec<_>>();
    let find = |name: &str| names.iter().position(|header| header == name);
    find("date").ok_or_else(|| "the index tab has no Date column".to_owned())?;
    let pack_at =
        find("pack name").ok_or_else(|| "the index tab has no Pack name column".to_owned())?;
    find("songcount").ok_or_else(|| "the index tab has no Songcount column".to_owned())?;
    let author_at = find("stepartist(s)")
        .ok_or_else(|| "the index tab has no Stepartist(s) column".to_owned())?;
    find("target block").ok_or_else(|| "the index tab has no Target block column".to_owned())?;
    let tags_at = find("content type")
        .ok_or_else(|| "the index tab has no Content Type column".to_owned())?;
    let mut packs = Vec::<SheetPack>::new();
    let mut index = HashMap::<String, usize>::new();
    for row in rows {
        let cell = |at: usize| row.get(at).map_or("", |value| value.trim());
        if row.iter().skip(1).all(|value| value.trim().is_empty()) {
            continue;
        }
        let pack = cell(pack_at);
        if pack.is_empty() {
            continue;
        }
        let at = *index.entry(pack.to_owned()).or_insert_with(|| {
            let at = packs.len();
            packs.push(SheetPack {
                pack: pack.to_owned(),
                authors: Vec::new(),
                tags: Vec::new(),
            });
            at
        });
        let entry = &mut packs[at];
        let author = cell(author_at);
        // Many rows repeat the name of the pack there, and then nobody has said who made it (ADR-0039).
        let authors = if from_name_alone(author) == from_name_alone(pack) {
            Vec::new()
        } else {
            split_names(author)
        };
        for name in authors {
            if !entry.authors.contains(&name) {
                entry.authors.push(name);
            }
        }
        for tag in cell(tags_at)
            .split([',', ';'])
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            if !entry.tags.iter().any(|known| known == tag) {
                entry.tags.push(tag.to_owned());
            }
        }
    }
    Ok(Sheet {
        events: Vec::new(),
        packs,
    })
}
/// Splits an author text and leaves out names of nobody.
#[must_use]
pub fn split_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for part in text.split([',', '&', '+', '/']) {
        let mut name = part.trim();
        // The end of `A (B, C)`.
        if !name.contains('(') {
            name = name.trim_end_matches(')');
        }
        if name.is_empty() || is_nobody(name) {
            continue;
        }
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// If a name means nobody in particular.
#[must_use]
pub fn is_nobody(name: &str) -> bool {
    ["various", "unknown", "?", "others", "more"]
        .iter()
        .any(|nobody| name.eq_ignore_ascii_case(nobody))
}

fn csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(letter) = chars.next() {
        if quoted {
            if letter == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(letter);
            }
            continue;
        }
        match letter {
            '"' if field.is_empty() => quoted = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(letter),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_days_ranges_and_other_text() {
        assert_eq!(
            dates("Dec 16", Some(2006)),
            (Some("2006-12-16".to_owned()), Some("2006-12-16".to_owned()),)
        );
        assert_eq!(
            dates("Mar 9-12", Some(2026)),
            (Some("2026-03-09".to_owned()), Some("2026-03-12".to_owned()),)
        );
        assert_eq!(
            dates("Dec 30-Jan 2", Some(2025)),
            (Some("2025-12-30".to_owned()), Some("2026-01-02".to_owned()),)
        );
        for other in ["", "?", "Apr", "Q3 ", "Mar 9 - Feb 31"] {
            assert_eq!(dates(other, Some(2026)), (None, None), "{other}");
        }
    }

    #[test]
    fn authors_split_and_leave_out_nobody() {
        assert_eq!(
            split_names("Chabala, cmmf + Various"),
            ["Chabala".to_owned(), "cmmf".to_owned()]
        );
        assert_eq!(split_names("Various"), Vec::<String>::new());
        assert_eq!(split_names("Ele)"), ["Ele"]);
        assert_eq!(split_names("DAN.(period)"), ["DAN.(period)"]);
    }

    #[test]
    fn a_cell_that_repeats_the_pack_names_no_author() {
        let header = "Date,Pack name,Songcount,Stepartist(s),Target block,Content Type";
        let authors = |pack: &str, cell: &str| {
            let sheet = parse_index(&format!("{header}\n2026,{pack},1,{cell},1,Tech")).unwrap();
            sheet.packs[0].authors.clone()
        };
        assert_eq!(authors("Jump & Spin", "Jump & Spin"), Vec::<String>::new());
        assert_eq!(authors("LOUD Steps", "loud Steps"), Vec::<String>::new());
        assert_eq!(authors("Ann's Steps", "Ann"), ["Ann"]);
        assert_eq!(authors("Ann", "Ann & Bob"), ["Ann", "Bob"]);
    }
}
