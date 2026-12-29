//! What the schema says about methods, fields and paths. The steps before a method read it here, so the code does not say it
//! again.

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use anyhow::{Context, Result, bail, ensure};
use buffa::{Enumeration, ExtensionSet};
use buffa_descriptor::{
    DescriptorPool, FieldDescriptor, FieldKind, MessageDescriptor, MessageIndex, SingularKind,
};
use grooverr_proto::{
    aep::{FIELD_INFO, FieldBehavior, RESOURCE, ResourceDescriptor},
    v1::{ACCESS, Access as AccessOption, OWNER, Role, access::Rule, descriptor_pool},
};

use crate::server::rules::{self, Rules};

/// All that the server needs from the schema.
#[derive(Debug)]
pub struct Schema {
    pool: Arc<DescriptorPool>,
    methods: HashMap<String, Method>,
    messages: HashMap<MessageIndex, HashMap<String, Field>>,
    resources: Vec<Resource>,
}

/// One method of the API.
#[derive(Debug)]
pub struct Method {
    /// Such as `DeletePack`.
    pub name: String,
    /// The type of the request.
    pub input: MessageIndex,
    /// Who can call it.
    pub access: Access,
    /// If it can change something.
    pub writes: bool,
    /// The rules of the request.
    pub rules: Rules,
}

/// The roles that a method needs. Both are the same if it does not matter whose it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// No login is needed.
    Public,
    /// The role for your own, and for what belongs to somebody else.
    Role {
        /// The lowest role with which the method can be called at all.
        own: Role,
        /// The role for what belongs to somebody else.
        others: Role,
    },
}

/// One field of a message.
#[derive(Debug)]
pub struct Field {
    /// Such as `display_name`.
    pub name: String,
    /// Such as `displayName`.
    pub json_name: String,
    /// Its type.
    pub kind: FieldKind,
    /// If a request cannot set it.
    pub output_only: bool,
    /// If it says whose things a request is about: a field with `owner`, and the paths of the request itself.
    pub owner: bool,
    /// The forms of the path that it can have, such as `packs/{pack_id}`. Empty if it is not a path.
    pub patterns: Vec<String>,
}

#[derive(Debug)]
struct Resource {
    descriptor: ResourceDescriptor,
    /// Who can get it.
    get: Option<Access>,
}

impl Schema {
    /// Reads the schema that is built into the program.
    ///
    /// # Errors
    ///
    /// If a method does not say who can call it, or its request has no line in `rules.rs`.
    pub fn load() -> Result<Self> {
        let pool = Arc::clone(descriptor_pool());
        let mut rules = rules::all();
        let mut methods = HashMap::new();
        for service in pool.services() {
            for method in service.methods() {
                let options = method
                    .options()
                    .with_context(|| format!("{} has no options", method.name()))?;
                let access = options
                    .extension(&ACCESS)
                    .and_then(|access| to_access(&access));
                let access = access
                    .with_context(|| format!("{} does not say who can call it", method.name()))?;
                let input = pool.message(method.input()).full_name();
                let rules = rules
                    .remove(input)
                    .with_context(|| format!("`rules.rs` has no {input}"))?;
                let path = format!("/{}/{}", service.full_name(), method.name());
                let method = Method {
                    name: method.name().to_owned(),
                    input: method.input(),
                    access,
                    writes: options.idempotency_level.unwrap_or_default().proto_name()
                        != "NO_SIDE_EFFECTS",
                    rules,
                };
                methods.insert(path, method);
            }
        }
        ensure!(
            rules.is_empty(),
            "`rules.rs` has requests that no method takes: {:?}",
            rules.keys()
        );

        let ours = || {
            pool.messages()
                .iter()
                .filter(|message| message.full_name().starts_with("grooverr."))
        };
        let resources = ours().filter_map(|message| {
            let descriptor = message.options()?.extension(&RESOURCE)?;
            let get = format!("Get{}", message.full_name().rsplit('.').next()?);
            let get = methods
                .values()
                .find(|method| method.name == get)
                .map(|method| method.access);
            Some(Resource { descriptor, get })
        });
        let resources = resources.collect::<Vec<_>>();
        let mut messages = HashMap::new();
        for message in ours() {
            let index = pool
                .message_index(message.full_name())
                .context("the pool finds its own message")?;
            messages.insert(index, read_fields(message, &resources)?);
        }
        Ok(Self {
            pool,
            methods,
            messages,
            resources,
        })
    }

    /// The types of all messages.
    #[must_use]
    pub fn pool(&self) -> &Arc<DescriptorPool> {
        &self.pool
    }

    /// The method at a path of HTTP, such as `/grooverr.v1.PackService/DeletePack`.
    #[must_use]
    pub fn method(&self, http_path: &str) -> Option<&Method> {
        self.methods.get(http_path)
    }

    /// The method with this name, such as `DeletePack`.
    #[must_use]
    pub fn method_named(&self, name: &str) -> Option<&Method> {
        self.methods.values().find(|method| method.name == name)
    }

    /// All methods, by their path of HTTP.
    #[must_use]
    pub fn methods(&self) -> BTreeMap<&str, &Method> {
        self.methods
            .iter()
            .map(|(path, method)| (path.as_str(), method))
            .collect()
    }

