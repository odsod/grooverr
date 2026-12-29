//! The API reference that the server writes from the schema (ADR-0031).

use std::{collections::BTreeSet, fs, path::Path};

use grooverr::server::{
    docs::{self, DocsError},
    schema::{Schema, type_name},
};
use serde_json::json;

use crate::support::TestServer;

const LIMIT: usize = 20_000;
const UPDATE: &str = "UPDATE_DOCS_SNAPSHOTS";

#[test]
fn every_method_and_type_renders_has_comments_and_fits() {
    let schema = Schema::load().unwrap();
    let mut names = schema
        .methods()
        .into_values()
        .map(|method| method.name.clone())
        .collect::<Vec<_>>();
    names.extend(
        schema
            .pool()
            .messages()
            .iter()
            .filter_map(|message| type_name(message.full_name())),
    );
    names.extend(
        schema
            .pool()
            .enums()
            .iter()
            .filter_map(|enumeration| type_name(enumeration.full_name())),
    );
    names.sort();
    names.dedup();
    assert!(names.len() > 100, "there are only {} names", names.len());
    for name in names {
        let page = docs::page(&schema, &name).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(page.contains("/**"), "{name} has no comment");
        assert!(
            page.len() <= LIMIT,
            "{name} is {} bytes, over {LIMIT}",
            page.len()
        );
    }
    for service in schema
        .pool()
        .services()
        .iter()
        .filter(|service| service.full_name().starts_with("grooverr.v1."))
    {
        let name = service.full_name().rsplit('.').next().unwrap_or_default();
        let page = docs::page(&schema, name).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(!page.is_empty(), "{name} has no page");
        assert!(
            page.len() <= LIMIT,
            "{name} is {} bytes, over {LIMIT}",
            page.len()
        );
    }
}

#[test]
fn typical_pages_match_their_snapshots() {
    let schema = Schema::load().unwrap();
    check_snapshot("index.md", &docs::index(&schema).unwrap());
    for name in ["ListSongs", "UpdateCourse", "Song"] {
        let page = docs::page(&schema, name).unwrap();
        check_snapshot(&format!("{name}.md"), &page);
    }
}

fn check_snapshot(name: &str, actual: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs");
    let path = folder.join(name);
    if std::env::var_os(UPDATE).is_some() {
        fs::create_dir_all(&folder).unwrap();
        fs::write(&path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    assert_eq!(actual, expected, "{}", path.display());
}

#[test]
fn several_names_give_each_type_once() {
    let schema = Schema::load().unwrap();
    let page = docs::page(&schema, "ListSongs,AddPlaylistSong").unwrap();
    assert!(page.contains("# ListSongs\n"));
    assert!(page.contains("# AddPlaylistSong\n"));
    for line in [
        "type SongPath = string;",
        "interface Song {",
        "type ProblemReason =",
        "interface AddPlaylistSongRequest {",
    ] {
        assert_eq!(page.matches(line).count(), 1, "{line}");
    }
}

#[test]
fn a_name_has_many_forms() {
    let schema = Schema::load().unwrap();
    let page = docs::page(&schema, "ListSongs").unwrap();
    for name in [
        "listsongs",
        "SongService/ListSongs",
        "grooverr.v1.SongService/ListSongs",
        "/grooverr.v1.SongService/ListSongs",
    ] {
        assert_eq!(docs::page(&schema, name).unwrap(), page, "{name}");
    }
    let type_page = docs::page(&schema, "Song").unwrap();
    assert_eq!(docs::page(&schema, "grooverr.v1.Song").unwrap(), type_page);
    assert_eq!(
        docs::page(&schema, "Difficulty")
            .unwrap()
            .matches("type Difficulty =")
            .count(),
        1
    );
}

#[test]
fn an_unknown_name_says_the_nearest() {
    let schema = Schema::load().unwrap();
    let error = docs::page(&schema, "ListSong").unwrap_err();
    let DocsError::NotFound { nearest, .. } = error else {
        panic!("{error}");
    };
    assert_eq!(nearest.as_deref(), Some("ListSongs"));
}

#[tokio::test]
async fn the_docs_need_no_key_and_an_unknown_page_is_markdown() {
    let server = TestServer::start().await;
    let nobody = server.nobody();
    let response = nobody.get("/docs").await;
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.headers()["content-type"],
        "text/markdown; charset=utf-8"
    );
    let body = response.text().await.unwrap();
    assert!(body.contains("# Grooverr API"));
    assert!(body.contains("[ListSongs](/docs/ListSongs)"));
    assert!(body.contains("### [SongService](/docs/SongService)"));

    let response = nobody.get("/docs/Song").await;
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.headers()["content-type"],
        "text/markdown; charset=utf-8"
    );
    let body = response.text().await.unwrap();
    assert!(body.contains("# Song"));

    let response = nobody.get("/docs/grooverr.v1.SongService/ListSongs").await;
    assert_eq!(response.status(), 200);
    assert!(response.text().await.unwrap().contains("# ListSongs"));

    let response = nobody.get("/docs/ListSong").await;
    assert_eq!(response.status(), 404);
    assert_eq!(
        response.headers()["content-type"],
        "text/markdown; charset=utf-8"
    );
    let body = response.text().await.unwrap();
    assert!(body.contains("ListSongs"), "{body}");
    assert!(body.contains("/docs"), "{body}");
}

