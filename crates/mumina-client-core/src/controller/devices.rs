//! Sound devices: which there are, and what to say when the chosen one is gone.

use mumina_audio::{AudioDeviceInventory, DeviceState, list_audio_devices};

use super::{ClientController, ControllerEvent, ControllerState};

/// What the user should know about their sound devices.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct DeviceMessages {
    /// Something can't be heard at all.
    pub error: Option<String>,
    /// Another device stands in for the chosen one.
    pub notice: Option<String>,
}

impl DeviceMessages {
    /// `chosen` are the names of the microphone and the speakers in the settings.
    fn new(states: (DeviceState, DeviceState), chosen: (Option<&str>, Option<&str>)) -> Self {
        let error = match states {
            (DeviceState::Missing, DeviceState::Missing) => {
                Some("The sound devices are gone. Voice continues when one is back.")
            }
            (DeviceState::Missing, _) => {
                Some("The microphone is gone. Nobody hears you until one is back.")
            }
            (_, DeviceState::Missing) => {
                Some("The speakers are gone. You hear nothing until some are back.")
            }
            _ => None,
        };
        let stand_in = |state, name: Option<&str>, what| {
            (state == DeviceState::Fallback).then(|| {
                let name = name.unwrap_or("The chosen device");
                format!("{name} is not available. Using the default {what} until it is.")
            })
        };
        let notices: Vec<String> = [
            stand_in(states.0, chosen.0, "microphone"),
            stand_in(states.1, chosen.1, "speakers"),
        ]
        .into_iter()
        .flatten()
        .collect();
        Self {
            error: error.map(str::to_string),
            notice: (!notices.is_empty()).then(|| notices.join("\n")),
        }
    }
}

impl ControllerState {
    pub(super) fn device_messages(&self) -> DeviceMessages {
        let Some(audio) = &self.voice.audio else {
            return DeviceMessages::default();
        };
        let settings = self.engine.settings();
        let name =
            |choice: &Option<mumina_audio::DeviceChoice>| choice.as_ref().map(|c| c.name.clone());
        let (input, output) = (name(&settings.input_device), name(&settings.output_device));
        let mut messages =
            DeviceMessages::new(audio.device_states(), (input.as_deref(), output.as_deref()));
        if let Some(error) = audio.startup_error() {
            messages.error = Some(error.to_owned());
        } else if audio.listen_only() {
            let reason = messages.error.as_deref().unwrap_or("Microphone available.");
            messages.error = Some(format!("{reason} Listen only. Unmute to speak."));
        }
        messages
    }

    /// Whether a device was lost, found or replaced since the last [`Self::device_change_told`].
    pub(super) fn device_changed(&self) -> bool {
        self.current_device_states() != self.voice.device_states
            || self
                .voice
                .audio
                .as_ref()
                .is_some_and(|a| a.startup_changed() || (a.listen_only() && !self.voice.self_muted))
    }

    pub(super) fn device_change_told(&mut self) {
        self.voice.device_states = self.current_device_states();
    }

    fn current_device_states(&self) -> (DeviceState, DeviceState) {
        self.voice
            .audio
            .as_ref()
            .map(mumina_audio::AudioEngine::device_states)
            .unwrap_or_default()
    }
}

impl ClientController {
    /// The audio devices found by the last [`Self::refresh_devices`] (or at startup).
    pub async fn devices(&self) -> AudioDeviceInventory {
        self.state.read().await.voice.devices.clone()
    }

    pub async fn refresh_devices(&self) -> AudioDeviceInventory {
        // Device enumeration talks to the OS audio stack and can take a while.
        let devices = tokio::task::spawn_blocking(list_audio_devices)
            .await
            .unwrap_or_default();
        let mut guard = self.state.write().await;
        guard.voice.devices = devices.clone();
        let snap = guard.build_snapshot().await;
        drop(guard);
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap)));
        devices
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DeviceState::{Chosen, Fallback, Missing};

    #[test]
    fn messages_say_what_is_missing_and_what_is_used_instead() {
        let new = |states| DeviceMessages::new(states, (Some("Headset"), None));
        assert_eq!(new((Chosen, Chosen)), DeviceMessages::default());
        let lost = new((Missing, Fallback));
        assert!(lost.error.unwrap().contains("microphone"));
        assert!(lost.notice.unwrap().contains("The chosen device"));
        let replaced = new((Fallback, Chosen));
        assert_eq!(replaced.error, None);
        assert!(replaced.notice.unwrap().starts_with("Headset is not"));
    }
}
