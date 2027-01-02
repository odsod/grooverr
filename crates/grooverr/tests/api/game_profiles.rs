//! What each game knows about a person, and who that is (ADR-0056).

use std::{fs, path::PathBuf};

use deadsync_judge::ScoreFile;
use serde_json::{Value as Json, json};

use crate::support::{self, Failure, TestServer, hash_of, write_profile};

const ANN: &str = "0a0a0a0a-0000-4000-8000-000000000001";
const BOB: &str = "0a0a0a0a-0000-4000-8000-000000000002";

/// Two games, and the paths and folders of a profile in each.
struct Setup {
    server: TestServer,
    games: [String; 2],
    profiles: [String; 2],
    folders: [PathBuf; 2],
}

impl Setup {
    async fn new(guids: [&str; 2]) -> Self {
        let server = TestServer::start().await;
        let (second, second_profiles) = server.add_game("second").await;
        let games = [support::game(), second];
        let folders = [
            write_profile(&server.profiles(), "Ann", guids[0]),
            write_profile(&second_profiles, "Annie", guids[1]),
        ];
        server.read_small_folders().await;
        let profiles = [0, 1].map(|at| format!("{}/profiles/{}", games[at], guids[at]));
        Self {
            server,
            games,
            profiles,
            folders,
        }
    }

    async fn players(&self) -> Vec<Json> {
        self.server.list("ListPlayers", json!({})).await
    }

    /// Gives a profile to a player, or to one of its own.
    async fn give(&self, profile: &str, player: Option<&str>) -> Result<Json, Failure> {
        let request =
            json!({"path": profile, "game_profile": {"player": player}, "update_mask": "player"});
        self.server
            .editor()
            .call("UpdateGameProfile", request)
            .await
    }

    async fn plays(&self) -> Vec<Json> {
        let all = json!({"parent": "players/-"});
        self.server.list("ListPlays", all).await
    }
}

#[tokio::test]
async fn a_copy_of_a_profile_is_the_same_player_until_somebody_separates_them() {
    let setup = Setup::new([ANN, ANN]).await;
    let players = setup.players().await;
    assert_eq!(players.len(), 1, "{players:?}");
    assert_eq!(players[0]["path"], json!(format!("players/{ANN}")));
    assert_eq!(players[0]["displayName"], "Ann", "the first game says it");

    let apart = setup.give(&setup.profiles[1], None).await.unwrap();
    let id = setup.games[1].replace("games/", "");
    assert_eq!(apart["player"], json!(format!("players/{ANN}-{id}")));
    assert_eq!(setup.players().await.len(), 2);
    // Grooverr remembers that, also after the next look at the files.
    setup.server.read_small_folders().await;
    assert_eq!(setup.players().await.len(), 2);

    let ann = format!("players/{ANN}");
    let together = setup.give(&setup.profiles[1], Some(&ann)).await;
    together.unwrap();
    assert_eq!(setup.players().await.len(), 1);
}

#[tokio::test]
async fn a_player_of_a_user_cannot_lose_the_last_profile() {
    let setup = Setup::new([ANN, BOB]).await;
    let [ann, bob] = [ANN, BOB].map(|guid| format!("players/{guid}"));
    let access = json!({"path": "users/member/access", "user_access": {"player": bob}});
    let admin = setup.server.admin();
    admin.call("UpdateUserAccess", access).await.unwrap();
    let refused = setup
        .give(&setup.profiles[1], Some(&ann))
        .await
        .unwrap_err();
    assert_eq!(refused.reason, "PLAYER_IN_USE");
    setup.give(&setup.profiles[0], Some(&bob)).await.unwrap();
    let players = setup.players().await;
    assert_eq!(players.len(), 1);
    assert_eq!(players[0]["path"], json!(bob));
    // A Member would take the hearts and lists of somebody else.
    let take = json!({"path": setup.profiles[0], "game_profile": {"player": ann}});
    let refused = setup.server.call_err("UpdateGameProfile", take).await;
    assert_eq!(refused.reason, "ROLE_TOO_LOW");
}

