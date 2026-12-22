use crate::{
    profile::Profile,
    storage::*,
    transfer::{self, Action, Progress},
};
use anyhow::Result;

#[tokio::test]
#[ignore = "requires an isolated Moto server on localhost:5000"]
async fn s3_round_trip() -> Result<()> {
    let profile = Profile {
        endpoint_url: "http://127.0.0.1:5000".into(),
        access_key: "local".into(),
        secret: "local".into(),
        ..Default::default()
    };
    let client = profile.client()?;
    let bucket = format!("rus3b-{}", chrono::Utc::now().timestamp_micros());
    client.create_bucket().bucket(&bucket).send().await?;
    assert!(buckets(&client, &profile).await?.contains(&bucket));
    use aws_sdk_s3::types::{BucketVersioningStatus, VersioningConfiguration};
    client
        .put_bucket_versioning()
        .bucket(&bucket)
        .versioning_configuration(
            VersioningConfiguration::builder()
                .status(BucketVersioningStatus::Enabled)
                .build(),
        )
        .send()
        .await?;
    let source = tempfile::tempdir()?;
    let output = tempfile::tempdir()?;
    let a = source.path().join("a space.txt");
    let b = source.path().join("b.bin");
    std::fs::write(&a, b"hello")?;
    std::fs::File::create(&b)?.set_len(transfer::CHUNK + 1)?;
    transfer::run(
        client.clone(),
        bucket.clone(),
        Action::Upload(vec![a, b], "folder/".into()),
        Progress::default(),
    )
    .await?;
    let mut location = Location {
        bucket: bucket.clone(),
        ..Default::default()
    };
    let root = list(&client, location.clone(), 10).await?;
    assert!(root.rows[0].folder);
    location.prefix = root.rows[0].key.clone();
    let first = list(&client, location.clone(), 1).await?;
    assert!(first.more.is_some());
    location.cursor = first.more;
    let next = list(&client, location.clone(), 1).await?;
    assert_eq!(next.rows[0].size, transfer::CHUNK as i64 + 1);
    let item = first.rows[0].clone();
    assert!(
        details(client.clone(), bucket.clone(), Some(item.clone()))
            .await?
            .fields
            .contains(&("Content type".into(), "text/plain".into()))
    );
    let put = share(
        client.clone(),
        profile.clone(),
        bucket.clone(),
        Item {
            key: "folder/not yet.txt".into(),
            ..Default::default()
        },
        Method::Put,
        604800,
        1,
    )
    .await?;
    assert!(put.contains("folder/not%20yet.txt"));
    assert!(put.contains("X-Amz-Expires=604800"));
    for method in [Method::Get, Method::Put, Method::Post] {
        let signed = share(
            client.clone(),
            profile.clone(),
            bucket.clone(),
            item.clone(),
            method,
            600,
            1,
        )
        .await?;
        assert!(signed.to_lowercase().contains("x-amz-signature"));
    }
    transfer::run(
        client.clone(),
        bucket.clone(),
        Action::Delete(vec![item]),
        Progress::default(),
    )
    .await?;
    location.cursor = None;
    location.versions = true;
    let history = list(&client, location, 100).await?;
    assert!(history.rows.iter().any(|r| r.deleted));
    let old = history
        .rows
        .iter()
        .find(|r| !r.deleted && r.key.ends_with(".txt"))
        .unwrap()
        .clone();
    assert!(old.version.is_some());
    let download = || Action::Download(vec![old.clone()], output.path().into());
    transfer::run(
        client.clone(),
        bucket.clone(),
        download(),
        Progress::default(),
    )
    .await?;
    assert_eq!(std::fs::read(output.path().join("a space.txt"))?, b"hello");
    assert!(
        transfer::run(
            client.clone(),
            bucket.clone(),
            download(),
            Progress::default()
        )
        .await
        .is_err()
    );
    transfer::run(
        client.clone(),
        bucket.clone(),
        Action::Delete(history.rows),
        Progress::default(),
    )
    .await?;
    client.delete_bucket().bucket(bucket).send().await?;
    Ok(())
}
