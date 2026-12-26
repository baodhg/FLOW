use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::{Error, ErrorCode, Result};
use crate::private_store::{PrivateStore, hex, open_file, replace};

const FOLDER: &str = "embeddings";
const MAGIC: &[u8] = b"FLOWEMB1";
const KEY_BYTES: usize = 32;
const NUMBER_BYTES: usize = size_of::<f32>();

pub type Key = [u8; KEY_BYTES];
pub type Vectors = BTreeMap<Key, Vec<f32>>;

pub struct EmbeddingCache {
    files: PrivateStore,
    name: String,
}

impl EmbeddingCache {
    pub fn for_repo(path: &Path) -> Result<Self> {
        PrivateStore::for_repo(path, FOLDER)
            .map(Self::new)
            .map_err(unusable)
    }

    fn new(files: PrivateStore) -> Self {
        let path = files.root().as_os_str().as_encoded_bytes();
        let name = format!("{}.bin", hex(&Sha256::digest(path)));
        Self { files, name }
    }

    pub fn load(&self) -> Result<Vectors> {
        let Some(bytes) = self.read().map_err(unusable)? else {
            return Ok(Vectors::new());
        };
        Ok(decode(&bytes).unwrap_or_else(|| {
            tracing::warn!("the embedding cache is damaged and will be rebuilt");
            Vectors::new()
        }))
    }

    fn read(&self) -> anyhow::Result<Option<Vec<u8>>> {
        let Some(directory) = self.files.directory(false)? else {
            return Ok(None);
        };
        let Some(mut file) = open_file(&directory, &self.name)? else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(Some(bytes))
    }

    pub fn save(&self, vectors: &Vectors) -> Result<()> {
        self.write(&encode(vectors)).map_err(unusable)
    }

    fn write(&self, bytes: &[u8]) -> anyhow::Result<()> {
        let directory = self
            .files
            .directory(true)?
            .ok_or_else(|| anyhow::anyhow!("the cache directory disappeared"))?;
        replace(&directory, &self.name, bytes)
    }
}

fn unusable(error: anyhow::Error) -> Error {
    Error::new(ErrorCode::Internal, "cannot use the embedding cache").caused_by(error)
}

fn encode(vectors: &Vectors) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    for (key, vector) in vectors {
        if bytes.len() == MAGIC.len() {
            bytes.extend((vector.len() as u32).to_le_bytes());
        }
        bytes.extend(key);
        bytes.extend(vector.iter().flat_map(|number| number.to_le_bytes()));
    }
    bytes
}

fn decode(bytes: &[u8]) -> Option<Vectors> {
    let body = bytes.strip_prefix(MAGIC)?;
    if body.is_empty() {
        return Some(Vectors::new());
    }
    let (dimension, entries) = body.split_first_chunk()?;
    let dimension = u32::from_le_bytes(*dimension) as usize;
    let entry_bytes = dimension
        .checked_mul(NUMBER_BYTES)?
        .checked_add(KEY_BYTES)?;
    if dimension == 0 || entries.len() % entry_bytes != 0 {
        return None;
    }
    entries
        .chunks_exact(entry_bytes)
        .map(|entry| {
            let (key, numbers) = entry.split_first_chunk()?;
            let vector: Vec<f32> = numbers
                .as_chunks()
                .0
                .iter()
                .map(|number| f32::from_le_bytes(*number))
                .collect();
            vector
                .iter()
                .all(|number| number.is_finite())
                .then_some((*key, vector))
        })
        .collect()
}
