//! Tests that read the schema (ADR-0029). They hold for each method, also for one that is added later.

use std::{collections::BTreeSet, fs, path::Path};

use grooverr::server::{
    docs,
    schema::{Access, Schema},
};
use grooverr_core::id;
use grooverr_proto::v1::Role;
use serde_json::{Value as Json, json};

use crate::{
    publications::{SHARED, shared_pack_server},
    support::{self, Client, PASSWORD, TestServer, course_path, playlist_path, songs::TestSong},
};

const EXISTING_COURSE: &str = "#COURSE:Existing;\n#SONG:Pack/Song:Hard:;\n";

#[tokio::test]
async fn every_method_refuses_nobody() {
    let server = TestServer::start().await;
    let nobody = server.nobody();
    for method in Schema::load().unwrap().methods().values() {
        if method.access != Access::Public {
            let failure = nobody.call(&method.name, json!({})).await.unwrap_err();
            assert_eq!(
                failure.reason, "NOT_SIGNED_IN",
                "{}: {failure}",
                method.name
            );
        }
    }
}

#[tokio::test]
async fn every_method_refuses_an_unknown_field() {
    let server = TestServer::start().await;
    for method in Schema::load().unwrap().methods().values() {
        let failure = server
            .admin()
            .call(&method.name, json!({"nope": 1}))
            .await
            .unwrap_err();
        assert_eq!(
            failure.reason, "UNKNOWN_FIELD",
            "{}: {failure}",
            method.name
        );
    }
}

#[tokio::test]
async fn every_method_refuses_a_low_role() {
    let server = TestServer::start().await;
    let (player, _) = server.player("Other", "users/admin").await;
    let playlist = json!({"playlist": {"display_name": "Other", "player": player}});
    let playlist = server.admin().call("CreatePlaylist", playlist).await;
    let playlist = playlist.unwrap()["path"].as_str().unwrap().to_owned();
    let below = |role: Role| -> Option<&Client> {
        match role {
            Role::ADMIN => Some(server.editor()),
            Role::EDITOR => Some(server.member()),
            Role::MEMBER | Role::ROLE_UNSPECIFIED => None,
        }
    };
    for method in Schema::load().unwrap().methods().values() {
        let Access::Role { own, others } = method.access else {
            continue;
        };
        let answers = [
            // The role is checked before the request is read, so an empty one is enough.
            match below(own) {
                Some(client) => Some(client.call(&method.name, json!({})).await),
                None => None,
            },
            match below(others) {
                Some(client) if own != others => Some(
                    client
                        .call(
                            &method.name,
                            of_somebody_else(&method.name, &player, &playlist),
                        )
                        .await,
                ),
                _ => None,
            },
        ];
        for answer in answers.into_iter().flatten() {
            let failure = answer.unwrap_err();
            assert_eq!(failure.reason, "ROLE_TOO_LOW", "{}: {failure}", method.name);
        }
    }
}

/// A request that fits the rules, about what `users/admin` or its player has.
fn of_somebody_else(method: &str, player: &str, playlist: &str) -> Json {
    let song = "packs/a-1/songs/b-2";
    let (key, session) = ("users/admin/api-keys/a-1", "users/admin/sessions/1");
    let favorite = format!("{player}/favorites/a-1");
    match method {
        "GetApiKey" | "DeleteApiKey" => json!({"path": key}),
        "ListApiKeys" => json!({"parent": "users/-"}),
        "CreateApiKey" => json!({"parent": "users/admin", "api_key": {"display_name": "Mine"}}),
        "GetSession" | "DeleteSession" => json!({"path": session}),
        "ListSessions" => json!({"parent": "users/admin"}),
        "UpdateUser" => json!({"path": "users/admin", "user": {"display_name": "Mine"}}),
        "UpdatePlayer" => json!({"path": player, "player": {"display_name": "Mine"}}),
        "CreateFavorite" => {
            json!({"parent": player, "favorite": {"chart": "charts/4084bc61acb512d3"}})
        }
        "BatchCreateFavorites" => {
            json!({"parent": player, "requests": [{"parent": player, "favorite": {"chart": "charts/4084bc61acb512d3"}}]})
        }
        "DeleteFavorite" => json!({"path": favorite}),
        "BatchDeleteFavorites" => json!({"parent": player, "paths": [favorite]}),
        "DeletePlay" => json!({"path": format!("{player}/plays/2026-12-28-c86adc")}),
        "CreatePlaylist" => json!({"playlist": {"display_name": "Mine", "player": player}}),
        "UpdatePlaylist" => {
            json!({"path": playlist, "playlist": {"display_name": "Mine", "etag": "x"}})
        }
        "RenamePlaylist" => json!({"path": playlist, "display_name": "Mine"}),
        "DeletePlaylist" => json!({"path": playlist}),
        "AddPlaylistSong" | "RemovePlaylistSong" => json!({"path": playlist, "song": song}),
        "BatchAddPlaylistSongs" | "BatchRemovePlaylistSongs" => {
            json!({"path": playlist, "requests": [{"path": playlist, "song": song}]})
        }
        method => {
            panic!("{method} depends on the owner: say here how to call it for somebody else")
        }
    }
}

