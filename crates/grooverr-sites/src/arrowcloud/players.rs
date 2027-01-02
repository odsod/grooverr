//! The players of `ArrowCloud`, and what they played (ADR-0046).

use grooverr_proto::v1::{
    Play, SiteProfile, StepsType,
    play::{Grade, Judgments, Played, Type},
};
use serde::{Deserialize, de::DeserializeOwned};

use super::{ID, MAX_BODY_BYTES, SITE, player_id};
use crate::{
    Failure, Http, PlayerPlays, RecordedPlay, percent_encode, player_path, read_text, timestamp,
};

/// The most that the site gives at once.
const PAGE: i32 = 100;

/// Finds the players whose name has this text.
pub(super) async fn find(http: &Http, name: &str) -> Result<Vec<SiteProfile>, Failure> {
    let path = format!("/users?search={}&page=1&limit={PAGE}", percent_encode(name));
    let found: Found = parse(&http.get_text(&path, MAX_BODY_BYTES).await?)?;
    found.data.into_iter().map(found_player).collect()
}

/// Reads a player and a page of their plays.
pub(super) async fn plays(http: &Http, id: &str, page: i32) -> Result<PlayerPlays, Failure> {
    let path = format!("/user/{}?page={page}&limit={PAGE}", percent_encode(id));
    let response = http.get_response(&path, true, None).await?;
    let mut read = player_plays(&read_text(response, MAX_BODY_BYTES).await?)?;
    if page == 1
        && let Some(last) = read.plays.first()
    {
        read.player.last_receive_time = last.play.receive_time.clone();
    }
    Ok(read)
}

fn player_plays(text: &str) -> Result<PlayerPlays, Failure> {
    let answer: Profile = parse(text)?;
    let plays = answer.user.recent_plays.into_iter().map(site_play);
    let plays = plays.collect::<Result<Vec<_>, _>>()?;
    let player = SiteProfile {
        region_code: answer
            .user
            .country
            .and_then(|country| region(&country.code)),
        play_count: Some(answer.recent_plays_meta.total),
        ..player(&answer.user.id, answer.user.alias)
    };
    Ok(PlayerPlays {
        player,
        plays,
        has_next_page: answer.recent_plays_meta.has_next_page,
    })
}

fn player(id: &str, alias: Option<String>) -> SiteProfile {
    let alias = alias.map(|alias| alias.trim().to_owned());
    SiteProfile {
        path: Some(player_path(ID, id)),
        site: Some(format!("sites/{ID}")),
        display_name: Some(
            alias
                .filter(|alias| !alias.is_empty())
                .unwrap_or_else(|| id.to_owned()),
        ),
        page_url: Some(format!("{SITE}user/{}", percent_encode(id))),
        ..SiteProfile::default()
    }
}

fn found_player(found: FoundPlayer) -> Result<SiteProfile, Failure> {
    let last = found.last_played_at.as_deref().map(time).transpose()?;
    let plays = found.card.and_then(|card| card.headline);
    Ok(SiteProfile {
        play_count: plays.and_then(|plays| plays.plays),
        last_receive_time: last.into(),
        ..player(&found.id, found.alias)
    })
}

fn region(code: &str) -> Option<String> {
    let is_code = code.len() == 2 && code.bytes().all(|letter| letter.is_ascii_alphabetic());
    is_code.then(|| code.to_ascii_uppercase())
}

