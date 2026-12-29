//! The types of steps, by their name in a simfile.

use std::{collections::HashMap, sync::LazyLock};

use buffa::{Enumeration, ExtensionSet};
use grooverr_proto::v1::{SIMFILE_VALUE, StepsType, descriptor_pool};

/// The type with this name in a simfile, or `STEPS_TYPE_UNKNOWN`.
///
/// Capitals do not count, and `dance_single` is `dance-single`, as in the games.
#[must_use]
pub fn from_simfile(name: &str) -> StepsType {
    let name = name.trim().to_ascii_lowercase().replace('_', "-");
    BY_NAME
        .get(&name)
        .copied()
        .unwrap_or(StepsType::STEPS_TYPE_UNKNOWN)
}

/// The names are in the schema, at each value.
static BY_NAME: LazyLock<HashMap<String, StepsType>> = LazyLock::new(|| {
    let steps_type = descriptor_pool()
        .enum_by_name("grooverr.v1.StepsType")
        .expect("it is in the schema");
    let values = steps_type.values().iter();
    values
        .filter_map(|value| {
            let name = value.options()?.extension(&SIMFILE_VALUE)?;
            Some((name, StepsType::from_i32(value.number())?))
        })
        .collect()
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_names_of_the_schema() {
        assert_eq!(from_simfile("dance-single"), StepsType::DANCE_SINGLE);
        assert_eq!(from_simfile(" Dance_Double "), StepsType::DANCE_DOUBLE);
        assert_eq!(from_simfile("bm-single"), StepsType::STEPS_TYPE_UNKNOWN);
    }

    #[test]
    fn every_type_except_unknown_has_a_name() {
        assert_eq!(BY_NAME.len(), StepsType::values().len() - 2);
    }
}
