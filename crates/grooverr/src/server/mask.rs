//! Update masks (AEP-134).

use buffa_descriptor::reflect::Reflectable;
use buffa_types::google::protobuf::FieldMask;

/// The names of the fields to write: those of the mask, or without one, those that `message` has.
///
/// A field that the mask names and `message` does not have is to be emptied.
#[must_use]
pub fn fields(mask: Option<&FieldMask>, message: &impl Reflectable) -> Vec<String> {
    if let Some(mask) = mask.filter(|mask| !mask.paths.is_empty()) {
        return mask.paths.clone();
    }
    let mut fields = Vec::new();
    message
        .reflect()
        .for_each_set(&mut |field, _| fields.push(field.name().to_owned()));
    fields
}

#[cfg(test)]
mod tests {
    use grooverr_proto::v1::User;

    use super::*;

    #[test]
    fn without_a_mask_the_fields_that_are_set_count() {
        let user = User {
            display_name: Some("Alice".to_owned()),
            ..User::default()
        };
        assert_eq!(fields(None, &user), ["display_name"]);
        let mask = FieldMask {
            paths: vec!["password".to_owned()],
            ..FieldMask::default()
        };
        assert_eq!(fields(Some(&mask), &user), ["password"]);
    }
}
