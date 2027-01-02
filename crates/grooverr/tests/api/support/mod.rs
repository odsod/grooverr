//! A server with users, and what calls it.

pub mod arrowcloud;
pub mod etterna;
pub mod files;
pub mod folder;
pub mod itgdb;
pub mod itgmania;
pub mod simfile_archive;
pub mod site;
pub mod smo;
pub mod songs;

use std::{
    fmt,
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use connectrpc::CodecFormat;
use grooverr::{
    app::App,
    library::refresh,
    server::{
        config::Config,
        mounts::Mounts,
        start::{Running, start},
        work::Progress,
    },
    song_folder,
};
use grooverr_core::id;
use protovalidate_buffa::Validate;
use reqwest::header::{
    AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, COOKIE, HeaderMap, HeaderValue, ORIGIN, SET_COOKIE,
};
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};
use tempfile::TempDir;

/// The password of the Admin.
pub const PASSWORD: &str = "correct horse";

/// A server of its own for one test, with a user for each role: `users/admin`, `users/editor` and `users/member`.
pub struct TestServer {
    pub running: Running,
    folder: TempDir,
    admin: Client,
    editor: Client,
    member: Client,
}

/// Calls the server as somebody.
#[derive(Clone)]
pub struct Client {
    pub http: reqwest::Client,
    address: String,
    /// With the login.
    pub headers: HeaderMap,
}

/// A call that failed.
#[derive(Debug)]
pub struct Failure {
    pub status: u16,
    /// Such as `NOT_FOUND`. Empty if the error has none.
    pub reason: String,
    pub json: Json,
}

/// The hash of a chart, from its path such as `charts/4084bc61acb512d3`.
pub fn hash_of(chart: &Json) -> &str {
    chart["path"]
        .as_str()
        .unwrap()
        .strip_prefix("charts/")
        .unwrap()
}

/// Each resource with a parent has a field with the path of it (ADR-0022).
fn names_its_parent(resource: &Json) {
    let Some(parent) = resource["path"].as_str().and_then(id::parent) else {
        return;
    };
    let mut fields = resource.as_object().unwrap().values();
    assert!(
        fields.any(|field| *field == parent),
        "it does not say that its parent is {parent}: {resource}"
    );
}

/// The path of the song folder that each [`TestServer`] has.
pub fn song_folder() -> String {
    format!("song-folders/{}", id::from_name("Packs"))
}

/// The path of the pack that is in the folder `name` there.
pub fn pack_path(name: &str) -> String {
    let hashed = format!("{}/{name}", song_folder());
    format!("packs/{}", id::from_name_and(name, &hashed))
}

/// Adds it, for a server with all its files in `folder`.
pub async fn add_song_folder(admin: &Client, folder: &Path) {
    let packs = json!({"display_name": "Packs", "directory": folder.join("packs")});
    let packs = json!({"song_folder": packs});
    let packs = admin.call("CreateSongFolder", packs).await.unwrap();
    assert_eq!(packs["path"], song_folder());
}

/// The path of the game that each [`TestServer`] has.
pub fn game() -> String {
    format!("games/{}", id::from_name("Game"))
}

/// The path of the profile there of a player that has only this one.
pub fn profile_path(player: &str) -> String {
    format!("{}/profiles/{}", game(), player.replace("players/", ""))
}

/// The path of the playlist for everybody with this name there.
pub fn playlist_path(name: &str) -> String {
    let hashed = format!("{}/{name}", game());
    format!("playlists/{}", id::from_name_and(name, &hashed))
}

/// The path of the course in the file `{name}.crs` there.
pub fn course_path(name: &str) -> String {
    let hashed = format!("{}/{name}.crs", game());
    format!("courses/{}", id::from_name_and(name, &hashed))
}

/// Adds it, for a server with all its files in `folder`.
pub async fn add_game(admin: &Client, folder: &Path) {
    std::fs::create_dir_all(folder.join("save/profiles")).unwrap();
    let game = json!({"display_name": "Game", "type": "DEADSYNC", "directory": folder});
    let game = admin.call("CreateGame", json!({"game": game})).await;
    assert_eq!(game.unwrap()["path"], self::game());
}

