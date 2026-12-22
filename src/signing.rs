use crate::{
    profile,
    storage::{Item, Method},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    Minutes,
    Hours,
    Days,
}

impl Unit {
    fn seconds(self) -> u64 {
        match self {
            Self::Minutes => 60,
            Self::Hours => 3600,
            Self::Days => 86400,
        }
    }
    pub fn max_count(self) -> u64 {
        604800 / self.seconds()
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Expiry {
    pub count: u64,
    pub unit: Unit,
}
impl Default for Expiry {
    fn default() -> Self {
        Self {
            count: 1,
            unit: Unit::Hours,
        }
    }
}
impl Expiry {
    pub fn seconds(self) -> u64 {
        self.count.clamp(1, self.unit.max_count()) * self.unit.seconds()
    }
    pub fn load() -> Result<Self> {
        let path = profile::config_dir()?.join("expiry.json");
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let value: Self = serde_json::from_slice(&std::fs::read(path)?)?;
        ensure!(
            (1..=value.unit.max_count()).contains(&value.count),
            "Saved expiry is outside the allowed range"
        );
        Ok(value)
    }
    pub fn save(self) -> Result<()> {
        profile::write_config("expiry.json", &self)
    }
}

pub struct Draft {
    pub path: String,
    pub method: Method,
    pub expiry: Expiry,
    pub max_mb: u64,
    pub error: String,
    source: Item,
}
impl Draft {
    pub fn new(source: Item, expiry: Expiry) -> Self {
        Self {
            path: format!("/{}", source.key),
            method: if source.folder {
                Method::Put
            } else {
                Method::Get
            },
            expiry,
            max_mb: 100,
            error: String::new(),
            source,
        }
    }
    pub fn target(&self) -> Result<Item> {
        let key = self.path.strip_prefix('/').unwrap_or(&self.path);
        ensure!(
            !key.is_empty()
                && (!key.ends_with('/') || (!self.source.folder && key == self.source.key)),
            "Enter a file name after the folder path."
        );
        ensure!(
            key.len() <= 1024 && !key.contains('\0'),
            "Use a key of at most 1,024 bytes without null characters."
        );
        let version = if self.method == Method::Get && key == self.source.key {
            self.source.version.clone()
        } else {
            None
        };
        Ok(Item {
            key: key.into(),
            version,
            ..Default::default()
        })
    }
}

#[test]
fn expiry_is_bounded_in_each_unit() {
    for (unit, max, seconds) in [
        (Unit::Minutes, 10080, 60),
        (Unit::Hours, 168, 3600),
        (Unit::Days, 7, 86400),
    ] {
        assert_eq!(unit.max_count(), max);
        assert_eq!(Expiry { count: 1, unit }.seconds(), seconds);
        assert_eq!(
            Expiry {
                count: u64::MAX,
                unit
            }
            .seconds(),
            604800
        );
    }
}
#[test]
fn path_preserves_keys_and_scopes_versions() {
    let mut d = Draft::new(
        Item {
            key: "dir/a".into(),
            version: Some("old".into()),
            ..Default::default()
        },
        Expiry::default(),
    );
    assert_eq!(d.target().unwrap().version.as_deref(), Some("old"));
    d.method = Method::Put;
    assert!(d.target().unwrap().version.is_none());
    d.method = Method::Get;
    d.path = "/dir/new file".into();
    let target = d.target().unwrap();
    assert_eq!(target.key, "dir/new file");
    assert!(target.version.is_none());
    d.path = "//dir//file".into();
    assert_eq!(d.target().unwrap().key, "/dir//file");
}
#[test]
fn folder_starts_an_upload_to_a_new_key() {
    let mut d = Draft::new(
        Item {
            key: "some/path/".into(),
            folder: true,
            ..Default::default()
        },
        Expiry::default(),
    );
    assert!(d.method == Method::Put);
    assert!(d.target().is_err());
    d.path.push_str("file2.txt");
    assert_eq!(d.target().unwrap().key, "some/path/file2.txt");
}
