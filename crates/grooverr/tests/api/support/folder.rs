//! A made-up plain web folder of zips.

use std::fmt::Write as _;

use super::site::{FakeSite, Reply};

pub struct Row<'a> {
    pub href: &'a str,
    pub text: &'a str,
    pub date: &'a str,
    pub size: &'a str,
}

pub fn page(rows: &[Row<'_>]) -> String {
    let mut body = String::from(
        "<html><head><title>Index of /simfiles/</title></head><body><h1>Index of /simfiles/</h1><hr><pre><a href=\"../\">../</a>\n",
    );
    for row in rows {
        writeln!(
            body,
            "<a href=\"{}\">{}</a>       {}          {}",
            row.href, row.text, row.date, row.size
        )
        .unwrap();
    }
    body.push_str("</pre><hr></body></html>");
    body
}

/// A site with only this folder.
pub async fn site(page: String) -> FakeSite {
    FakeSite::start(move |path| {
        if path == "/simfiles/" {
            Reply::ok(page.clone())
        } else {
            Reply::status(404)
        }
    })
    .await
}