/// Each method that writes, with a request and all that it changes. A `*` at the end is an ID that nobody knows before.
fn writes(
    player: &str,
    song: &str,
    chart: &str,
    play: &str,
    other_game: &Path,
) -> Vec<(&'static str, Json, Vec<String>)> {
    // A site that accepts the connection and never answers, so a link download never becomes FAILED here.
    let slow = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = slow.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in slow.incoming().flatten() {
            held.push(stream);
        }
    });
    let slow_url = format!("http://127.0.0.1:{port}/slow.zip");
    let [party, goal] = ["Party", "Goal"].map(playlist_path);
    let other_songs = format!("song-folders/{}", id::from_name("Other"));
    let game = support::game();
    let game_profile = support::profile_path(player);
    let second = format!("games/{}", id::from_name("Second"));
    let etag = &id::sha256(b"")[..16];
    let entry = json!({"path": party, "song": song});
    let batch = json!({"path": party, "requests": [entry]});
    let chart_favorite = format!(
        "{player}/favorites/chart-{}",
        chart.strip_prefix("charts/").unwrap()
    );
    let new_course = course_path("Weekend");
    let existing_course = course_path("Existing");
    let existing_etag = &id::sha256(EXISTING_COURSE.as_bytes())[..16];
    let writes = [
        (
            "CreateSession",
            json!({"parent": "users/admin", "session": {"password": PASSWORD}}),
            "CREATE users/admin/sessions/2",
        ),
        (
            "DeleteSession",
            json!({"path": "users/admin/sessions/2"}),
            "DELETE users/admin/sessions/2",
        ),
        (
            "CreateUser",
            json!({"id": "ann", "user": {}}),
            "CREATE users/ann",
        ),
        (
            "UpdateUser",
            json!({"path": "users/ann", "user": {"display_name": "Ann"}}),
            "UPDATE users/ann",
        ),
        // Nothing is different after this one, and it is an activity too.
        (
            "UpdateUserAccess",
            json!({"path": "users/ann/access", "user_access": {"role": "MEMBER"}}),
            "",
        ),
        (
            "CreateApiKey",
            json!({"parent": "users/ann", "api_key": {"display_name": "Agent"}}),
            "CREATE users/ann/api-keys/agent-11b39c",
        ),
        (
            "DeleteApiKey",
            json!({"path": "users/ann/api-keys/agent-11b39c"}),
            "DELETE users/ann/api-keys/agent-11b39c",
        ),
        (
            "DeleteUser",
            json!({"path": "users/ann"}),
            "DELETE users/ann",
        ),
        // The songs that it finds are not what the call changed.
        (
            "RefreshSongFolder",
            json!({"path": support::song_folder()}),
            "",
        ),
        (
            "CreatePlayer",
            json!({"player": {"display_name": "New"}}),
            "CREATE players/*",
        ),
        (
            "UpdatePlayer",
            json!({"path": player, "player": {"initials": "X"}}),
            &format!("UPDATE {player}"),
        ),
        (
            "CreatePlaylist",
            json!({"playlist": {"display_name": "Party"}}),
            &format!("CREATE {party}"),
        ),
        (
            "UpdatePlaylist",
            json!({"path": party, "playlist": {"etag": etag, "sections": [{"display_name": "All"}]}}),
            &format!("UPDATE {party}"),
        ),
        ("AddPlaylistSong", entry.clone(), &format!("UPDATE {party}")),
        ("BatchAddPlaylistSongs", batch.clone(), ""),
        ("RemovePlaylistSong", entry, &format!("UPDATE {party}")),
        ("BatchRemovePlaylistSongs", batch, ""),
        (
            "RenamePlaylist",
            json!({"path": party, "display_name": "Goal"}),
            &format!("UPDATE {goal}"),
        ),
        (
            "DeletePlaylist",
            json!({"path": goal}),
            &format!("DELETE {goal}"),
        ),
        (
            "CreateCourse",
            json!({"course": {"display_name": "Weekend", "entries": [{"song": song, "difficulty": "HARD"}]}}),
            &format!("CREATE {new_course}"),
        ),
        (
            "UpdateCourse",
            json!({"path": existing_course, "course": {"etag": existing_etag, "display_name": "Existing Two"}, "updateMask": "display_name"}),
            &format!("UPDATE {existing_course}"),
        ),
        (
            "DeleteCourse",
            json!({"path": existing_course}),
            &format!("DELETE {existing_course}"),
        ),
        (
            "CreateFavorite",
            json!({"parent": player, "favorite": {"chart": chart}}),
            &format!("CREATE {chart_favorite}"),
        ),
        (
            "DeleteFavorite",
            json!({"path": chart_favorite}),
            &format!("DELETE {chart_favorite}"),
        ),
        (
            "BatchCreateFavorites",
            json!({"parent": player, "requests": [
                {"parent": player, "favorite": {"chart": chart}},
            ]}),
            &format!("CREATE {chart_favorite}"),
        ),
        (
            "BatchDeleteFavorites",
            json!({"parent": player, "paths": [chart_favorite]}),
            &format!("DELETE {chart_favorite}"),
        ),
        (
            "DeletePlay",
            json!({"path": play}),
            &format!("DELETE {play}"),
        ),
        (
            "CreateSongFolder",
            json!({"song_folder": {"display_name": "Other"}}),
            &format!("CREATE {other_songs}"),
        ),
        (
            "UpdateSongFolder",
            json!({"path": support::song_folder(), "song_folder": {"display_name": "New name"}}),
            &format!("UPDATE {}", support::song_folder()),
        ),
        (
            "DeleteSongFolder",
            json!({"path": other_songs}),
            &format!("DELETE {other_songs}"),
        ),
        (
            "UpdateGame",
            json!({"path": game, "game": {"display_name": "New name"}}),
            &format!("UPDATE {game}"),
        ),
        (
            "CreateGame",
            json!({"game": {"display_name": "Second", "type": "DEADSYNC", "directory": other_game}}),
            &format!("CREATE {second}"),
        ),
        (
            "DeleteGame",
            json!({"path": second}),
            &format!("DELETE {second}"),
        ),
        (
            "UpdateGameProfile",
            json!({"path": game_profile, "game_profile": {"player": player}}),
            "",
        ),
        (
            "LinkPublication",
            json!({"path": "publications/shared-pack", "release": SHARED}),
            "UPDATE publications/shared-pack",
        ),
        (
            "UpdateSite",
            json!({"path": "sites/stepmania-online", "site": {"enabled": false}, "update_mask": "enabled"}),
            "UPDATE sites/stepmania-online",
        ),
        (
            "BatchUpdateSites",
            json!({"requests": [{"path": "sites/stepmania-online", "site": {"priority": 7}}]}),
            "UPDATE sites/stepmania-online",
        ),
        (
            "TestSite",
            json!({"path": "sites/stepmania-online"}),
            "UPDATE sites/stepmania-online",
        ),
        ("RefreshSite", json!({"path": "sites/stepmania-online"}), ""),
        (
            "UpdateSiteProfile",
            json!({"path": "sites/arrowcloud/profiles/bob", "site_profile": {"monitored": true}}),
            "UPDATE sites/arrowcloud/profiles/bob",
        ),
        (
            "RefreshSiteProfile",
            json!({"path": "sites/arrowcloud/profiles/bob"}),
            "",
        ),
        (
            "CreateDownload",
            json!({"download": {"url": slow_url, "song_folder": support::song_folder()}}),
            "CREATE downloads/*",
        ),
        (
            "BatchCreateDownloads",
            json!({"requests": [{"download": {"url": format!("{slow_url}?again"), "song_folder": support::song_folder()}}]}),
            "CREATE downloads/*",
        ),
        ("RetryDownload", json!({"path": "downloads/1"}), ""),
        (
            "DeleteDownload",
            json!({"path": "downloads/1"}),
            "DELETE downloads/*",
        ),
    ];
    let mut writes: Vec<(&'static str, Json, Vec<String>)> = writes
        .into_iter()
        .map(|(method, request, change)| {
            let changes = [change].into_iter().filter(|change| !change.is_empty());
            (method, request, changes.map(ToOwned::to_owned).collect())
        })
        .collect();
    let doomed_pack = support::pack_path("Doomed Pack");
    let doomed_series = format!("series/{}", id::from_name("Doomed"));
    let doomed_song = format!("{doomed_pack}/songs/{}", id::from_name("Doomed"));
    let song_pack = support::pack_path("Pack");
    let old_pack = support::pack_path("Old Pack");
    let old_song = format!("{old_pack}/songs/{}", id::from_name("Old"));
    writes.extend([
        (
            "UpdateSong",
            json!({"path": song, "song": {"offset_seconds": 0.0}}),
            vec![format!("UPDATE {song_pack}"), format!("UPDATE {song}")],
        ),
        (
            "RestoreSong",
            json!({"path": song}),
            vec![format!("UPDATE {song_pack}"), format!("UPDATE {song}")],
        ),
        (
            "ConvertSong",
            json!({"path": old_song}),
            vec![format!("UPDATE {old_pack}"), format!("UPDATE {old_song}")],
        ),
        (
            "RestoreSong",
            json!({"path": old_song}),
            vec![format!("UPDATE {old_pack}"), format!("UPDATE {old_song}")],
        ),
        (
            "ConvertPack",
            json!({"path": old_pack}),
            vec![format!("UPDATE {old_pack}"), format!("UPDATE {old_song}")],
        ),
        (
            "BatchUpdateSongs",
            json!({"requests": [{"path": song, "song": {"offset_seconds": 0.0}}]}),
            vec![format!("UPDATE {song_pack}"), format!("UPDATE {song}")],
        ),
        (
            "BatchRestoreSongs",
            json!({"requests": [{"path": song}]}),
            vec![format!("UPDATE {song_pack}"), format!("UPDATE {song}")],
        ),
        (
            "BatchUpdatePacks",
            json!({"requests": [
                {"path": song_pack, "pack": {"sort_title": "2"}},
                {"path": doomed_pack, "pack": {"sort_title": "1"}},
            ]}),
            vec![
                format!("UPDATE {song_pack}"),
                format!("UPDATE {doomed_pack}"),
            ],
        ),
        (
            "UpdateLibrary",
            json!({"path": "library", "library": {"sync_measurement_enabled": false}}),
            vec!["UPDATE library".to_owned()],
        ),
        (
            "PurgeLibraryVideos",
            json!({"path": "library"}),
            vec!["UPDATE library".to_owned()],
        ),
        (
            "DeleteSong",
            json!({"path": song}),
            vec![format!("DELETE {song}")],
        ),
        (
            "UpdatePack",
            json!({"path": doomed_pack, "pack": {"display_name": "Corrected", "series_display_name": "Doomed"}}),
            vec![format!("UPDATE {doomed_pack}")],
        ),
        (
            "OrderSeries",
            json!({"series": [doomed_series]}),
            vec![format!("UPDATE {doomed_series}")],
        ),
        (
            "UploadPackBanner",
            json!({"path": doomed_pack, "image": "iVBORw0KGgo="}),
            vec![format!("UPDATE {doomed_pack}")],
        ),
        (
            "UpdateSong",
            json!({"path": doomed_song, "song": {"offset_seconds": 0.0}}),
            vec![format!("UPDATE {doomed_song}")],
        ),
        (
            "RestorePack",
            json!({"path": doomed_pack}),
            vec![
                format!("UPDATE {doomed_pack}"),
                format!("UPDATE {doomed_song}"),
            ],
        ),
        (
            "BatchUpdateSongs",
            json!({"requests": [{"path": doomed_song, "song": {"offset_seconds": 0.0}}]}),
            vec![
                format!("UPDATE {doomed_pack}"),
                format!("UPDATE {doomed_song}"),
            ],
        ),
        (
            "BatchRestorePacks",
            json!({"requests": [{"path": doomed_pack}]}),
            vec![
                format!("UPDATE {doomed_pack}"),
                format!("UPDATE {doomed_song}"),
            ],
        ),
        (
            "DeletePack",
            json!({"path": doomed_pack, "force": true}),
            vec![
                format!("DELETE {doomed_pack}"),
                format!("DELETE {doomed_song}"),
            ],
        ),
    ]);
    writes
}

