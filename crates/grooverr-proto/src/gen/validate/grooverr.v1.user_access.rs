use super::*;
#[allow(
    clippy::all,
    unused_mut,
    unused_variables,
    unused_parens,
    dead_code,
    unreachable_patterns,
    reason = "protovalidate-buffa generated validators — codegen emits uniform scaffolding regardless of which rules apply"
)]
impl ::protovalidate_buffa::Validate for UserAccess {
    fn validate(
        &self,
    ) -> ::core::result::Result<(), ::protovalidate_buffa::ValidationError> {
        let mut violations: ::std::vec::Vec<::protovalidate_buffa::Violation> = ::std::vec::Vec::new();
        if let Some(v) = self.role {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                {
                    let raw_val: i32 = (v).to_i32();
                    if <grooverr::v1::Role as ::buffa::Enumeration>::from_i32(raw_val)
                        .is_none()
                    {
                        violations
                            .push(::protovalidate_buffa::Violation {
                                field: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(3i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("role")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Enum), key_type :
                                        None, value_type : None, subscript : None, },
                                    ],
                                },
                                rule: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(16i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("enum")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Message), key_type :
                                        None, value_type : None, subscript : None, },
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(2i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("defined_only")),
                                        field_type : Some(::protovalidate_buffa::FieldType::Bool),
                                        key_type : None, value_type : None, subscript : None, }
                                    ],
                                },
                                rule_id: ::std::borrow::Cow::Borrowed("enum.defined_only"),
                                message: ::std::borrow::Cow::Owned(
                                    ::std::format!(
                                        "value {} is not a defined enum value", raw_val
                                    ),
                                ),
                                for_key: false,
                            });
                    }
                }
                {
                    const DISALLOWED: &[i32] = &[0i32];
                    let raw_val: i32 = (v).to_i32();
                    if DISALLOWED.contains(&raw_val) {
                        violations
                            .push(::protovalidate_buffa::Violation {
                                field: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(3i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("role")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Enum), key_type :
                                        None, value_type : None, subscript : None, },
                                    ],
                                },
                                rule: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(16i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("enum")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Message), key_type :
                                        None, value_type : None, subscript : None, },
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(4i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("not_in")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Int32), key_type :
                                        None, value_type : None, subscript : None, }
                                    ],
                                },
                                rule_id: ::std::borrow::Cow::Borrowed("enum.not_in"),
                                message: ::std::borrow::Cow::Owned(
                                    ::std::format!(
                                        "value {} must not be in {:?}", raw_val, DISALLOWED
                                    ),
                                ),
                                for_key: false,
                            });
                    }
                }
            }
        }
        if let Some(v) = self.player.as_deref() {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                {
                    const DISALLOWED: &[&str] = &["players/me"];
                    if DISALLOWED
                        .iter()
                        .any(|candidate| {
                            *candidate
                                == ::core::convert::AsRef::<
                                    str,
                                >::as_ref(&(::core::convert::AsRef::<str>::as_ref(&(v))))
                        })
                    {
                        violations
                            .push(::protovalidate_buffa::Violation {
                                field: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(4i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("player")), field_type :
                                        Some(::protovalidate_buffa::FieldType::String), key_type :
                                        None, value_type : None, subscript : None, },
                                    ],
                                },
                                rule: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(14i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("string")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Message), key_type :
                                        None, value_type : None, subscript : None, },
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(11i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("not_in")), field_type :
                                        Some(::protovalidate_buffa::FieldType::String), key_type :
                                        None, value_type : None, subscript : None, }
                                    ],
                                },
                                rule_id: ::std::borrow::Cow::Borrowed("string.not_in"),
                                message: ::std::borrow::Cow::Owned(
                                    ::std::format!(
                                        "value must not be one of [{}]", DISALLOWED.join(", ")
                                    ),
                                ),
                                for_key: false,
                            });
                    }
                }
            }
        }
        ::protovalidate_buffa::__private::validation_result(violations)
    }
}
#[allow(
    clippy::all,
    unused_mut,
    unused_variables,
    unused_parens,
    dead_code,
    unreachable_patterns,
    reason = "protovalidate-buffa generated validators — codegen emits uniform scaffolding regardless of which rules apply"
)]
impl ::protovalidate_buffa::Validate for __buffa::view::UserAccessView<'_> {
    fn validate(
        &self,
    ) -> ::core::result::Result<(), ::protovalidate_buffa::ValidationError> {
        let mut violations: ::std::vec::Vec<::protovalidate_buffa::Violation> = ::std::vec::Vec::new();
        if let Some(v) = self.role {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                {
                    let raw_val: i32 = (v).to_i32();
                    if <grooverr::v1::Role as ::buffa::Enumeration>::from_i32(raw_val)
                        .is_none()
                    {
                        violations
                            .push(::protovalidate_buffa::Violation {
                                field: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(3i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("role")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Enum), key_type :
                                        None, value_type : None, subscript : None, },
                                    ],
                                },
                                rule: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(16i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("enum")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Message), key_type :
                                        None, value_type : None, subscript : None, },
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(2i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("defined_only")),
                                        field_type : Some(::protovalidate_buffa::FieldType::Bool),
                                        key_type : None, value_type : None, subscript : None, }
                                    ],
                                },
                                rule_id: ::std::borrow::Cow::Borrowed("enum.defined_only"),
                                message: ::std::borrow::Cow::Owned(
                                    ::std::format!(
                                        "value {} is not a defined enum value", raw_val
                                    ),
                                ),
                                for_key: false,
                            });
                    }
                }
                {
                    const DISALLOWED: &[i32] = &[0i32];
                    let raw_val: i32 = (v).to_i32();
                    if DISALLOWED.contains(&raw_val) {
                        violations
                            .push(::protovalidate_buffa::Violation {
                                field: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(3i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("role")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Enum), key_type :
                                        None, value_type : None, subscript : None, },
                                    ],
                                },
                                rule: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(16i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("enum")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Message), key_type :
                                        None, value_type : None, subscript : None, },
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(4i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("not_in")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Int32), key_type :
                                        None, value_type : None, subscript : None, }
                                    ],
                                },
                                rule_id: ::std::borrow::Cow::Borrowed("enum.not_in"),
                                message: ::std::borrow::Cow::Owned(
                                    ::std::format!(
                                        "value {} must not be in {:?}", raw_val, DISALLOWED
                                    ),
                                ),
                                for_key: false,
                            });
                    }
                }
            }
        }
        if let Some(v) = self.player.as_deref() {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                {
                    const DISALLOWED: &[&str] = &["players/me"];
                    if DISALLOWED
                        .iter()
                        .any(|candidate| {
                            *candidate
                                == ::core::convert::AsRef::<
                                    str,
                                >::as_ref(&(::core::convert::AsRef::<str>::as_ref(&(v))))
                        })
                    {
                        violations
                            .push(::protovalidate_buffa::Violation {
                                field: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(4i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("player")), field_type :
                                        Some(::protovalidate_buffa::FieldType::String), key_type :
                                        None, value_type : None, subscript : None, },
                                    ],
                                },
                                rule: ::protovalidate_buffa::FieldPath {
                                    elements: ::std::vec![
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(14i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("string")), field_type :
                                        Some(::protovalidate_buffa::FieldType::Message), key_type :
                                        None, value_type : None, subscript : None, },
                                        ::protovalidate_buffa::FieldPathElement { field_number :
                                        Some(11i32), field_name :
                                        Some(::std::borrow::Cow::Borrowed("not_in")), field_type :
                                        Some(::protovalidate_buffa::FieldType::String), key_type :
                                        None, value_type : None, subscript : None, }
                                    ],
                                },
                                rule_id: ::std::borrow::Cow::Borrowed("string.not_in"),
                                message: ::std::borrow::Cow::Owned(
                                    ::std::format!(
                                        "value must not be one of [{}]", DISALLOWED.join(", ")
                                    ),
                                ),
                                for_key: false,
                            });
                    }
                }
            }
        }
        ::protovalidate_buffa::__private::validation_result(violations)
    }
}
