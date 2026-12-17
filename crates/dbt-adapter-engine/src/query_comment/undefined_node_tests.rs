//! The default query comments must render when `node` is not in the Jinja context.
//!
//! Some adapter calls run with an empty Jinja state. For example, the microbatch
//! `is_incremental` check calls `adapter.get_relation` outside a node context.
//! When `node` is undefined, `node is not none` is true, so `node.unique_id` fails
//! with "undefined value". The caller then treats the relation as missing.

use std::collections::BTreeMap;

use minijinja::{Environment, Error, ErrorKind, Value, context};
use minijinja_contrib::pycompat::unknown_method_callback;
use serde_json::Value as JsonValue;

use super::databricks::DATABRICKS_QUERY_COMMENT;
use super::{DEFAULT_QUERY_COMMENT, DEFAULT_QUERY_COMMENT_WITH_CLOUD};

const TEMPLATES: [(&str, &str); 3] = [
    ("default", DEFAULT_QUERY_COMMENT),
    ("default_with_cloud", DEFAULT_QUERY_COMMENT_WITH_CLOUD),
    ("databricks", DATABRICKS_QUERY_COMMENT),
];

fn env() -> Environment<'static> {
    let mut env = Environment::new();
    env.set_unknown_method_callback(unknown_method_callback);
    env.add_function("return", |value: Value| value);
    env.add_function("tojson", |value: Value| -> Result<String, Error> {
        serde_json::to_string(&value)
            .map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))
    });
    env.add_function("env_var", |_name: String, default: Option<String>| {
        default.unwrap_or_default()
    });
    env
}

fn target() -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("profile_name".to_string(), Value::from("profile")),
        ("target_name".to_string(), Value::from("dev")),
    ])
}

fn render(template: &str, ctx: Value) -> Result<JsonValue, Error> {
    let rendered = env().render_str(template, ctx, &[])?;
    Ok(serde_json::from_str(rendered.trim()).expect("query comment should be valid JSON"))
}

#[test]
fn test_default_query_comments_render_without_node_in_context() {
    for (name, template) in TEMPLATES {
        let comment = render(
            template,
            context! {
                dbt_version => "2.0.0",
                target => target(),
                invocation_id => "11111111-2222-4333-8444-555555555555",
                connection_name => "master",
            },
        )
        .unwrap_or_else(|err| panic!("{name} query comment failed without `node`: {err:#}"));

        assert_eq!(comment["connection_name"], "master", "{name}");
        assert!(
            !comment.as_object().unwrap().contains_key("node_id"),
            "{name}"
        );
    }
}

#[test]
fn test_default_query_comments_render_without_node_or_connection_name() {
    for (name, template) in TEMPLATES {
        let comment = render(
            template,
            context! {
                dbt_version => "2.0.0",
                target => target(),
                invocation_id => "11111111-2222-4333-8444-555555555555",
            },
        )
        .unwrap_or_else(|err| {
            panic!("{name} query comment failed during a metadata lookup: {err:#}")
        });

        assert_eq!(
            comment.get("connection_name"),
            Some(&JsonValue::Null),
            "{name}"
        );
        assert!(comment.get("node_id").is_none(), "{name}");
    }
}

#[test]
fn test_default_query_comments_still_include_node_id_with_node() {
    for (name, template) in TEMPLATES {
        let comment = render(
            template,
            context! {
                dbt_version => "2.0.0",
                target => target(),
                invocation_id => "11111111-2222-4333-8444-555555555555",
                node => context! { unique_id => "model.proj.mb" },
                connection_name => "model.proj.mb",
            },
        )
        .unwrap_or_else(|err| panic!("{name} query comment failed with `node`: {err:#}"));

        assert_eq!(comment["node_id"], "model.proj.mb", "{name}");
    }
}
