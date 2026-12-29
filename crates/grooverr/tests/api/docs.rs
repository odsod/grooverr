//! The API reference that the server writes from the schema (ADR-0031).

use std::{collections::BTreeSet, fs, path::Path};

use bytes::Bytes;
use connectrpc::CodecFormat;
use grooverr::server::{
    caller::Caller,
    docs::{self, DocsError},
    prepare,
    schema::Schema,
};
use serde_json::json;

use crate::support::TestServer;

const LIMIT: usize = 20_000;
const UPDATE: &str = "UPDATE_DOCS_SNAPSHOTS";

/// The names of all methods, types and services.
fn page_names(schema: &Schema) -> BTreeSet<String> {
    let methods = schema.methods().into_values();
    let services = schema.pool().services().iter();
    methods
        .map(|method| method.name.clone())
        .chain(schema.all_types().into_iter().map(|(name, _)| name))
        .chain(services.map(|service| service.full_name().to_owned()))
        .filter(|name| !name.contains('.') || name.starts_with("grooverr.v1."))
        .collect()
}

#[test]
fn every_page_renders_and_fits() {
    let schema = Schema::load().unwrap();
    let names = page_names(&schema);
    assert!(names.len() > 100, "there are only {} names", names.len());
    for name in names {
        let page = docs::page(&schema, &name).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(
            name.ends_with("Service") || page.contains("/**"),
            "{name} has no comment"
        );
        assert!(
            page.len() <= LIMIT,
            "{name} is {} bytes, over {LIMIT}",
            page.len()
        );
    }
}

