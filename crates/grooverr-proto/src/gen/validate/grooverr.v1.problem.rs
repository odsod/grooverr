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
impl ::protovalidate_buffa::Validate for Problem {
    fn validate(
        &self,
    ) -> ::core::result::Result<(), ::protovalidate_buffa::ValidationError> {
        let mut violations: ::std::vec::Vec<::protovalidate_buffa::Violation> = ::std::vec::Vec::new();
        if let Some(v) = self.file.as_deref() {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                if (::core::convert::AsRef::<
                    str,
                >::as_ref(&(::core::convert::AsRef::<str>::as_ref(&(v)))))
                    .chars()
                    .count() < 1usize
                {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(3i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("file")), field_type :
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
                                    Some(2i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("min_len")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Uint64), key_type :
                                    None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("string.min_len"),
                            message: ::std::borrow::Cow::Owned(
                                ::std::format!(
                                    "value length must be at least {} characters", 1usize
                                ),
                            ),
                            for_key: false,
                        });
                }
            }
        }
        if let Some(v) = self.directory.as_deref() {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                if (::core::convert::AsRef::<
                    str,
                >::as_ref(&(::core::convert::AsRef::<str>::as_ref(&(v)))))
                    .chars()
                    .count() < 1usize
                {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(4i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("directory")), field_type
                                    : Some(::protovalidate_buffa::FieldType::String), key_type :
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
                                    Some(2i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("min_len")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Uint64), key_type :
                                    None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("string.min_len"),
                            message: ::std::borrow::Cow::Owned(
                                ::std::format!(
                                    "value length must be at least {} characters", 1usize
                                ),
                            ),
                            for_key: false,
                        });
                }
            }
        }
        {
            if !((((self
                .reason
                .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                == (0i64 as i64))
                || (((self.file.is_some())
                    == ([(1i64 as i64), (12i64 as i64)].as_slice())
                        .iter()
                        .any(|__x| {
                            (*__x)
                                == ((self
                                    .reason
                                    .map_or(
                                        0i64,
                                        ::protovalidate_buffa::cel::CelScalar::cel_int,
                                    )))
                        }))
                    && ((self.directory.is_some())
                        == ([
                            (2i64 as i64),
                            (10i64 as i64),
                            (14i64 as i64),
                            (15i64 as i64),
                            (16i64 as i64),
                            (17i64 as i64),
                        ]
                            .as_slice())
                            .iter()
                            .any(|__x| {
                                (*__x)
                                    == ((self
                                        .reason
                                        .map_or(
                                            0i64,
                                            ::protovalidate_buffa::cel::CelScalar::cel_int,
                                        )))
                            })))))
            {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath::default(),
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("problem.reason"),
                        message: ::std::borrow::Cow::Borrowed(
                            "`INVALID_FILE` and `CONFLICT_COPY` have a `file`, `STORAGE_FAILED`, `SONGS_IGNORED`, `WRONG_DIRECTORY`, `STORAGE_LOW`, `STORAGE_NOT_KEPT` and `NOT_WRITABLE` have a `directory`, and others have none",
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
impl ::protovalidate_buffa::Validate for __buffa::view::ProblemView<'_> {
    fn validate(
        &self,
    ) -> ::core::result::Result<(), ::protovalidate_buffa::ValidationError> {
        let mut violations: ::std::vec::Vec<::protovalidate_buffa::Violation> = ::std::vec::Vec::new();
        if let Some(v) = self.file.as_deref() {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                if (::core::convert::AsRef::<
                    str,
                >::as_ref(&(::core::convert::AsRef::<str>::as_ref(&(v)))))
                    .chars()
                    .count() < 1usize
                {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(3i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("file")), field_type :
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
                                    Some(2i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("min_len")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Uint64), key_type :
                                    None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("string.min_len"),
                            message: ::std::borrow::Cow::Owned(
                                ::std::format!(
                                    "value length must be at least {} characters", 1usize
                                ),
                            ),
                            for_key: false,
                        });
                }
            }
        }
        if let Some(v) = self.directory.as_deref() {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                if (::core::convert::AsRef::<
                    str,
                >::as_ref(&(::core::convert::AsRef::<str>::as_ref(&(v)))))
                    .chars()
                    .count() < 1usize
                {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(4i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("directory")), field_type
                                    : Some(::protovalidate_buffa::FieldType::String), key_type :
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
                                    Some(2i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("min_len")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Uint64), key_type :
                                    None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("string.min_len"),
                            message: ::std::borrow::Cow::Owned(
                                ::std::format!(
                                    "value length must be at least {} characters", 1usize
                                ),
                            ),
                            for_key: false,
                        });
                }
            }
        }
        {
            if !((((self
                .reason
                .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                == (0i64 as i64))
                || (((self.file.is_some())
                    == ([(1i64 as i64), (12i64 as i64)].as_slice())
                        .iter()
                        .any(|__x| {
                            (*__x)
                                == ((self
                                    .reason
                                    .map_or(
                                        0i64,
                                        ::protovalidate_buffa::cel::CelScalar::cel_int,
                                    )))
                        }))
                    && ((self.directory.is_some())
                        == ([
                            (2i64 as i64),
                            (10i64 as i64),
                            (14i64 as i64),
                            (15i64 as i64),
                            (16i64 as i64),
                            (17i64 as i64),
                        ]
                            .as_slice())
                            .iter()
                            .any(|__x| {
                                (*__x)
                                    == ((self
                                        .reason
                                        .map_or(
                                            0i64,
                                            ::protovalidate_buffa::cel::CelScalar::cel_int,
                                        )))
                            })))))
            {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath::default(),
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("problem.reason"),
                        message: ::std::borrow::Cow::Borrowed(
                            "`INVALID_FILE` and `CONFLICT_COPY` have a `file`, `STORAGE_FAILED`, `SONGS_IGNORED`, `WRONG_DIRECTORY`, `STORAGE_LOW`, `STORAGE_NOT_KEPT` and `NOT_WRITABLE` have a `directory`, and others have none",
                        ),
                        for_key: false,
                    });
            }
        }
        ::protovalidate_buffa::__private::validation_result(violations)
    }
}