/// Writes a profile as DeadSync does, and gives its folder.
pub fn write_profile(profiles: &Path, name: &str, guid: &str) -> PathBuf {
    let folder = profiles.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let ini = format!("[userprofile]\nDisplayName={name}\nPlayerInitials=\nGuid={guid}\n");
    std::fs::write(folder.join("profile.ini"), ini).unwrap();
    folder
}

/// Reads all song folders now, and waits until that is done.
pub async fn refresh(app: &App) {
    let folders = app.db.read(song_folder::all).await.unwrap();
    for path in folders.into_iter().filter_map(|folder| folder.path) {
        refresh::run(app, &path, &Progress::default())
            .await
            .unwrap();
    }
}

/// The settings of a server that has all its files in `folder`.
pub fn config(folder: &Path) -> Config {
    Config {
        address: ([127, 0, 0, 1], 0).into(),
        config_dir: folder.join("config"),
        cache_dir: folder.join("config/cache"),
        mounts: Mounts::default(),
        data_dirs: vec![folder.to_owned()],
        own_dir: folder.to_owned(),
        umask: 0o002,
        quiet_time: Duration::from_millis(50),
        small_folders_every: Duration::from_millis(50),
        restart_after: Duration::ZERO,
        site_urls: [
            ("stepmania-online", "http://127.0.0.1:1".to_owned()),
            ("arrowcloud", "http://127.0.0.1:1".to_owned()),
            ("itgcontent", "http://127.0.0.1:1".to_owned()),
            ("etterna-online", "http://127.0.0.1:1".to_owned()),
            ("itgdb", "http://127.0.0.1:1".to_owned()),
            ("reenigne", "http://127.0.0.1:1".to_owned()),
            ("simfile-archive", "http://127.0.0.1:1".to_owned()),
            ("itg-packs", "http://127.0.0.1:1".to_owned()),
        ]
        .into(),
        site_delay: Duration::from_nanos(1),
        site_backoff: Duration::from_millis(1),
        site_retry_cap: Duration::from_millis(4),
        site_cache: Duration::from_hours(24),
        catalogue: false,
        join_pause: Duration::from_millis(100),
    }
}

/// A new server without a user.
pub async fn new_server() -> (Running, TempDir) {
    // The cause of an `INTERNAL` is only in the log. Another test may have set it.
    let log = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_test_writer();
    let _ = log.try_init();
    let folder = tempfile::tempdir().unwrap();
    (start(config(folder.path())).await.unwrap(), folder)
}

impl TestServer {
    pub async fn start() -> Self {
        let (running, folder) = new_server().await;
        Self::with(running, folder).await
    }

    /// The same with files that are there already, but no database.
    pub async fn start_in(folder: TempDir) -> Self {
        Self::with(start(config(folder.path())).await.unwrap(), folder).await
    }

    /// Adds the users to a server that has none.
    pub async fn with(running: Running, folder: TempDir) -> Self {
        let nobody = Client::new(&running);
        nobody
            .call(
                "CreateUser",
                json!({"id": "admin", "user": {"password": PASSWORD}}),
            )
            .await
            .unwrap();
        let session = nobody.log_in("users/admin", PASSWORD).await;
        let admin = session.with_key("users/admin", "ADMIN").await;
        let [editor, member] = ["editor", "member"];
        for user in [editor, member] {
            admin
                .call("CreateUser", json!({"id": user, "user": {}}))
                .await
                .unwrap();
        }
        let access = json!({"path": "users/editor/access", "user_access": {"role": "EDITOR"}});
        admin.call("UpdateUserAccess", access).await.unwrap();
        add_song_folder(&admin, folder.path()).await;
        add_game(&admin, folder.path()).await;
        let editor = admin.with_key("users/editor", "EDITOR").await;
        let member = admin.with_key("users/member", "MEMBER").await;
        Self {
            running,
            folder,
            admin,
            editor,
            member,
        }
    }

    pub fn admin(&self) -> &Client {
        &self.admin
    }

    pub fn editor(&self) -> &Client {
        &self.editor
    }

    pub fn member(&self) -> &Client {
        &self.member
    }

    pub fn nobody(&self) -> Client {
        Client::new(&self.running)
    }