/// All activities, the newest first, as the Admin sees them.
async fn activities(server: &TestServer) -> Vec<(String, Vec<String>)> {
    let answer = server
        .admin()
        .call(
            "ListActivities",
            json!({"view": "FULL", "max_page_size": 1000}),
        )
        .await
        .unwrap();
    let results = answer["results"].as_array().cloned().unwrap_or_default();
    results
        .into_iter()
        .map(|activity| {
            let method = activity["method"].as_str().unwrap_or_default().to_owned();
            let changes = activity["changes"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|change| {
                    let kind = change["type"].as_str().unwrap();
                    let resource = change["resource"].as_str().unwrap();
                    format!("{kind} {resource}")
                })
                .collect();
            (method, changes)
        })
        .collect()
}

#[tokio::test]
async fn every_write_makes_an_activity() {
    let server = shared_pack_server("Shared Pack", &["First Song"]).await;
    let (player, profile) = server.player("Other", "users/admin").await;
    let score = deadsync_judge::ScoreFile::default();
    deadsync_judge::write_score(&profile, "0123456789abcdef", &score).unwrap();
    TestSong::new("Song").write(&server.packs().join("Pack"));
    for file in ["bg.png", "video.mp4"] {
        std::fs::write(server.packs().join("Pack/Song").join(file), ".").unwrap();
    }
    TestSong::new("Doomed").write(&server.packs().join("Doomed Pack"));
    let old = server.packs().join("Old Pack/Old");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("old.dwi"), "#BPM:120;#SINGLE:BASIC:1:80;").unwrap();
    server.refresh().await;
    let courses = server.folder().join("courses");
    fs::create_dir_all(&courses).unwrap();
    fs::write(courses.join("Existing.crs"), EXISTING_COURSE).unwrap();
    server.read_small_folders().await;
    let songs = server
        .list(
            "ListSongs",
            json!({"parent": "packs/-", "include_copies": true}),
        )
        .await;
    let song = songs
        .iter()
        .find(|song| song["displayName"] == "Song")
        .unwrap();
    let song_path = song["path"].as_str().unwrap();
    let chart = server
        .list(
            "ListCharts",
            json!({"filter": format!("in_song(\"{song_path}\")")}),
        )
        .await;
    let chart = chart[0]["path"].as_str().unwrap();
    let play = server.list("ListPlays", json!({"parent": player})).await;
    let play = play[0]["path"].as_str().unwrap();
    // The site of the test does not answer, so the player is there already.
    let known = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        let sql = "INSERT INTO site_profile (path, display_name) VALUES ('sites/arrowcloud/profiles/bob', 'Bob')";
        Ok(tx.execute(sql, [])?)
    };
    let caller = grooverr::server::caller::Caller::server();
    server.running.app.db.write(&caller, known).await.unwrap();
    let writes = writes(
        &player,
        song_path,
        chart,
        play,
        &server.folder().join("second"),
    );
    for (method, request, expected) in &writes {
        let before = activities(&server).await.len();
        let answer = server.admin().call(method, request.clone()).await;
        answer.unwrap_or_else(|failure| panic!("{method}: {failure}"));
        let mut after = activities(&server).await;
        assert_eq!(after.len(), before + 1, "{method}");
        let mut after = vec![after.remove(0)];
        for change in after.iter_mut().flat_map(|(_, changes)| changes) {
            let known = expected
                .iter()
                .filter_map(|change| change.strip_suffix('*'));
            if let Some(start) = known.into_iter().find(|start| change.starts_with(start)) {
                *change = format!("{start}*");
            }
        }
        assert_eq!(after, [((*method).to_owned(), expected.clone())]);
    }

    let schema = Schema::load().unwrap();
    let methods = schema.methods().into_values();
    let all = methods
        .filter(|method| method.writes)
        .map(|method| method.name.as_str())
        .collect::<BTreeSet<_>>();
    let known = writes.iter().map(|(method, ..)| *method).collect();
    assert_eq!(all, known);
}

