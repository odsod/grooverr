//! The guides and skill that the server has inside (ADR-0031).

use grooverr_core::id::sha256;

use super::DocsError;

/// One guide of the server.
pub struct Guide {
    /// Such as `suggest-songs`.
    pub task: &'static str,
    /// The Markdown file.
    pub text: &'static str,
}

/// All guides.
pub const GUIDES: &[Guide] = &[
    Guide {
        task: "set-up",
        text: include_str!("../../../../../guides/set-up.md"),
    },
    Guide {
        task: "start-a-library",
        text: include_str!("../../../../../guides/start-a-library.md"),
    },
    Guide {
        task: "correct-packs",
        text: include_str!("../../../../../guides/correct-packs.md"),
    },
    Guide {
        task: "organize-packs",
        text: include_str!("../../../../../guides/organize-packs.md"),
    },
    Guide {
        task: "order-series",
        text: include_str!("../../../../../guides/order-series.md"),
    },
    Guide {
        task: "suggest-songs",
        text: include_str!("../../../../../guides/suggest-songs.md"),
    },
    Guide {
        task: "find-and-download",
        text: include_str!("../../../../../guides/find-and-download.md"),
    },
    Guide {
        task: "install",
        text: include_str!("../../../../../guides/install.md"),
    },
];

/// The skill file.
pub const SKILL: &str = include_str!("../../../../../skills/grooverr/SKILL.md");

impl Guide {
    /// The title, from its first heading.
    pub fn title(&self) -> &str {
        self.text
            .lines()
            .find_map(|line| line.strip_prefix("# "))
            .unwrap_or(self.task)
    }

    /// Its first paragraph.
    pub fn summary(&self) -> String {
        let lines = self
            .text
            .lines()
            .skip_while(|line| !line.starts_with("# "))
            .skip(1)
            .skip_while(|line| line.trim().is_empty());
        let paragraph = lines
            .take_while(|line| !line.trim().is_empty())
            .collect::<Vec<_>>();
        paragraph.join(" ")
    }
}

/// The discovery index of the skill.
///
/// # Errors
///
/// If the skill has no name or description in its front matter.
pub fn skill_index() -> Result<String, DocsError> {
    let (name, description) = front_matter(SKILL)?;
    let digest = sha256(SKILL.as_bytes());
    let index = serde_json::json!({
        "$schema": "https://schemas.agentskills.io/discovery/0.2.0/schema.json",
        "skills": [{
            "name": name,
            "description": description,
            "type": "skill-md",
            "url": "/.well-known/agent-skills/grooverr/SKILL.md",
            "digest": format!("sha256:{digest}"),
        }],
    });
    Ok(index.to_string())
}

fn front_matter(text: &str) -> Result<(&str, &str), DocsError> {
    let mut lines = text.lines().skip_while(|line| line.trim().is_empty());
    if lines.next().map(str::trim) != Some("---") {
        return Err(DocsError::render("the skill has no front matter"));
    }
    let mut name = None;
    let mut description = None;
    for line in lines {
        if line.trim() == "---" {
            break;
        }
        if let Some(value) = line.strip_prefix("name:") {
            name = Some(value.trim());
        }
        if let Some(value) = line.strip_prefix("description:") {
            description = Some(value.trim());
        }
    }
    match (name, description) {
        (Some(name), Some(description)) if !name.is_empty() && !description.is_empty() => {
            Ok((name, description))
        }
        _ => Err(DocsError::render(
            "the skill front matter needs name and description",
        )),
    }
}
