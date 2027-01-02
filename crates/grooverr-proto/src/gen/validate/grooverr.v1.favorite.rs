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
impl ::protovalidate_buffa::Validate for Favorite {
    fn validate(
        &self,
    ) -> ::core::result::Result<(), ::protovalidate_buffa::ValidationError> {
        let mut violations: ::std::vec::Vec<::protovalidate_buffa::Violation> = ::std::vec::Vec::new();
        {
            let mut seen = ::std::collections::HashSet::with_capacity(self.games.len());
            let dup = self.games.iter().any(|item| { !seen.insert(item) });
            if dup {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath {
                            elements: ::std::vec![
                                ::protovalidate_buffa::FieldPathElement { field_number :
                                Some(12i32), field_name :
                                Some(::std::borrow::Cow::Borrowed("games")), field_type :
                                Some(::protovalidate_buffa::FieldType::String), key_type :
                                None, value_type : None, subscript : None, },
                            ],
                        },
                        rule: ::protovalidate_buffa::FieldPath {
                            elements: ::std::vec![
                                ::protovalidate_buffa::FieldPathElement { field_number :
                                Some(18i32), field_name :
                                Some(::std::borrow::Cow::Borrowed("repeated")), field_type :
                                Some(::protovalidate_buffa::FieldType::Message), key_type :
                                None, value_type : None, subscript : None, },
                                ::protovalidate_buffa::FieldPathElement { field_number :
                                Some(3i32), field_name :
                                Some(::std::borrow::Cow::Borrowed("unique")), field_type :
                                Some(::protovalidate_buffa::FieldType::Bool), key_type :
                                None, value_type : None, subscript : None, },
                            ],
                        },
                        rule_id: ::std::borrow::Cow::Borrowed("repeated.unique"),
                        message: ::std::borrow::Cow::Borrowed(
                            "repeated value must contain unique items",
                        ),
                        for_key: false,
                    });
            }
        }
        match &self.target {
            Some(__buffa::oneof::favorite::Target::Chart(v)) => {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                if (::core::convert::AsRef::<
                    str,
                >::as_ref(&(::core::convert::AsRef::<str>::as_ref(&(v)))))
                    .contains("grooverr-")
                {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(5i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("chart")), field_type :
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
                                    Some(23i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("not_contains")),
                                    field_type : Some(::protovalidate_buffa::FieldType::String),
                                    key_type : None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("string.not_contains"),
                            message: ::std::borrow::Cow::Owned(
                                ::std::format!("value must not contain {:?}", "grooverr-"),
                            ),
                            for_key: false,
                        });
                }
            }
            Some(_) => {}
            None => {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath {
                            elements: ::std::vec![
                                ::protovalidate_buffa::FieldPathElement { field_number :
                                None, field_name :
                                Some(::std::borrow::Cow::Borrowed("target")), field_type :
                                None, key_type : None, value_type : None, subscript : None,
                                },
                            ],
                        },
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("required"),
                        message: ::std::borrow::Cow::Borrowed(
                            "at least one variant is required",
                        ),
                        for_key: false,
                    });
            }
        }
        {
            if !((((self
                .r#type
                .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                == (0i64 as i64))
                || ((((matches!(
                    & self.target, Some(__buffa::oneof::favorite::Target::Chart(_))
                )
                    || matches!(
                        & self.target,
                        Some(__buffa::oneof::favorite::Target::UnresolvedChart(_))
                    ))
                    == ((self
                        .r#type
                        .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                        == (1i64 as i64)))
                    && ((matches!(
                        & self.target, Some(__buffa::oneof::favorite::Target::Pack(_))
                    )
                        || matches!(
                            & self.target,
                            Some(__buffa::oneof::favorite::Target::UnresolvedPack(_))
                        ))
                        == ((self
                            .r#type
                            .map_or(
                                0i64,
                                ::protovalidate_buffa::cel::CelScalar::cel_int,
                            )) == (2i64 as i64))))
                    && ((matches!(
                        & self.target, Some(__buffa::oneof::favorite::Target::Series(_))
                    )
                        || matches!(
                            & self.target,
                            Some(__buffa::oneof::favorite::Target::UnresolvedSeries(_))
                        ))
                        == ((self
                            .r#type
                            .map_or(
                                0i64,
                                ::protovalidate_buffa::cel::CelScalar::cel_int,
                            )) == (3i64 as i64))))))
            {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath::default(),
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("favorite.type"),
                        message: ::std::borrow::Cow::Borrowed(
                            "`CHART` has a `chart`, `PACK` a `pack`, and `SERIES` a `series`, or one of the `unresolved_` fields in their place",
                        ),
                        for_key: false,
                    });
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
impl ::protovalidate_buffa::Validate for __buffa::view::FavoriteView<'_> {
    fn validate(
        &self,
    ) -> ::core::result::Result<(), ::protovalidate_buffa::ValidationError> {
        let mut violations: ::std::vec::Vec<::protovalidate_buffa::Violation> = ::std::vec::Vec::new();
        {
            let mut seen = ::std::collections::HashSet::with_capacity(self.games.len());
            let dup = self.games.iter().any(|item| { !seen.insert(item) });
            if dup {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath {
                            elements: ::std::vec![
                                ::protovalidate_buffa::FieldPathElement { field_number :
                                Some(12i32), field_name :
                                Some(::std::borrow::Cow::Borrowed("games")), field_type :
                                Some(::protovalidate_buffa::FieldType::String), key_type :
                                None, value_type : None, subscript : None, },
                            ],
                        },
                        rule: ::protovalidate_buffa::FieldPath {
                            elements: ::std::vec![
                                ::protovalidate_buffa::FieldPathElement { field_number :
                                Some(18i32), field_name :
                                Some(::std::borrow::Cow::Borrowed("repeated")), field_type :
                                Some(::protovalidate_buffa::FieldType::Message), key_type :
                                None, value_type : None, subscript : None, },
                                ::protovalidate_buffa::FieldPathElement { field_number :
                                Some(3i32), field_name :
                                Some(::std::borrow::Cow::Borrowed("unique")), field_type :
                                Some(::protovalidate_buffa::FieldType::Bool), key_type :
                                None, value_type : None, subscript : None, },
                            ],
                        },
                        rule_id: ::std::borrow::Cow::Borrowed("repeated.unique"),
                        message: ::std::borrow::Cow::Borrowed(
                            "repeated value must contain unique items",
                        ),
                        for_key: false,
                    });
            }
        }
        match &self.target {
            Some(__buffa::view::oneof::favorite::Target::Chart(v)) => {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                if (::core::convert::AsRef::<
                    str,
                >::as_ref(&(::core::convert::AsRef::<str>::as_ref(&(v)))))
                    .contains("grooverr-")
                {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(5i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("chart")), field_type :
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
                                    Some(23i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("not_contains")),
                                    field_type : Some(::protovalidate_buffa::FieldType::String),
                                    key_type : None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("string.not_contains"),
                            message: ::std::borrow::Cow::Owned(
                                ::std::format!("value must not contain {:?}", "grooverr-"),
                            ),
                            for_key: false,
                        });
                }
            }
            Some(_) => {}
            None => {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath {
                            elements: ::std::vec![
                                ::protovalidate_buffa::FieldPathElement { field_number :
                                None, field_name :
                                Some(::std::borrow::Cow::Borrowed("target")), field_type :
                                None, key_type : None, value_type : None, subscript : None,
                                },
                            ],
                        },
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("required"),
                        message: ::std::borrow::Cow::Borrowed(
                            "at least one variant is required",
                        ),
                        for_key: false,
                    });
            }
        }
        {
            if !((((self
                .r#type
                .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                == (0i64 as i64))
                || ((((matches!(
                    & self.target, Some(__buffa::view::oneof::favorite::Target::Chart(_))
                )
                    || matches!(
                        & self.target,
                        Some(__buffa::view::oneof::favorite::Target::UnresolvedChart(_))
                    ))
                    == ((self
                        .r#type
                        .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                        == (1i64 as i64)))
                    && ((matches!(
                        & self.target,
                        Some(__buffa::view::oneof::favorite::Target::Pack(_))
                    )
                        || matches!(
                            & self.target,
                            Some(__buffa::view::oneof::favorite::Target::UnresolvedPack(_))
                        ))
                        == ((self
                            .r#type
                            .map_or(
                                0i64,
                                ::protovalidate_buffa::cel::CelScalar::cel_int,
                            )) == (2i64 as i64))))
                    && ((matches!(
                        & self.target,
                        Some(__buffa::view::oneof::favorite::Target::Series(_))
                    )
                        || matches!(
                            & self.target,
                            Some(__buffa::view::oneof::favorite::Target::UnresolvedSeries(_))
                        ))
                        == ((self
                            .r#type
                            .map_or(
                                0i64,
                                ::protovalidate_buffa::cel::CelScalar::cel_int,
                            )) == (3i64 as i64))))))
            {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath::default(),
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("favorite.type"),
                        message: ::std::borrow::Cow::Borrowed(
                            "`CHART` has a `chart`, `PACK` a `pack`, and `SERIES` a `series`, or one of the `unresolved_` fields in their place",
                        ),
                        for_key: false,
                    });
            }
        }
        ::protovalidate_buffa::__private::validation_result(violations)
    }
}
