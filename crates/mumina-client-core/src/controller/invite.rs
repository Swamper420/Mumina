use super::{ClientController, lock_link};
use crate::ClientError;
use mumina_protocol::AccountRequest;
pub use mumina_session::invite::*;

impl ClientController {
    /// Manage our account, its devices, invites and (as an admin) everybody's accounts. Answers
    /// arrive as `ControllerEvent::Account`.
    pub async fn account_request(&self, request: AccountRequest) -> Result<(), ClientError> {
        let session = self.active_session().await;
        let session = session.ok_or(ClientError::NotConnected)?;
        session.account_request(request).await
    }

    /// A link to the current server that carries `secret`. `None` while not on a server.
    #[must_use]
    pub fn share_uri(&self, secret: InviteSecret) -> Option<String> {
        let link = lock_link(&self.server_link).clone()?;
        let link = InviteUri {
            secret: Some(secret),
            ..link
        };
        Some(link.to_uri())
    }
}
