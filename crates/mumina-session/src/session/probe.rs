//! Opens the upload test of this connection.

use mumina_net::{ProbeReplyReader, ProbeWriter, open_probe};

use super::ClientSession;
use crate::ClientError;

impl ClientSession {
    /// Ask the server to measure our upload. The answer comes through the reader.
    pub async fn open_upload_probe(
        &self,
        probe_id: u32,
    ) -> Result<(ProbeWriter, ProbeReplyReader), ClientError> {
        Ok(open_probe(&self.conn, probe_id).await?)
    }
}
