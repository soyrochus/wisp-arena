use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::{
    fmt,
    path::{Component, Path, PathBuf},
    str::FromStr,
};
use thiserror::Error;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ResourcePath(PathBuf);

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum ResourcePathError {
    #[error("resource path must not be empty")]
    Empty,
    #[error("resource path must be relative and contain only normal components")]
    Unsafe,
    #[error("resource path contains a NUL byte")]
    Nul,
}

impl ResourcePath {
    pub fn parse(value: impl AsRef<str>) -> Result<Self, ResourcePathError> {
        let value = value.as_ref();
        if value.is_empty() {
            return Err(ResourcePathError::Empty);
        }
        if value.contains('\0') || value.starts_with("//") || value.starts_with("\\\\") {
            return Err(ResourcePathError::Nul);
        }
        // Reject Windows drive/prefix syntax on every host, not only Windows.
        if value.as_bytes().get(1) == Some(&b':') || value.contains('\\') {
            return Err(ResourcePathError::Unsafe);
        }
        let path = Path::new(value);
        if path.is_absolute()
            || path
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(ResourcePathError::Unsafe);
        }
        Ok(Self(path.to_path_buf()))
    }

    pub fn as_path(&self) -> &Path {
        &self.0
    }
    pub fn as_str(&self) -> &str {
        self.0.to_str().expect("validated UTF-8 resource path")
    }
}

impl fmt::Display for ResourcePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
impl FromStr for ResourcePath {
    type Err = ResourcePathError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}
impl Serialize for ResourcePath {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}
impl<'de> Deserialize<'de> for ResourcePath {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(String::deserialize(deserializer)?).map_err(de::Error::custom)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ContextDisclosure {
    Selected,
    LocalToolRead,
    SentToRemoteProvider,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ContextReference {
    pub path: ResourcePath,
    pub is_directory_focus: bool,
    pub available: bool,
    pub disclosure: ContextDisclosure,
}
