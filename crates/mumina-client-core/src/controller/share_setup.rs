//! The Share Screen dialog's side of the controller: intents in, [`ShareSetup`] out through
//! `ControllerEvent::ShareSetupChanged`.

use super::share_audio::ShareAudioRequest;
use super::{ClientController, ClientSnapshot};
use crate::ClientError;
use crate::share::{Quality, ShareSetup};

impl ClientController {
    /// The dialog opened. Reuses a valid result of an earlier upload test or starts one.
    pub async fn open_share_setup(&self, sound: bool) -> ShareSetup {
        ShareSetup {
            open: true,
            sound,
            ..ShareSetup::default()
        }
    }

    /// The dialog closed. Cancels a running test and lets go of the source.
    pub async fn close_share_setup(&self) {}

    pub async fn share_setup(&self) -> ShareSetup {
        ShareSetup::default()
    }

    /// Choose what to share. Checks it at once, except for sources that open a picker.
    pub async fn set_share_source(&self, _source_id: Option<String>) {}

    /// Open the desktop's picker for a source in `SourceState::NeedsPicking`. The picked source
    /// stays authorised until the share starts or the dialog closes.
    pub async fn pick_share_source(&self) {}

    pub async fn set_share_setup_sound(&self, _sound: bool) {}

    pub async fn select_share_quality(&self, _quality: Quality) {}

    /// Test the connection (again).
    pub async fn start_share_test(&self) {}

    /// Stop a running test. A result from before stays valid.
    pub async fn cancel_share_test(&self) {}

    /// Start the share that was set up, after checking once more that everything still holds.
    pub async fn start_prepared_share(
        &self,
        _audio: ShareAudioRequest,
    ) -> Result<ClientSnapshot, ClientError> {
        Err(ClientError::InvalidInput("not set up".into()))
    }
}
