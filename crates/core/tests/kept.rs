//! An update must not touch anything people have set up. The files in `kept` are those of a copy of 2026.12.1 in which nothing is
//! as it comes. They stay as they are: if a test here fails, whoever updates would lose something, so mend the program and not the file.
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use smooth_core::{config::Config, stash, store, talks};
use std::path::{Path, PathBuf};

/// A copy, as the program writes over it.
fn copy(name: &str) -> PathBuf {
    let to = std::env::temp_dir().join(format!("smooth-kept-{}-{name}", std::process::id()));
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kept").join(name), &to).unwrap();
    to
}
/// Everything that was there is still there, and the same. Something new may have come.
fn within(old: &Value, new: &Value, at: &str) {
    match (old, new) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in a {
                within(v, b.get(k).unwrap_or(&Value::Null), &format!("{at}.{k}"));
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{at}: {old} became {new}");
            a.iter().zip(b).enumerate().for_each(|(i, (a, b))| within(a, b, &format!("{at}[{i}]")));
        }
        // Some settings are kept with fewer digits.
        (Value::Number(a), Value::Number(b)) if (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-6 => {}
        _ => assert_eq!(old, new, "{at}"),
    }
}
fn toml_at(p: &Path) -> Value {
    serde_json::to_value(std::fs::read_to_string(p).unwrap().parse::<toml::Table>().unwrap()).unwrap()
}
fn json_at(p: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn every_setting_stays() {
    let p = copy("config.toml");
    let old = toml_at(&p);
    // Twice, as with the second change after an update.
    for _ in 0..2 {
        Config::load(&p).save(&p).unwrap();
        within(&old, &toml_at(&p), "config");
    }
    std::fs::remove_file(p).unwrap();
}
/// An older version, put back because the new one did not start, may find something in the list that it does not know.
#[test]
fn an_unknown_island_does_not_cost_the_order() {
    let c = Config::parse("[bar]\norder = [\"pill\", \"from-the-future\", \"apps\", \"status\"]\nmagnify = false");
    let want = Config::parse("[bar]\norder = [\"pill\", \"apps\", \"status\"]\nmagnify = false");
    assert_eq!(c, want);
    assert_ne!(c.bar.order, Config::default().bar.order);
}

fn stays<T: DeserializeOwned + Serialize + Default>(name: &str) {
    let p = copy(name);
    let old = json_at(&p);
    for _ in 0..2 {
        store::save(&p, &store::load::<T>(&p)).unwrap();
        within(&old, &json_at(&p), name);
    }
    std::fs::remove_file(p).unwrap();
}
#[test]
fn chats_and_what_rogue_knows_stay() {
    stays::<talks::Talks>("conversations.json");
}
#[test]
fn the_rest_stays() {
    stays::<stash::Stash>("stash.json");
    stays::<Vec<store::Todo>>("todos.json");
    stays::<Vec<store::OwnEvent>>("events.json");
    stays::<store::ScreenTime>("screen.json");
}
