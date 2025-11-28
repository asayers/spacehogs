use anyhow::Result;
use serde::{
    Deserialize, Deserializer,
    de::{EnumAccess, MapAccess, SeqAccess, Visitor},
};
use std::{collections::BTreeMap, sync::OnceLock};

pub static MIN_SIZE: OnceLock<usize> = OnceLock::new();

#[derive(Debug)]
pub enum Breakdown {
    Leaf(usize),
    Map(BTreeMap<String, usize>),
}

impl std::ops::Add<usize> for Breakdown {
    type Output = Breakdown;

    fn add(self, rhs: usize) -> Self::Output {
        match self {
            Breakdown::Leaf(x) => Breakdown::Leaf(x + rhs),
            Breakdown::Map(mut xs) => {
                let share = rhs / xs.len().max(1);
                xs.values_mut().for_each(|x| *x += share);
                Breakdown::Map(xs)
            }
        }
    }
}

impl<'de> Deserialize<'de> for Breakdown {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Breakdown;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "a valid RON file")
            }

            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(1))
            }
            fn visit_i8<E>(self, _: i8) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(1))
            }
            fn visit_i16<E>(self, _: i16) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(2))
            }
            fn visit_i32<E>(self, _: i32) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(4))
            }
            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(8))
            }
            fn visit_i128<E>(self, _: i128) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(16))
            }
            fn visit_u8<E>(self, _: u8) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(1))
            }
            fn visit_u16<E>(self, _: u16) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(2))
            }
            fn visit_u32<E>(self, _: u32) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(4))
            }
            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(8))
            }
            fn visit_u128<E>(self, _: u128) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(16))
            }
            fn visit_f32<E>(self, _: f32) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(4))
            }
            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(8))
            }
            fn visit_char<E>(self, _: char) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(4))
            }
            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(8 + v.len()))
            }
            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(8 + v.len()))
            }
            fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(8 + v.len()))
            }
            fn visit_bytes<E>(self, v: &[u8]) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(8 + v.len()))
            }
            fn visit_borrowed_bytes<E>(self, v: &'de [u8]) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(8 + v.len()))
            }
            fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(8 + v.len()))
            }
            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(1))
            }
            fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
            where
                D: Deserializer<'de>,
            {
                Ok(deserializer.deserialize_any(self)? + 1)
            }
            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(Breakdown::Leaf(0))
            }
            fn visit_newtype_struct<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
            where
                D: Deserializer<'de>,
            {
                deserializer.deserialize_any(self)
            }
            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut node = BTreeMap::default();
                let mut n = 0;
                let mut n_small = 0;
                let mut sum_small = 0;
                while let Some(x) = seq.next_element::<Breakdown>()? {
                    match x {
                        Breakdown::Leaf(x) => {
                            sum_small += x;
                            n_small += 1;
                        }
                        Breakdown::Map(xs) => {
                            for (k, v) in xs {
                                if v > *MIN_SIZE.get().unwrap() {
                                    node.insert(format!("[{n}].{k}"), v);
                                } else {
                                    sum_small += v;
                                    n_small += 1;
                                }
                            }
                        }
                    }
                    n += 1;
                }
                if n_small == 1 && node.is_empty() {
                    node.insert(format!("[0]"), sum_small);
                } else if n_small > 0 {
                    node.insert(format!("[..({n_small})]"), sum_small);
                }
                let len_field = 8;
                Ok(Breakdown::Map(node) + len_field)
            }
            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut node = BTreeMap::default();
                let mut n_small = 0;
                let mut sum_small = 0;
                while let Some((k, v)) = map.next_entry::<ron::Value, Breakdown>()? {
                    let ksize = ron_size(&k);
                    let k = match k {
                        ron::Value::String(s) => s,
                        _ => ron::to_string(&k).unwrap(),
                    };
                    match v {
                        Breakdown::Map(xs) => {
                            let s = ksize / xs.len().max(1);
                            for (k2, x) in xs {
                                let s = s + x;
                                if s > *MIN_SIZE.get().unwrap() {
                                    node.insert(format!("{k}.{k2}"), s);
                                } else {
                                    n_small += 1;
                                    sum_small += s;
                                }
                            }
                        }
                        Breakdown::Leaf(x) => {
                            let s = x + ksize;
                            if s > *MIN_SIZE.get().unwrap() {
                                node.insert(k, s);
                            } else {
                                n_small += 1;
                                sum_small += s;
                            }
                        }
                    }
                }
                if n_small > 0 {
                    node.insert(format!("{{..({n_small})}}"), sum_small);
                }
                let len_field = 8;
                Ok(Breakdown::Map(node) + len_field)
            }
            fn visit_enum<A>(self, _data: A) -> Result<Self::Value, A::Error>
            where
                A: EnumAccess<'de>,
            {
                // TODO
                Ok(Breakdown::Leaf(8))
            }
        }

        deserializer.deserialize_any(V)
    }
}

fn ron_size(x: &ron::Value) -> usize {
    match x {
        ron::Value::Bool(_) => 1,
        ron::Value::Char(_) => 4,
        ron::Value::Map(xs) => xs.iter().map(|(k, v)| ron_size(k) + ron_size(v)).sum(),
        ron::Value::Number(x) => match x {
            ron::Number::I8(_) => 1,
            ron::Number::I16(_) => 2,
            ron::Number::I32(_) => 4,
            ron::Number::I64(_) => 8,
            ron::Number::U8(_) => 1,
            ron::Number::U16(_) => 2,
            ron::Number::U32(_) => 4,
            ron::Number::U64(_) => 8,
            ron::Number::F32(_) => 4,
            ron::Number::F64(_) => 8,
            _ => 16,
        },
        ron::Value::Option(None) => 1,
        ron::Value::Option(Some(x)) => 1 + ron_size(x),
        ron::Value::String(xs) => 8 + xs.len(),
        ron::Value::Bytes(xs) => 8 + xs.len(),
        ron::Value::Seq(xs) => 8 + xs.iter().map(ron_size).sum::<usize>(),
        ron::Value::Unit => 0,
    }
}