    /// The directory of its song folder.
    pub fn packs(&self) -> PathBuf {
        self.folder.path().join("packs")
    }

    /// What is wrong with the profile of a player that has only this one.
    pub async fn problems_of(&self, player: &str) -> Vec<Json> {
        let profile = json!({"path": profile_path(player)});
        let profile = self.call("GetGameProfile", profile).await;
        profile["problems"].as_array().cloned().unwrap_or_default()
    }

    /// The folder with the profiles of its game.
    pub fn profiles(&self) -> PathBuf {
        self.folder.path().join("save/profiles")
    }

    /// Reads all song folders now, and waits until that is done.
    pub async fn refresh(&self) {
        refresh(&self.running.app).await;
    }

    /// The folder with all files of the server.
    pub fn folder(&self) -> &Path {
        self.folder.path()
    }

    /// Reads the profiles and playlists now.
    pub async fn read_small_folders(&self) {
        self.running.app.read_small_folders().await.unwrap();
    }

    /// Makes a player, gives it to the user, and gives its path and folder.
    pub async fn player(&self, name: &str, user: &str) -> (String, PathBuf) {
        let player = json!({"player": {"display_name": name}});
        let player = self.admin.call("CreatePlayer", player).await.unwrap();
        let access =
            json!({"path": format!("{user}/access"), "user_access": {"player": player["path"]}});
        self.admin.call("UpdateUserAccess", access).await.unwrap();
        let path = player["path"].as_str().unwrap().to_owned();
        (path, self.profiles().join(name))
    }

    /// Calls a method as the member, and stops on an error.
    pub async fn call(&self, method: &str, request: Json) -> Json {
        self.member.call(method, request).await.unwrap()
    }

    /// Adds one more DeadSync in the folder `name`, and gives the folder with its profiles.
    pub async fn add_game(&self, name: &str) -> (String, PathBuf) {
        let directory = self.folder().join(name);
        let profiles = directory.join("save/profiles");
        std::fs::create_dir_all(&profiles).unwrap();
        let game = json!({"display_name": name, "type": "DEADSYNC", "directory": directory});
        let game = self.admin.call("CreateGame", json!({"game": game})).await;
        let path = game.unwrap()["path"].as_str().unwrap().to_owned();
        (path, profiles)
    }

    /// Runs an action while nobody reads or writes the files.
    pub async fn locked(&self, action: impl FnOnce()) {
        let _files = self.running.app.files.lock().await;
        action();
    }

    /// Calls a method as the member, and gives the failure.
    pub async fn call_err(&self, method: &str, request: Json) -> Failure {
        self.member.call(method, request).await.unwrap_err()
    }

    /// Writes a song in `Pack`, refreshes, and gives the paths of its song and chart.
    pub async fn song(&self) -> (String, String) {
        songs::TestSong::new("Song").write(&self.packs().join("Pack"));
        self.refresh().await;
        let songs = self.list("ListSongs", json!({"parent": "packs/-"})).await;
        let charts = self.list("ListCharts", json!({})).await;
        let path = |item: &Json| item["path"].as_str().unwrap().to_owned();
        (path(&songs[0]), path(&charts[0]))
    }

    /// The results of a list, as the member gets them.
    pub async fn list(&self, method: &str, request: Json) -> Vec<Json> {
        let answer = self.member.call(method, request).await.unwrap();
        answer["results"].as_array().cloned().unwrap_or_default()
    }

    /// Takes ITG sync off all songs of a pack that do not have another offset yet, and says so in the pack.
    pub async fn fix_pack(&self, path: &str) -> Result<Json, Failure> {
        let all = json!({"parent": path, "include_copies": true, "max_page_size": 1000});
        let mut requests = Vec::new();
        for song in self.list("ListSongs", all).await {
            let Some(offset) = song["offsetSeconds"].as_f64() else {
                continue;
            };
            let itg = if song["corrected"] == true {
                0.0
            } else {
                0.009
            };
            requests.push(json!({"path": song["path"], "song": {"offset_seconds": offset - itg}}));
        }
        if !requests.is_empty() {
            let requests = json!({"requests": requests});
            self.editor().call("BatchUpdateSongs", requests).await?;
        }
        let pack = json!({"path": path, "pack": {"sync": "NULL_SYNC"}});
        self.editor().call("UpdatePack", pack).await
    }

