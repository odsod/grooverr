//! `ApiKeyService`: how programs, such as agents, call as a user.

use buffa::Enumeration;
use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::id;
use grooverr_proto::v1::{
    ApiKey, ApiKeyService, CreateApiKeyRequest, DeleteApiKeyRequest, GetApiKeyRequest,
    ListApiKeysRequest, ListApiKeysResponse, Role,
};
use rusqlite::{Connection, OptionalExtension, Row};

use crate::{
    app::App,
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Error},
        page::{self, Page},
        row, secret, time,
    },
    user,
};

/// So that a person, and a tool that looks for secrets, sees what it is.
const PREFIX: &str = "grv_";

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl ApiKeyService for App {
    async fn get_api_key(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetApiKeyRequest>,
    ) -> ServiceResult<ApiKey> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_api_keys(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, ListApiKeysRequest>,
    ) -> ServiceResult<ListApiKeysResponse> {
        let request = request.to_owned_message();
        let parent = request.parent.expect("required");
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&parent],
        )?;
        Response::ok(self.db.read(move |conn| list(conn, &parent, &page)).await?)
    }

    async fn create_api_key(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateApiKeyRequest>,
    ) -> ServiceResult<ApiKey> {
        let request = request.to_owned_message();
        let user = request.parent.expect("required");
        let key = request.api_key.into_option().expect("required");
        let caller = Caller::of(&ctx).clone();
        let secret_value = format!("{PREFIX}{}", secret::random());
        let secret_hash = secret::hash(&secret_value);
        let created = self.db.write(Caller::of(&ctx), move |tx, changes| {
            insert(tx, changes, &caller, &user, &key, &secret_hash)
        });
        Response::ok(ApiKey {
            secret_value: Some(secret_value),
            ..created.await?
        })
    }

    async fn delete_api_key(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteApiKeyRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        let caller = Caller::of(&ctx).clone();
        self.db
            .write(Caller::of(&ctx), move |tx, changes| {
                delete(tx, changes, &caller, &path)
            })
            .await?;
        Response::ok(Empty::default())
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<ApiKey> {
    Ok(ApiKey {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        display_name: row.get("display_name")?,
        role: row::value(row, "role")?,
        last_use_time: row::time(row, "last_use_time")?.into(),
        ..ApiKey::default()
    })
}

fn get(conn: &Connection, path: &str) -> Result<ApiKey, Error> {
    let key = conn
        .query_row("SELECT * FROM api_key WHERE path = ?", [path], from_row)
        .optional()?;
    key.ok_or_else(|| error::not_found(path))
}

fn list(conn: &Connection, user: &str, page: &Page) -> Result<ListApiKeysResponse, Error> {
    if user != "users/-" {
        user::get(conn, user)?;
    }
    let total = conn.query_row(
        "SELECT count(*) FROM api_key WHERE ?1 IN ('users/-', user)",
        [user],
        |row| row.get(0),
    )?;
    let sql = "SELECT * FROM api_key WHERE ?1 IN ('users/-', user) ORDER BY display_name COLLATE NOCASE, path LIMIT ?2 OFFSET ?3";
    let mut keys = conn.prepare(sql)?;
    let keys = keys.query_map((user, page.size, page.offset), from_row)?;
    Ok(ListApiKeysResponse {
        results: keys.collect::<Result<_, _>>()?,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListApiKeysResponse::default()
    })
}

fn insert(
    conn: &Connection,
    changes: &mut Changes,
    caller: &Caller,
    user: &str,
    key: &ApiKey,
    secret_hash: &str,
) -> Result<ApiKey, Error> {
    let role = key
        .role
        .and_then(|role| role.as_known())
        .unwrap_or(Role::MEMBER);
    let user_role = user::get(conn, user)?
        .role
        .and_then(|role| role.as_known())
        .unwrap_or(Role::MEMBER);
    if role.to_i32() > user_role.to_i32() {
        return Err(error::role_too_low(caller.method(), role));
    }
    check_role(caller, role)?;
    let display_name = key.display_name.as_deref().expect("required");
    let path = format!("{user}/api-keys/{}", id::from_name(display_name));
    let inserted = conn.execute(
        "INSERT INTO api_key (path, user, display_name, role, secret_hash, create_time) VALUES (?, ?, ?, ?, ?, ?)
            ON CONFLICT (path) DO NOTHING",
        (&path, user, display_name, row::name(role), secret_hash, time::now()),
    )?;
    if inserted == 0 {
        return Err(error::already_exists(&path));
    }
    changes.create(&path, display_name);
    get(conn, &path)
}

fn delete(
    conn: &Connection,
    changes: &mut Changes,
    caller: &Caller,
    path: &str,
) -> Result<(), Error> {
    let key = get(conn, path)?;
    check_role(
        caller,
        key.role
            .and_then(|role| role.as_known())
            .unwrap_or(Role::MEMBER),
    )?;
    conn.execute("DELETE FROM api_key WHERE path = ?", [path])?;
    changes.delete(path, key.display_name.as_deref().unwrap_or_default());
    Ok(())
}

/// A key with a low role could else take over its user.
fn check_role(caller: &Caller, role: Role) -> Result<(), Error> {
    let too_low = caller
        .signed_in()
        .is_some_and(|user| user.role.to_i32() < role.to_i32());
    if caller.api_key().is_some() && too_low {
        return Err(error::role_too_low(caller.method(), role));
    }
    Ok(())
}
