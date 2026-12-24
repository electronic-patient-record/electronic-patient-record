//! The data dictionary (DX-5): what each field that a person writes into a patient's record means, what it means when it is
//! absent, and which rules of the catalogue (`spec/data-quality/rules.csv`) apply to it.
//!
//! `data_dictionary.tsv` is written by hand, one field to a line: `field`, `meaning`, `absent`, `rules`. The meaning is
//! empty where the API document already gives one. Where it is not, [`describe`] puts it into the document, before what
//! that says of the format, so each meaning is written once. `absent` is `-` for a field that must be sent. `tests/data_dictionary_census.rs`
//! fails when a field has no line; `spec/data-quality/dictionary.md` is generated from both.

use serde_json::{Value, json};

const TEXT: &str = include_str!("data_dictionary.tsv");

/// One line of the dictionary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// The schema and the path in it, such as `AllergyRecord.coding.code`.
    pub name: &'static str,
    /// What it means; empty where the API document says it.
    pub meaning: &'static str,
    /// What its absence means; `-` for a field that must be sent.
    pub absent: &'static str,
    /// The ids of the rules that apply, with `;` between them, or `none`.
    pub rules: &'static str,
}

/// Every line, in the order of the file. One without four columns is left out, and the census fails for its field.
pub fn fields() -> impl Iterator<Item = Field> {
    TEXT.lines().skip(1).filter_map(|line| {
        let mut columns = line.split('\t');
        let field = Field {
            name: columns.next()?,
            meaning: columns.next()?,
            absent: columns.next()?,
            rules: columns.next()?,
        };
        columns.next().is_none().then_some(field)
    })
}

/// The schema of a field, by its name, stepping into the items of a list.
fn find<'a>(schemas: &'a mut Value, name: &str) -> Option<&'a mut Value> {
    let mut parts = name.split('.');
    let mut at = schemas.get_mut(parts.next()?)?;
    for part in parts {
        if at.get("items").is_some() {
            at = at.get_mut("items")?;
        }
        at = at.get_mut("properties")?.get_mut(part)?;
    }
    Some(at)
}

/// Give each field the dictionary's meaning, before any description of its own.
pub fn describe(schemas: &mut Value) {
    for field in fields().filter(|f| !f.meaning.is_empty()) {
        if let Some(Value::Object(schema)) = find(schemas, field.name) {
            let said = schema.get("description").and_then(Value::as_str);
            let whole = said.map_or_else(
                || field.meaning.to_string(),
                |own| format!("{} {own}", field.meaning),
            );
            schema.insert("description".into(), json!(whole));
        }
    }
}