    pub async fn library(&self) -> Json {
        self.call("GetLibrary", json!({"path": "library"})).await
    }

    /// Its song folder, at a moment when it is not being read. After a change of files the watcher can start one more refresh.
    pub async fn song_folder(&self) -> Json {
        loop {
            let found = self
                .call("GetSongFolder", json!({"path": song_folder()}))
                .await;
            if found["state"] == "ACTIVE" || found["state"] == "FAILED" {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    /// Waits until the work in the background made this true, but not for ever.
    pub async fn until(&self, done: impl AsyncFn() -> bool) {
        let wait = async {
            while !done().await {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        let done = tokio::time::timeout(Duration::from_secs(20), wait).await;
        done.expect("it takes too long");
    }

    /// Waits until the catalogue has the lists of these sites. Sites answer in any order, so a test that compares what two of them
    /// say waits for both, and not only for the pack.
    pub async fn until_read(&self, sites: &[&str]) {
        let is_read = async || {
            let answer = self.call("ListPublications", json!({})).await;
            let missing = answer["unreachable"].as_array().cloned();
            let missing = missing.unwrap_or_default();
            !sites.iter().any(|site| missing.contains(&json!(site)))
        };
        self.until(is_read).await;
    }

    /// Stops the server and gives the folder with its files.
    pub async fn stop(self) -> TempDir {
        self.running.stop().await.unwrap();
        self.folder
    }

    /// Stops the server and starts it again with the same files.
    pub async fn restart(self) -> (Running, TempDir) {
        let folder = self.stop().await;
        (start(config(folder.path())).await.unwrap(), folder)
    }

    /// The same server with the same users, after a stop and a start.
    pub async fn started_again(self) -> Self {
        self.started_again_after(|| ()).await
    }

    /// Changes files while the server is stopped.
    pub async fn started_again_after(self, change: impl FnOnce()) -> Self {
        let clients = [&self.admin, &self.editor, &self.member].map(Clone::clone);
        let folder = self.stop().await;
        change();
        Self::again(folder, clients).await
    }

    /// Starts again with a changed configuration.
    pub async fn started_again_with(self, change: impl FnOnce(&mut Config)) -> Self {
        let clients = [&self.admin, &self.editor, &self.member].map(Clone::clone);
        let folder = self.stop().await;
        let mut config = config(folder.path());
        change(&mut config);
        let running = start(config).await.unwrap();
        Self::with_running(running, folder, clients)
    }

    /// Starts a server that has users already.
    pub async fn again(folder: TempDir, clients: [Client; 3]) -> Self {
        let running = start(config(folder.path())).await.unwrap();
        Self::with_running(running, folder, clients)
    }

    fn with_running(running: Running, folder: TempDir, clients: [Client; 3]) -> Self {
        let [admin, editor, member] = clients.map(|client| client.at(&running));
        Self {
            running,
            folder,
            admin,
            editor,
            member,
        }
    }
}

impl Client {
    /// Somebody without a login.
    pub fn new(running: &Running) -> Self {
        Self {
            http: reqwest::Client::new(),
            address: format!("http://{}", running.address),
            headers: HeaderMap::new(),
        }
    }

    /// The same user in a browser.
    pub async fn log_in(&self, user: &str, password: &str) -> Self {
        let request = json!({"parent": user, "session": {"password": password}});
        let response = self.send("CreateSession", &request).await;
        assert_eq!(response.status(), 200);
        let cookie = response.headers()[SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        self.with(COOKIE, &cookie).with(ORIGIN, &self.address)
    }

    /// A program with a new key of `user`.
    pub async fn with_key(&self, user: &str, role: &str) -> Self {
        let request = json!({"parent": user, "api_key": {"display_name": format!("Test {role}"), "role": role}});
        let key = self.call("CreateApiKey", request).await.unwrap();
        Self {
            headers: HeaderMap::new(),
            ..self.clone()
        }
        .with(
            AUTHORIZATION,
            &format!("Bearer {}", key["secretValue"].as_str().unwrap()),
        )
    }

    pub fn with(&self, name: reqwest::header::HeaderName, value: &str) -> Self {
        let mut client = self.clone();
        client
            .headers
            .insert(name, HeaderValue::from_str(value).unwrap());
        client
    }

    /// Uploads an archive to the song folder of the tests, with an optional declared length.
    pub async fn upload(
        &self,
        name: &str,
        body: Vec<u8>,
        length: Option<u64>,
    ) -> Result<Json, Failure> {
        let mut request = self
            .http
            .post(format!(
                "{}/uploads/{name}?song_folder={}",
                self.address,
                song_folder()
            ))
            .headers(self.headers.clone())
            .body(body);
        if let Some(length) = length {
            request = request.header(CONTENT_LENGTH, length.to_string());
        }
        let response = request.send().await.unwrap();
        let status = response.status().as_u16();
        let json = response.json::<Json>().await.unwrap();
        if status == 200 {
            let results = json["results"].as_array().into_iter().flatten();
            results.chain([&json]).for_each(names_its_parent);
            return Ok(json);
        }
        let reason = json["details"][0]["debug"]["reason"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        Err(Failure {
            status,
            reason,
            json,
        })
    }

    /// Calls a method by its name.
    pub async fn call(&self, method: &str, request: Json) -> Result<Json, Failure> {
        let response = self.send(method, &request).await;
        let status = response.status().as_u16();
        let json = response.json::<Json>().await.unwrap();
        if status == 200 {
            return Ok(json);
        }
        let reason = json["details"][0]["debug"]["reason"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        Err(Failure {
            status,
            reason,
            json,
        })
    }

    async fn send(&self, method: &str, request: &Json) -> reqwest::Response {
        self.post(method, CodecFormat::Json, request.to_string().into())
            .await
    }

    /// Calls a method with a request that is encoded already, and gives the encoded answer.
    pub async fn send_bytes(&self, method: &str, format: CodecFormat, request: Vec<u8>) -> Vec<u8> {
        let response = self.post(method, format, request).await;
        assert_eq!(response.status(), 200);
        response.bytes().await.unwrap().into()
    }

    async fn post(&self, method: &str, format: CodecFormat, request: Vec<u8>) -> reqwest::Response {
        let url = format!("{}{}", self.address, path_of(method));
        let request = self
            .http
            .post(url)
            .headers(self.headers.clone())
            .body(request);
        request
            .header(CONTENT_TYPE, format.content_type())
            .send()
            .await
            .unwrap()
    }

    /// A GET of a file that is not a call, with the same login.
    pub async fn get(&self, path: &str) -> reqwest::Response {
        self.http
            .get(format!("{}{}", self.address, path))
            .headers(self.headers.clone())
            .send()
            .await
            .unwrap()
    }

    /// A HEAD of a file that is not a call, with the same login.
    pub async fn head(&self, path: &str) -> reqwest::Response {
        self.http
            .head(format!("{}{}", self.address, path))
            .headers(self.headers.clone())
            .send()
            .await
            .unwrap()
    }

    /// The same user on another server, such as after a restart.
    pub fn at(&self, running: &Running) -> Self {
        self.at_address(running.address)
    }

    pub fn at_address(&self, address: SocketAddr) -> Self {
        Self {
            address: format!("http://{address}"),
            ..self.clone()
        }
    }
}

/// Checks a resource in an answer against the rules of the schema. The server checks only what it gets.
pub fn assert_fits_rules<T: DeserializeOwned + Validate>(resource: &Json) {
    let message = serde_json::from_value::<T>(resource.clone()).unwrap();
    if let Err(error) = message.validate() {
        panic!("{:?}: {resource}", error.violations);
    }
}

/// Such as `/grooverr.v1.PackService/GetPack` for `GetPack`.
fn path_of(method: &str) -> String {
    let services = grooverr_proto::v1::descriptor_pool().services();
    let service = services
        .iter()
        .find(|service| service.method(method).is_some());
    let service = service.unwrap_or_else(|| panic!("there is no method {method}"));
    format!("/{}/{method}", service.full_name())
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.status, self.json)
    }
}
