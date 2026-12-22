use anyhow::{Context, Result, ensure};
use aws_sdk_s3::{
    Client, Config,
    config::{BehaviorVersion, Credentials, Region},
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub name: String,
    pub endpoint_url: String,
    pub region: String,
    pub access_key: String,
    pub bucket: String,
    #[serde(skip)]
    pub secret: String,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::new(),
            endpoint_url: String::new(),
            region: "us-east-1".into(),
            access_key: String::new(),
            bucket: String::new(),
            secret: String::new(),
        }
    }
}

impl Profile {
    pub fn client(&self) -> Result<Client> {
        ensure!(
            !self.access_key.is_empty() && !self.secret.is_empty(),
            "Enter both keys."
        );
        ensure!(
            !self.region.is_empty()
                && self
                    .region
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-'),
            "Enter a signing region."
        );
        ensure!(
            self.bucket.is_empty()
                || (self.bucket != "."
                    && self.bucket != ".."
                    && self
                        .bucket
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))),
            "Enter a bucket name without a path."
        );
        let timeouts = aws_sdk_s3::config::timeout::TimeoutConfig::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .read_timeout(std::time::Duration::from_secs(120))
            .build();
        let mut builder = Config::builder()
            .timeout_config(timeouts)
            .behavior_version(BehaviorVersion::latest())
            .credentials_provider(Credentials::new(
                &self.access_key,
                &self.secret,
                None,
                None,
                "rus3b",
            ))
            .region(Region::new(self.region.clone()))
            .force_path_style(true);
        if !self.endpoint_url.is_empty() {
            let url = url::Url::parse(&self.endpoint_url).context("Enter a full endpoint URL")?;
            ensure!(
                url.has_host()
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none()
                    && url.fragment().is_none()
                    && (url.scheme() == "https"
                        || (url.scheme() == "http"
                            && matches!(
                                url.host_str(),
                                Some("localhost" | "127.0.0.1" | "[::1]")
                            ))),
                "Use HTTPS or a local HTTP endpoint without credentials, query or fragment."
            );
            builder = builder.endpoint_url(url.to_string());
        }
        Ok(Client::from_conf(builder.build()))
    }

    fn entry(&self) -> Result<keyring::Entry> {
        Ok(keyring::Entry::new("rus3b", &self.name)?)
    }

    pub fn unlock(&mut self) -> Result<()> {
        self.secret = self
            .entry()?
            .get_password()
            .context("Could not unlock profile in the system credential store")?;
        Ok(())
    }

    pub fn save(&self) -> Result<Vec<Self>> {
        ensure!(
            !self.name.trim().is_empty(),
            "Name the profile before saving."
        );
        let mut profiles = load()?;
        ensure!(
            !profiles.iter().any(|p| p.name == self.name),
            "That name is in use. Choose another or remove the saved profile."
        );
        self.entry()?
            .set_password(&self.secret)
            .context("Could not save secret in the system credential store")?;
        let mut public = self.clone();
        public.secret.clear();
        profiles.push(public);
        write(&profiles)?;
        Ok(profiles)
    }

    pub fn remove(&self) -> Result<Vec<Self>> {
        let mut profiles = load()?;
        profiles.retain(|p| p.name != self.name);
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(err) => return Err(err.into()),
        }
        write(&profiles)?;
        Ok(profiles)
    }
}

pub fn config_dir() -> Result<PathBuf> {
    #[cfg(target_os = "linux")]
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::home_dir().map(|home| home.join(".config")));
    #[cfg(target_os = "macos")]
    let dir = std::env::home_dir().map(|home| home.join("Library/Application Support"));
    #[cfg(windows)]
    let dir = std::env::var_os("APPDATA").map(PathBuf::from);
    let dir = dir
        .filter(|path| path.is_absolute())
        .context("No configuration directory")?;
    Ok(dir.join("rus3b"))
}
pub fn load() -> Result<Vec<Profile>> {
    match std::fs::read(config_dir()?.join("profiles.json")) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}
fn write(profiles: &[Profile]) -> Result<()> {
    write_config("profiles.json", &profiles)
}
pub fn write_config(name: &str, value: &impl Serialize) -> Result<()> {
    let dir = config_dir()?;
    let path = dir.join(name);
    std::fs::create_dir_all(&dir)?;
    let temp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&temp, value)?;
    temp.persist(path)?;
    Ok(())
}

#[test]
fn secrets_never_round_trip() {
    let profile = Profile {
        secret: "private".into(),
        ..Default::default()
    };
    let json = serde_json::to_string(&profile).unwrap();
    assert!(!json.contains("private"));
    assert!(
        serde_json::from_str::<Profile>(&json)
            .unwrap()
            .secret
            .is_empty()
    );
}

#[test]
fn rejects_unsafe_endpoints_and_paths() {
    let mut p = Profile {
        access_key: "local".into(),
        secret: "local".into(),
        ..Default::default()
    };
    for endpoint in [
        "http://test.rs.ag",
        "https://user@demo.rs.ag",
        "https://demo.rs.ag/?key=value",
        "file:///tmp",
    ] {
        p.endpoint_url = endpoint.into();
        assert!(p.client().is_err());
    }
    p.endpoint_url.clear();
    p.bucket = "bucket/folder".into();
    assert!(p.client().is_err());
}
