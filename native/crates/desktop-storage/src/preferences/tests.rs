use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::{
    PreferenceEnum, get_boolean, get_enum, get_float, get_integer, get_number_list, get_object,
    get_string, get_string_list, remove, set_boolean, set_enum, set_float, set_integer,
    set_number_list, set_object, set_string, set_string_list,
};
use crate::{StorageError, test_support::database};

const BOOLEAN_KEY: &str = "some-boolean-key";
const NUMBER_KEY: &str = "some-number-key";
const KEY: &str = "some-key";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Theme {
    Light,
    Dark,
}

impl PreferenceEnum for Theme {
    const VARIANTS: &'static [Self] = &[Self::Light, Self::Dark];

    fn stored_value(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

#[test]
fn round_trips_a_true_value() {
    let database = database();
    set_boolean(&database, BOOLEAN_KEY, true).unwrap();
    assert_eq!(get_boolean(&database, BOOLEAN_KEY).unwrap(), Some(true));
    assert_eq!(
        get_string(&database, BOOLEAN_KEY).unwrap().as_deref(),
        Some("1")
    );
}

#[test]
fn round_trips_a_false_value() {
    let database = database();
    set_boolean(&database, BOOLEAN_KEY, false).unwrap();
    assert_eq!(get_boolean(&database, BOOLEAN_KEY).unwrap(), Some(false));
    assert_eq!(
        get_string(&database, BOOLEAN_KEY).unwrap().as_deref(),
        Some("0")
    );
}

#[test]
fn returns_the_default_boolean_when_no_key_is_found() {
    let database = database();
    let actual = get_boolean(&database, BOOLEAN_KEY).unwrap().unwrap_or(true);
    assert!(actual);
}

#[test]
fn returns_the_default_boolean_when_a_malformed_string_is_encountered() {
    let database = database();
    set_string(&database, BOOLEAN_KEY, "blahblahblah").unwrap();
    assert_eq!(get_boolean(&database, BOOLEAN_KEY).unwrap(), None);
}

#[test]
fn returns_false_if_found_and_ignores_the_default_value() {
    let database = database();
    set_string(&database, BOOLEAN_KEY, "0").unwrap();
    let actual = get_boolean(&database, BOOLEAN_KEY).unwrap().unwrap_or(true);
    assert!(!actual);
}

#[test]
fn can_parse_the_strings_true_and_false() {
    let database = database();
    set_string(&database, BOOLEAN_KEY, "true").unwrap();
    assert_eq!(get_boolean(&database, BOOLEAN_KEY).unwrap(), Some(true));
    set_string(&database, BOOLEAN_KEY, "false").unwrap();
    assert_eq!(get_boolean(&database, BOOLEAN_KEY).unwrap(), Some(false));
    set_string(&database, BOOLEAN_KEY, "TRUE").unwrap();
    assert_eq!(get_boolean(&database, BOOLEAN_KEY).unwrap(), None);
}

#[test]
fn round_trips_a_valid_number() {
    let database = database();
    set_integer(&database, NUMBER_KEY, 12_345).unwrap();
    assert_eq!(get_integer(&database, NUMBER_KEY).unwrap(), Some(12_345));
}

#[test]
fn round_trips_zero_and_ignores_the_default_value() {
    let database = database();
    set_integer(&database, NUMBER_KEY, 0).unwrap();
    let actual = get_integer(&database, NUMBER_KEY).unwrap().unwrap_or(1_234);
    assert_eq!(actual, 0);
}

#[test]
fn returns_the_default_number_when_no_key_is_found() {
    let database = database();
    let actual = get_integer(&database, NUMBER_KEY).unwrap().unwrap_or(3_456);
    assert_eq!(actual, 3_456);
}

#[test]
fn returns_the_default_number_when_a_malformed_string_is_encountered() {
    let database = database();
    set_string(&database, NUMBER_KEY, "blahblahblah").unwrap();
    assert_eq!(get_integer(&database, NUMBER_KEY).unwrap(), None);
    set_string(&database, NUMBER_KEY, "").unwrap();
    assert_eq!(get_integer(&database, NUMBER_KEY).unwrap(), None);
}

#[test]
fn returns_zero_if_found_and_ignores_the_default_value() {
    let database = database();
    set_string(&database, NUMBER_KEY, "0").unwrap();
    let actual = get_integer(&database, NUMBER_KEY).unwrap().unwrap_or(3_456);
    assert_eq!(actual, 0);
}

#[test]
fn reads_the_integer_part_of_a_stored_float() {
    let database = database();
    set_float(&database, NUMBER_KEY, 250.75).unwrap();
    assert_eq!(get_integer(&database, NUMBER_KEY).unwrap(), Some(250));
    assert_eq!(get_float(&database, NUMBER_KEY).unwrap(), Some(250.75));
}

#[test]
fn round_trips_floats_and_rejects_malformed_ones() {
    let database = database();
    for value in [0.0, -1.5, 0.1, 1e21, f64::INFINITY] {
        set_float(&database, NUMBER_KEY, value).unwrap();
        assert_eq!(get_float(&database, NUMBER_KEY).unwrap(), Some(value));
    }
    set_float(&database, NUMBER_KEY, f64::NAN).unwrap();
    assert_eq!(get_float(&database, NUMBER_KEY).unwrap(), None);
    set_string(&database, NUMBER_KEY, "blahblahblah").unwrap();
    assert_eq!(get_float(&database, NUMBER_KEY).unwrap(), None);
    assert_eq!(get_float(&database, "missing").unwrap(), None);
}

#[test]
fn round_trips_a_list_of_numbers() {
    let database = database();
    set_number_list(&database, KEY, &[250.0, 0.5, -3.0]).unwrap();
    assert_eq!(
        get_string(&database, KEY).unwrap().as_deref(),
        Some("250,0.5,-3")
    );
    assert_eq!(get_number_list(&database, KEY).unwrap(), [250.0, 0.5, -3.0]);
}

#[test]
fn skips_the_entries_of_a_number_list_that_are_not_numbers() {
    let database = database();
    assert_eq!(get_number_list(&database, KEY).unwrap().len(), 0);
    set_number_list(&database, KEY, &[]).unwrap();
    assert_eq!(get_number_list(&database, KEY).unwrap().len(), 0);
    set_string(&database, KEY, "1, 2px,,abc,4.5").unwrap();
    assert_eq!(get_number_list(&database, KEY).unwrap(), [1.0, 2.0, 4.5]);
}

#[test]
fn round_trips_a_list_of_strings() {
    let database = database();
    let values = ["first", "with \"quotes\", and a comma", ""];
    set_string_list(&database, KEY, &values).unwrap();
    assert_eq!(get_string_list(&database, KEY).unwrap(), values);
    set_string_list(&database, KEY, &[String::from("owned")]).unwrap();
    assert_eq!(get_string_list(&database, KEY).unwrap(), ["owned"]);
}

#[test]
fn returns_an_empty_string_list_for_anything_else() {
    let database = database();
    assert_eq!(get_string_list(&database, KEY).unwrap().len(), 0);
    for stored in ["", "not json", "{\"a\":1}", "[\"a\", 1]", "\"a\"", "null"] {
        set_string(&database, KEY, stored).unwrap();
        assert!(
            get_string_list(&database, KEY).unwrap().is_empty(),
            "{stored:?}"
        );
    }
}

#[test]
fn reads_an_enum_from_its_stored_value() {
    let database = database();
    assert_eq!(get_enum::<Theme>(&database, KEY).unwrap(), None);
    set_enum(&database, KEY, Theme::Dark).unwrap();
    assert_eq!(get_string(&database, KEY).unwrap().as_deref(), Some("dark"));
    assert_eq!(get_enum(&database, KEY).unwrap(), Some(Theme::Dark));
    set_string(&database, KEY, "light").unwrap();
    assert_eq!(get_enum(&database, KEY).unwrap(), Some(Theme::Light));
    set_string(&database, KEY, "Dark").unwrap();
    assert_eq!(get_enum::<Theme>(&database, KEY).unwrap(), None);
}

#[test]
fn round_trips_an_object_as_json() {
    let database = database();
    let value = json!({ "width": 250, "tabs": ["changes", "history"], "nested": { "on": true } });
    set_object(&database, KEY, &value).unwrap();
    assert_eq!(get_object::<Value>(&database, KEY).unwrap(), Some(value));

    let typed = BTreeMap::from([("a".to_owned(), 1_i64), ("b".to_owned(), 2)]);
    set_object(&database, KEY, &typed).unwrap();
    assert_eq!(
        get_string(&database, KEY).unwrap().as_deref(),
        Some("{\"a\":1,\"b\":2}")
    );
    assert_eq!(get_object(&database, KEY).unwrap(), Some(typed));
}

#[test]
fn returns_no_object_when_the_value_is_missing_or_corrupted() {
    let database = database();
    assert_eq!(get_object::<Value>(&database, KEY).unwrap(), None);
    set_string(&database, KEY, "{ not json").unwrap();
    assert_eq!(get_object::<Value>(&database, KEY).unwrap(), None);
    set_string(&database, KEY, "[1, 2]").unwrap();
    assert_eq!(
        get_object::<BTreeMap<String, i64>>(&database, KEY).unwrap(),
        None
    );
}

#[test]
fn reports_a_value_that_cannot_be_serialized() {
    let database = database();
    let unserializable = BTreeMap::from([((1, 2), "tuple key")]);
    let error = set_object(&database, KEY, &unserializable).unwrap_err();
    assert!(matches!(error, StorageError::Serialization { ref key, .. } if key == KEY));
    assert_eq!(get_string(&database, KEY).unwrap(), None);
}

#[test]
fn overwrites_and_removes_a_value() {
    let database = database();
    set_string(&database, KEY, "first").unwrap();
    set_string(&database, KEY, "second").unwrap();
    assert_eq!(
        get_string(&database, KEY).unwrap().as_deref(),
        Some("second")
    );
    remove(&database, KEY).unwrap();
    remove(&database, KEY).unwrap();
    assert_eq!(get_string(&database, KEY).unwrap(), None);
}

#[test]
fn keeps_keys_apart_exactly() {
    let database = database();
    set_string(&database, "Key", "upper").unwrap();
    set_string(&database, "key", "lower").unwrap();
    assert_eq!(
        get_string(&database, "Key").unwrap().as_deref(),
        Some("upper")
    );
    assert_eq!(
        get_string(&database, "key").unwrap().as_deref(),
        Some("lower")
    );
}
