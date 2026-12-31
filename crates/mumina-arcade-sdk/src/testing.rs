//! Stands in for Mumina in tests on the desktop: saves what a game saves, and collects what it
//! sends. Every test thread has its own.

use std::cell::RefCell;
use std::collections::BTreeMap;

pub use mumina_arcade::abi::{ClientCall, ServerCall};
use mumina_arcade::abi::{MAX_KEYS, Reply};

use crate::To;

#[derive(Default)]
struct Fake {
    saved: BTreeMap<String, Vec<u8>>,
    server: Vec<ServerCall>,
    client: Vec<ClientCall>,
}

thread_local! {
    static FAKE: RefCell<Fake> = RefCell::default();
}

/// Everything the server half did since the last time, apart from saving and loading.
pub fn take_server_calls() -> Vec<ServerCall> {
    FAKE.with_borrow_mut(|fake| std::mem::take(&mut fake.server))
}

/// Everything the client half did since the last time, apart from saving and loading.
pub fn take_client_calls() -> Vec<ClientCall> {
    FAKE.with_borrow_mut(|fake| std::mem::take(&mut fake.client))
}

/// The messages the server half sent since the last time. Its other calls are dropped.
///
/// # Panics
/// One of them is not a `T`.
pub fn take_sent<T: serde::de::DeserializeOwned>() -> Vec<(To, T)> {
    take_server_calls()
        .into_iter()
        .filter_map(|call| match call {
            ServerCall::Send { to, data, .. } => {
                Some((to, crate::unpack(&data).expect("a message of this type")))
            }
            _ => None,
        })
        .collect()
}

/// Forget everything, saved values included.
pub fn reset() {
    FAKE.take();
}

pub(crate) fn call(bytes: &[u8]) -> Vec<u8> {
    let reply = FAKE.with_borrow_mut(|fake| {
        if let Some(call) = mumina_arcade::decode::<ServerCall>(bytes) {
            match call {
                ServerCall::Get { key } => fake.get(&key),
                ServerCall::Put { key, value } => fake.put(key, value.into_vec()),
                ServerCall::Delete { key } => fake.delete(&key),
                ServerCall::Keys { prefix, after } => fake.keys(&prefix, after.as_deref()),
                other => {
                    fake.server.push(other);
                    Reply::Done
                }
            }
        } else if let Some(call) = mumina_arcade::decode::<ClientCall>(bytes) {
            fake.client.push(call);
            Reply::Done
        } else {
            Reply::Error("unknown call".into())
        }
    });
    mumina_arcade::encode(&reply)
}

impl Fake {
    fn get(&self, key: &str) -> Reply {
        Reply::Value(self.saved.get(key).map(|v| v.clone().into()))
    }

    fn put(&mut self, key: String, value: Vec<u8>) -> Reply {
        self.saved.insert(key, value);
        Reply::Done
    }

    fn delete(&mut self, key: &str) -> Reply {
        self.saved.remove(key);
        Reply::Done
    }

    fn keys(&self, prefix: &str, after: Option<&str>) -> Reply {
        let keys = self.saved.keys();
        let keys = keys.filter(|k| k.starts_with(prefix) && after.is_none_or(|a| k.as_str() > a));
        Reply::Keys(keys.take(MAX_KEYS).cloned().collect())
    }
}

pub(crate) fn present(_rgba: &[u8], _width: u32, _height: u32) {}

pub(crate) fn audio(_stereo: &[f32]) -> u32 {
    0
}

#[cfg(test)]
mod tests {
    use crate::server;

    #[test]
    fn saved_values_come_back_and_messages_are_collected() {
        super::reset();
        for i in 0..1500 {
            server::save(&format!("n/{i:04}"), &i).unwrap();
        }
        assert_eq!(server::load::<i32>("n/0007"), Some(7));
        assert_eq!(server::keys("n/").len(), 1500, "more than one answer holds");
        server::delete("n/0007");
        assert_eq!(server::load::<i32>("n/0007"), None);
        server::send(crate::To::Everyone, &"hi");
        assert_eq!(
            super::take_sent::<String>(),
            [(crate::To::Everyone, "hi".into())]
        );
    }
}