/// The comment of `filter` in each request of a list, by the name of the method, with its lines put together.
fn filter_comments(schema: &Schema) -> Vec<(String, String)> {
    let mut comments = schema
        .pool()
        .messages()
        .iter()
        .filter_map(|message| {
            let field = message.field_by_name("filter")?;
            let method = message
                .full_name()
                .rsplit('.')
                .next()?
                .strip_suffix("Request")?;
            let comment = schema.comment(&format!("{}.{}", message.full_name(), field.name()))?;
            let comment = comment.lines().map(str::trim).collect::<Vec<_>>().join(" ");
            Some((method.to_owned(), comment))
        })
        .collect::<Vec<_>>();
    comments.sort();
    comments
}

/// The lists that are built. The others follow with their services, and this list goes away with the last one.
const FILTERS: &[&str] = &[
    "ListActivities",
    "ListCharts",
    "ListDownloads",
    "ListFavorites",
    "ListHealthIssues",
    "ListJobs",
    "ListPacks",
    "ListPlaylists",
    "ListPublications",
    "ListReleases",
    "ListPlays",
    "ListSeries",
    "ListSongs",
];

fn list_request(method: &str, filter: &str) -> Json {
    match method {
        "ListSongs" => json!({"parent": "packs/-", "filter": filter}),
        "ListFavorites" | "ListPlays" => json!({"parent": "players/-", "filter": filter}),
        "ListReleases" => json!({"parent": "sites/-", "filter": filter}),
        _ => json!({"filter": filter}),
    }
}