/// Links, and the names of methods and services in the text of a comment.
#[test]
fn every_page_that_a_page_names_is_there() {
    let schema = Schema::load().unwrap();
    let names = page_names(&schema);
    let mut pages = vec![docs::index(&schema).unwrap()];
    pages.extend(names.iter().map(|name| docs::page(&schema, name).unwrap()));
    let words = pages
        .iter()
        .flat_map(|page| page.split(|c: char| !c.is_ascii_alphanumeric() && c != '/'))
        .filter_map(|word| {
            let name = word.strip_prefix("/docs/").unwrap_or(word);
            let is_link = name != word || name.ends_with("Service") || is_method_name(name);
            // `RetryInfo` is a type of Google in the details of an error.
            let other = name.is_empty() || name.starts_with("guides") || name == "RetryInfo";
            (is_link && !other).then_some(name)
        })
        .collect::<BTreeSet<_>>();
    assert!(words.len() > 80, "there are only {} names", words.len());
    for name in words {
        if let Err(error) = docs::page(&schema, name) {
            panic!("a page names `{name}`: {error}");
        }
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
    assert!(body.contains("[SongService](/docs/SongService)"));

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
    assert!(page.contains("Find the songs of the catalog by title"));
    assert!(page.contains("- [GetSong](/docs/GetSong): Needs Member. Gets a song.\n"));
    assert!(
        page.contains(
            "- [ListSongs](/docs/ListSongs): Needs Member. Finds songs, such as by title"
        )
    );
    assert!(!page.contains("```ts"));
    let index = docs::index(&schema).unwrap();
    assert!(
        index
            .contains("- [SongService](/docs/SongService): Find the songs of the catalog by title")
    );
    assert!(!index.contains("(/docs/ListSongs)"));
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
                .is_some_and(|comment| comment.starts_with("Not built yet, so do not call it:"))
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

#[test]
fn every_page_named_by_a_guide_renders() {
    let schema = Schema::load().unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guides");
    let mut pages = 0;
    for entry in fs::read_dir(&folder).unwrap() {
        let file = entry.unwrap().path();
        let text = fs::read_to_string(&file).unwrap();
        for line in text.lines() {
            let Some(line) = line.strip_prefix("Page: ") else {
                continue;
            };
            for page in line.split('`').skip(1).step_by(2) {
                let names = page
                    .strip_prefix("/docs/")
                    .unwrap_or_else(|| panic!("{}: {page}", file.display()));
                docs::page(&schema, names)
                    .unwrap_or_else(|error| panic!("{}: {names}: {error}", file.display()));
                pages += 1;
            }
        }
    }
    assert!(pages > 0);
}

#[test]
fn every_method_in_a_guide_exists() {
    let schema = Schema::load().unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guides");
    let mut methods = BTreeSet::new();
    for entry in fs::read_dir(&folder).unwrap() {
        let file = entry.unwrap().path();
        let text = fs::read_to_string(&file).unwrap();
        for token in backticked(&text) {
            if !is_method_name(token) {
                continue;
            }
            assert!(
                schema.method_named(token).is_some(),
                "{} names `{token}`, which is no method",
                file.display()
            );
            methods.insert(token.to_owned());
        }
    }
    assert!(!methods.is_empty());
}

#[test]
fn every_json_example_in_a_guide_passes_its_rules() {
    let schema = Schema::load().unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guides");
    let mut checked = 0;
    for entry in fs::read_dir(&folder).unwrap() {
        let file = entry.unwrap().path();
        let text = fs::read_to_string(&file).unwrap();
        let mut rest = text.as_str();
        while let Some((before, after)) = rest.split_once("```json\n") {
            let (json, next) = after.split_once("```").unwrap();
            let method_name = backticked(before)
                .into_iter()
                .rev()
                .find(|token| is_method_name(token))
                .unwrap_or_else(|| panic!("{}: no method before JSON", file.display()));
            let method = schema.method_named(method_name).unwrap();
            let prepared = prepare::prepare(
                &schema,
                method,
                &Caller::server(),
                &Bytes::from(json.to_owned()),
                CodecFormat::Json,
            );
            assert!(
                prepared.is_ok(),
                "{}: {method_name}: {}",
                file.display(),
                prepared.unwrap_err()
            );
            checked += 1;
            rest = next;
        }
    }
    assert!(checked >= 3);
}

fn backticked(text: &str) -> Vec<&str> {
    text.split('`').skip(1).step_by(2).collect()
}

fn is_method_name(token: &str) -> bool {
    const VERBS: [&str; 11] = [
        "Get", "List", "Create", "Update", "Delete", "Add", "Remove", "Batch", "Retry", "Rename",
        "Refresh",
    ];
    VERBS.iter().any(|verb| {
        token.strip_prefix(verb).is_some_and(|rest| {
            rest.chars()
                .next()
                .is_some_and(|character| character.is_ascii_uppercase())
        })
    })
}

#[tokio::test]
async fn the_guides_and_skill_need_no_key() {
    let server = TestServer::start().await;
    let nobody = server.nobody();
    for task in ["suggest-songs", "find-and-download"] {
        let response = nobody.get(&format!("/docs/guides/{task}")).await;
        assert_eq!(response.status(), 200, "{task}");
        assert_eq!(
            response.headers()["content-type"],
            "text/markdown; charset=utf-8"
        );
        let body = response.text().await.unwrap();
        assert!(body.starts_with("# "), "{task}");
    }
    let response = nobody.get("/docs/guides/nope").await;
    assert_eq!(response.status(), 404);
    assert_eq!(
        response.headers()["content-type"],
        "text/markdown; charset=utf-8"
    );
    assert!(response.text().await.unwrap().contains("/docs"));

    let response = nobody.get("/.well-known/agent-skills/index.json").await;
    assert_eq!(response.status(), 200);
    assert!(
        response.headers()["content-type"]
            .to_str()
            .unwrap()
            .starts_with("application/json")
    );
    let index = response.json::<serde_json::Value>().await.unwrap();
    assert_eq!(
        index["$schema"],
        "https://schemas.agentskills.io/discovery/0.2.0/schema.json"
    );
    let skills = index["skills"].as_array().unwrap();
    assert_eq!(skills.len(), 1);
    let entry = &skills[0];
    assert_eq!(entry["name"], "grooverr");
    assert_eq!(entry["type"], "skill-md");

    let response = nobody
        .get("/.well-known/agent-skills/grooverr/SKILL.md")
        .await;
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.headers()["content-type"],
        "text/markdown; charset=utf-8"
    );
    let body = response.text().await.unwrap();
    let (name, description) = skill_front_matter(&body);
    assert_eq!(entry["name"], name);
    assert_eq!(entry["description"], description);
    let digest = format!("sha256:{}", grooverr_core::id::sha256(body.as_bytes()));
    assert_eq!(entry["digest"], digest);
    let url = entry["url"].as_str().unwrap();
    let response = nobody.get(url).await;
    assert_eq!(response.status(), 200);
    assert_eq!(response.text().await.unwrap(), body);
}

fn skill_front_matter(text: &str) -> (String, String) {
    let mut name = None;
    let mut description = None;
    for line in text.lines().skip(1) {
        if line.trim() == "---" {
            break;
        }
        if let Some(value) = line.strip_prefix("name:") {
            name = Some(value.trim().to_owned());
        }
        if let Some(value) = line.strip_prefix("description:") {
            description = Some(value.trim().to_owned());
        }
    }
    (name.unwrap(), description.unwrap())
}
