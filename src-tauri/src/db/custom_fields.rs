//! User-defined fields.
//!
//! A field is defined once (label, kind, which media types it applies to) and
//! every entry in scope can carry a value for it. Values live in typed shadow
//! columns rather than a JSON blob, so sorting and filtering stay indexable, and
//! exports reference fields by `key` so a library survives a rename of the
//! internal id.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::db::entries;
use crate::db::models::{MediaType, validate_local_date};
use crate::error::{Error, Result};

pub const MAX_LABEL_LEN: usize = 100;
pub const MAX_KEY_LEN: usize = 60;
pub const MAX_TEXT_VALUE_LEN: usize = 2000;
pub const MAX_OPTIONS: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
    Text,
    Number,
    Date,
    Boolean,
    Select,
    Url,
}

impl FieldKind {
    pub const ALL: [FieldKind; 6] = [
        FieldKind::Text,
        FieldKind::Number,
        FieldKind::Date,
        FieldKind::Boolean,
        FieldKind::Select,
        FieldKind::Url,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            FieldKind::Text => "text",
            FieldKind::Number => "number",
            FieldKind::Date => "date",
            FieldKind::Boolean => "boolean",
            FieldKind::Select => "select",
            FieldKind::Url => "url",
        }
    }

    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "text" => Ok(FieldKind::Text),
            "number" => Ok(FieldKind::Number),
            "date" => Ok(FieldKind::Date),
            "boolean" => Ok(FieldKind::Boolean),
            "select" => Ok(FieldKind::Select),
            "url" => Ok(FieldKind::Url),
            other => Err(Error::Validation(format!(
                "'{other}' is not a valid field kind"
            ))),
        }
    }
}

/// `*` (every type) or one media type.
pub const APPLIES_TO_ANY: &str = "*";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomField {
    pub id: i64,
    pub key: String,
    pub label: String,
    pub kind: FieldKind,
    pub applies_to: String,
    pub unit: Option<String>,
    pub options: Vec<String>,
    pub position: i64,
}

impl CustomField {
    pub fn applies_to_type(&self, media_type: MediaType) -> bool {
        self.applies_to == APPLIES_TO_ANY || self.applies_to == media_type.as_str()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldInput {
    pub label: String,
    #[serde(default)]
    pub key: Option<String>,
    pub kind: FieldKind,
    #[serde(default)]
    pub applies_to: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
}

/// A value in its canonical string form, which is also what exports carry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FieldValue {
    pub key: String,
    pub value: Option<String>,
}

fn slug(label: &str) -> String {
    let mut key = String::new();
    let mut last_was_separator = false;
    for character in label.trim().to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            key.push(character);
            last_was_separator = false;
        } else if !last_was_separator && !key.is_empty() {
            key.push('_');
            last_was_separator = true;
        }
    }
    key.trim_matches('_').to_string()
}

