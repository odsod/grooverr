//! Turns a link into the address of a file (ADR-0036).

use reqwest::Url;

use crate::{BaseUrls, Failure, stepmania_online};

const DRIVE_DOWNLOAD: &str = "https://drive.usercontent.google.com/download";
const DRIVE_HOSTS: &[&str] = &[
    "drive.google.com",
    "www.drive.google.com",
    "docs.google.com",
    "drive.usercontent.google.com",
];
const UNSUPPORTED_HOSTS: &[&str] = &[
    "mega.nz",
    "www.mega.nz",
    "mega.co.nz",
    "www.mega.co.nz",
    "mediafire.com",
    "www.mediafire.com",
];

/// Turns a link into the direct address of a file.
pub(crate) fn resolve(url: &str, sites: &BaseUrls) -> Result<String, Failure> {
    let parsed = Url::parse(url).map_err(|error| {
        unsupported(format!("The link `{url}` is not a valid address: {error}."))
    })?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(unsupported(format!(
            "The link is not an HTTP or HTTPS link. The link is on `{url}`."
        )));
    }
    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
    if UNSUPPORTED_HOSTS.contains(&host.as_str()) {
        return Err(unsupported(format!(
            "The link is to a host that Grooverr does not read. The link is on `{host}`."
        )));
    }
    if DRIVE_HOSTS.contains(&host.as_str()) {
        if parsed.path().contains("/folders/") {
            return Err(unsupported(format!(
                "The link is to a folder on Google Drive. The link is on `{host}`."
            )));
        }
        let id = drive_id(&parsed).ok_or_else(|| {
            unsupported(format!(
                "The Google Drive link has no file ID. The link is on `{host}`."
            ))
        })?;
        return Ok(format!(
            "{DRIVE_DOWNLOAD}?id={id}&export=download&confirm=t"
        ));
    }
    if matches!(host.as_str(), "dropbox.com" | "www.dropbox.com") {
        let mut next = parsed.clone();
        let pairs = next
            .query_pairs()
            .filter(|(key, _)| key != "dl")
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect::<Vec<_>>();
        next.set_query(None);
        let mut query = next.query_pairs_mut();
        for (key, value) in pairs {
            query.append_pair(&key, &value);
        }
        query.append_pair("dl", "1");
        drop(query);
        return Ok(next.to_string());
    }
    if matches!(
        host.as_str(),
        "stepmaniaonline.net" | "www.stepmaniaonline.net"
    ) && let Some(id) = parsed.path().trim_matches('/').strip_prefix("pack/")
        && !id.is_empty()
        && id.bytes().all(|byte| byte.is_ascii_digit())
    {
        let base = sites
            .get(stepmania_online::ID)
            .ok_or_else(|| unsupported(format!("The link is to StepManiaOnline on `{host}`.")))?;
        return Ok(format!(
            "{}/download/pack/{id}/",
            base.trim_end_matches('/')
        ));
    }
    Ok(url.to_owned())
}

/// A link that cannot give a file. `what` says what is wrong.
pub(crate) fn unsupported(what: impl Into<String>) -> Failure {
    Failure::UnsupportedLink(format!(
        "{} Open the link in a browser, get the file, and upload it to Grooverr.",
        what.into()
    ))
}

fn query(url: &Url, key: &str) -> Option<String> {
    url.query_pairs()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.into_owned())
}

fn drive_id(url: &Url) -> Option<String> {
    if let Some(id) = query(url, "id") {
        return Some(id);
    }
    let rest = url.path().strip_prefix("/file/d/")?;
    let id = rest.split('/').next()?;
    (!id.is_empty()).then(|| id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sites() -> BaseUrls {
        [("stepmania-online", "https://smo.test".to_owned())].into()
    }

    fn drive() -> String {
        "https://drive.usercontent.google.com/download?id=abc&export=download&confirm=t".to_owned()
    }

    #[test]
    fn a_pack_page_of_stepmaniaonline_becomes_its_file() {
        for url in [
            "https://stepmaniaonline.net/pack/123",
            "https://www.stepmaniaonline.net/pack/123/",
        ] {
            assert_eq!(
                resolve(url, &sites()).unwrap(),
                "https://smo.test/download/pack/123/"
            );
        }
    }

    #[test]
    fn google_drive_files_become_direct_downloads() {
        for url in [
            "https://drive.google.com/file/d/abc/view?usp=sharing",
            "https://drive.google.com/open?id=abc",
            "https://drive.google.com/uc?export=download&id=abc",
            "https://drive.usercontent.google.com/download?id=abc&foo=bar",
        ] {
            assert_eq!(resolve(url, &sites()).unwrap(), drive(), "{url}");
        }
    }

    #[test]
    fn dropbox_links_ask_for_the_file_and_no_page() {
        for (url, expected) in [
            (
                "https://www.dropbox.com/s/x/file.zip?dl=0",
                "https://www.dropbox.com/s/x/file.zip?dl=1",
            ),
            (
                "https://dropbox.com/s/x/file.zip",
                "https://dropbox.com/s/x/file.zip?dl=1",
            ),
            (
                "https://www.dropbox.com/s/x/file.zip?foo=bar&dl=0",
                "https://www.dropbox.com/s/x/file.zip?foo=bar&dl=1",
            ),
        ] {
            assert_eq!(resolve(url, &sites()).unwrap(), expected, "{url}");
        }
    }

    #[test]
    fn folders_mega_and_mediafire_are_not_supported() {
        for url in [
            "https://drive.google.com/drive/folders/abc",
            "https://mega.nz/file/abc",
            "https://mega.co.nz/#!abc",
            "https://www.mediafire.com/file/abc/Pack.zip/file",
            "https://mediafire.com/file/abc/Pack.zip/file",
        ] {
            assert!(
                matches!(resolve(url, &sites()), Err(Failure::UnsupportedLink(_))),
                "{url}"
            );
        }
    }

    #[test]
    fn other_links_are_files_as_given() {
        for url in [
            "http://example.test/archive.zip",
            "https://downloads.example.test/Pack%201%23.zip?x=1",
        ] {
            assert_eq!(resolve(url, &sites()).unwrap(), url);
        }
    }
}