fn site_play(play: ProfilePlay) -> Result<RecordedPlay, Failure> {
    let result = |name: &str| {
        let mut results = play.leaderboards.iter();
        results
            .find(|result| result.leaderboard == name)
            .map(|result| &result.data)
    };
    let (itg, ex, hard_ex) = (result("ITG"), result("EX"), result("HardEX"));
    let percent = |result: Option<&ResultData>| result.and_then(|result| result.score.0);
    // The game shows five stars for 100 % of the EX score, and the site only in the list for that score.
    let is_quint = ex.is_some_and(|ex| ex.grade.as_deref() == Some("Quint"));
    let grade = if is_quint {
        Some(Grade::QUINT)
    } else {
        itg.and_then(|itg| itg.grade.as_deref()).and_then(grade_of)
    };
    let steps_type = play
        .chart
        .steps_type
        .as_deref()
        .map(grooverr_core::steps_type::from_simfile);
    let steps_type = steps_type.filter(|known| *known != StepsType::STEPS_TYPE_UNKNOWN);
    let hash = play.chart.hash.trim().to_ascii_lowercase();
    if hash.len() != 16 || !hash.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return Err(Failure::Changed(
            "ArrowCloud has a play of a chart without a hash.".to_owned(),
        ));
    }
    Ok(RecordedPlay {
        id: play.play_id,
        artist: text(play.chart.artist),
        play: Play {
            display_name: text(play.chart.title),
            r#type: Some(Type::CHART.into()),
            played: Some(Played::UnresolvedChart(hash.clone())),
            steps_type: steps_type.map(Into::into),
            level: play.chart.meter.filter(|level| *level >= 0),
            score_percent: percent(itg),
            ex_score_percent: percent(ex),
            hard_ex_score_percent: percent(hard_ex),
            passed: grade.map(|grade| grade != Grade::FAILED),
            grade: grade.map(Into::into),
            judgments: itg.and_then(judgments).into(),
            music_rate: itg
                .and_then(|itg| itg.music_rate)
                .filter(|rate| rate.is_finite() && *rate > 0.0),
            receive_time: Some(time(&play.created_at)?).into(),
            ..Play::default()
        },
        hash,
    })
}

