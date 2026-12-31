//! Running the server we are connected to, as one of its SuperUsers.

use mumina_protocol::{AdminReply, AdminRequest};

use super::ClientController;
use crate::ClientError;

impl ClientController {
    /// Ask the server for something only SuperUsers may do. A refusal is an error.
    pub async fn admin_request(&self, request: AdminRequest) -> Result<AdminReply, ClientError> {
        let session = self.active_session().await;
        let session = session.ok_or(ClientError::NotConnected)?;
        session.admin_request(request).await
    }

    /// Add a game to the server's arcade, or update it.
    pub async fn install_game(&self, file: Vec<u8>) -> Result<AdminReply, ClientError> {
        let session = self.active_session().await;
        let session = session.ok_or(ClientError::NotConnected)?;
        session.install_game(file).await
    }
}