#[tokio::test]
async fn every_filter_example_works() {
    let server = TestServer::start().await;
    server.player("Me", "users/member").await;
    let schema = Schema::load().unwrap();
    let mut tried = BTreeSet::new();
    for method in FILTERS {
        let page = docs::page(&schema, method).unwrap();
        let Some(filters) = filter_examples(&page) else {
            continue;
        };
        for filter in filters {
            let answer = server
                .member()
                .call(method, list_request(method, &filter))
                .await;
            // An example can name a resource that this server does not have.
            if let Err(failure) = answer {
                assert_eq!(failure.reason, "NOT_FOUND", "{method}: {filter}: {failure}");
            }
            tried.insert(method.to_owned());
        }
    }
    assert_eq!(tried, FILTERS.iter().copied().collect());
}

/// The filter examples of a rendered method page, as the page shows them.
fn filter_examples(page: &str) -> Option<Vec<String>> {
    let examples = page.split_once("Example")?.1;
    let examples = examples.split_once("*/")?.0;
    let examples = examples
        .lines()
        .map(|line| line.trim().trim_start_matches('*').trim())
        .collect::<Vec<_>>()
        .join(" ");
    let bullets = if examples.contains(" - ") {
        examples.split(" - ").skip(1).collect::<Vec<_>>()
    } else {
        vec![examples.as_str()]
    };
    let filters = bullets
        .into_iter()
        .filter_map(|bullet| bullet.split('`').skip(1).step_by(2).last())
        .map(|filter| filter.trim().to_owned())
        .collect::<Vec<_>>();
    Some(filters)
}

