use crate::profile::Profile;
use anyhow::{Context, Result, ensure};
use aws_sdk_s3::{Client, presigning::PresigningConfig};
use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub key: String,
    pub folder: bool,
    pub size: i64,
    pub modified: String,
    pub version: Option<String>,
    pub deleted: bool,
    pub latest: bool,
}
#[derive(Clone, Default)]
pub struct Location {
    pub bucket: String,
    pub prefix: String,
    pub versions: bool,
    pub cursor: Option<(String, Option<String>)>,
}
pub struct Page {
    pub location: Location,
    pub rows: Vec<Item>,
    pub more: Option<(String, Option<String>)>,
}

pub async fn buckets(client: &Client, profile: &Profile) -> Result<Vec<String>> {
    if !profile.bucket.is_empty() {
        return Ok(vec![profile.bucket.clone()]);
    }
    let mut list = vec![];
    let mut token = None;
    loop {
        let response = client
            .list_buckets()
            .set_continuation_token(token)
            .send()
            .await?;
        list.extend(response.buckets().iter().filter_map(|b| b.name.clone()));
        token = response.continuation_token;
        if token.is_none() {
            break;
        }
    }
    list.sort();
    Ok(list)
}

pub async fn list(client: &Client, location: Location, limit: i32) -> Result<Page> {
    let mut rows = vec![];
    let (first, second) = location.cursor.clone().unzip();
    let folders;
    let more;
    if location.versions {
        let result = client
            .list_object_versions()
            .bucket(&location.bucket)
            .prefix(&location.prefix)
            .delimiter("/")
            .max_keys(limit)
            .set_key_marker(first)
            .set_version_id_marker(second.flatten())
            .send()
            .await?;
        more = result
            .next_key_marker
            .map(|key| (key, result.next_version_id_marker));
        folders = result.common_prefixes;
        for v in result.versions.unwrap_or_default() {
            rows.push(Item {
                key: v.key.context("Missing object key")?,
                version: Some(
                    v.version_id
                        .filter(|id| !id.is_empty())
                        .context("Missing version ID")?,
                ),
                latest: v.is_latest.unwrap_or(false),
                size: v.size.unwrap_or_default(),
                modified: format_date(v.last_modified),
                ..Default::default()
            });
        }
        for v in result.delete_markers.unwrap_or_default() {
            rows.push(Item {
                key: v.key.context("Missing marker key")?,
                version: Some(
                    v.version_id
                        .filter(|id| !id.is_empty())
                        .context("Missing version ID")?,
                ),
                latest: v.is_latest.unwrap_or(false),
                deleted: true,
                modified: format_date(v.last_modified),
                ..Default::default()
            });
        }
    } else {
        let result = client
            .list_objects_v2()
            .bucket(&location.bucket)
            .prefix(&location.prefix)
            .delimiter("/")
            .max_keys(limit)
            .set_continuation_token(first)
            .send()
            .await?;
        more = result.next_continuation_token.map(|key| (key, None));
        folders = result.common_prefixes;
        for v in result.contents.unwrap_or_default() {
            let key = v.key.context("Missing object key")?;
            if key == location.prefix && v.size == Some(0) {
                continue;
            }
            rows.push(Item {
                key,
                size: v.size.unwrap_or_default(),
                modified: format_date(v.last_modified),
                ..Default::default()
            });
        }
    }
    for folder in folders.unwrap_or_default() {
        rows.push(Item {
            key: folder.prefix.context("Missing prefix")?,
            folder: true,
            ..Default::default()
        });
    }
    rows.sort_by(|a, b| {
        b.folder
            .cmp(&a.folder)
            .then(a.key.cmp(&b.key))
            .then(b.modified.cmp(&a.modified))
    });
    Ok(Page {
        location,
        rows,
        more,
    })
}

fn format_date(time: Option<aws_sdk_s3::primitives::DateTime>) -> String {
    time.map(|t| t.to_string()).unwrap_or_default()
}

pub fn size(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["B", "KiB", "MiB", "GiB", "TiB"] {
        if value < 1024. || unit == "TiB" {
            return if unit == "B" {
                format!("{bytes} B")
            } else {
                format!("{value:.1} {unit}")
            };
        }
        value /= 1024.;
    }
    unreachable!()
}
pub struct Details {
    pub title: &'static str,
    pub name: String,
    pub fields: Vec<(String, String)>,
    pub metadata: Vec<(String, String)>,
}

impl Details {
    pub fn copy_text(&self) -> String {
        let mut text = self.name.clone();
        for (key, value) in self.fields.iter().chain(&self.metadata) {
            text.push_str(&format!("\n{key}: {value}"));
        }
        text
    }
}

