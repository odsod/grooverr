//! `search()` in the library (ADR-0055). The rule itself has its tests in `grooverr-core`.

use std::fs;

use serde_json::json;

use crate::support::{TestServer, songs::TestSong};

/// The names of what a list has for a filter, in its order.
async fn names(server: &TestServer, method: &str, filter: &str) -> Vec<String> {
    let mut request = json!({"filter": filter});
    if method == "ListSongs" {
        request["parent"] = "packs/-".into();
        // All songs of the tests have the same chart.
        request["include_copies"] = true.into();
    }
    let found = server.list(method, request).await;
    let names = found
        .iter()
        .map(|each| each["displayName"].as_str().unwrap().to_owned());
    names.collect()
}

async fn with_songs() -> TestServer {
    let server = TestServer::start().await;
    let packs = server.packs();
    TestSong::new("Nightfall")
        .with_artist("Hard Core Crew")
        .write(&packs.join("J-Pop Party"));
    let other = packs.join("Hardcore Mix");
    TestSong::new("A Hardcore Anthem").write(&other);
    TestSong::new("Hard-Core").write(&other);
    TestSong::new("Hardcores").write(&other);
    TestSong::new("Lantern").write(&other);
    let simfile = other.join("Lantern/song.sm");
    let text = fs::read_to_string(&simfile).unwrap();
    fs::write(simfile, format!("#GENRE:Eurobeat;\n{text}")).unwrap();
    fs::write(
        other.join("Pack.ini"),
        "[Group]\nVersion=1\nSeries=Summer Tour\n",
    )
    .unwrap();
    server.refresh().await;
    server
}

#[tokio::test]
async fn library_ac73_a_word_is_found_in_all_its_spellings_and_the_best_comes_first() {
    let server = with_songs().await;
    for words in ["hardcore", "hard-core", "hard core", "HARDCORE"] {
        let filter = format!("search(\"{words}\")");
        // The same name, all words, the start of a word, and then those that only have it elsewhere.
        let songs = [
            "Hard-Core",
            "A Hardcore Anthem",
            "Hardcores",
            "Lantern",
            "Nightfall",
        ];
        assert_eq!(names(&server, "ListSongs", &filter).await, songs, "{words}");
        assert_eq!(
            names(&server, "ListCharts", &filter).await.len(),
            1,
            "{words}"
        );
        assert_eq!(names(&server, "ListPacks", &filter).await, ["Hardcore Mix"]);
    }
    for words in ["jpop", "j-pop", "j pop"] {
        let filter = format!("search(\"{words}\")");
        assert_eq!(names(&server, "ListSongs", &filter).await, ["Nightfall"]);
        assert_eq!(names(&server, "ListPacks", &filter).await, ["J-Pop Party"]);
    }
    for (method, filter, expected) in [
        ("ListSongs", "search(\"eurobeat\")", vec!["Lantern"]),
        ("ListPacks", "search(\"summer mix\")", vec!["Hardcore Mix"]),
        ("ListSeries", "search(\"summertour\")", vec!["Summer Tour"]),
        ("ListSongs", "search(\"hard nightfall\")", vec!["Nightfall"]),
        ("ListSongs", "search(\"night crew\")", vec![]),
        ("ListSongs", "search(\"?!\")", vec![]),
    ] {
        assert_eq!(names(&server, method, filter).await, expected, "{filter}");
    }
}

#[tokio::test]
async fn library_ac74_one_of_several_words_is_enough() {
    let server = with_songs().await;
    let filter = "search(\"eurobeat\") || search(\"jpop\")";
    assert_eq!(
        names(&server, "ListSongs", filter).await,
        ["Lantern", "Nightfall"]
    );
    assert_eq!(names(&server, "ListCharts", filter).await.len(), 1);
    let filter = "search(\"summer\") || search(\"jpop\")";
    assert_eq!(
        names(&server, "ListPacks", filter).await,
        ["Hardcore Mix", "J-Pop Party"]
    );
    let filter = "search(\"hardcore\") && !search(\"anthem\") && !search(\"crew\")";
    assert_eq!(
        names(&server, "ListSongs", filter).await,
        ["Hard-Core", "Hardcores", "Lantern"]
    );
}
