//! Chunked media upload and download methods on `ClientSession`.

use std::path::Path;
use std::time::Duration;

use mumina_net::{read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{
    AttachmentMetaDto, ChannelId, MAX_MEDIA_THUMBNAIL_BYTES, MediaDownloadRequest,
    MediaThumbnailResponse, StreamKind,
};

use super::ClientSession;
use crate::ClientError;
use crate::chat::{DownloadedMedia, guess_mime_from_filename};

impl ClientSession {
    pub async fn upload_media_bytes(
        &self,
        channel_id: ChannelId,
        filename: String,
        mime_type: String,
        data: Vec<u8>,
    ) -> Result<AttachmentMetaDto, ClientError> {
        self.upload_bytes_to(
            channel_id,
            filename,
            mime_type,
            data,
            crate::UploadDest::Chat,
        )
        .await
    }
    pub async fn upload_bytes_to(
        &self,
        channel_id: ChannelId,
        filename: String,
        mime_type: String,
        data: Vec<u8>,
        dest: crate::UploadDest,
    ) -> Result<AttachmentMetaDto, ClientError> {
        let outcome = crate::media_transfer::upload_bytes_chunked(
            self, channel_id, filename, mime_type, data, dest,
        )
        .await?;
        Ok(outcome.meta)
    }

    pub async fn upload_media_file(
        &self,
        channel_id: ChannelId,
        path: &Path,
        mime_type: Option<String>,
    ) -> Result<AttachmentMetaDto, ClientError> {
        let outcome = self
            .upload_media_file_with_progress(
                channel_id,
                path,
                mime_type,
                &crate::media_transfer::TransferObserver::default(),
            )
            .await?;
        Ok(outcome.meta)
    }

    pub async fn upload_media_file_with_progress(
        &self,
        channel_id: ChannelId,
        path: &Path,
        mime_type: Option<String>,
        observer: &crate::media_transfer::TransferObserver,
    ) -> Result<crate::media_transfer::UploadOutcome, ClientError> {
        self.upload_file_to(
            channel_id,
            path,
            mime_type,
            observer,
            crate::UploadDest::Chat,
        )
        .await
    }
    pub async fn upload_file_to(
        &self,
        channel_id: ChannelId,
        path: &Path,
        mime_type: Option<String>,
        observer: &crate::TransferObserver,
        dest: crate::UploadDest,
    ) -> Result<crate::media_transfer::UploadOutcome, ClientError> {
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("attachment.bin")
            .to_string();
        let resolved_mime = mime_type.unwrap_or_else(|| guess_mime_from_filename(&filename));
        crate::media_transfer::upload_file_chunked(
            self,
            channel_id,
            path,
            filename,
            resolved_mime,
            observer,
            dest,
        )
        .await
    }

    pub async fn download_video_thumbnail(
        &self,
        media_id: &str,
    ) -> Result<Option<Vec<u8>>, ClientError> {
        tokio::time::timeout(Duration::from_secs(35), async {
            let (mut send, mut recv) = self
                .conn
                .open_bi()
                .await
                .map_err(mumina_net::NetError::from)?;
            let _ = send.set_priority(mumina_net::STREAM_PRIORITY_BULK);
            write_stream_kind(&mut send, StreamKind::MediaThumbnail).await?;
            write_cbor_frame(
                &mut send,
                &MediaDownloadRequest {
                    media_id: media_id.to_owned(),
                },
            )
            .await?;
            let _ = send.finish();
            match read_cbor_frame(&mut recv).await? {
                Some(MediaThumbnailResponse::Jpeg) => recv
                    .read_to_end(MAX_MEDIA_THUMBNAIL_BYTES)
                    .await
                    .map(Some)
                    .map_err(|err| {
                        ClientError::MediaError(format!("video thumbnail read failed: {err}"))
                    }),
                Some(MediaThumbnailResponse::Unavailable) => Ok(None),
                None => Err(ClientError::ChannelClosed),
            }
        })
        .await
        .map_err(|_| ClientError::MediaError("video thumbnail request timed out".into()))?
    }

    pub async fn download_media_bytes(
        &self,
        media_id: &str,
    ) -> Result<DownloadedMedia, ClientError> {
        crate::media_transfer::download_bytes_chunked(
            &self.conn,
            media_id,
            self.max_upload_bytes().max(64 * 1024 * 1024),
        )
        .await
    }

    pub async fn download_media_to_path(
        &self,
        media_id: &str,
        dest_path: &Path,
    ) -> Result<AttachmentMetaDto, ClientError> {
        self.download_media_to_path_with_progress(
            media_id,
            dest_path,
            &crate::media_transfer::TransferObserver::default(),
        )
        .await
    }

    pub async fn download_media_to_path_with_progress(
        &self,
        media_id: &str,
        dest_path: &Path,
        observer: &crate::media_transfer::TransferObserver,
    ) -> Result<AttachmentMetaDto, ClientError> {
        let dir = dest_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let (meta, path) = self.download_media_staged(media_id, dir, observer).await?;
        let dest = dest_path.to_owned();
        tokio::task::spawn_blocking(move || path.persist(dest).map_err(|e| e.error))
            .await
            .map_err(|e| ClientError::MediaError(e.to_string()))??;
        Ok(meta)
    }

    /// The caller chooses how to publish the verified file, e.g. without replacing an existing download.
    pub async fn download_media_staged(
        &self,
        media_id: &str,
        dir: &Path,
        observer: &crate::media_transfer::TransferObserver,
    ) -> Result<(AttachmentMetaDto, tempfile::TempPath), ClientError> {
        crate::media_transfer::download_to_path_chunked(&self.conn, media_id, dir, observer).await
    }

    pub async fn open_remote_media_reader(
        &self,
        media_id: &str,
    ) -> Result<crate::media_transfer::RemoteReaderInit, ClientError> {
        crate::media_transfer::RemoteMediaReader::open(self.conn.clone(), media_id.to_string())
            .await
    }
}
