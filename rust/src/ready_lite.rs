// The `ready_lite` module of RustCord's crates/discord/src/gateway.rs, unchanged.
// Required Notice: Copyright (c) 2026 VRonGitHub (https://github.com/VRonGitHub/RustCord)
// PolyForm Noncommercial License 1.0.0, see ../../LICENSE.
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{value::RawValue, Map, Value};
use std::fmt;

/// Keys of an object to keep; `nested` keys hold arrays of objects that
/// are filtered with their own `Keep`; `as_text` keys are kept as their
/// JSON text (a string), not as a `Value` tree.
pub struct Keep {
    keys: &'static [&'static str],
    nested: &'static [(&'static str, &'static Keep)],
    as_text: &'static [&'static str],
}

static GUILD: Keep = Keep {
    keys: &[
        "id", "name", "icon", "owner_id", "unavailable", "properties", "members", "presences", "voice_states",
        // Boost level / count and banner: top-level on user READY guilds
        // (the channel list header and Server Boosts page need them).
        "premium_subscription_count", "premium_tier", "banner", "features", "premium_progress_bar_enabled",
        // What the server spent Boosts on (Server Boosts page: "Spent").
        "premium_features",
        // The server's tag (server dropdown → Server Tag).
        "profile",
        // How many people are in it (Rencord's MemberCount).
        "member_count",
        // Active threads in this guild (the channel list shows the ones you joined).
        "threads",
    ],
    nested: &[("guild_scheduled_events", &EVENT)],
    // Nine tenths of READY: thousands of small objects, each a map of
    // keys as a `Value` (~4 KB a channel), only ever read into
    // `model::Guild`, which takes the text as it is (`list_or_text`).
    as_text: &["channels", "roles", "emojis", "stickers"],
};

/// A server's scheduled events (the Events row, Happening Now, the Events
/// popup), kept as Discord web keeps them from READY.
static EVENT: Keep = Keep {
    keys: &[
        "id", "guild_id", "channel_id", "creator_id", "creator", "name", "description", "scheduled_start_time",
        "scheduled_end_time", "status", "entity_type", "entity_metadata", "image",
    ],
    nested: &[],
    as_text: &[],
};

pub static READY: Keep = Keep {
    keys: &[
        "user", "private_channels", "users", "relationships", "read_state", "user_guild_settings", "user_settings",
        "user_settings_proto", "merged_members", "merged_presences", "presences", "sessions", "session_id",
        "resume_gateway_url", "auth_token",
        // The account's experiment variants (what the Nitro Home shows).
        "apex_experiments",
        // Your linked accounts (is Spotify among them?). They hold tokens:
        // the app takes them out before READY is kept for the next start.
        "connected_accounts",
    ],
    nested: &[("guilds", &GUILD)],
    as_text: &[],
};

pub fn parse(json: &str) -> Result<Value, serde_json::Error> {
    let mut de = serde_json::Deserializer::from_str(json);
    let v = (&READY).deserialize(&mut de)?;
    de.end()?;
    Ok(v)
}

impl<'de> DeserializeSeed<'de> for &'static Keep {
    type Value = Value;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(ObjectVisitor(self))
    }
}

struct ObjectVisitor(&'static Keep);

impl<'de> Visitor<'de> for ObjectVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an object")
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut out = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if let Some((_, sub)) = self.0.nested.iter().find(|(k, _)| *k == key) {
                out.insert(key, map.next_value_seed(ArrayOf(sub))?);
            } else if self.0.keys.contains(&key.as_str()) {
                out.insert(key, map.next_value::<Value>()?);
            } else if self.0.as_text.contains(&key.as_str()) {
                out.insert(key, map.next_value_seed(ListText)?);
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(Value::Object(out))
    }
}

/// A list kept as its JSON text: from Discord it comes as the list, from
/// a saved snapshot as the text already (one pass over it either way).
struct ListText;

impl<'de> DeserializeSeed<'de> for ListText {
    type Value = Value;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for ListText {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a list, or its JSON text")
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Value, E> {
        Ok(Value::String(text.to_owned()))
    }

    fn visit_string<E: serde::de::Error>(self, text: String) -> Result<Value, E> {
        Ok(Value::String(text))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut text = String::from("[");
        while let Some(item) = seq.next_element::<&'de RawValue>()? {
            if text.len() > 1 {
                text.push(',');
            }
            text.push_str(item.get());
        }
        text.push(']');
        Ok(Value::String(text))
    }
}

struct ArrayOf(&'static Keep);

impl<'de> DeserializeSeed<'de> for ArrayOf {
    type Value = Value;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(ArrayVisitor(self.0))
    }
}

struct ArrayVisitor(&'static Keep);

impl<'de> Visitor<'de> for ArrayVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an array of objects")
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut out = Vec::with_capacity(seq.size_hint().unwrap_or(0));
        while let Some(v) = seq.next_element_seed(self.0)? {
            out.push(v);
        }
        Ok(Value::Array(out))
    }
}