#[tokio::test]
async fn filter_comments_match_the_code() {
    let server = TestServer::start().await;
    let schema = Schema::load().unwrap();
    for (method, comment) in filter_comments(&schema) {
        if !FILTERS.contains(&method.as_str()) {
            continue;
        }
        let (supported, _) = comment.split_once("Combine with").unwrap();
        let request = list_request(&method, "nope");
        let failure = server.member().call(&method, request).await.unwrap_err();
        let fields = failure.json["details"][0]["debug"]["metadata"]["supported_fields"]
            .as_str()
            .unwrap()
            .to_owned();
        // Such as `problems.exists() with reason and ...`.
        let names = fields.replace("() with ", ", ").replace(" and ", ", ");
        for name in names.split(", ") {
            // The numbers of `stats` and `judgments` are in their schema, and the comments say "all".
            let name = if name.starts_with("stats.") {
                "stats"
            } else if name.starts_with("judgments.") {
                "judgments"
            } else {
                name
            };
            let name = name.trim_end_matches(".size()").trim_end_matches("()");
            let name = name.trim_end_matches(".exists");
            assert!(
                supported.contains(name),
                "{method}: the comment lacks {name}"
            );
        }
        // Each line of a field starts with its kind and the names: "Text: `a`, `b`. With ...".
        for line in supported.split(" - ").skip(1) {
            let (kind, names) = line.split_once(':').unwrap();
            let names = names.split(['.', '(']).next().unwrap();
            if kind.contains('`') || kind.contains("Questions") || kind.contains("steps") {
                continue;
            }
            for name in names.split('`').skip(1).step_by(2) {
                let known = fields.split(", ").any(|field| field.starts_with(name));
                assert!(known, "{method}: the code lacks {name}");
            }
        }
    }
}