pub async fn details(client: Client, bucket: String, item: Option<Item>) -> Result<Details> {
    if let Some(item) = item {
        let h = client
            .head_object()
            .checksum_mode(aws_sdk_s3::types::ChecksumMode::Enabled)
            .bucket(bucket)
            .key(&item.key)
            .set_version_id(item.version)
            .send()
            .await?;
        let bytes = h.content_length().unwrap_or_default().max(0) as u64;
        let size = if bytes < 1024 {
            format!("{bytes} bytes")
        } else {
            format!("{}  ({bytes} bytes)", size(bytes))
        };
        let modified = h
            .last_modified()
            .map(|t| t.to_string())
            .unwrap_or(item.modified);
        let date = chrono::DateTime::parse_from_rfc3339(&modified)
            .map(|t| t.to_utc().format("%d %b %Y   %H:%M:%S%.f UTC").to_string())
            .unwrap_or(modified);
        let mut fields = vec![
            ("Size".into(), size),
            ("Modified".into(), date),
            (
                "Content type".into(),
                h.content_type().unwrap_or("—").into(),
            ),
            (
                "Storage class".into(),
                h.storage_class()
                    .map(|s| s.as_str())
                    .unwrap_or("STANDARD")
                    .into(),
            ),
            ("ETag".into(), h.e_tag().unwrap_or("—").into()),
            ("Version ID".into(), h.version_id().unwrap_or("—").into()),
        ];
        for (name, value) in [
            ("SHA256", h.checksum_sha256()),
            ("SHA1", h.checksum_sha1()),
            ("CRC32", h.checksum_crc32()),
            ("CRC32C", h.checksum_crc32_c()),
            ("CRC64NVME", h.checksum_crc64_nvme()),
        ] {
            if let Some(value) = value {
                fields.push((name.into(), value.into()));
            }
        }
        let mut metadata: Vec<_> = h.metadata.unwrap_or_default().into_iter().collect();
        metadata.sort();
        Ok(Details {
            title: "Object details",
            name: item.key,
            fields,
            metadata,
        })
    } else {
        let region = client.get_bucket_location().bucket(&bucket).send().await?;
        let versioning = client
            .get_bucket_versioning()
            .bucket(&bucket)
            .send()
            .await?;
        Ok(Details {
            title: "Bucket details",
            name: bucket,
            fields: vec![
                (
                    "Region".into(),
                    region
                        .location_constraint()
                        .map(|r| r.as_str())
                        .unwrap_or("us-east-1")
                        .into(),
                ),
                (
                    "Versioning".into(),
                    versioning
                        .status()
                        .map(|s| s.as_str())
                        .unwrap_or("Off")
                        .into(),
                ),
            ],
            metadata: vec![],
        })
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Method {
    #[default]
    Get,
    Put,
    Post,
}
pub async fn share(
    client: Client,
    profile: Profile,
    bucket: String,
    item: Item,
    method: Method,
    seconds: u64,
    max_mb: u64,
) -> Result<String> {
    let config = PresigningConfig::expires_in(Duration::from_secs(seconds))?;
    match method {
        Method::Get => Ok(client
            .get_object()
            .bucket(bucket)
            .key(item.key)
            .set_version_id(item.version)
            .presigned(config)
            .await?
            .uri()
            .into()),
        Method::Put => Ok(client
            .put_object()
            .bucket(bucket)
            .key(item.key)
            .presigned(config)
            .await?
            .uri()
            .into()),
        Method::Post => post_form(&profile, &bucket, &item.key, seconds, max_mb),
    }
}

fn post_form(
    profile: &Profile,
    bucket: &str,
    key: &str,
    seconds: u64,
    max_mb: u64,
) -> Result<String> {
    use aws_sigv4::sign::v4::{calculate_signature, generate_signing_key};
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde_json::json;
    let now = chrono::Utc::now();
    let date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let credential = format!(
        "{}/{}/{}/s3/aws4_request",
        profile.access_key,
        now.format("%Y%m%d"),
        profile.region
    );
    ensure!(
        !key.contains("${filename}"),
        "This key contains a form variable."
    );
    let mut fields = json!({"key":key,"x-amz-algorithm":"AWS4-HMAC-SHA256","x-amz-credential":credential,"x-amz-date":date});
    let mut conditions = vec![
        json!({"bucket":bucket}),
        json!(["content-length-range", 0, max_mb * 1024 * 1024]),
    ];
    for (k, v) in fields.as_object().unwrap() {
        conditions.push(json!({(k):v}));
    }
    let expiration = (now + chrono::Duration::seconds(seconds as i64))
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let policy = STANDARD.encode(serde_json::to_vec(
        &json!({"expiration":expiration,"conditions":conditions}),
    )?);
    let signing_key = generate_signing_key(&profile.secret, now.into(), &profile.region, "s3");
    fields["x-amz-signature"] = json!(calculate_signature(signing_key, policy.as_bytes()));
    fields["policy"] = json!(policy);
    let endpoint = if profile.endpoint_url.is_empty() {
        format!("https://s3.{}.amazonaws.com", profile.region)
    } else {
        profile.endpoint_url.clone()
    };
    Ok(serde_json::to_string_pretty(
        &json!({"url":format!("{}/{bucket}",endpoint.trim_end_matches('/')),"fields":fields}),
    )?)
}

#[test]
fn signed_post_constrains_key_and_size() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let profile = Profile {
        access_key: "local".into(),
        secret: "private".into(),
        ..Default::default()
    };
    let form = post_form(&profile, "bucket", "dir/sample", 120, 2).unwrap();
    assert!(!form.contains("private"));
    let json: serde_json::Value = serde_json::from_str(&form).unwrap();
    let bytes = STANDARD
        .decode(json["fields"]["policy"].as_str().unwrap())
        .unwrap();
    let policy: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let conditions = policy["conditions"].as_array().unwrap();
    assert!(conditions.contains(&serde_json::json!({"key":"dir/sample"})));
    assert!(conditions.contains(&serde_json::json!(["content-length-range", 0, 2097152])));
}
