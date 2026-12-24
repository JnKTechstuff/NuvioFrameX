//! JSON another version of FramePlayerX saved: as much of it as this one can
//! read, and the rest kept, to be put back when it is saved again.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

/// Reads as much of `saved` as a `T` takes. Returns it with the JSON it was
/// read from, `saved` without the parts that were left out; `None` when
/// nothing of it makes a `T`.
pub fn read<T: DeserializeOwned>(saved: &Value) -> Option<(T, Value)> {
    if let Ok(all) = T::deserialize(saved) {
        return Some((all, saved.clone()));
    }
    let kept = readable(saved, &|v| T::deserialize(v).is_ok())?;
    Some((T::deserialize(&kept).ok()?, kept))
}

/// `saved` without what keeps `reads` from taking it.
fn readable(saved: &Value, reads: &dyn Fn(&Value) -> bool) -> Option<Value> {
    if reads(saved) {
        return Some(saved.clone());
    }
    match saved {
        Value::Object(fields) => {
            let none = Value::Object(Map::new());
            if !reads(&none) {
                return without_one(fields, reads);
            }
            // Every field can be missing, so each is tried by itself.
            let kept = fields
                .iter()
                .filter_map(|(k, v)| {
                    let alone = |v: &Value| reads(&with(&Map::new(), k, v));
                    Some((k.clone(), readable(v, &alone)?))
                })
                .collect();
            Some(Value::Object(kept)).filter(|v| reads(v))
        }
        Value::Array(items) => {
            let alone = |v: &Value| reads(&Value::Array(vec![v.clone()]));
            let kept = items.iter().filter_map(|v| readable(v, &alone)).collect();
            Some(Value::Array(kept)).filter(|v| reads(v))
        }
        _ => None,
    }
}

/// `fields` with the one that can't be read cut down or left out. Some of
/// them have to be there, so each is tried among the others.
fn without_one(fields: &Map<String, Value>, reads: &dyn Fn(&Value) -> bool) -> Option<Value> {
    fields.iter().find_map(|(k, v)| {
        let among = |v: &Value| reads(&with(fields, k, v));
        if let Some(v) = readable(v, &among) {
            return Some(with(fields, k, &v));
        }
        let mut others = fields.clone();
        others.remove(k);
        Some(Value::Object(others)).filter(|v| reads(v))
    })
}

fn with(fields: &Map<String, Value>, key: &str, value: &Value) -> Value {
    let mut fields = fields.clone();
    fields.insert(key.into(), value.clone());
    Value::Object(fields)
}

/// What a file holds that this version can't read or doesn't know.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unread(Vec<Part>);

#[derive(Clone, Debug, PartialEq)]
struct Part {
    path: Vec<String>,
    saved: Value,
    /// What this version has there instead.
    instead: Option<Value>,
}