#[tokio::test]
async fn a_name_and_a_heart_go_to_all_profiles() {
    let setup = Setup::new([ANN, ANN]).await;
    let (server, player) = (&setup.server, format!("players/{ANN}"));
    let (_, chart) = server.song().await;
    let hash = hash_of(&json!({"path": chart})).to_owned();
    let renamed = json!({"path": player, "player": {"display_name": "Anna"}});
    server.editor().call("UpdatePlayer", renamed).await.unwrap();
    for folder in &setup.folders {
        let ini = fs::read_to_string(folder.join("profile.ini")).unwrap();
        assert!(ini.contains("DisplayName=Anna\n"), "{ini}");
    }

    // One game has it already, so the call only brings it to the other.
    let file = |at: usize| setup.folders[at].join("favorites.txt");
    fs::write(file(1), &hash).unwrap();
    server.read_small_folders().await;
    let hearts = async || {
        server
            .list("ListFavorites", json!({"parent": player}))
            .await
    };
    let before = hearts().await;
    assert_eq!(before.len(), 1);
    assert_eq!(before[0]["games"], json!([setup.games[1]]));
    let heart = json!({"parent": player, "favorite": {"chart": chart}});
    let heart = server.editor().call("CreateFavorite", heart).await.unwrap();
    assert_eq!(heart["path"], before[0]["path"]);
    assert_eq!(heart["games"], json!(setup.games));
    assert!(fs::read_to_string(file(0)).unwrap().contains(&hash));

    let clear = json!({"path": heart["path"]});
    server.editor().call("DeleteFavorite", clear).await.unwrap();
    assert_eq!(hearts().await.len(), 0);
    for at in [0, 1] {
        assert!(!fs::read_to_string(file(at)).unwrap().contains(&hash));
    }
}

#[tokio::test]
async fn existing_library_ac14_a_play_in_two_games_counts_once() {
    let setup = Setup::new([ANN, ANN]).await;
    let (_, chart) = setup.server.song().await;
    let hash = hash_of(&json!({"path": chart})).to_owned();
    let score = ScoreFile::default();
    let files = setup.folders.each_ref();
    let files = files.map(|folder| deadsync_judge::write_score(folder, &hash, &score).unwrap());
    setup.server.read_small_folders().await;
    let plays = setup.plays().await;
    assert_eq!(plays.len(), 1, "{plays:?}");
    assert_eq!(plays[0]["games"], json!(setup.games));
    let of_second = format!("\"{}\" in games", setup.games[1]);
    let of_second = json!({"parent": "players/-", "filter": of_second});
    assert_eq!(setup.server.list("ListPlays", of_second).await.len(), 1);

    // To delete it deletes it everywhere.
    let delete = json!({"path": plays[0]["path"]});
    setup
        .server
        .editor()
        .call("DeletePlay", delete)
        .await
        .unwrap();
    assert!(files.iter().all(|file| !file.exists()));
    setup.server.read_small_folders().await;
    assert_eq!(setup.plays().await.len(), 0);
}

#[tokio::test]
async fn existing_library_ac21_plays_that_do_not_count_are_nowhere() {
    let setup = Setup::new([ANN, ANN]).await;
    let (_, chart) = setup.server.song().await;
    let hash = hash_of(&json!({"path": chart})).to_owned();
    let score = |played_at_ms: i64| ScoreFile {
        played_at_ms,
        ..ScoreFile::default()
    };
    let (both, only_second) = (score(1_767_225_600_000), score(1_767_229_200_000));
    for (folder, score) in [(0, &both), (1, &both), (1, &only_second)] {
        deadsync_judge::write_score(&setup.folders[folder], &hash, score).unwrap();
    }
    setup.server.read_small_folders().await;
    assert_eq!(setup.plays().await.len(), 2);
    let count = async |enabled: bool| {
        let game = json!({"path": setup.games[1], "game": {"plays_enabled": enabled}});
        setup.server.admin().call("UpdateGame", game).await.unwrap();
    };
    count(false).await;
    setup
        .server
        .until(async || setup.plays().await.len() == 1)
        .await;
    assert_eq!(setup.plays().await[0]["games"], json!([setup.games[0]]));
    count(true).await;
    setup
        .server
        .until(async || setup.plays().await.len() == 2)
        .await;
}
