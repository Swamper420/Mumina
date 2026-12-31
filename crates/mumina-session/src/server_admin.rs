//! Running the server from a client, for SuperUsers (`StreamKind::ServerAdmin`). Every request
//! has a stream of its own.

use std::time::Duration;

use mumina_net::{read_cbor_frame, write_cbor_frame};
use mumina_protocol::{AdminReply, AdminRequest, StreamKind};

use crate::ClientError;
use crate::session::ClientSession;

/// Requests that go through the whole database or many files.
const LONG_TIMEOUT: Duration = Duration::from_mins(10);
const TIMEOUT: Duration = Duration::from_secs(30);

fn timeout(request: &AdminRequest) -> Duration {
    match request {
        AdminRequest::CreateBackup
        | AdminRequest::InstallGame { .. }
        | AdminRequest::Unlisted
        | AdminRequest::DeleteUnlisted { .. }
        | AdminRequest::Statistics { .. } => LONG_TIMEOUT,
        _ => TIMEOUT,
    }
}

impl ClientSession {
    /// Ask the server for something only SuperUsers may do. A refusal is a
    /// [`ClientError::Server`], so the answer is never [`AdminReply::Failed`].
    pub async fn admin_request(&self, request: AdminRequest) -> Result<AdminReply, ClientError> {
        self.admin_exchange(request, &[]).await
    }

    /// Add the game in `file` to the server's arcade, or update it.
    pub async fn install_game(&self, file: Vec<u8>) -> Result<AdminReply, ClientError> {
        let bytes = file.len() as u64;
        self.admin_exchange(AdminRequest::InstallGame { bytes }, &file)
            .await
    }

    /// `file` follows the request on the stream.
    async fn admin_exchange(
        &self,
        request: AdminRequest,
        file: &[u8],
    ) -> Result<AdminReply, ClientError> {
        let wait = timeout(&request);
        let exchange = async {
            let (mut send, mut recv) = self.open_stream(StreamKind::ServerAdmin).await?;
            write_cbor_frame(&mut send, &request).await?;
            // A server that refuses doesn't read the file, but it does say why.
            let _ = send.write_all(file).await;
            Ok::<_, ClientError>(read_cbor_frame::<AdminReply>(&mut recv).await?)
        };
        match tokio::time::timeout(wait, exchange).await {
            Ok(Ok(Some(AdminReply::Failed { message }))) => Err(ClientError::Server(message)),
            Ok(Ok(Some(reply))) => Ok(reply),
            Ok(Err(error)) if self.is_closed() => Err(error),
            Ok(Ok(None) | Err(_)) => Err(ClientError::Server(
                "This server can't do that. It may need an update.".into(),
            )),
            Err(_) => Err(ClientError::Server("The server didn't answer.".into())),
        }
    }
}
