use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use crate::embedding_cache::{EmbeddingCache, Key, Vectors};
use crate::error::{Error, ErrorCode, Result, require};
use crate::runtime::LlamaServer;
use crate::search::{Passage, Similarity};

const QUERY_PREFIX: &str = "task: code retrieval | query: ";
const CHUNKING_VERSION: &str = "declarations-1";
const MAX_INPUT_TOKENS: usize = 500;
const BATCH_PASSAGES: usize = 32;
const CHECKPOINT_BATCHES: usize = 32;

pub fn similarity(
    server: &LlamaServer,
    cache: &EmbeddingCache,
    query: &str,
    passages: &[Passage<'_>],
) -> Result<Similarity> {
    let model = server.embedding_model()?;
    let mut vectors = embed_whole(
        server,
        &[
            (QUERY_PREFIX.to_owned(), query),
            (String::new(), "flow embedding cache identity"),
        ],
    )?
    .into_iter();
    let query = vectors
        .next()
        .ok_or_else(|| Error::new(ErrorCode::ModelFailed, "missing query embedding"))?;
    let probe = vectors
        .next()
        .ok_or_else(|| Error::new(ErrorCode::ModelFailed, "missing reference embedding"))?;
    require(probe.len() == query.len(), ErrorCode::ModelFailed, || {
        "the embedding vectors differ in dimension".to_owned()
    })?;
    let mut signature = Sha256::new();
    signature.update(model.as_bytes());
    for value in probe {
        signature.update(value.to_le_bytes());
    }
    let identity = signature.finalize();
    let keys: Vec<Option<Key>> = passages
        .iter()
        .map(|passage| {
            passage
                .text
                .contains(char::is_alphanumeric)
                .then(|| key(&identity, passage))
        })
        .collect();
    let vectors = refresh(server, cache, &keys, passages, query.len())?;
    let scores = keys
        .iter()
        .map(|key| {
            key.and_then(|key| vectors.get(&key))
                .map_or(0.0, |vector| dot(&query, vector))
        })
        .collect();
    Ok(Similarity {
        model: crate::private_store::hex(&identity),
        scores,
    })
}

fn refresh(
    server: &LlamaServer,
    cache: &EmbeddingCache,
    keys: &[Option<Key>],
    passages: &[Passage<'_>],
    dimension: usize,
) -> Result<Vectors> {
    let mut stored = cache.load()?;
    let before = stored.len();
    let mut current = Vectors::new();
    let mut missing: BTreeMap<Key, &Passage> = BTreeMap::new();
    for (key, passage) in keys.iter().zip(passages) {
        let Some(key) = key else { continue };
        if current.contains_key(key) {
            continue;
        }
        match stored
            .remove(key)
            .filter(|vector| vector.len() == dimension)
        {
            Some(vector) => {
                current.insert(*key, vector);
            }
            None => {
                missing.insert(*key, passage);
            }
        }
    }
    let missing: Vec<(Key, &Passage)> = missing.into_iter().collect();
    if missing.is_empty() && current.len() == before {
        return Ok(current);
    }
    tracing::info!(
        reused = current.len(),
        missing = missing.len(),
        "updating the embedding cache"
    );
    for group in missing.chunks(BATCH_PASSAGES * CHECKPOINT_BATCHES) {
        for batch in group.chunks(BATCH_PASSAGES) {
            let inputs: Vec<(String, &str)> = batch
                .iter()
                .map(|(_, passage)| (heading(passage), passage.text.as_str()))
                .collect();
            let vectors = embed_whole(server, &inputs)?;
            require(
                vectors.iter().all(|vector| vector.len() == dimension),
                ErrorCode::ModelFailed,
                || "the embedding vectors differ in dimension".to_owned(),
            )?;
            current.extend(batch.iter().map(|(key, _)| *key).zip(vectors));
        }
        cache.save(&current)?;
    }
    if missing.is_empty() {
        cache.save(&current)?;
    }
    Ok(current)
}

fn heading(passage: &Passage) -> String {
    format!("title: {} | text: ", passage.path)
}

fn key(model: &[u8], passage: &Passage) -> Key {
    let mut hash = Sha256::new();
    hash.update(model);
    for part in [CHUNKING_VERSION, &heading(passage), &passage.text] {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    hash.finalize().into()
}

fn embed_whole(server: &LlamaServer, inputs: &[(String, &str)]) -> Result<Vec<Vec<f32>>> {
    let mut owners = Vec::new();
    let mut parts = Vec::new();
    for (owner, (prefix, text)) in inputs.iter().enumerate() {
        for part in split(server, prefix, text)? {
            owners.push(owner);
            parts.push(part);
        }
    }
    let mut sums: Vec<Vec<f32>> = vec![Vec::new(); inputs.len()];
    let mut start = 0;
    for batch in parts.chunks(BATCH_PASSAGES) {
        for vector in server.embed(batch)? {
            let vector = normalize(vector)?;
            let sum = &mut sums[owners[start]];
            start += 1;
            if sum.is_empty() {
                *sum = vector;
                continue;
            }
            require(sum.len() == vector.len(), ErrorCode::ModelFailed, || {
                "the embedding vectors differ in dimension".to_owned()
            })?;
            for (total, number) in sum.iter_mut().zip(vector) {
                *total += number;
            }
        }
    }
    sums.into_iter().map(normalize).collect()
}

fn split(server: &LlamaServer, prefix: &str, text: &str) -> Result<Vec<String>> {
    let mut pending = vec![text];
    let mut parts = Vec::new();
    while let Some(text) = pending.pop() {
        let input = format!("{prefix}{text}");
        if input.len() <= MAX_INPUT_TOKENS || server.tokenize(&input)?.len() <= MAX_INPUT_TOKENS {
            parts.push(input);
            continue;
        }
        require(
            text.chars().nth(1).is_some(),
            ErrorCode::ModelFailed,
            || "embedding input exceeds the token limit even at the smallest split".to_owned(),
        )?;
        let (first, second) = halves(text);
        pending.push(second);
        pending.push(first);
    }
    Ok(parts)
}

fn halves(text: &str) -> (&str, &str) {
    let middle = text
        .floor_char_boundary(text.len() / 2)
        .max(text.ceil_char_boundary(1));
    let at = [&['\n'][..], &[' ', '\t'][..]]
        .into_iter()
        .find_map(|breaks| {
            text[..middle]
                .rfind(breaks)
                .filter(|at| *at >= text.len() / 4)
        })
        .map_or(middle, |at| at + 1);
    text.split_at(at)
}

fn normalize(mut vector: Vec<f32>) -> Result<Vec<f32>> {
    let length = vector
        .iter()
        .map(|number| number * number)
        .sum::<f32>()
        .sqrt();
    require(
        length.is_finite() && length > 0.0,
        ErrorCode::ModelFailed,
        || "the server returned an empty or invalid embedding vector".to_owned(),
    )?;
    for number in &mut vector {
        *number /= length;
    }
    Ok(vector)
}

fn dot(left: &[f32], right: &[f32]) -> f64 {
    left.iter()
        .zip(right)
        .map(|(left, right)| f64::from(left * right))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chia_đoạn_unicode_luôn_ngắn_hơn_đầu_vào() {
        for text in ["éa", "ệa", "🌱x", "a b", "x\ny"] {
            let (left, right) = halves(text);
            assert!(!left.is_empty() && !right.is_empty(), "{text}");
            assert_eq!(format!("{left}{right}"), text);
        }
    }
}
