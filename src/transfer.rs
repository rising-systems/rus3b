use crate::storage::Item;
use anyhow::{Context, Result, ensure};
use aws_sdk_s3::{
    Client,
    primitives::{ByteStream, Length},
    types::{CompletedMultipartUpload, CompletedPart},
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
};
use tokio::io::AsyncWriteExt;

#[derive(Clone, Default)]
pub struct Progress {
    pub cancel: Arc<AtomicBool>,
    pub bytes: Arc<AtomicU64>,
    pub completed: Arc<AtomicU64>,
}

impl Progress {
    fn check(&self) -> Result<()> {
        ensure!(!self.cancel.load(Relaxed), "Transfer cancelled");
        Ok(())
    }
}

pub enum Action {
    Upload(Vec<PathBuf>, String),
    Download(Vec<Item>, PathBuf),
    Delete(Vec<Item>),
}

pub async fn run(
    client: Client,
    bucket: String,
    action: Action,
    progress: Progress,
) -> Result<String> {
    let verb = match action {
        Action::Upload(paths, prefix) => {
            let mut keys = std::collections::HashSet::new();
            let mut files = vec![];
            for path in paths {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .context("Invalid file name")?;
                let key = format!("{prefix}{name}");
                ensure!(keys.insert(key.clone()), "Duplicate destination {key}");
                ensure!(path.is_file(), "Select files only");
                files.push((key, path));
            }
            for (key, path) in files {
                progress.check()?;
                upload(&client, &bucket, &key, &path, &progress)
                    .await
                    .with_context(|| format!("Uploading {key}"))?;
                progress.completed.fetch_add(1, Relaxed);
            }
            "Uploaded"
        }
        Action::Download(items, dir) => {
            for item in items {
                progress.check()?;
                download(&client, &bucket, &item, &dir, &progress)
                    .await
                    .with_context(|| format!("Downloading {}", item.key))?;
                progress.completed.fetch_add(1, Relaxed);
            }
            "Downloaded"
        }
        Action::Delete(items) => {
            for item in items {
                client
                    .delete_object()
                    .bucket(&bucket)
                    .key(&item.key)
                    .set_version_id(item.version)
                    .send()
                    .await
                    .with_context(|| format!("Deleting {}", item.key))?;
                progress.completed.fetch_add(1, Relaxed);
            }
            "Deleted"
        }
    };
    Ok(format!(
        "{verb} {} object(s)",
        progress.completed.load(Relaxed)
    ))
}

fn destination(dir: &Path, key: &str) -> Result<PathBuf> {
    let name = key.rsplit('/').next().unwrap_or("");
    ensure!(
        !matches!(name, "" | "." | "..") && !name.contains(['\\', '\0']),
        "Unsafe or empty file name"
    );
    #[cfg(windows)]
    ensure!(valid_windows_name(name), "Invalid Windows filename");
    Ok(dir.join(name))
}

#[cfg(any(windows, test))]
fn valid_windows_name(name: &str) -> bool {
    if name.ends_with([' ', '.'])
        || name.contains([':', '<', '>', '"', '|', '?', '*'])
        || name.chars().any(|c| c < ' ')
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "AUX" | "PRN" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return false;
    }
    !matches!(
        stem.strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT")),
        Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
    )
}

#[test]
fn windows_downloads_reject_devices_and_streams() {
    for name in [
        "C:other",
        "file:stream",
        "nul.txt",
        "COM1",
        "lpt².doc",
        "aux .txt",
        "name.",
        "name ",
    ] {
        assert!(!valid_windows_name(name), "{name}");
    }
    assert!(valid_windows_name("company report.zip"));
}

async fn download(
    client: &Client,
    bucket: &str,
    item: &Item,
    dir: &Path,
    progress: &Progress,
) -> Result<()> {
    let path = destination(dir, &item.key)?;
    ensure!(!path.try_exists()?, "{} already exists", path.display());
    let temp = tempfile::NamedTempFile::new_in(dir)?;
    let mut file = tokio::fs::File::from_std(temp.reopen()?);
    let response = client
        .get_object()
        .bucket(bucket)
        .key(&item.key)
        .set_version_id(item.version.clone())
        .send()
        .await?;
    let mut body = response.body;
    let mut received = 0;
    while let Some(chunk) = body.try_next().await? {
        progress.check()?;
        file.write_all(&chunk).await?;
        received += chunk.len() as i64;
        progress.bytes.fetch_add(chunk.len() as u64, Relaxed);
    }
    ensure!(
        response.content_length.is_none_or(|len| len == received),
        "Incomplete download"
    );
    file.flush().await?;
    drop(file);
    progress.check()?;
    temp.persist_noclobber(path)?;
    Ok(())
}

pub const CHUNK: u64 = 16 * 1024 * 1024;
async fn upload(
    client: &Client,
    bucket: &str,
    key: &str,
    path: &Path,
    progress: &Progress,
) -> Result<()> {
    let size = tokio::fs::metadata(path).await?.len();
    let mime = mime_guess::from_path(path)
        .first_or_octet_stream()
        .to_string();
    if size <= CHUNK {
        client
            .put_object()
            .bucket(bucket)
            .key(key)
            .content_type(mime)
            .body(ByteStream::from_path(path).await?)
            .send()
            .await?;
        progress.bytes.fetch_add(size, Relaxed);
        return Ok(());
    }
    let start = client
        .create_multipart_upload()
        .bucket(bucket)
        .key(key)
        .content_type(mime)
        .send()
        .await?;
    let id = start.upload_id.context("Missing upload ID")?;
    let result: Result<()> = async {
        let chunk = CHUNK.max(size.div_ceil(10000));
        let mut parts = vec![];
        for i in 0..size.div_ceil(chunk) {
            progress.check()?;
            let offset = i * chunk;
            let length = chunk.min(size - offset);
            let body = ByteStream::read_from()
                .path(path)
                .offset(offset)
                .length(Length::Exact(length))
                .build()
                .await?;
            let number = (i + 1) as i32;
            let part = client
                .upload_part()
                .bucket(bucket)
                .key(key)
                .upload_id(&id)
                .part_number(number)
                .body(body)
                .send()
                .await?;
            let mut completed = CompletedPart::builder()
                .part_number(number)
                .e_tag(part.e_tag.context("Missing part ETag")?);
            completed = completed.set_checksum_crc32(part.checksum_crc32);
            parts.push(completed.build());
            progress.bytes.fetch_add(length, Relaxed);
        }
        progress.check()?;
        client
            .complete_multipart_upload()
            .bucket(bucket)
            .key(key)
            .upload_id(&id)
            .multipart_upload(
                CompletedMultipartUpload::builder()
                    .set_parts(Some(parts))
                    .build(),
            )
            .send()
            .await?;
        Ok(())
    }
    .await;
    if let Err(error) = result {
        if client
            .abort_multipart_upload()
            .bucket(bucket)
            .key(key)
            .upload_id(&id)
            .send()
            .await
            .is_err()
        {
            return Err(error.context("Could not clean up incomplete multipart upload"));
        }
        return Err(error);
    }
    Ok(())
}

#[test]
fn downloads_are_confined_to_folder() {
    let dir = Path::new("/downloads");
    for key in ["folder/..", ".", "x/", "..\\bad"] {
        assert!(destination(dir, key).is_err());
    }
    assert_eq!(destination(dir, "../../ok").unwrap(), dir.join("ok"));
}
