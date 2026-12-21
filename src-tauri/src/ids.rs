//! JavaScript numbers cannot hold every 64-bit image ID without losing
//! precision. IDs cross the IPC boundary as decimal strings and are parsed back
//! on the Rust side. Older numeric values are still accepted on input.

use serde::{Deserialize, Deserializer, Serializer};

#[derive(Deserialize)]
#[serde(untagged)]
enum IdValue {
    Text(String),
    Number(u64),
}

impl IdValue {
    fn into_u64<E: serde::de::Error>(self) -> Result<u64, E> {
        match self {
            IdValue::Text(text) => text.trim().parse::<u64>().map_err(E::custom),
            IdValue::Number(n) => Ok(n),
        }
    }
}

pub fn parse(value: &str) -> Result<u64, String> {
    value
        .trim()
        .parse::<u64>()
        .map_err(|_| format!("invalid image id: {value}"))
}

pub mod single {
    use super::*;

    pub fn serialize<S: Serializer>(value: &u64, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&value.to_string())
    }

    #[allow(dead_code)]
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
        IdValue::deserialize(deserializer)?.into_u64()
    }
}

pub mod vec {
    use super::*;
    use serde::ser::SerializeSeq;

    pub fn serialize<S: Serializer>(values: &Vec<u64>, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(values.len()))?;
        for value in values {
            seq.serialize_element(&value.to_string())?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u64>, D::Error> {
        let raw = Vec::<IdValue>::deserialize(deserializer)?;
        raw.into_iter().map(IdValue::into_u64).collect()
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct Holder {
        #[serde(with = "super::single")]
        id: u64,
        #[serde(default, with = "super::vec")]
        list: Vec<u64>,
    }

    #[test]
    fn ids_round_trip_as_strings() {
        let holder = Holder {
            id: 17186421639516502001,
            list: vec![1, 18446744073709551615],
        };
        let json = serde_json::to_string(&holder).unwrap();
        assert!(json.contains("\"17186421639516502001\""));
        let back: Holder = serde_json::from_str(&json).unwrap();
        assert_eq!(back, holder);
    }

    #[test]
    fn numeric_ids_are_still_accepted() {
        let back: Holder = serde_json::from_str(r#"{"id":42,"list":[7,8]}"#).unwrap();
        assert_eq!(back.id, 42);
        assert_eq!(back.list, vec![7, 8]);
    }
}
