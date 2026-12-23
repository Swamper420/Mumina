//! Sound packs: one file with somebody's custom sounds, to share with others.
//!
//! A pack is a CBOR map with Ogg Opus clips named after the cue they are for. Packs come from
//! strangers: everything in one is limited and checked before it is used, names of cues this
//! version doesn't know are ignored, and nothing in it ever becomes a file name.
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mumina_audio::{PackClip, SoundClip, SoundCue, cues::MAX_SOUND_BYTES};
use serde::de::{self, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::ClientError;
use crate::settings::write_user_private;

/// File name extension of sound packs.
pub const SOUND_PACK_EXTENSION: &str = "muminasounds";
/// The largest pack that is read or written.
pub const MAX_SOUND_PACK_BYTES: u64 = 16 * 1024 * 1024;
/// More than there are cues and takes, with room for newer versions.
pub const MAX_PACK_SOUNDS: usize = 256;
/// Longest pack name and author, in characters.
pub const MAX_PACK_TEXT: usize = 40;
/// Packs kept in the pack folder.
pub const MAX_INSTALLED_PACKS: usize = 32;

const FORMAT: &str = "mumina-sounds";
const VERSION: u32 = 1;

/// A pack that was read and checked.
#[derive(Debug, Clone)]
pub struct SoundPack {
    pub name: String,
    /// Who made it, if they said.
    pub author: String,
    /// The usable sounds.
    pub clips: Vec<PackClip>,
    /// Sounds left out: broken, too long, or for something this version doesn't have.
    pub skipped: usize,
    /// The file as it came, so installing it loses nothing.
    file: Arc<[u8]>,
}

/// A pack in the pack folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPack {
    pub id: String,
    pub name: String,
    pub author: String,
    pub sounds: usize,
}

#[derive(Serialize, Deserialize)]
struct FileHead {
    format: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    name: String,
    #[serde(default)]
    author: String,
    #[serde(deserialize_with = "bounded_sounds")]
    sounds: Vec<Sound>,
}

#[derive(Serialize, Deserialize)]
struct Sound {
    /// `SoundCue::file_stem`.
    cue: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    take: Option<u8>,
    opus: Clip,
}

/// A CBOR byte string of at most [`MAX_SOUND_BYTES`]; a longer one reads as empty, so that one
/// bad sound doesn't spoil the pack.
struct Clip(Vec<u8>);

impl Serialize for Clip {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bytes(&self.0)
    }
}

impl<'de> Deserialize<'de> for Clip {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Bytes;
        impl Visitor<'_> for Bytes {
            type Value = Clip;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a byte string")
            }
            fn visit_byte_buf<E: de::Error>(self, v: Vec<u8>) -> Result<Clip, E> {
                Ok(Clip(if v.len() > MAX_SOUND_BYTES {
                    Vec::new()
                } else {
                    v
                }))
            }
        }
        d.deserialize_byte_buf(Bytes)
    }
}

fn bounded_sounds<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Sound>, D::Error> {
    struct Sounds;
    impl<'de> Visitor<'de> for Sounds {
        type Value = Vec<Sound>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            write!(f, "at most {MAX_PACK_SOUNDS} sounds")
        }
        // Whatever length the file claims, room is only made for sounds that are there.
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut sounds = Vec::new();
            while let Some(sound) = seq.next_element()? {
                if sounds.len() == MAX_PACK_SOUNDS {
                    return Err(de::Error::custom("too many sounds"));
                }
                sounds.push(sound);
            }
            Ok(sounds)
        }
    }
    d.deserialize_seq(Sounds)
}