fn validate_key(key: &str) -> Result<String> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err(Error::Validation("a field needs a key".into()));
    }
    if trimmed.chars().count() > MAX_KEY_LEN {
        return Err(Error::Validation(format!(
            "a field key must be at most {MAX_KEY_LEN} characters"
        )));
    }
    let mut chars = trimmed.chars();
    let first = chars.next().unwrap_or('a');
    if !first.is_ascii_lowercase() {
        return Err(Error::Validation(
            "a field key must start with a lowercase letter".into(),
        ));
    }
    if !trimmed.chars().all(|character| {
        character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
    }) {
        return Err(Error::Validation(
            "a field key may only contain lowercase letters, digits and underscores".into(),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_options(kind: FieldKind, options: &[String]) -> Result<Vec<String>> {
    if kind != FieldKind::Select {
        return Ok(Vec::new());
    }

    let cleaned: Vec<String> = options
        .iter()
        .map(|option| option.trim().to_string())
        .filter(|option| !option.is_empty())
        .collect();

    if cleaned.is_empty() {
        return Err(Error::Validation(
            "a list field needs at least one option".into(),
        ));
    }
    if cleaned.len() > MAX_OPTIONS {
        return Err(Error::Validation(format!(
            "a field can have at most {MAX_OPTIONS} options"
        )));
    }
    Ok(cleaned)
}

fn row_to_field(
    row: &rusqlite::Row<'_>,
    options_json: Option<String>,
) -> rusqlite::Result<CustomField> {
    let kind: String = row.get("kind")?;
    let options = options_json
        .and_then(|json| serde_json::from_str::<Vec<String>>(&json).ok())
        .unwrap_or_default();

    Ok(CustomField {
        id: row.get("id")?,
        key: row.get("key")?,
        label: row.get("label")?,
        kind: FieldKind::parse(&kind).map_err(|_| {
            rusqlite::Error::FromSqlConversionFailure(
                0,
                rusqlite::types::Type::Text,
                Box::new(std::io::Error::other("unknown field kind")),
            )
        })?,
        applies_to: row.get("applies_to")?,
        unit: row.get("unit")?,
        options,
        position: row.get("position")?,
    })
}

pub fn list_fields(conn: &Connection) -> Result<Vec<CustomField>> {
    let mut statement = conn.prepare_cached(
        "SELECT id, key, label, kind, applies_to, unit, options_json, position
         FROM custom_fields ORDER BY position, id",
    )?;
    let rows = statement.query_map([], |row| {
        let options: Option<String> = row.get("options_json")?;
        row_to_field(row, options)
    })?;

    let mut fields = Vec::new();
    for row in rows {
        fields.push(row?);
    }
    Ok(fields)
}

pub fn fields_for(conn: &Connection, media_type: MediaType) -> Result<Vec<CustomField>> {
    Ok(list_fields(conn)?
        .into_iter()
        .filter(|field| field.applies_to_type(media_type))
        .collect())
}

pub fn find_field(conn: &Connection, key: &str) -> Result<Option<CustomField>> {
    let mut statement = conn.prepare_cached(
        "SELECT id, key, label, kind, applies_to, unit, options_json, position
         FROM custom_fields WHERE key = ?1",
    )?;
    let field = statement
        .query_row([key], |row| {
            let options: Option<String> = row.get("options_json")?;
            row_to_field(row, options)
        })
        .optional()?;
    Ok(field)
}

pub fn create_field(conn: &Connection, input: &FieldInput) -> Result<CustomField> {
    let label = input.label.trim();
    if label.is_empty() {
        return Err(Error::Validation("a field needs a label".into()));
    }
    if label.chars().count() > MAX_LABEL_LEN {
        return Err(Error::Validation(format!(
            "a field label must be at most {MAX_LABEL_LEN} characters"
        )));
    }

    let key = match &input.key {
        Some(key) if !key.trim().is_empty() => validate_key(key)?,
        _ => {
            let generated = slug(label);
            if generated.is_empty() {
                return Err(Error::Validation(
                    "that label cannot be turned into a field key; set one explicitly".into(),
                ));
            }
            generated
        }
    };

    let applies_to = input
        .applies_to
        .clone()
        .unwrap_or_else(|| APPLIES_TO_ANY.to_string());
    if applies_to != APPLIES_TO_ANY && applies_to.parse::<MediaType>().is_err() {
        return Err(Error::Validation(format!(
            "'{applies_to}' is not a media type"
        )));
    }

    let options = validate_options(input.kind, &input.options)?;

    if find_field(conn, &key)?.is_some() {
        return Err(Error::Conflict(format!(
            "a field with the key '{key}' already exists"
        )));
    }

    let position: i64 = conn.query_row(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM custom_fields",
        [],
        |row| row.get(0),
    )?;

    conn.execute(
        "INSERT INTO custom_fields (key, label, kind, applies_to, unit, options_json, position)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            key,
            label,
            input.kind.as_str(),
            applies_to,
            input
                .unit
                .as_ref()
                .map(|unit| unit.trim().to_string())
                .filter(|unit| !unit.is_empty()),
            serde_json::to_string(&options).ok(),
            position,
        ],
    )?;

    find_field(conn, &key)?.ok_or_else(|| Error::Internal("the field vanished after insert".into()))
}

/// Updates a definition, keeping its key so existing values and exports stay valid.
pub fn update_field(conn: &Connection, id: i64, input: &FieldInput) -> Result<CustomField> {
    let label = input.label.trim();
    if label.is_empty() {
        return Err(Error::Validation("a field needs a label".into()));
    }
    if label.chars().count() > MAX_LABEL_LEN {
        return Err(Error::Validation(format!(
            "a field label must be at most {MAX_LABEL_LEN} characters"
        )));
    }

    let applies_to = input
        .applies_to
        .clone()
        .unwrap_or_else(|| APPLIES_TO_ANY.to_string());
    if applies_to != APPLIES_TO_ANY && applies_to.parse::<MediaType>().is_err() {
        return Err(Error::Validation(format!(
            "'{applies_to}' is not a media type"
        )));
    }
    let options = validate_options(input.kind, &input.options)?;

    let changed = conn.execute(
        "UPDATE custom_fields
         SET label = ?1, kind = ?2, applies_to = ?3, unit = ?4, options_json = ?5
         WHERE id = ?6",
        params![
            label,
            input.kind.as_str(),
            applies_to,
            input
                .unit
                .as_ref()
                .map(|unit| unit.trim().to_string())
                .filter(|unit| !unit.is_empty()),
            serde_json::to_string(&options).ok(),
            id,
        ],
    )?;

    if changed == 0 {
        return Err(Error::NotFound(id));
    }

    let mut statement = conn.prepare_cached(
        "SELECT id, key, label, kind, applies_to, unit, options_json, position
         FROM custom_fields WHERE id = ?1",
    )?;
    let field = statement
        .query_row([id], |row| {
            let options: Option<String> = row.get("options_json")?;
            row_to_field(row, options)
        })
        .optional()?
        .ok_or(Error::NotFound(id))?;
    Ok(field)
}

/// Deleting a definition deletes its values too: they have no meaning without it.
pub fn delete_field(conn: &Connection, id: i64) -> Result<()> {
    let changed = conn.execute("DELETE FROM custom_fields WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(Error::NotFound(id));
    }
    Ok(())
}

/// Applies an explicit order, which is what the up/down buttons submit.
pub fn reorder(conn: &Connection, ordered_ids: &[i64]) -> Result<()> {
    let transaction = conn.unchecked_transaction()?;
    for (position, id) in ordered_ids.iter().enumerate() {
        transaction.execute(
            "UPDATE custom_fields SET position = ?1 WHERE id = ?2",
            params![position as i64, id],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

/// Values for one entry, keyed by field, in the canonical string form.
pub fn values_for_entry(conn: &Connection, entry_id: i64) -> Result<Vec<FieldValue>> {
    let mut statement = conn.prepare_cached(
        "SELECT f.key, f.kind, v.value_text, v.value_num, v.value_date, v.value_bool
         FROM entry_custom_values v
         JOIN custom_fields f ON f.id = v.field_id
         WHERE v.entry_id = ?1
         ORDER BY f.position, f.id",
    )?;

    let rows = statement.query_map([entry_id], |row| {
        let key: String = row.get(0)?;
        let kind: String = row.get(1)?;
        let text: Option<String> = row.get(2)?;
        let number: Option<f64> = row.get(3)?;
        let date: Option<String> = row.get(4)?;
        let boolean: Option<i64> = row.get(5)?;

        let value = match kind.as_str() {
            "number" => number.map(|value| value.to_string()),
            "date" => date,
            "boolean" => boolean.map(|value| if value == 1 { "true" } else { "false" }.to_string()),
            _ => text,
        };

        Ok(FieldValue { key, value })
    })?;

    let mut values = Vec::new();
    for row in rows {
        values.push(row?);
    }
    Ok(values)
}

/// Replaces an entry's custom values. A `None` value clears the field.
pub fn set_values(
    conn: &Connection,
    entry_id: i64,
    values: &[FieldValue],
) -> Result<Vec<FieldValue>> {
    let entry = entries::get(conn, entry_id)?;
    let fields: BTreeMap<String, CustomField> = fields_for(conn, entry.media_type)?
        .into_iter()
        .map(|field| (field.key.clone(), field))
        .collect();

    let transaction = conn.unchecked_transaction()?;

    for value in values {
        let Some(field) = fields.get(&value.key) else {
            // A field scoped to another media type, or one that was deleted.
            continue;
        };

        match &value.value {
            None => {
                transaction.execute(
                    "DELETE FROM entry_custom_values WHERE entry_id = ?1 AND field_id = ?2",
                    params![entry_id, field.id],
                )?;
            }
            Some(raw) if raw.trim().is_empty() => {
                transaction.execute(
                    "DELETE FROM entry_custom_values WHERE entry_id = ?1 AND field_id = ?2",
                    params![entry_id, field.id],
                )?;
            }
            Some(raw) => {
                let (text, number, date, boolean) = typed(field, raw)?;
                transaction.execute(
                    "INSERT INTO entry_custom_values
                         (entry_id, field_id, value_text, value_num, value_date, value_bool)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT (entry_id, field_id) DO UPDATE SET
                         value_text = excluded.value_text,
                         value_num = excluded.value_num,
                         value_date = excluded.value_date,
                         value_bool = excluded.value_bool",
                    params![entry_id, field.id, text, number, date, boolean],
                )?;
            }
        }
    }

    transaction.commit()?;
    values_for_entry(conn, entry_id)
}

type Typed = (Option<String>, Option<f64>, Option<String>, Option<i64>);

/// Puts a raw string into the one shadow column its kind owns.
fn typed(field: &CustomField, raw: &str) -> Result<Typed> {
    let value = raw.trim();

    match field.kind {
        FieldKind::Text => {
            if value.chars().count() > MAX_TEXT_VALUE_LEN {
                return Err(Error::Validation(format!(
                    "'{}' must be at most {MAX_TEXT_VALUE_LEN} characters",
                    field.label
                )));
            }
            Ok((Some(value.to_string()), None, None, None))
        }
        FieldKind::Url => {
            if value.chars().count() > MAX_TEXT_VALUE_LEN {
                return Err(Error::Validation(format!(
                    "'{}' must be at most {MAX_TEXT_VALUE_LEN} characters",
                    field.label
                )));
            }
            if !(value.starts_with("http://") || value.starts_with("https://")) {
                return Err(Error::Validation(format!(
                    "'{}' must be a link starting with http:// or https://",
                    field.label
                )));
            }
            Ok((Some(value.to_string()), None, None, None))
        }
        FieldKind::Number => {
            let number: f64 = value
                .parse()
                .map_err(|_| Error::Validation(format!("'{}' must be a number", field.label)))?;
            if !number.is_finite() {
                return Err(Error::Validation(format!(
                    "'{}' must be a finite number",
                    field.label
                )));
            }
            Ok((None, Some(number), None, None))
        }
        FieldKind::Date => {
            validate_local_date(value)?;
            Ok((None, None, Some(value.to_string()), None))
        }
        FieldKind::Boolean => {
            let flag = match value.to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" => 1,
                "false" | "0" | "no" => 0,
                other => {
                    return Err(Error::Validation(format!(
                        "'{other}' is not true or false for '{}'",
                        field.label
                    )));
                }
            };
            Ok((None, None, None, Some(flag)))
        }
        FieldKind::Select => {
            if !field.options.iter().any(|option| option == value) {
                return Err(Error::Validation(format!(
                    "'{value}' is not one of the options for '{}'",
                    field.label
                )));
            }
            Ok((Some(value.to_string()), None, None, None))
        }
    }
}

/// Reads every custom value in the library, keyed by entry and field key.
pub fn all_values(conn: &Connection) -> Result<BTreeMap<i64, Vec<FieldValue>>> {
    let mut statement = conn.prepare(
        "SELECT v.entry_id, f.key, f.kind, v.value_text, v.value_num, v.value_date, v.value_bool
         FROM entry_custom_values v
         JOIN custom_fields f ON f.id = v.field_id
         ORDER BY f.position, f.id",
    )?;

    let rows = statement.query_map([], |row| {
        let entry_id: i64 = row.get(0)?;
        let key: String = row.get(1)?;
        let kind: String = row.get(2)?;
        let text: Option<String> = row.get(3)?;
        let number: Option<f64> = row.get(4)?;
        let date: Option<String> = row.get(5)?;
        let boolean: Option<i64> = row.get(6)?;

        let value = match kind.as_str() {
            "number" => number.map(|value| value.to_string()),
            "date" => date,
            "boolean" => boolean.map(|value| if value == 1 { "true" } else { "false" }.to_string()),
            _ => text,
        };

        Ok((entry_id, FieldValue { key, value }))
    })?;

    let mut result: BTreeMap<i64, Vec<FieldValue>> = BTreeMap::new();
    for row in rows {
        let (entry_id, value) = row?;
        result.entry(entry_id).or_default().push(value);
    }
    Ok(result)
}
