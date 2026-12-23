use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

struct Home {
    dir: PathBuf,
    ctrl: ClientController,
}

impl Home {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "mumina-sounds-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let ctrl = ClientController::open_in_dir(&dir).unwrap();
        Self { dir, ctrl }
    }

    async fn sound(&self, cue: SoundCue) -> SoundView {
        let view = self.ctrl.sounds().await;
        *view.sounds.iter().find(|s| s.cue == cue).unwrap()
    }

    /// Length of what plays now, in frames.
    fn plays(&self, cue: SoundCue) -> usize {
        self.ctrl.cue_router.bank().sound(cue, false).pcm.len() / 2
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn clip(seconds: f32) -> SoundClip {
    let n = (seconds * 48_000.0) as usize;
    let tone: Vec<f32> = (0..n).map(|i| (i as f32 * 0.05).sin()).collect();
    SoundClip::from_mono(&tone).unwrap()
}

fn frames(clip: &SoundClip) -> usize {
    clip.pcm().len() / 2
}

#[tokio::test]
async fn a_new_sound_is_used_at_once_and_after_a_restart() {
    let home = Home::new();
    let cue = SoundCue::PeerJoined;
    let bundled = home.plays(cue);
    assert_eq!(home.sound(cue).await.origin, SoundOrigin::Bundled);

    // Files put there by hand keep working, and make way for a recording.
    let sounds = home.dir.join("sounds");
    std::fs::create_dir_all(&sounds).unwrap();
    let old = sounds.join("peer_joined.wav");
    std::fs::write(&old, b"RIFF").unwrap();
    let mine = clip(1.5);
    home.ctrl.set_custom_sound(cue, mine.clone()).await.unwrap();
    assert!(!old.exists());
    assert_eq!(home.sound(cue).await.origin, SoundOrigin::Own);
    assert_eq!(home.plays(cue), frames(&mine));

    home.ctrl.set_sound_enabled(cue, false).await.unwrap();
    home.ctrl.set_sound_volume(cue, 5_000).await.unwrap();
    let again = ClientController::open_in_dir(&home.dir).unwrap();
    let view = again.sounds().await;
    let sound = view.sounds.iter().find(|s| s.cue == cue).unwrap();
    assert_eq!((sound.enabled, sound.volume_pct), (false, 200));
    assert_eq!(sound.origin, SoundOrigin::Own);

    home.ctrl.reset_sound(cue).await.unwrap();
    assert_eq!(home.plays(cue), bundled);
    let sound = home.sound(cue).await;
    assert_eq!(sound.origin, SoundOrigin::Bundled);
    assert!(!sound.enabled, "resetting the sound leaves its switch");
}

#[tokio::test]
async fn sounds_travel_to_a_friend_in_a_pack() {
    let maker = Home::new();
    let (hello, bye) = (clip(1.0), clip(2.0));
    let ctrl = &maker.ctrl;
    let nothing = ctrl.export_sounds("Mine".into(), String::new()).await;
    assert!(nothing.unwrap_err().to_string().contains("no custom"));
    ctrl.set_custom_sound(SoundCue::PeerJoined, hello.clone())
        .await
        .unwrap();
    ctrl.set_custom_sound(SoundCue::PeerLeft, bye.clone())
        .await
        .unwrap();
    let file = ctrl
        .export_sounds("../Farm: life".into(), "Aino".into())
        .await
        .unwrap();
    assert_eq!(file.parent().unwrap(), maker.dir.join("downloads"));
    assert!(file.to_str().unwrap().ends_with(".muminasounds"));
    let again = ctrl.export_sounds("../Farm: life".into(), "Aino".into());
    assert_ne!(again.await.unwrap(), file, "nothing is overwritten");

    let friend = Home::new();
    let ctrl = &friend.ctrl;
    let own = clip(0.5);
    ctrl.set_custom_sound(SoundCue::PeerLeft, own.clone())
        .await
        .unwrap();
    let pack = ctrl.open_sound_pack(file).await.unwrap();
    assert_eq!(
        (pack.name.as_str(), pack.author.as_str(), pack.cues()),
        ("../Farm: life", "Aino", 2)
    );
    // Added: my own sound stays.
    let saved = ctrl.install_sound_pack(pack.clone(), false).await.unwrap();
    assert_eq!(saved.moved_to, None);
    assert_eq!(friend.plays(SoundCue::PeerJoined), frames(&hello));
    assert_eq!(friend.plays(SoundCue::PeerLeft), frames(&own));
    assert_eq!(
        friend.sound(SoundCue::PeerJoined).await.origin,
        SoundOrigin::Pack
    );

    // Replaced: the pack everywhere, and my own sound waits in a pack.
    let saved = ctrl.install_sound_pack(pack.clone(), true).await.unwrap();
    assert_eq!(friend.plays(SoundCue::PeerLeft), frames(&bye));
    let packs = ctrl.sounds().await.packs;
    assert_eq!(packs.len(), 2);
    let mine = packs
        .iter()
        .find(|p| Some(&p.name) == saved.moved_to.as_ref());
    let mine = mine.unwrap().id.clone();
    ctrl.select_sound_pack(Some(mine.clone())).await.unwrap();
    assert_eq!(friend.plays(SoundCue::PeerLeft), frames(&own));

    // The choice outlives a restart, and a pack that is gone does no harm.
    let again = ClientController::open_in_dir(&friend.dir).unwrap();
    assert_eq!(again.sounds().await.active_pack, Some(mine.clone()));
    let origin = again.cue_router.bank().origin(SoundCue::PeerLeft);
    assert_eq!(origin, SoundOrigin::Pack);
    ctrl.remove_sound_pack(mine.clone()).await.unwrap();
    let view = ctrl.sounds().await;
    assert_eq!((view.packs.len(), view.active_pack), (1, None));
    assert_eq!(
        friend.sound(SoundCue::PeerLeft).await.origin,
        SoundOrigin::Bundled
    );
    assert!(ctrl.select_sound_pack(Some(mine)).await.is_err());
    assert!(ctrl.select_sound_pack(Some("../x".into())).await.is_err());
}

#[tokio::test]
async fn resetting_reaches_through_a_pack() {
    let home = Home::new();
    let ctrl = &home.ctrl;
    let bundled = home.plays(SoundCue::Mute);
    let long = clip(3.0);
    ctrl.set_custom_sound(SoundCue::Mute, long.clone())
        .await
        .unwrap();
    let file = ctrl
        .export_sounds("Long".into(), String::new())
        .await
        .unwrap();
    let pack = ctrl.open_sound_pack(file).await.unwrap();
    ctrl.install_sound_pack(pack.clone(), false).await.unwrap();

    ctrl.reset_sound(SoundCue::Mute).await.unwrap();
    assert_eq!(home.plays(SoundCue::Mute), bundled);
    // Choosing the pack again brings its sound back.
    ctrl.install_sound_pack(pack, false).await.unwrap();
    assert_eq!(home.plays(SoundCue::Mute), frames(&long));

    ctrl.set_sound_enabled(SoundCue::Unmute, false)
        .await
        .unwrap();
    ctrl.reset_all_sounds().await.unwrap();
    assert_eq!(home.plays(SoundCue::Mute), bundled);
    assert!(home.sound(SoundCue::Unmute).await.enabled);
    let view = ctrl.sounds().await;
    assert_eq!((view.packs.len(), view.active_pack), (1, None));
}

#[tokio::test]
async fn files_are_checked_before_they_become_sounds() {
    let home = Home::new();
    let write = |name: &str, bytes: &[u8]| {
        let path = home.dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let good = write("a.bin", &clip(1.0).encode().unwrap());
    let got = home.ctrl.import_sound(good.clone()).await.unwrap();
    assert!((0.9..1.1).contains(&got.seconds()));
    let long = write("b.opus", &[]);
    assert!(home.ctrl.import_sound(long).await.is_err());
    let text = write("c.mp3", b"certainly not music");
    let err = home.ctrl.import_sound(text).await.unwrap_err();
    assert!(err.to_string().contains("can't read audio"), "{err}");
    let missing = home.dir.join("nope");
    assert!(home.ctrl.import_sound(missing).await.is_err());
    // A sound is not a pack.
    assert!(home.ctrl.open_sound_pack(good).await.is_err());
}