/// One line of at most [`MAX_PACK_TEXT`] printable characters.
#[must_use]
pub fn clean_pack_text(raw: &str) -> String {
    let printable = |c: &char| {
        // No invisible formatting either: it could make a name read as something else.
        !c.is_control()
            && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let line: String = raw
        .trim()
        .chars()
        .filter(printable)
        .take(MAX_PACK_TEXT)
        .collect();
    line.trim_end().to_string()
}

impl SoundPack {
    /// Put `clips` into a new pack.
    pub fn build(name: &str, author: &str, clips: Vec<PackClip>) -> Result<Self, ClientError> {
        let name = clean_pack_text(name);
        if name.is_empty() {
            return Err(ClientError::Sound("Give the sound pack a name.".into()));
        }
        if clips.is_empty() {
            return Err(ClientError::Sound(
                "There are no custom sounds to put into a pack yet.".into(),
            ));
        }
        let author = clean_pack_text(author);
        let file = File {
            format: FORMAT.into(),
            version: VERSION,
            name: name.clone(),
            author: author.clone(),
            sounds: clips
                .iter()
                .map(|c| Sound {
                    cue: c.cue.file_stem().into(),
                    take: c.take,
                    opus: Clip(c.ogg_opus.to_vec()),
                })
                .collect(),
        };
        let mut bytes = Vec::new();
        ciborium::into_writer(&file, &mut bytes)
            .map_err(|e| ClientError::Sound(format!("Couldn't write the sound pack: {e}")))?;
        if bytes.len() as u64 > MAX_SOUND_PACK_BYTES {
            return Err(ClientError::Sound(
                "The sounds are too large for one pack.".into(),
            ));
        }
        Ok(Self {
            name,
            author,
            clips,
            skipped: 0,
            file: bytes.into(),
        })
    }

    /// Read a pack and check that its sounds play. Decodes every one of them, so not on the UI
    /// or a Tokio thread.
    pub fn parse(bytes: &[u8]) -> Result<Self, ClientError> {
        Self::read(bytes, true)
    }

    fn read(bytes: &[u8], decode: bool) -> Result<Self, ClientError> {
        let bad = || ClientError::Sound("This is not a Mumina sound pack, or it is broken.".into());
        if bytes.len() as u64 > MAX_SOUND_PACK_BYTES {
            return Err(too_large());
        }
        let head: FileHead = ciborium::from_reader(bytes).map_err(|_| bad())?;
        if head.format != FORMAT {
            return Err(bad());
        }
        if head.version > VERSION {
            return Err(ClientError::Sound(
                "This sound pack needs a newer version of Mumina.".into(),
            ));
        }
        let file: File = ciborium::from_reader(bytes).map_err(|_| bad())?;
        let total = file.sounds.len();
        let mut clips: Vec<PackClip> = Vec::new();
        for sound in file.sounds {
            let Some(cue) = SoundCue::from_stem(&sound.cue) else {
                continue;
            };
            let fits = sound
                .take
                .is_none_or(|t| usize::from(t) < cue.variant_count());
            let twice = clips.iter().any(|c| c.cue == cue && c.take == sound.take);
            let plays = !sound.opus.0.is_empty()
                && (!decode || SoundClip::from_encoded(&sound.opus.0).is_ok());
            if fits && !twice && plays {
                clips.push(PackClip {
                    cue,
                    take: sound.take,
                    ogg_opus: sound.opus.0.into(),
                });
            }
        }
        if clips.is_empty() {
            return Err(ClientError::Sound(
                "There are no sounds in this pack that Mumina can play.".into(),
            ));
        }
        let mut name = clean_pack_text(&file.name);
        if name.is_empty() {
            name = "Unnamed sounds".into();
        }
        Ok(Self {
            name,
            author: clean_pack_text(&file.author),
            skipped: total - clips.len(),
            clips,
            file: bytes.into(),
        })
    }

    /// Read and check a pack file.
    pub fn open(path: &Path) -> Result<Self, ClientError> {
        Self::parse(&read_limited(path)?)
    }

    /// How many different cues it has a sound for.
    #[must_use]
    pub fn cues(&self) -> usize {
        let mut cues: Vec<usize> = self.clips.iter().map(|c| c.cue as usize).collect();
        cues.sort_unstable();
        cues.dedup();
        cues.len()
    }

    /// Write the pack to `path`, all of it or nothing.
    pub fn save(&self, path: &Path) -> Result<(), ClientError> {
        Ok(write_user_private(path, &self.file)?)
    }

    /// Name of the pack in the pack folder. The same file always gets the same one.
    #[must_use]
    pub fn id(&self) -> String {
        hex::encode(&Sha256::digest(&self.file)[..16])
    }
}

/// Whether `id` can be a [`SoundPack::id`], and so a safe file name.
#[must_use]
pub fn valid_pack_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn too_large() -> ClientError {
    ClientError::Sound("This sound pack is too large.".into())
}

fn read_limited(path: &Path) -> Result<Vec<u8>, ClientError> {
    let file = fs::File::open(path)?;
    if file.metadata()?.len() > MAX_SOUND_PACK_BYTES {
        return Err(too_large());
    }
    // It could still grow while it is read.
    let mut bytes = Vec::new();
    file.take(MAX_SOUND_PACK_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_SOUND_PACK_BYTES {
        return Err(too_large());
    }
    Ok(bytes)
}

/// The folder with the installed packs. Its methods read and write files.
#[derive(Debug, Clone)]
pub struct PackFolder(PathBuf);

impl PackFolder {
    #[must_use]
    pub fn new(sound_dir: &Path) -> Self {
        Self(sound_dir.join("packs"))
    }

    fn file(&self, id: &str) -> Option<PathBuf> {
        valid_pack_id(id).then(|| self.0.join(format!("{id}.{SOUND_PACK_EXTENSION}")))
    }

    /// Every readable pack, by name.
    #[must_use]
    pub fn list(&self) -> Vec<InstalledPack> {
        let Ok(entries) = fs::read_dir(&self.0) else {
            return Vec::new();
        };
        let mut packs: Vec<InstalledPack> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name();
                let id = name
                    .to_str()?
                    .strip_suffix(&format!(".{SOUND_PACK_EXTENSION}"))?;
                let pack = self.load(id)?;
                Some(InstalledPack {
                    id: id.to_string(),
                    sounds: pack.cues(),
                    name: pack.name,
                    author: pack.author,
                })
            })
            .take(MAX_INSTALLED_PACKS)
            .collect();
        packs.sort_by_key(|p| (p.name.to_lowercase(), p.id.clone()));
        packs
    }

    /// An installed pack. Its clips were checked when it was installed; one that broke since
    /// falls back to the bundled sound when it is played.
    #[must_use]
    pub fn load(&self, id: &str) -> Option<SoundPack> {
        SoundPack::read(&read_limited(&self.file(id)?).ok()?, false).ok()
    }

    /// Keep `pack` and return its id.
    pub fn install(&self, pack: &SoundPack) -> Result<String, ClientError> {
        let id = pack.id();
        let path = self.file(&id).ok_or(ClientError::MissingConfigDir)?;
        if !path.exists() {
            if self.list().len() >= MAX_INSTALLED_PACKS {
                return Err(ClientError::Sound(format!(
                    "There are already {MAX_INSTALLED_PACKS} sound packs. Remove one first."
                )));
            }
            fs::create_dir_all(&self.0)?;
            pack.save(&path)?;
        }
        Ok(id)
    }

    pub fn remove(&self, id: &str) -> Result<(), ClientError> {
        let Some(path) = self.file(id) else {
            return Ok(());
        };
        match fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ciborium::Value;

    fn clip(seconds: f32) -> Arc<[u8]> {
        let n = (seconds * 48_000.0) as usize;
        let tone: Vec<f32> = (0..n).map(|i| (i as f32 * 0.05).sin()).collect();
        SoundClip::from_mono(&tone)
            .unwrap()
            .encode()
            .unwrap()
            .into()
    }

    fn packed(cue: SoundCue, take: Option<u8>, ogg_opus: &Arc<[u8]>) -> PackClip {
        PackClip {
            cue,
            take,
            ogg_opus: Arc::clone(ogg_opus),
        }
    }

    fn text(s: &str) -> Value {
        Value::Text(s.into())
    }

    fn sound(cue: &str, opus: &[u8]) -> Value {
        Value::Map(vec![
            (text("cue"), text(cue)),
            (text("opus"), Value::Bytes(opus.to_vec())),
        ])
    }

    fn file(version: u32, sounds: Vec<Value>) -> Vec<u8> {
        let mut out = Vec::new();
        let map = Value::Map(vec![
            (text("format"), text(FORMAT)),
            (text("version"), Value::Integer(version.into())),
            (text("name"), text("Test")),
            (text("later"), text("a field from the future")),
            (text("sounds"), Value::Array(sounds)),
        ]);
        ciborium::into_writer(&map, &mut out).unwrap();
        out
    }

    fn error(bytes: &[u8]) -> String {
        SoundPack::parse(bytes).unwrap_err().to_string()
    }

    #[test]
    fn a_pack_survives_the_trip() {
        let opus = clip(0.4);
        let clips = vec![
            packed(SoundCue::PeerJoined, None, &opus),
            packed(SoundCue::Fail, Some(1), &opus),
        ];
        let pack = SoundPack::build("  Farm\nsounds ", "Aino", clips.clone()).unwrap();
        let back = SoundPack::parse(&pack.file).unwrap();
        assert_eq!(back.name, "Farmsounds");
        assert_eq!(back.author, "Aino");
        assert_eq!(back.clips, clips);
        assert_eq!((back.skipped, back.cues()), (0, 2));
        assert_eq!(back.id(), pack.id());
        assert!(valid_pack_id(&back.id()));

        assert!(SoundPack::build(" ", "", clips).is_err(), "needs a name");
        assert!(SoundPack::build("Empty", "", vec![]).is_err());
    }

    #[test]
    fn unknown_and_broken_sounds_are_left_out() {
        let opus = clip(0.3);
        let long: Vec<Value> = [
            sound("mute", &opus),
            sound("mute", &opus),
            sound("sound_of_the_future", &opus),
            sound("../../../.bashrc", &opus),
            sound("unmute", b"OggS garbage"),
            sound("deafen", &[]),
            sound("undeafen", &vec![0; MAX_SOUND_BYTES + 1]),
        ]
        .into();
        let pack = SoundPack::parse(&file(1, long)).unwrap();
        assert_eq!(pack.clips, [packed(SoundCue::Mute, None, &opus)]);
        assert_eq!(pack.skipped, 6);
        assert!(error(&file(1, vec![sound("nope", &opus)])).contains("no sounds"));
        assert!(error(&file(2, vec![sound("mute", &opus)])).contains("newer version"));
    }

    #[test]
    fn hostile_files_are_refused() {
        assert!(error(b"").contains("not a Mumina"));
        assert!(error(&[0xff; 64]).contains("not a Mumina"));
        assert!(error(b"PK\x03\x04 surprise").contains("not a Mumina"));
        assert!(error(&vec![0; MAX_SOUND_PACK_BYTES as usize + 1]).contains("too large"));
        let many = vec![sound("mute", b"x"); MAX_PACK_SOUNDS + 1];
        assert!(error(&file(1, many)).contains("broken"));

        // Claims of enormous lengths with nothing behind them.
        let good = file(1, vec![]);
        for claim in [0x9b_u8, 0x5b, 0x7b, 0xbb] {
            let mut bad = good[..good.len() - 1].to_vec();
            bad.push(claim);
            bad.extend([0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]);
            assert!(error(&bad).contains("broken"));
        }
        // Nested far deeper than anything real.
        let mut deep = good[..good.len() - 1].to_vec();
        deep.extend(vec![0x81; 100_000]);
        assert!(error(&deep).contains("broken"));

        // Any cut or flipped byte either reads or is refused, but never panics.
        let real = file(1, vec![sound("mute", &clip(0.1))]);
        for at in 0..real.len() {
            let _ = SoundPack::read(&real[..at], false);
            let mut bad = real.clone();
            bad[at] ^= 0x41;
            let _ = SoundPack::parse(&bad);
        }
    }

    #[test]
    fn names_are_one_clean_line() {
        assert_eq!(clean_pack_text(" a\u{202e}b\u{0}\tc "), "abc");
        assert_eq!(clean_pack_text(&"x".repeat(500)).len(), MAX_PACK_TEXT);
    }

    #[test]
    fn the_folder_keeps_packs_under_safe_names() {
        let dir = std::env::temp_dir().join(format!("mumina-packs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let folder = PackFolder::new(&dir);
        assert!(folder.list().is_empty());
        let opus = clip(0.2);
        let pack = |name: &str| {
            SoundPack::build(name, "", vec![packed(SoundCue::Mute, None, &opus)]).unwrap()
        };
        let evil = folder.install(&pack("../../evil")).unwrap();
        let id = folder.install(&pack("Better")).unwrap();
        assert_eq!(folder.install(&pack("Better")).unwrap(), id, "only once");
        let listed = folder.list();
        assert_eq!(listed.len(), 2);
        assert_eq!((listed[0].id.as_str(), listed[0].sounds), (&*evil, 1));
        assert_eq!(fs::read_dir(dir.join("packs")).unwrap().count(), 2);
        assert_eq!(folder.load(&id).unwrap().name, "Better");
        assert!(folder.load("../packs/x").is_none());
        folder.remove("../../evil").unwrap();
        folder.remove(&id).unwrap();
        folder.remove(&id).unwrap();
        assert_eq!(folder.list().len(), 1);
        let _ = fs::remove_dir_all(dir);
    }
}