    /// The fields of a message of ours, by both of their names. `None` for a message of Google, such as a time.
    #[must_use]
    pub fn fields(&self, message: MessageIndex) -> Option<&HashMap<String, Field>> {
        self.messages.get(&message)
    }

    /// The user who alone can see the resource at `path`, besides Admins. `None` if everybody can.
    #[must_use]
    pub fn only_visible_to(&self, path: &str) -> Option<String> {
        let resource = self.resources.iter();
        let mut resource = resource.filter(|resource| {
            resource
                .descriptor
                .pattern
                .iter()
                .any(|form| fits(path, form))
        });
        let private =
            matches!(resource.next()?.get, Some(Access::Role { own, others }) if own != others);
        let user = path.splitn(3, '/').take(2).collect::<Vec<_>>().join("/");
        private.then_some(user)
    }
}

/// If a path has the form of `pattern`, such as `packs/{pack_id}`. In place of an ID, a `-` is allowed too.
#[must_use]
pub fn fits(path: &str, pattern: &str) -> bool {
    let is_id = |text: &str| {
        !text.is_empty()
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    };
    path.split('/').count() == pattern.split('/').count()
        && path.split('/').zip(pattern.split('/')).all(|(part, form)| {
            if form.starts_with('{') {
                is_id(part)
            } else {
                part == form
            }
        })
}

fn to_access(access: &AccessOption) -> Option<Access> {
    match access.rule.as_ref()? {
        Rule::Public(_) => Some(Access::Public),
        Rule::Role(role) => {
            let role = role.as_known()?;
            Some(Access::Role {
                own: role,
                others: role,
            })
        }
        Rule::ByOwner(by_owner) => Some(Access::Role {
            own: by_owner.own?.as_known()?,
            others: by_owner.others?.as_known()?,
        }),
    }
}

fn read_fields(
    message: &MessageDescriptor,
    resources: &[Resource],
) -> Result<HashMap<String, Field>> {
    let mut fields = HashMap::new();
    for field in message.fields() {
        for name in [field.name(), field.json_name()] {
            let read = read_field(message, field, resources);
            fields.insert(
                name.to_owned(),
                read.with_context(|| message.full_name().to_owned())?,
            );
        }
    }
    Ok(fields)
}

fn read_field(
    message: &MessageDescriptor,
    field: &FieldDescriptor,
    resources: &[Resource],
) -> Result<Field> {
    let info = field
        .options()
        .and_then(|options| options.extension(&FIELD_INFO))
        .unwrap_or_default();
    let mut patterns = Vec::new();
    for name in &info.resource_reference {
        patterns.extend(patterns_of(name, resources)?);
    }
    for name in &info.resource_reference_child_type {
        for parent in &find(name, resources)?.parent {
            patterns.extend(patterns_of(parent, resources)?);
        }
    }
    let behaviors = info.field_behavior.iter();
    let has_owner = field
        .options()
        .and_then(|options| options.extension(&OWNER))
        .unwrap_or_default();
    let is_about = message.full_name().ends_with("Request")
        && ["path", "parent", "paths"].contains(&field.name());
    Ok(Field {
        name: field.name().to_owned(),
        json_name: field.json_name().to_owned(),
        kind: field.kind(),
        output_only: behaviors
            .into_iter()
            .any(|behavior| *behavior == FieldBehavior::FIELD_BEHAVIOR_OUTPUT_ONLY),
        owner: has_owner || is_about,
        patterns,
    })
}

fn patterns_of(name: &str, resources: &[Resource]) -> Result<Vec<String>> {
    Ok(find(name, resources)?.pattern.clone())
}

fn find<'a>(name: &str, resources: &'a [Resource]) -> Result<&'a ResourceDescriptor> {
    let mut all = resources.iter().map(|resource| &resource.descriptor);
    let Some(found) = all.find(|resource| resource.r#type == name) else {
        bail!("there is no resource {name}");
    };
    Ok(found)
}

impl Field {
    /// The message in this field, also if it is a list.
    #[must_use]
    pub fn message(&self) -> Option<MessageIndex> {
        match self.kind {
            FieldKind::Singular(SingularKind::Message(index))
            | FieldKind::List(SingularKind::Message(index)) => Some(index),
            FieldKind::Singular(_) | FieldKind::List(_) | FieldKind::Map { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_fit_their_form() {
        for (path, pattern, expected) in [
            ("packs/a-1", "packs/{pack_id}", true),
            ("packs/-/songs/-", "packs/{pack_id}/songs/{song_id}", true),
            ("users/me/access", "users/{user_id}/access", true),
            ("packs/", "packs/{pack_id}", false),
            ("packs/a/b", "packs/{pack_id}", false),
            ("songs/a", "packs/{pack_id}", false),
            ("packs/a*", "packs/{pack_id}", false),
        ] {
            assert_eq!(fits(path, pattern), expected, "{path}");
        }
    }

    #[test]
    fn only_logins_are_private() {
        let schema = Schema::load().unwrap();
        let user = Some("users/alice".to_owned());
        assert_eq!(schema.only_visible_to("users/alice/sessions/3"), user);
        assert_eq!(
            schema.only_visible_to("users/alice/api-keys/laptop-3f2a91"),
            user
        );
        assert_eq!(schema.only_visible_to("users/alice"), None);
        assert_eq!(schema.only_visible_to("packs/a-1"), None);
    }
}
