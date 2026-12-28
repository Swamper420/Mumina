use mumina_protocol::AttachmentMetaDto;
use std::path::Path;

/// In-memory downloaded media payload (used for inline previews and headless tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadedMedia {
    pub meta: AttachmentMetaDto,
    pub bytes: Vec<u8>,
}

#[must_use]
pub fn guess_mime_from_filename(filename: &str) -> String {
    let ext = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("heic") => "image/heic",
        Some("heif") => "image/heif",
        Some("avif") => "image/avif",
        Some("tif") | Some("tiff") => "image/tiff",
        Some("svg") => "image/svg+xml",
        Some("ico") => "image/x-icon",
        Some("jxl") => "image/jxl",
        Some("psd") => "image/vnd.adobe.photoshop",
        Some("txt") | Some("log") => "text/plain",
        Some("md") => "text/markdown",
        Some("json") => "application/json",
        Some("pdf") => "application/pdf",
        Some("zip") => "application/zip",
        Some("mp3") => "audio/mpeg",
        Some("ogg") | Some("oga") => "audio/ogg",
        Some("wav") => "audio/wav",
        Some("aac") => "audio/aac",
        Some("aif") | Some("aiff") => "audio/aiff",
        Some("wma") => "audio/x-ms-wma",
        Some("mid") | Some("midi") => "audio/midi",
        Some("amr") => "audio/amr",
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("ogv") => "video/ogg",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("avi") => "video/x-msvideo",
        Some("flv") => "video/x-flv",
        Some("ts") => "video/mp2t",
        Some("mpg") | Some("mpeg") => "video/mpeg",
        Some("wmv") => "video/x-ms-wmv",
        Some("asf") => "video/x-ms-asf",
        Some("3gp") => "video/3gpp",
        Some("3g2") => "video/3gpp2",
        Some("m2ts") | Some("mts") => "video/mp2t",
        Some("vob") => "video/x-ms-vob",
        Some("rm") | Some("rmvb") => "application/vnd.rn-realmedia",
        Some("mxf") => "application/mxf",
        Some("m4a") => "audio/mp4",
        Some("opus") => "audio/opus",
        Some("flac") => "audio/flac",
        _ => "application/octet-stream",
    }
    .to_string()
}
