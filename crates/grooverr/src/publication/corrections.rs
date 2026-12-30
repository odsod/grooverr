//! Short lists of facts that the sites lack or get wrong (ADR-0037).

/// The words that mean others. An entry goes away when the sites use the same words.
pub(crate) const TAG_SYNONYMS: &[(&str, &[&str])] = &[
    ("technical-stream", &["technical", "stream"]),
    ("technical-stamina", &["technical", "stream"]),
    ("singles", &["single"]),
    ("doubles", &["double"]),
];
