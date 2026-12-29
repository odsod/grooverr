//! A server with users, and what calls it.

pub mod songs;

use std::{
    fmt,
    path::{Path, PathBuf},
    time::Duration,
};

use connectrpc::CodecFormat;
use grooverr::server::{
    config::Config,
    start::{Running, start},
};
use reqwest::header::{
    AUTHORIZATION, CONTENT_TYPE, COOKIE, HeaderMap, HeaderValue, ORIGIN, SET_COOKIE,
};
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
    http: reqwest::Client,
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

/// The settings of a server that has all its files in `folder`.
pub fn config(folder: &Path) -> Config {
    Config {
        address: ([127, 0, 0, 1], 0).into(),
        config_dir: folder.join("config"),
        packs_dir: folder.join("packs"),
        projections_dir: folder.join("projections"),
        courses_dir: folder.join("courses"),
        playlists_dir: folder.join("playlists"),
        profiles_dir: folder.join("profiles"),
        umask: 0o002,
        quiet_time: Duration::from_millis(50),
        small_folders_every: Duration::from_millis(50),
        restart_after: Duration::ZERO,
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

    /// The folder of the first library.
    pub fn packs(&self) -> PathBuf {
        self.folder.path().join("packs")
    }

    /// Reads the libraries now, and waits until that is done.
    pub async fn refresh(&self) {
        grooverr::library::refresh::run(&self.running.app)
            .await
            .unwrap();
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
        (path, self.folder.path().join("profiles").join(name))
    }

    /// The results of a list, as the member gets them.
    pub async fn list(&self, method: &str, request: Json) -> Vec<Json> {
        let answer = self.member.call(method, request).await.unwrap();
        answer["results"].as_array().cloned().unwrap_or_default()
    }

    /// The libraries, at a moment when none is being read. After a change of files the watcher can start one more refresh.
    pub async fn libraries(&self) -> Vec<Json> {
        loop {
            let libraries = self.list("ListLibraries", json!({})).await;
            let is_read =
                |library: &Json| library["state"] == "ACTIVE" || library["state"] == "FAILED";
            if libraries.iter().all(is_read) {
                return libraries;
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

    /// The table `activity`, the oldest first: each method, and what it changed, such as `CREATE users/ann`.
    pub async fn activity(&self) -> Vec<(String, Vec<String>)> {
        let read = |conn: &rusqlite::Connection| {
            let sql = "SELECT method, (SELECT group_concat(type || ' ' || resource, ',' ORDER BY position) FROM activity_change
                WHERE activity = activity.id) FROM activity ORDER BY id";
            let mut calls = conn.prepare(sql)?;
            let calls = calls.query_map([], |row| {
                let changes = row.get::<_, Option<String>>(1)?.unwrap_or_default();
                let changes = changes.split(',').filter(|change| !change.is_empty());
                Ok((row.get(0)?, changes.map(ToOwned::to_owned).collect()))
            })?;
            Ok(calls.collect::<Result<_, _>>()?)
        };
        self.running.app.db.read(read).await.unwrap()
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

    /// The same user on another server, such as after a restart.
    pub fn at(&self, running: &Running) -> Self {
        Self {
            headers: self.headers.clone(),
            ..Self::new(running)
        }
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