impl Unread {
    /// What of `saved` is missing from `loaded`, which was made from `kept`
    /// (see [`read`]).
    pub fn new(saved: &Value, kept: &Value, loaded: &impl Serialize) -> Unread {
        let mut parts = Vec::new();
        if let Ok(loaded) = serde_json::to_value(loaded) {
            collect(
                &mut Vec::new(),
                saved,
                Some(kept),
                Some(&loaded),
                &mut parts,
            );
        }
        Unread(parts)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Where the parts are, for the log: `controls.right.a`.
    pub fn names(&self) -> Vec<String> {
        self.0.iter().map(|p| p.path.join(".")).collect()
    }

    /// Puts the parts back into `now`, about to be saved. One whose place
    /// was given another value since stays out.
    pub fn put_back(&self, now: &mut Value) {
        for part in &self.0 {
            let Some((name, parents)) = part.path.split_last() else {
                continue;
            };
            let parent = parents
                .iter()
                .try_fold(&mut *now, |v, key| v.get_mut(key))
                .and_then(Value::as_object_mut);
            if let Some(fields) = parent
                && fields.get(name) == part.instead.as_ref()
            {
                fields.insert(name.clone(), part.saved.clone());
            }
        }
    }
}

fn collect(
    path: &mut Vec<String>,
    saved: &Value,
    kept: Option<&Value>,
    loaded: Option<&Value>,
    parts: &mut Vec<Part>,
) {
    if let (Value::Object(saved), Some(Value::Object(kept)), Some(Value::Object(loaded))) =
        (saved, kept, loaded)
    {
        for (k, v) in saved {
            path.push(k.clone());
            collect(path, v, kept.get(k), loaded.get(k), parts);
            path.pop();
        }
        return;
    }
    let unknown = loaded.is_none() && !saved.is_null();
    if unknown || kept != Some(saved) {
        parts.push(Part {
            path: path.clone(),
            saved: saved.clone(),
            instead: loaded.cloned(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use serde_json::json;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Room {
        #[default]
        Black,
        Aurora,
    }

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Preset {
        name: String,
        look: Look,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct Look {
        zoom: f32,
        room: Room,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct File {
        volume: f32,
        look: Look,
        presets: Vec<Preset>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pin: Option<String>,
    }

    fn load(saved: &Value) -> (File, Unread) {
        let (file, kept) = read::<File>(saved).unwrap();
        let unread = Unread::new(saved, &kept, &file);
        (file, unread)
    }

    fn save(file: &File, unread: &Unread) -> Value {
        let mut v = serde_json::to_value(file).unwrap();
        unread.put_back(&mut v);
        v
    }

    #[test]
    fn what_this_version_knows_has_nothing_unread() {
        let saved = json!({"volume": 0.5, "look": {"zoom": 2.0, "room": "aurora"}, "pin": "1"});
        let (mut file, unread) = load(&saved);
        assert!(unread.is_empty(), "{unread:?}");
        // Taken away by the viewer: it doesn't come back.
        file.pin = None;
        assert!(save(&file, &unread).get("pin").is_none());
    }

    #[test]
    fn one_unreadable_value_leaves_the_others_as_they_were_set() {
        let saved =
            json!({"volume": 0.5, "look": {"zoom": 2.0, "room": "forest"}, "sound": {"a": 1}});
        let (mut file, unread) = load(&saved);
        assert_eq!((file.volume, file.look.zoom), (0.5, 2.0));
        assert_eq!(file.look.room, Room::Black);
        assert_eq!(unread.names(), ["look.room", "sound"]);

        file.volume = 0.25;
        let again = save(&file, &unread);
        assert_eq!(again["look"]["room"], "forest");
        assert_eq!(again["sound"], json!({"a": 1}));
        assert_eq!(again["volume"], 0.25);
    }

    #[test]
    fn a_value_chosen_since_is_the_one_saved() {
        let (mut file, unread) = load(&json!({"look": {"room": "forest"}}));
        file.look.room = Room::Aurora;
        assert_eq!(save(&file, &unread)["look"]["room"], "aurora");
    }

    #[test]
    fn a_list_keeps_its_readable_entries() {
        let preset =
            |name: &str, room: &str| json!({"name": name, "look": {"zoom": 2.0, "room": room}});
        let saved =
            json!({"presets": [preset("a", "aurora"), preset("b", "forest"), {"title": "c"}]});
        let (file, unread) = load(&saved);
        // `b` loses only its room; `c` has no name, so it can't be shown.
        assert_eq!(file.presets.len(), 2);
        assert_eq!(file.presets[1].name, "b");
        assert_eq!(file.presets[1].look.zoom, 2.0);
        assert_eq!(save(&file, &unread)["presets"], saved["presets"]);
    }

    #[test]
    fn nothing_readable_is_none() {
        assert!(read::<Preset>(&json!({"title": "c"})).is_none());
        assert!(read::<File>(&json!("text")).is_none());
        assert!(read::<File>(&json!({})).is_some());
    }
}