/// It has no file yet, because no site is built.
const NO_FILE: &str = "ReleasePreview.audio_url";
/// These are pages of other sites.
const OTHER_SITES: &[&str] = &["page_url", "page_url"];

#[tokio::test]
async fn every_address_of_a_file_works() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Song").write(&pack);
    let images =
        "#BANNER:banner.png;\n#BACKGROUND:bg.png;\n#CDTITLE:cd.png;\n#JACKET:jacket.png;\n";
    let simfile = pack.join("Song/song.sm");
    let song = fs::read_to_string(&simfile).unwrap();
    fs::write(&simfile, images.to_owned() + &song).unwrap();
    let ini = "[Group]\nVersion=1\nSeries=Series\nBanner=banner.png\nBackground=bg.png\n";
    fs::write(pack.join("Pack.ini"), ini).unwrap();
    let courses = server.folder().join("courses");
    fs::create_dir_all(&courses).unwrap();
    let course =
        "#COURSE:Course;\n#BANNER:banner.png;\n#BACKGROUND:bg.png;\n#SONG:Pack/Song:Hard:;\n";
    fs::write(courses.join("Course.crs"), course).unwrap();
    for (folder, file) in [
        (&pack, "banner.png"),
        (&pack, "bg.png"),
        (&courses, "banner.png"),
        (&courses, "bg.png"),
        (&pack.join("Song"), "banner.png"),
        (&pack.join("Song"), "bg.png"),
        (&pack.join("Song"), "cd.png"),
        (&pack.join("Song"), "jacket.png"),
    ] {
        fs::write(folder.join(file), file).unwrap();
    }
    server.refresh().await;
    server.read_small_folders().await;
    let song = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let preview = json!({"path": format!("{}/preview", song[0]["path"].as_str().unwrap())});
    let resources = [
        ("Song", song[0].clone()),
        ("Pack", server.list("ListPacks", json!({})).await[0].clone()),
        (
            "Series",
            server.list("ListSeries", json!({})).await[0].clone(),
        ),
        (
            "Course",
            server.list("ListCourses", json!({})).await[0].clone(),
        ),
        ("SongPreview", server.call("GetSongPreview", preview).await),
    ];

    let schema = Schema::load().unwrap();
    let mut checked = 0;
    for message in schema.pool().messages() {
        let name = message.full_name().rsplit('.').next().unwrap();
        for field in message.fields() {
            let place = format!("{name}.{}", field.name());
            if !field.name().ends_with("_url")
                || !message.full_name().starts_with("grooverr.v1.")
                || OTHER_SITES.contains(&field.name())
                || place == NO_FILE
            {
                continue;
            }
            let resource = resources.iter().find(|(resource, _)| *resource == name);
            let resource = resource.unwrap_or_else(|| panic!("say here how to get a {place}"));
            let address = resource.1[field.json_name()].as_str();
            let address = address.unwrap_or_else(|| panic!("{place} is not set"));
            let answer = server.member().get(address).await;
            assert_eq!(answer.status(), 200, "{place}: {address}");
            checked += 1;
        }
    }
    assert_eq!(checked, 10);
}
