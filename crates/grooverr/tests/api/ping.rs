//! The health check of the image.

use serde_json::{Value as Json, json};

use crate::support::new_server;

#[tokio::test]
async fn ping_says_without_a_login_if_the_database_works() {
    let (running, _folder) = new_server().await;
    let ping = async || {
        let address = format!("http://{}/ping", running.address);
        let answer = reqwest::get(address).await.unwrap();
        (
            answer.status().as_u16(),
            answer.json::<Json>().await.unwrap(),
        )
    };
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(
        ping().await,
        (200, json!({"status": "OK", "version": version}))
    );

    let break_it = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute_batch("ALTER TABLE user RENAME TO broken")?;
        Ok(())
    };
    let nobody = grooverr::server::caller::Caller::server();
    running.app.db.write(&nobody, break_it).await.unwrap();
    assert_eq!(
        ping().await,
        (503, json!({"status": "ERROR", "version": version}))
    );
}