fn text(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// All of them, or none: the match of plays compares them (ADR-0048).
fn judgments(result: &ResultData) -> Option<Judgments> {
    let counts = result.judgments.as_ref()?;
    let radar = result.radar.as_ref();
    let of = |count: fn(&Radar) -> Option<i32>| radar.and_then(count).filter(|count| *count >= 0);
    Some(Judgments {
        fantastic_count: Some(counts.fantastic),
        excellent_count: Some(counts.excellent),
        great_count: Some(counts.great),
        decent_count: Some(counts.decent),
        way_off_count: Some(counts.way_off),
        miss_count: Some(counts.miss),
        held_hold_count: of(|radar| radar.holds_held),
        hold_count: of(|radar| radar.holds_total),
        held_roll_count: of(|radar| radar.rolls_hit),
        roll_count: of(|radar| radar.rolls_total),
        avoided_mine_count: of(|radar| radar.mines_dodged),
        mine_count: of(|radar| radar.mines_total),
        ..Judgments::default()
    })
}

fn grade_of(name: &str) -> Option<Grade> {
    Some(match name {
        "Quad" => Grade::TIER01,
        "Tristar" => Grade::TIER02,
        "Twostar" => Grade::TIER03,
        "Star" => Grade::TIER04,
        "S+" => Grade::TIER05,
        "S" => Grade::TIER06,
        "S-" => Grade::TIER07,
        "A+" => Grade::TIER08,
        "A" => Grade::TIER09,
        "A-" => Grade::TIER10,
        "B+" => Grade::TIER11,
        "B" => Grade::TIER12,
        "B-" => Grade::TIER13,
        "C+" => Grade::TIER14,
        "C" => Grade::TIER15,
        "C-" => Grade::TIER16,
        "D" => Grade::TIER17,
        "F" => Grade::FAILED,
        _ => return None,
    })
}

fn time(text: &str) -> Result<buffa_types::google::protobuf::Timestamp, Failure> {
    let time = text.parse::<jiff::Timestamp>().ok().and_then(timestamp);
    time.ok_or_else(unreadable)
}

fn unreadable() -> Failure {
    Failure::Changed("The players of ArrowCloud cannot be read.".to_owned())
}

fn parse<T: DeserializeOwned>(text: &str) -> Result<T, Failure> {
    // Never put the error text in the failure: it can contain a value of a person.
    serde_json::from_str(text).map_err(|_error| unreadable())
}

#[derive(Deserialize)]
struct Found {
    data: Vec<FoundPlayer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FoundPlayer {
    #[serde(deserialize_with = "player_id")]
    id: String,
    alias: Option<String>,
    last_played_at: Option<String>,
    card: Option<Card>,
}

#[derive(Deserialize)]
struct Card {
    headline: Option<Headline>,
}

#[derive(Deserialize)]
struct Headline {
    plays: Option<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    user: ProfileUser,
    recent_plays_meta: ProfileMeta,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileUser {
    #[serde(deserialize_with = "player_id")]
    id: String,
    alias: Option<String>,
    country: Option<Country>,
    recent_plays: Vec<ProfilePlay>,
}

#[derive(Deserialize)]
struct Country {
    #[serde(default)]
    code: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileMeta {
    total: i32,
    has_next_page: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfilePlay {
    #[serde(deserialize_with = "player_id")]
    play_id: String,
    chart: ProfileChart,
    #[serde(default)]
    leaderboards: Vec<PlayResult>,
    created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileChart {
    hash: String,
    title: Option<String>,
    artist: Option<String>,
    steps_type: Option<String>,
    meter: Option<i32>,
}

/// What one of the scores of the site says of a play.
#[derive(Deserialize)]
struct PlayResult {
    leaderboard: String,
    data: ResultData,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResultData {
    #[serde(default)]
    score: Percent,
    grade: Option<String>,
    judgments: Option<Counts>,
    radar: Option<Radar>,
    music_rate: Option<f64>,
}

/// How many steps got each judgment. In the list for the normal score, Fantastic is one count, as in the game.
#[derive(Deserialize)]
struct Counts {
    #[serde(rename = "Fantastic (23ms)")]
    fantastic: i32,
    #[serde(rename = "Excellent")]
    excellent: i32,
    #[serde(rename = "Great")]
    great: i32,
    #[serde(rename = "Decent")]
    decent: i32,
    #[serde(rename = "Way Off")]
    way_off: i32,
    #[serde(rename = "Miss")]
    miss: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Radar {
    holds_held: Option<i32>,
    holds_total: Option<i32>,
    rolls_hit: Option<i32>,
    rolls_total: Option<i32>,
    mines_dodged: Option<i32>,
    mines_total: Option<i32>,
}

/// A percentage, which the site sends as text. Not set if it is none.
#[derive(Default, Deserialize)]
#[serde(from = "serde_json::Value")]
struct Percent(Option<f64>);

impl From<serde_json::Value> for Percent {
    fn from(value: serde_json::Value) -> Self {
        let number = value.as_f64().or_else(|| value.as_str()?.parse().ok());
        Self(number.filter(|percent| (0.0..=100.0).contains(percent)))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn page(plays: &Value) -> String {
        json!({
            "user": {"id": "a1", "alias": " Ann ", "country": {"code": "se"}, "recentPlays": plays},
            "recentPlaysMeta": {"total": 7, "hasNextPage": true},
        })
        .to_string()
    }

    fn result(leaderboard: &str, score: &str, grade: &str, fantastic: &Value) -> Value {
        let mut judgments =
            json!({"Excellent": 3, "Great": 2, "Decent": 0, "Way Off": 0, "Miss": 1});
        judgments
            .as_object_mut()
            .unwrap()
            .extend(fantastic.as_object().unwrap().clone());
        json!({"leaderboard": leaderboard, "data": {
            "score": score, "grade": grade, "judgments": judgments, "musicRate": 1,
            "radar": {"holdsHeld": 4, "holdsTotal": 5, "rollsHit": 0, "rollsTotal": 1, "minesDodged": 6, "minesTotal": 6},
        }})
    }

    fn play(leaderboards: &Value) -> Value {
        json!({
            "playId": 12, "createdAt": "2026-12-31T20:15:03.250Z", "leaderboards": leaderboards,
            "chart": {"hash": "4084bc61acb512d3", "title": "First Song", "artist": "Somebody",
                "stepsType": "dance-single", "meter": 9},
        })
    }

    #[test]
    fn a_play_has_the_values_of_the_game() {
        let results = json!([
            result(
                "EX",
                "95.10",
                "S+",
                &json!({"Fantastic (15ms)": 90, "Fantastic (23ms)": 10})
            ),
            result("ITG", "97.20", "Star", &json!({"Fantastic (23ms)": 100})),
            result(
                "HardEX",
                "91.00",
                "S-",
                &json!({"Fantastic (10ms)": 60, "Fantastic (23ms)": 40})
            ),
        ]);
        let read = player_plays(&page(&json!([play(&results)]))).unwrap();
        assert_eq!(
            read.player.path.as_deref(),
            Some("sites/arrowcloud/profiles/a1")
        );
        assert_eq!(read.player.display_name.as_deref(), Some("Ann"));
        assert_eq!(read.player.region_code.as_deref(), Some("SE"));
        assert_eq!(read.player.play_count, Some(7));
        assert!(read.has_next_page);
        let found = &read.plays[0];
        assert_eq!(
            (found.id.as_str(), found.hash.as_str()),
            ("12", "4084bc61acb512d3")
        );
        let play = &found.play;
        assert_eq!(play.score_percent, Some(97.2));
        assert_eq!(play.ex_score_percent, Some(95.1));
        assert_eq!(play.hard_ex_score_percent, Some(91.0));
        assert_eq!(play.grade, Some(Grade::TIER04.into()));
        assert_eq!(play.passed, Some(true));
        let judgments = play.judgments.as_option().unwrap();
        assert_eq!(judgments.fantastic_count, Some(100));
        assert_eq!(judgments.hold_count, Some(5));
        assert_eq!(judgments.hit_hand_count, None);
        assert_eq!(play.receive_time.as_option().unwrap().nanos, 250_000_000);
        assert!(play.play_time.as_option().is_none());
    }

    #[test]
    fn a_play_without_a_result_is_still_a_play() {
        let mut bare = play(&json!([]));
        bare["chart"] = json!({"hash": "4084bc61acb512d3", "title": null, "artist": "", "stepsType": null, "meter": null});
        let read = player_plays(&page(&json!([bare]))).unwrap();
        let found = &read.plays[0];
        assert_eq!(found.artist, None);
        let play = &found.play;
        assert_eq!(
            (play.level, &play.steps_type, &play.display_name),
            (None, &None, &None)
        );
        assert_eq!(
            (play.score_percent, play.passed, &play.grade),
            (None, None, &None)
        );
        assert!(play.judgments.as_option().is_none());
    }

    #[test]
    fn five_stars_need_the_ex_score() {
        let results = json!([
            result(
                "EX",
                "100.00",
                "Quint",
                &json!({"Fantastic (15ms)": 90, "Fantastic (23ms)": 0})
            ),
            result("ITG", "100.00", "Quad", &json!({"Fantastic (23ms)": 90})),
        ]);
        let read = player_plays(&page(&json!([play(&results)]))).unwrap();
        assert_eq!(read.plays[0].play.grade, Some(Grade::QUINT.into()));
    }

    #[test]
    fn a_new_grade_is_not_known_and_not_a_fail() {
        let results = json!([result(
            "ITG",
            "97.20",
            "Newstar",
            &json!({"Fantastic (23ms)": 90})
        )]);
        let read = player_plays(&page(&json!([play(&results)]))).unwrap();
        assert_eq!(
            (&read.plays[0].play.grade, read.plays[0].play.passed),
            (&None, None)
        );
    }

    #[test]
    fn a_changed_answer_names_nobody() {
        let changed = r#"{"user": {"id": "a1", "alias": "Ann", "recentPlays": "Ann"}}"#;
        let Err(Failure::Changed(message)) = player_plays(changed) else {
            panic!("it cannot be read");
        };
        assert!(!message.contains("Ann"));
    }
}
