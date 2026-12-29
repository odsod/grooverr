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
impl ::protovalidate_buffa::Validate for Download {
    fn validate(
        &self,
    ) -> ::core::result::Result<(), ::protovalidate_buffa::ValidationError> {
        let mut violations: ::std::vec::Vec<::protovalidate_buffa::Violation> = ::std::vec::Vec::new();
        for (idx, elem) in self.problems.iter().enumerate() {
            if violations.len() >= ::protovalidate_buffa::__private::MAX_VIOLATIONS {
                break;
            }
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                if let Err(sub) = (elem).validate() {
                    if sub.compile_error.is_some() || sub.runtime_error.is_some() {
                        return Err(sub);
                    }
                    violations
                        .extend(
                            sub
                                .violations
                                .into_iter()
                                .map(|mut v| {
                                    v.field
                                        .elements
                                        .splice(
                                            0..0,
                                            (::protovalidate_buffa::FieldPath {
                                                elements: ::std::vec![
                                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                                    Some(7i32), field_name :
                                                    Some(::std::borrow::Cow::Borrowed("problems")), field_type :
                                                    Some(::protovalidate_buffa::FieldType::Message), key_type :
                                                    None, value_type : None, subscript :
                                                    Some(::protovalidate_buffa::Subscript::Index(idx as u64)),
                                                    },
                                                ],
                                            })
                                                .elements,
                                        );
                                    v
                                }),
                        );
                }
            }
        }
        if let Some(v) = self.downloaded_bytes {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                #[allow(
                    unused_comparisons,
                    reason = "schema bounds may coincide with type limits"
                )]
                if !(((v)) >= 0i64) {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(12i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("downloaded_bytes")),
                                    field_type : Some(::protovalidate_buffa::FieldType::Int64),
                                    key_type : None, value_type : None, subscript : None, },
                                ],
                            },
                            rule: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(4i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("int64")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Message), key_type :
                                    None, value_type : None, subscript : None, },
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(5i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("gte")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Int64), key_type :
                                    None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("int64.gte"),
                            message: ::std::borrow::Cow::Borrowed(
                                "value must satisfy int64.gte",
                            ),
                            for_key: false,
                        });
                }
            }
        }
        if let Some(v) = self.size_bytes {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                #[allow(
                    unused_comparisons,
                    reason = "schema bounds may coincide with type limits"
                )]
                if !(((v)) >= 0i64) {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(13i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("size_bytes")), field_type
                                    : Some(::protovalidate_buffa::FieldType::Int64), key_type :
                                    None, value_type : None, subscript : None, },
                                ],
                            },
                            rule: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(4i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("int64")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Message), key_type :
                                    None, value_type : None, subscript : None, },
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(5i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("gte")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Int64), key_type :
                                    None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("int64.gte"),
                            message: ::std::borrow::Cow::Borrowed(
                                "value must satisfy int64.gte",
                            ),
                            for_key: false,
                        });
                }
            }
        }
        {
            let mut seen = ::std::collections::HashSet::with_capacity(self.packs.len());
            let dup = self.packs.iter().any(|item| { !seen.insert(item) });
            if dup {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath {
                            elements: ::std::vec![
                                ::protovalidate_buffa::FieldPathElement { field_number :
                                Some(14i32), field_name :
                                Some(::std::borrow::Cow::Borrowed("packs")), field_type :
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
        match &self.content {
            Some(__buffa::oneof::download::Content::Url(v)) => {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                if !(((!(true))
                    || ({
                        static __RE: ::std::sync::OnceLock<
                            ::protovalidate_buffa::regex::Regex,
                        > = ::std::sync::OnceLock::new();
                        let re = __RE
                            .get_or_init(|| {
                                ::protovalidate_buffa::regex::Regex::new(
                                        "^https?://[^[\\t\\n\\f\\r\\x20]]+$",
                                    )
                                    .expect("the generator compiled this pattern")
                            });
                        re.is_match(((::core::convert::AsRef::<str>::as_ref(&(v)))))
                    })))
                {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(9i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("url")), field_type :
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
                                    Some(50002i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("[grooverr.v1.web_url]")),
                                    field_type : Some(::protovalidate_buffa::FieldType::Bool),
                                    key_type : None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("string.web_url"),
                            message: ::std::borrow::Cow::Borrowed(
                                "must start with `http://` or `https://`",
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
                                Some(::std::borrow::Cow::Borrowed("content")), field_type :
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
                .state
                .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                == (5i64 as i64))
                == ((((&self.problems)).len() as i64) > (0i64 as i64))))
            {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath::default(),
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("download.problems"),
                        message: ::std::borrow::Cow::Borrowed(
                            "`problems` has something if `state` is `FAILED`, and only then",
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
                || (((matches!(
                    & self.content, Some(__buffa::oneof::download::Content::Release(_))
                )
                    == ((self
                        .r#type
                        .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                        == (1i64 as i64)))
                    && (matches!(
                        & self.content, Some(__buffa::oneof::download::Content::Url(_))
                    )
                        == ((self
                            .r#type
                            .map_or(
                                0i64,
                                ::protovalidate_buffa::cel::CelScalar::cel_int,
                            )) == (2i64 as i64))))
                    && (matches!(
                        & self.content,
                        Some(__buffa::oneof::download::Content::FileName(_))
                    )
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
                        rule_id: ::std::borrow::Cow::Borrowed("download.type"),
                        message: ::std::borrow::Cow::Borrowed(
                            "`RELEASE` has a `release`, `LINK` a `url`, and `UPLOAD` a `file_name`",
                        ),
                        for_key: false,
                    });
            }
        }
        {
            if !((((self
                .r#type
                .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                != (3i64 as i64))
                || (((self
                    .state
                    .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                    != (2i64 as i64)) && (!(self.downloaded_bytes.is_some())))))
            {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath::default(),
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("download.upload"),
                        message: ::std::borrow::Cow::Borrowed(
                            "an `UPLOAD` is never `DOWNLOADING`, and has no `downloaded_bytes`",
                        ),
                        for_key: false,
                    });
            }
        }
        {
            if !((((self
                .state
                .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                == (4i64 as i64))
                || (((((&self.packs)).len() as i64) == (0i64 as i64))
                    && (!(self.song.is_some())))))
            {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath::default(),
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("download.result"),
                        message: ::std::borrow::Cow::Borrowed(
                            "`packs` and `song` are set only if `state` is `SUCCEEDED`",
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
impl ::protovalidate_buffa::Validate for __buffa::view::DownloadView<'_> {
    fn validate(
        &self,
    ) -> ::core::result::Result<(), ::protovalidate_buffa::ValidationError> {
        let mut violations: ::std::vec::Vec<::protovalidate_buffa::Violation> = ::std::vec::Vec::new();
        for (idx, elem) in self.problems.iter().enumerate() {
            if violations.len() >= ::protovalidate_buffa::__private::MAX_VIOLATIONS {
                break;
            }
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                if let Err(sub) = (elem).validate() {
                    if sub.compile_error.is_some() || sub.runtime_error.is_some() {
                        return Err(sub);
                    }
                    violations
                        .extend(
                            sub
                                .violations
                                .into_iter()
                                .map(|mut v| {
                                    v.field
                                        .elements
                                        .splice(
                                            0..0,
                                            (::protovalidate_buffa::FieldPath {
                                                elements: ::std::vec![
                                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                                    Some(7i32), field_name :
                                                    Some(::std::borrow::Cow::Borrowed("problems")), field_type :
                                                    Some(::protovalidate_buffa::FieldType::Message), key_type :
                                                    None, value_type : None, subscript :
                                                    Some(::protovalidate_buffa::Subscript::Index(idx as u64)),
                                                    },
                                                ],
                                            })
                                                .elements,
                                        );
                                    v
                                }),
                        );
                }
            }
        }
        if let Some(v) = self.downloaded_bytes {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                #[allow(
                    unused_comparisons,
                    reason = "schema bounds may coincide with type limits"
                )]
                if !(((v)) >= 0i64) {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(12i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("downloaded_bytes")),
                                    field_type : Some(::protovalidate_buffa::FieldType::Int64),
                                    key_type : None, value_type : None, subscript : None, },
                                ],
                            },
                            rule: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(4i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("int64")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Message), key_type :
                                    None, value_type : None, subscript : None, },
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(5i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("gte")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Int64), key_type :
                                    None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("int64.gte"),
                            message: ::std::borrow::Cow::Borrowed(
                                "value must satisfy int64.gte",
                            ),
                            for_key: false,
                        });
                }
            }
        }
        if let Some(v) = self.size_bytes {
            {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                #[allow(
                    unused_comparisons,
                    reason = "schema bounds may coincide with type limits"
                )]
                if !(((v)) >= 0i64) {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(13i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("size_bytes")), field_type
                                    : Some(::protovalidate_buffa::FieldType::Int64), key_type :
                                    None, value_type : None, subscript : None, },
                                ],
                            },
                            rule: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(4i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("int64")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Message), key_type :
                                    None, value_type : None, subscript : None, },
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(5i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("gte")), field_type :
                                    Some(::protovalidate_buffa::FieldType::Int64), key_type :
                                    None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("int64.gte"),
                            message: ::std::borrow::Cow::Borrowed(
                                "value must satisfy int64.gte",
                            ),
                            for_key: false,
                        });
                }
            }
        }
        {
            let mut seen = ::std::collections::HashSet::with_capacity(self.packs.len());
            let dup = self.packs.iter().any(|item| { !seen.insert(item) });
            if dup {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath {
                            elements: ::std::vec![
                                ::protovalidate_buffa::FieldPathElement { field_number :
                                Some(14i32), field_name :
                                Some(::std::borrow::Cow::Borrowed("packs")), field_type :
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
        match &self.content {
            Some(__buffa::view::oneof::download::Content::Url(v)) => {
                #[allow(
                    unused_imports,
                    reason = "closed enums need the Enumeration trait"
                )]
                use ::buffa::Enumeration as _;
                if !(((!(true))
                    || ({
                        static __RE: ::std::sync::OnceLock<
                            ::protovalidate_buffa::regex::Regex,
                        > = ::std::sync::OnceLock::new();
                        let re = __RE
                            .get_or_init(|| {
                                ::protovalidate_buffa::regex::Regex::new(
                                        "^https?://[^[\\t\\n\\f\\r\\x20]]+$",
                                    )
                                    .expect("the generator compiled this pattern")
                            });
                        re.is_match(((::core::convert::AsRef::<str>::as_ref(&(v)))))
                    })))
                {
                    violations
                        .push(::protovalidate_buffa::Violation {
                            field: ::protovalidate_buffa::FieldPath {
                                elements: ::std::vec![
                                    ::protovalidate_buffa::FieldPathElement { field_number :
                                    Some(9i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("url")), field_type :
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
                                    Some(50002i32), field_name :
                                    Some(::std::borrow::Cow::Borrowed("[grooverr.v1.web_url]")),
                                    field_type : Some(::protovalidate_buffa::FieldType::Bool),
                                    key_type : None, value_type : None, subscript : None, }
                                ],
                            },
                            rule_id: ::std::borrow::Cow::Borrowed("string.web_url"),
                            message: ::std::borrow::Cow::Borrowed(
                                "must start with `http://` or `https://`",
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
                                Some(::std::borrow::Cow::Borrowed("content")), field_type :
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
                .state
                .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                == (5i64 as i64))
                == ((((&self.problems)).len() as i64) > (0i64 as i64))))
            {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath::default(),
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("download.problems"),
                        message: ::std::borrow::Cow::Borrowed(
                            "`problems` has something if `state` is `FAILED`, and only then",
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
                || (((matches!(
                    & self.content,
                    Some(__buffa::view::oneof::download::Content::Release(_))
                )
                    == ((self
                        .r#type
                        .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                        == (1i64 as i64)))
                    && (matches!(
                        & self.content,
                        Some(__buffa::view::oneof::download::Content::Url(_))
                    )
                        == ((self
                            .r#type
                            .map_or(
                                0i64,
                                ::protovalidate_buffa::cel::CelScalar::cel_int,
                            )) == (2i64 as i64))))
                    && (matches!(
                        & self.content,
                        Some(__buffa::view::oneof::download::Content::FileName(_))
                    )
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
                        rule_id: ::std::borrow::Cow::Borrowed("download.type"),
                        message: ::std::borrow::Cow::Borrowed(
                            "`RELEASE` has a `release`, `LINK` a `url`, and `UPLOAD` a `file_name`",
                        ),
                        for_key: false,
                    });
            }
        }
        {
            if !((((self
                .r#type
                .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                != (3i64 as i64))
                || (((self
                    .state
                    .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                    != (2i64 as i64)) && (!(self.downloaded_bytes.is_some())))))
            {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath::default(),
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("download.upload"),
                        message: ::std::borrow::Cow::Borrowed(
                            "an `UPLOAD` is never `DOWNLOADING`, and has no `downloaded_bytes`",
                        ),
                        for_key: false,
                    });
            }
        }
        {
            if !((((self
                .state
                .map_or(0i64, ::protovalidate_buffa::cel::CelScalar::cel_int))
                == (4i64 as i64))
                || (((((&self.packs)).len() as i64) == (0i64 as i64))
                    && (!(self.song.is_some())))))
            {
                violations
                    .push(::protovalidate_buffa::Violation {
                        field: ::protovalidate_buffa::FieldPath::default(),
                        rule: ::protovalidate_buffa::FieldPath::default(),
                        rule_id: ::std::borrow::Cow::Borrowed("download.result"),
                        message: ::std::borrow::Cow::Borrowed(
                            "`packs` and `song` are set only if `state` is `SUCCEEDED`",
                        ),
                        for_key: false,
                    });
            }
        }
        ::protovalidate_buffa::__private::validation_result(violations)
    }
}