#[tokio::test]
async fn wrong_fields_end_with_the_page_of_their_method() {
    let server = TestServer::start().await;
    let failure = server
        .member()
        .call("ListSongs", json!({"parent": "packs/-", "nope": 1}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "UNKNOWN_FIELD");
    let message = failure.json["message"].as_str().unwrap();
    assert!(message.ends_with("See /docs/ListSongs."), "{message}");

    let failure = server
        .member()
        .call("ListSongs", json!({"parent": "not-a-path"}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "INVALID_FIELD");
    let message = failure.json["message"].as_str().unwrap();
    assert!(message.ends_with("See /docs/ListSongs."), "{message}");
}

#[test]
fn a_service_has_a_page_with_its_method_lines() {
    let schema = Schema::load().unwrap();
    let page = docs::page(&schema, "SongService").unwrap();
    assert!(page.starts_with("# SongService\n\n"));
    assert!(page.contains("The songs of the catalog."));
    assert!(page.contains("- [GetSong](/docs/GetSong): Needs Member. Gets a song.\n"));
    assert!(page.contains("- [ListSongs](/docs/ListSongs): Needs Member. Lists songs.\n"));
    assert!(!page.contains("```ts"));
    let index = docs::index(&schema).unwrap();
    assert!(index.contains("### [SongService](/docs/SongService)"));
    let full = docs::page(&schema, "grooverr.v1.SongService").unwrap();
    assert_eq!(full, page);
}

#[tokio::test]
async fn the_example_on_the_index_works() {
    let server = TestServer::start().await;
    let schema = Schema::load().unwrap();
    let index = docs::index(&schema).unwrap();
    let url = index
        .split_once("$GROOVERR_URL")
        .unwrap()
        .1
        .split_once('"')
        .unwrap()
        .0;
    let body = index
        .split_once("-d '")
        .unwrap()
        .1
        .split_once('\'')
        .unwrap()
        .0;
    let response = reqwest::Client::new()
        .post(format!("http://{}{url}", server.running.address))
        .headers(server.member().headers.clone())
        .header("content-type", "application/json")
        .body(body.to_owned())
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200, "{body}");
    serde_json::from_str::<serde_json::Value>(&response.text().await.unwrap()).unwrap();
}

#[tokio::test]
async fn a_field_error_from_a_method_body_names_its_page() {
    let server = TestServer::start().await;
    let failure = server
        .member()
        .call(
            "RenamePlaylist",
            json!({"path": "playlists/a-1", "display_name": "bad/name"}),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "INVALID_FIELD");
    let message = failure.json["message"].as_str().unwrap();
    assert!(message.ends_with("See /docs/RenamePlaylist."), "{message}");

    let failure = server
        .member()
        .call("ListSongs", json!({"parent": "packs/-", "filter": "nope"}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "INVALID_FILTER");
    let message = failure.json["message"].as_str().unwrap();
    assert!(message.ends_with("See /docs/ListSongs."), "{message}");
}

#[tokio::test]
async fn an_unknown_method_says_the_nearest_and_the_docs() {
    let server = TestServer::start().await;
    let url = format!(
        "http://{}/grooverr.v1.SongService/ListSong",
        server.running.address
    );
    let response = reqwest::Client::new()
        .post(url)
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 404);
    let json = response.json::<serde_json::Value>().await.unwrap();
    let message = json["message"].as_str().unwrap();
    assert!(message.contains("ListSongs"), "{message}");
    assert!(message.contains("/docs"), "{message}");
    assert_eq!(json["details"][0]["type"], "google.rpc.ErrorInfo");
}

#[tokio::test]
async fn the_methods_that_are_not_built_are_the_ones_that_say_so() {
    let schema = Schema::load().unwrap();
    let commented = schema
        .methods()
        .into_values()
        .filter(|method| {
            schema
                .comment(&format!("{}.{}", method.service, method.name))
                .is_some_and(|comment| comment.starts_with("Not built yet:"))
        })
        .map(|method| method.name.clone())
        .collect::<BTreeSet<_>>();
    let expected = [
        "GetRanking",
        "ListRankings",
        "GetRankingEntry",
        "ListRankingEntries",
        "GetReleasePreview",
    ]
    .map(ToOwned::to_owned)
    .into_iter()
    .collect::<BTreeSet<_>>();
    assert_eq!(commented, expected);

    let server = TestServer::start().await;
    let requests = [
        (
            "GetRanking",
            json!({"path": "indexers/stepmania-online/rankings/popular-packs"}),
        ),
        ("ListRankings", json!({"parent": "indexers/-"})),
        (
            "GetRankingEntry",
            json!({"path": "indexers/stepmania-online/rankings/popular-packs/entries/1"}),
        ),
        (
            "ListRankingEntries",
            json!({"parent": "indexers/stepmania-online/rankings/popular-packs"}),
        ),
        (
            "GetReleasePreview",
            json!({"path": "indexers/stepmania-online/releases/pack-1/preview"}),
        ),
    ];
    for (method, request) in requests {
        let failure = server.member().call(method, request).await.unwrap_err();
        assert_eq!(failure.json["code"], "unimplemented", "{method}: {failure}");
        assert_eq!(
            failure.json["message"],
            "This version of Grooverr cannot do this yet. Do not try again: tell the person."
        );
    }
}

#[test]
fn a_large_enum_is_short_outside_its_own_page() {
    let schema = Schema::load().unwrap();
    let page = docs::page(&schema, "ListSongs").unwrap();
    assert!(page.contains("What each means: /docs/ProblemReason."));
    assert!(!page.contains("A fault in Grooverr"));
    for line in short_enum_lines(&page, "ProblemReason") {
        assert!(line.len() <= 120, "{line}");
    }
    let own = docs::page(&schema, "ProblemReason").unwrap();
    assert!(own.contains("A fault in Grooverr"));
    assert!(!own.contains("What each means:"));

    let page = docs::page(&schema, "ListCharts").unwrap();
    assert!(page.contains("What each means: /docs/StepsType."));
    assert!(!page.contains("The simfile has a type"));
    for line in short_enum_lines(&page, "StepsType") {
        assert!(line.len() <= 120, "{line}");
    }
    let own = docs::page(&schema, "StepsType").unwrap();
    assert!(own.contains("The simfile has a type"));

    let page = docs::page(&schema, "UpdateCourse").unwrap();
    assert!(page.contains("Also called Novice."));
    assert!(!page.contains("What each means: /docs/Difficulty."));
}

fn short_enum_lines<'a>(page: &'a str, name: &str) -> Vec<&'a str> {
    let start = page
        .split_once(&format!("type {name} =\n"))
        .unwrap_or_else(|| panic!("no {name}"))
        .1;
    start.split_once(";\n").unwrap().0.lines().collect()
}

#[test]
fn comments_do_not_name_a_oneof_or_repeat_rules() {
    let schema = Schema::load().unwrap();
    let page = docs::page(&schema, "CreateDownload").unwrap();
    assert!(!page.contains("field in `content`"));
    assert!(page.contains("from `release`, `url` or `fileName`"));
    let page = docs::page(&schema, "Favorite").unwrap();
    assert!(!page.contains("field in `target`"));
    let page = docs::page(&schema, "UpdateCourse").unwrap();
    assert!(page.contains("Give `difficulty` or `minLevel` and `maxLevel`, not both."));
    assert!(!page.contains("must have a `difficulty`"));
    let page = docs::page(&schema, "UpdateProjection").unwrap();
    assert!(page.contains("Which songs it has: the filter of ListSongs. A song comes"));
    assert_eq!(page.matches("Must not have `in_projection()`").count(), 1);
}

