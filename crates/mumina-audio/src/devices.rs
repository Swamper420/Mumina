//! Finding the sound device someone chose, again and again: after a restart, after the device was
//! unplugged, and when two devices have the same name.

use serde::{Deserialize, Deserializer, Serialize};

/// The device a user picked. The id tells identical devices apart. The name finds the device when
/// the id changed (a headset in another USB port), and is what messages call it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceChoice {
    pub id: String,
    pub name: String,
}

impl DeviceChoice {
    /// Before v9.2 only a name was saved. Before v9.0 that name was ALSA's own id on Linux.
    #[must_use]
    pub fn legacy(name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            id: name.clone(),
            name,
        }
    }

    #[must_use]
    pub fn is_legacy(&self) -> bool {
        self.id == self.name
    }
}

impl<'de> Deserialize<'de> for DeviceChoice {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Saved {
            Name(String),
            Choice { id: String, name: String },
        }
        Ok(match Saved::deserialize(deserializer)? {
            Saved::Name(name) => Self::legacy(name),
            Saved::Choice { id, name } => Self { id, name },
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    /// Stays the same across restarts, and differs between identical devices.
    pub id: String,
    /// The name to show, unique within its list.
    pub label: String,
    /// What the operating system calls it. Identical devices share this.
    pub name: String,
    pub is_default: bool,
}

impl AudioDeviceInfo {
    #[must_use]
    pub fn choice(&self) -> DeviceChoice {
        DeviceChoice {
            id: self.id.clone(),
            name: self.name.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceInventory {
    pub inputs: Vec<AudioDeviceInfo>,
    pub outputs: Vec<AudioDeviceInfo>,
}

/// How well an opened device fits the choice. Later is better.
#[cfg(feature = "devices")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DeviceMatch {
    /// The chosen device isn't there: the system default stands in.
    Fallback,
    /// Another id, but the name fits.
    SameName,
    /// The chosen device, or the system default when that was chosen.
    Exact,
}

#[cfg(feature = "devices")]
pub(crate) use host::{Direction, best_match, select_device, system_default};
#[cfg(feature = "devices")]
pub use host::{list_audio_devices, resolve_legacy_choice};

#[cfg(feature = "devices")]
mod host {
    use cpal::traits::{DeviceTrait, HostTrait};

    use super::{AudioDeviceInfo, AudioDeviceInventory, DeviceChoice, DeviceMatch};
    use crate::AudioError;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Direction {
        Input,
        Output,
    }

    /// One device as the audio system reports it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(super) struct Entry {
        pub id: String,
        /// The id without cpal's host prefix, as saved before v9.0 on Linux.
        pub backend_id: String,
        pub name: String,
        /// Further words about what the device is for.
        pub detail: String,
    }

    impl Entry {
        fn of(device: &cpal::Device) -> Option<Self> {
            let id = device.id().ok()?;
            let description = device.description().ok()?;
            let name = description.name().to_string();
            let detail = description
                .extended()
                .find(|line| *line != name)
                .unwrap_or_default()
                .to_string();
            Some(Self {
                id: stable_id(&id.to_string(), card_id),
                backend_id: id.id().to_string(),
                name,
                detail,
            })
        }
    }

    /// The id of an ALSA card by its number, such as `Headset_1`.
    fn card_id(number: &str) -> Option<String> {
        if !cfg!(target_os = "linux") {
            return None;
        }
        let id = std::fs::read_to_string(format!("/proc/asound/card{number}/id")).ok()?;
        Some(id.trim().to_string()).filter(|id| !id.is_empty())
    }

    /// ALSA numbers the cards in the order they turned up, so `hw:CARD=1` can be another device
    /// after a restart. The card's id is used instead.
    pub(super) fn stable_id(id: &str, card_id: impl Fn(&str) -> Option<String>) -> String {
        let Some((before, card)) = id.split_once("CARD=") else {
            return id.to_string();
        };
        let (number, rest) = card.split_at(card.find(',').unwrap_or(card.len()));
        if !id.starts_with("alsa:")
            || number.is_empty()
            || !number.bytes().all(|b| b.is_ascii_digit())
        {
            return id.to_string();
        }
        match card_id(number) {
            Some(name) => format!("{before}CARD={name}{rest}"),
            None => id.to_string(),
        }
    }

    /// Where `choice` is among `entries`, and how well it fits.
    pub(super) fn find(entries: &[Entry], choice: &DeviceChoice) -> Option<(usize, DeviceMatch)> {
        let position = |f: &dyn Fn(&Entry) -> bool| entries.iter().position(f);
        if let Some(i) = position(&|e| e.id == choice.id) {
            return Some((i, DeviceMatch::Exact));
        }
        let by_name = || position(&|e| e.name == choice.name);
        if choice.is_legacy() {
            return position(&|e| e.backend_id == choice.id)
                .or_else(by_name)
                .map(|i| (i, DeviceMatch::Exact));
        }
        by_name().map(|i| (i, DeviceMatch::SameName))
    }

    /// ALSA names several ways to open one sound card, and conversions that aren't devices. The
    /// ones a voice chat has no use for only bury the rest.
    fn is_alsa_clutter(entry: &Entry, all: &[Entry]) -> bool {
        const CLUTTER: [&str; 17] = [
            "null",
            "front",
            "rear",
            "center_lfe",
            "side",
            "hw",
            "dmix",
            "dsnoop",
            "usbstream",
            "samplerate",
            "speexrate",
            "lavrate",
            "speex",
            "upmix",
            "vdownmix",
            "oss",
            "jack",
        ];
        let Some(pcm) = entry.id.strip_prefix("alsa:") else {
            return false;
        };
        let kind = |pcm: &str| pcm.split(':').next().unwrap_or_default().to_string();
        let kind_of = kind(pcm);
        // `plughw` is for the devices of a card that have no better entry.
        kind_of.starts_with("surround")
            || CLUTTER.contains(&kind_of.as_str())
            || (kind_of == "plughw"
                && all.iter().any(|other| {
                    let other_kind = kind(other.id.trim_start_matches("alsa:"));
                    other.name == entry.name && !["plughw", "hw"].contains(&other_kind.as_str())
                }))
    }

    /// The list to choose from: no clutter, and no two entries that look the same.
    pub(super) fn listing(entries: &[Entry], default_id: Option<&str>) -> Vec<AudioDeviceInfo> {
        let shown: Vec<&Entry> = entries
            .iter()
            .filter(|e| !is_alsa_clutter(e, entries))
            .collect();
        let mut list: Vec<AudioDeviceInfo> = Vec::with_capacity(shown.len());
        for entry in &shown {
            let twins = shown.iter().filter(|e| e.name == entry.name).count() > 1;
            let base = match entry.id.split_once("CARD=") {
                _ if !twins => entry.name.clone(),
                Some((_, card)) => {
                    let card = card.split(',').next().unwrap_or(card);
                    format!("{} [{card}]", entry.name)
                }
                None if !entry.detail.is_empty() => format!("{} [{}]", entry.name, entry.detail),
                None => entry.name.clone(),
            };
            let mut label = base.clone();
            let mut n = 2;
            while list.iter().any(|d| d.label == label) {
                label = format!("{base} ({n})");
                n += 1;
            }
            list.push(AudioDeviceInfo {
                id: entry.id.clone(),
                label,
                name: entry.name.clone(),
                is_default: default_id == Some(entry.id.as_str()),
            });
        }
        list
    }

    fn devices(direction: Direction) -> Vec<(Entry, cpal::Device)> {
        let host = cpal::default_host();
        let found: Vec<cpal::Device> = match direction {
            Direction::Input => host.input_devices().map(Iterator::collect),
            Direction::Output => host.output_devices().map(Iterator::collect),
        }
        .unwrap_or_default();
        found
            .into_iter()
            .filter_map(|d| Some((Entry::of(&d)?, d)))
            .collect()
    }

    /// The choice, unless Android decides: it routes audio itself, see [`list_audio_devices`]. A
    /// device saved by an older version would only cost the slow probe.
    fn effective(choice: Option<&DeviceChoice>) -> Option<&DeviceChoice> {
        choice.filter(|_| !cfg!(target_os = "android"))
    }

    pub(crate) fn system_default(direction: Direction) -> Result<cpal::Device, AudioError> {
        let host = cpal::default_host();
        match direction {
            Direction::Input => host.default_input_device(),
            Direction::Output => host.default_output_device(),
        }
        .ok_or_else(|| {
            AudioError::DeviceError(match direction {
                Direction::Input => "no audio input device available".to_string(),
                Direction::Output => "no audio output device available".to_string(),
            })
        })
    }

    /// The device to open for `choice`, or the system default when it isn't there.
    pub(crate) fn select_device(
        direction: Direction,
        choice: Option<&DeviceChoice>,
    ) -> Result<(cpal::Device, DeviceMatch), AudioError> {
        let Some(choice) = effective(choice) else {
            return Ok((system_default(direction)?, DeviceMatch::Exact));
        };
        let (entries, mut found): (Vec<_>, Vec<_>) = devices(direction).into_iter().unzip();
        match find(&entries, choice) {
            Some((i, fit)) => Ok((found.swap_remove(i), fit)),
            None => Ok((system_default(direction)?, DeviceMatch::Fallback)),
        }
    }

    /// How well the devices present now could fit `choice`, without opening one.
    pub(crate) fn best_match(direction: Direction, choice: &DeviceChoice) -> DeviceMatch {
        let entries: Vec<_> = devices(direction).into_iter().map(|(e, _)| e).collect();
        find(&entries, choice).map_or(DeviceMatch::Fallback, |(_, fit)| fit)
    }

    /// Turn a choice saved before v9.2 into one that identifies the device, if it is connected.
    /// A choice that is up to date needs nothing and gives `None`.
    #[must_use]
    pub fn resolve_legacy_choice(is_input: bool, saved: &DeviceChoice) -> Option<DeviceChoice> {
        let saved = effective(Some(saved)).filter(|c| c.is_legacy())?;
        let direction = if is_input {
            Direction::Input
        } else {
            Direction::Output
        };
        let entries: Vec<_> = devices(direction).into_iter().map(|(e, _)| e).collect();
        modernize(&entries, saved)
    }

    pub(super) fn modernize(entries: &[Entry], saved: &DeviceChoice) -> Option<DeviceChoice> {
        let found = &entries[find(entries, saved)?.0];
        let listed = listing(entries, None);
        // A way to open the card that is no longer listed becomes the card's listed entry.
        let device = listed
            .iter()
            .find(|d| d.id == found.id)
            .or_else(|| listed.iter().find(|d| d.name == found.name));
        Some(device.map_or_else(
            || DeviceChoice {
                id: found.id.clone(),
                name: found.name.clone(),
            },
            AudioDeviceInfo::choice,
        ))
    }

    /// Enumerate available audio input and output devices via `cpal`.
    /// Gracefully returns empty lists in headless environments without an audio daemon.
    ///
    /// Android lists nothing, so only "System Default" is offered: Android routes audio to the
    /// headset, Bluetooth or speaker itself. cpal's Oboe host names every built-in device after
    /// the phone model, so they could not be told apart, and it decides whether a device is an
    /// input or an output by asking `getMinBufferSize` over JNI for every sample rate, channel
    /// count and format of every device, which took seconds and held up Settings.
    #[must_use]
    pub fn list_audio_devices() -> AudioDeviceInventory {
        if cfg!(target_os = "android") {
            return AudioDeviceInventory::default();
        }
        let list = |direction| {
            let entries: Vec<_> = devices(direction).into_iter().map(|(e, _)| e).collect();
            let default = system_default(direction)
                .ok()
                .and_then(|d| Entry::of(&d))
                .map(|e| e.id);
            listing(&entries, default.as_deref())
        };
        AudioDeviceInventory {
            inputs: list(Direction::Input),
            outputs: list(Direction::Output),
        }
    }
}

#[cfg(all(test, feature = "devices"))]
mod tests {
    use super::host::{Entry, find, listing, modernize, stable_id};
    use super::*;

    fn entry(pcm: &str, name: &str, detail: &str) -> Entry {
        let cards = |n: &str| match n {
            "0" => Some("PCH".to_string()),
            "1" => Some("Headset".to_string()),
            "2" => Some("Headset_1".to_string()),
            _ => None,
        };
        Entry {
            id: stable_id(&format!("alsa:{pcm}"), cards),
            backend_id: pcm.to_string(),
            name: name.to_string(),
            detail: detail.to_string(),
        }
    }

    /// A computer with built-in sound and two identical headsets.
    fn linux() -> Vec<Entry> {
        vec![
            entry("null", "Discard all samples", ""),
            entry("pipewire", "PipeWire Sound Server", ""),
            entry("default", "Default ALSA Output", ""),
            entry("sysdefault:CARD=PCH", "HDA, ALC257", "Default Audio Device"),
            entry("front:CARD=PCH,DEV=0", "HDA, ALC257", "Front output"),
            entry("surround51:CARD=PCH,DEV=0", "HDA, ALC257", "5.1 Surround"),
            entry("sysdefault:CARD=Headset", "USB Headset, USB Audio", ""),
            entry("sysdefault:CARD=Headset_1", "USB Headset, USB Audio", ""),
            entry("hw:CARD=1,DEV=0", "USB Headset, USB Audio", "Direct"),
            entry("plughw:CARD=2,DEV=0", "USB Headset, USB Audio", "Conv"),
            entry("plughw:CARD=0,DEV=2", "HDA, ALC257 Alt", "Conv"),
        ]
    }

    fn windows() -> Vec<Entry> {
        [("{a}", "Headset"), ("{b}", "Headset"), ("{c}", "Speakers")]
            .map(|(id, name)| Entry {
                id: format!("wasapi:{id}"),
                backend_id: id.to_string(),
                name: name.to_string(),
                detail: String::new(),
            })
            .to_vec()
    }

    #[test]
    fn identical_devices_can_be_told_apart() {
        let list = listing(&linux(), Some("alsa:default"));
        let labels: Vec<_> = list.iter().map(|d| d.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "PipeWire Sound Server",
                "Default ALSA Output",
                "HDA, ALC257",
                "USB Headset, USB Audio [Headset]",
                "USB Headset, USB Audio [Headset_1]",
                "HDA, ALC257 Alt",
            ]
        );
        assert_eq!(list.iter().filter(|d| d.is_default).count(), 1);
        for (list, entries) in [(&list, linux()), (&listing(&windows(), None), windows())] {
            for device in list {
                let (i, fit) = find(&entries, &device.choice()).unwrap();
                assert_eq!((&entries[i].id, fit), (&device.id, DeviceMatch::Exact));
            }
        }
        assert_eq!(listing(&windows(), None)[1].label, "Headset (2)");
    }

    #[test]
    fn a_card_number_that_can_change_is_never_the_id() {
        let id = |id: &str| stable_id(id, |n| (n == "1").then(|| "Headset".to_string()));
        assert_eq!(id("alsa:hw:CARD=1,DEV=0"), "alsa:hw:CARD=Headset,DEV=0");
        assert_eq!(id("alsa:sysdefault:CARD=1"), "alsa:sysdefault:CARD=Headset");
        for unchanged in ["alsa:hw:CARD=7,DEV=0", "alsa:default", "wasapi:{CARD=1}"] {
            assert_eq!(id(unchanged), unchanged);
        }
    }

    #[test]
    fn a_device_with_a_new_id_is_found_by_name_and_a_missing_one_not_at_all() {
        let moved = DeviceChoice {
            id: "wasapi:{old}".into(),
            name: "Speakers".into(),
        };
        assert_eq!(find(&windows(), &moved), Some((2, DeviceMatch::SameName)));
        let gone = DeviceChoice {
            id: "wasapi:{gone}".into(),
            name: "Unplugged".into(),
        };
        assert_eq!(find(&windows(), &gone), None);
    }

    #[test]
    fn choices_from_older_versions_find_their_device() {
        let new = |old: &str| modernize(&linux(), &DeviceChoice::legacy(old)).map(|c| c.id);
        // v8 saved ALSA's id.
        assert_eq!(
            new("sysdefault:CARD=Headset_1").as_deref(),
            Some("alsa:sysdefault:CARD=Headset_1")
        );
        assert_eq!(
            new("front:CARD=PCH,DEV=0").as_deref(),
            Some("alsa:sysdefault:CARD=PCH")
        );
        // v9.0 saved the name.
        assert_eq!(
            new("HDA, ALC257").as_deref(),
            Some("alsa:sysdefault:CARD=PCH")
        );
        assert_eq!(new("Unplugged"), None);
    }

    #[test]
    fn a_saved_name_or_choice_can_be_read() {
        #[derive(Deserialize)]
        struct File {
            device: Option<DeviceChoice>,
        }
        let read = |json: &str| serde_json::from_str::<File>(json).unwrap().device;
        assert_eq!(
            read(r#"{"device":"Speakers"}"#),
            Some(DeviceChoice::legacy("Speakers"))
        );
        assert_eq!(read(r#"{"device":null}"#), None);
        let choice = windows()[2].clone();
        let choice = DeviceChoice {
            id: choice.id,
            name: choice.name,
        };
        let json = format!(
            r#"{{"device":{}}}"#,
            serde_json::to_string(&choice).unwrap()
        );
        assert_eq!(read(&json), Some(choice));
    }
}
