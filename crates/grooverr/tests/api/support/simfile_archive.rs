//! A made-up Simfile Archive catalogue.

use serde_json::json;

pub struct ArchivePack<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub songs: i32,
    pub file: &'a str,
    pub bytes: i64,
}

pub fn catalog(packs: &[ArchivePack<'_>]) -> String {
    let packs = packs
        .iter()
        .map(|pack| {
            json!({
                "id": pack.id,
                "name": pack.name,
                "hosted": true,
                "license": "made-up",
                "source": null,
                "songs": pack.songs,
                "file": pack.file,
                "bytes": pack.bytes,
                "sha256": "made-up",
            })
        })
        .collect::<Vec<_>>();
    json!({
        "format": 1,
        "serial": 1,
        "generated": "2026-11-10",
        "expires": "2027-11-09T23:25:45Z",
        "packs": packs,
    })
    .to_string()
}
