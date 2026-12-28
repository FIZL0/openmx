//! B181: a file into the store by Hugging Face's xet transfer, the only one it takes for a pull request
//! from an account that cannot write to the store (every player's). The documented protocol
//! (huggingface.co/docs/xet), its hashes held in the tests to what its own library, `hf_xet`, makes.
//!
//! A file is cut into chunks where its bytes say to ([`cut`]); a run of them goes up as one xorb, and a
//! shard then names the file by its chunks and its sha256, which is what the commit's `lfsFile` line
//! asks for. F129: a xorb the store has already (an upload that failed late) is asked for first and not
//! sent again; single chunks are not looked up, as a mod.zip shares few with another.

use std::time::Duration;

use sha2::{Digest, Sha256};

use super::super::{hex, plain_text, Store, REPO};
use super::Blob;

/// The most of a file in one xorb, and so in memory: under the protocol's 64 MiB and 8192 chunks, so a
/// slow line has less to send again.
const XORB: usize = 16 << 20;
/// A chunk's least and most bytes.
const CHUNK: (usize, usize) = (8 << 10, 128 << 10);
/// A chunk ends where the rolling hash has these bits clear.
const MASK: u64 = 0xffff_0000_0000_0000;
/// Tries at one request.
const TRIES: usize = 4;
/// The longest wait to hear whether a xorb is there.
const ASK: Duration = Duration::from_secs(20);

const DATA_KEY: [u8; 32] = [102, 151, 245, 119, 91, 149, 80, 222, 49, 53, 203, 172, 165, 151, 24, 28, 157, 228, 33, 16, 155, 235, 43, 88, 180, 208, 176, 75, 147, 173, 242, 41];
const NODE_KEY: [u8; 32] = [1, 126, 197, 199, 165, 71, 41, 150, 253, 148, 102, 102, 180, 138, 2, 230, 93, 221, 83, 111, 55, 199, 109, 210, 248, 99, 82, 230, 74, 83, 113, 63];
pub(super) const TERM_KEY: [u8; 32] = [127, 24, 87, 214, 206, 86, 237, 102, 18, 127, 249, 19, 231, 165, 195, 243, 164, 205, 38, 213, 181, 219, 73, 230, 65, 36, 152, 127, 40, 251, 148, 195];
/// A shard's first bytes.
const SHARD_TAG: [u8; 32] = *b"HFRepoMetaData\0\x55\x69\x67\x45\x6a\x7b\x81\x57\x83\xa5\xbd\xd9\x5c\xcd\xd1\x4a\xa9";

pub(super) type Hash = [u8; 32];

fn keyed(key: &[u8; 32], b: &[u8]) -> Hash {
    *blake3::keyed_hash(key, b).as_bytes()
}

/// `h` with each 8 bytes turned round: how xet writes a hash as text, and keeps a sha256 in a shard.
fn turned(h: &Hash) -> Hash {
    let mut out = *h;
    out.chunks_exact_mut(8).for_each(<[u8]>::reverse);
    out
}

pub(super) fn name_of(h: &Hash) -> String {
    hex(&turned(h))
}

pub(super) fn chunk_hash(b: &[u8]) -> Hash {
    keyed(&DATA_KEY, b)
}

/// Where the chunk starting `b` ends; None when `b` holds no end and is not the file's `last` bytes.
pub(super) fn cut(b: &[u8], last: bool) -> Option<usize> {
    let (least, most) = CHUNK;
    let upto = b.len().min(most);
    if upto >= least {
        // the hash is its last 64 bytes' alone, so it starts 64 before the first place a chunk may end
        let mut h = gearhash::Hasher::default();
        h.update(&b[least - 65..least - 1]);
        if let Some(n) = h.next_match(&b[least - 1..upto], MASK) {
            return Some(least - 1 + n);
        }
    }
    (last || upto == most).then_some(upto)
}

/// The root of the tree over `leaves` (a hash and its bytes each): groups of 3 to 9, one ending at a
/// hash whose last number divides by 4, each made one node until one is left.
pub(super) fn root(leaves: &[(Hash, u64)]) -> Hash {
    let mut level = leaves.to_vec();
    while level.len() > 1 {
        let (mut up, mut rest) = (Vec::new(), &level[..]);
        while !rest.is_empty() {
            let most = rest.len().min(9);
            let n = (2..most).find(|&i| rest[i].0[24] % 4 == 0).map_or(most, |i| i + 1);
            let text: String = rest[..n].iter().map(|(h, size)| format!("{} : {size}\n", name_of(h))).collect();
            up.push((keyed(&NODE_KEY, text.as_bytes()), rest[..n].iter().map(|x| x.1).sum()));
            rest = &rest[n..];
        }
        level = up;
    }
    level.first().map_or([0; 32], |x| x.0)
}

/// A xorb sent: its name, its chunks and its length as sent.
pub(super) struct Xorb {
    pub hash: Hash,
    pub chunks: Vec<(Hash, u64)>,
    pub sent: usize,
}

/// `b`'s chunks as a xorb and its bytes to send, each chunk as it is (a zip's do not pack smaller), and
/// how much of `b` they are: all of it when it is the file's `last`, else up to its last whole chunk.
pub(super) fn xorb_of(b: &[u8], last: bool) -> (Xorb, Vec<u8>, usize) {
    let (mut chunks, mut out, mut at) = (Vec::new(), Vec::with_capacity(b.len() + 16 * 1024), 0);
    while at < b.len() && let Some(n) = cut(&b[at..], last) {
        let size = (n as u32).to_le_bytes();
        // version 0, the size packed, 0 for not packed, the size
        out.extend([0, size[0], size[1], size[2], 0, size[0], size[1], size[2]]);
        out.extend(&b[at..at + n]);
        chunks.push((chunk_hash(&b[at..at + n]), n as u64));
        at += n;
    }
    (Xorb { hash: root(&chunks), chunks, sent: out.len() }, out, at)
}

/// The shard that makes `xorbs`, in turn, the file whose sha256 is `sha`.
pub(super) fn shard_of(xorbs: &[Xorb], sha: &Hash) -> Vec<u8> {
    fn row(out: &mut Vec<u8>, hash: &Hash, words: [u32; 4]) {
        out.extend(hash);
        words.iter().for_each(|w| out.extend(w.to_le_bytes()));
    }
    let all: Vec<(Hash, u64)> = xorbs.iter().flat_map(|x| x.chunks.iter().copied()).collect();
    let bytes = |x: &Xorb| x.chunks.iter().map(|c| c.1).sum::<u64>() as u32;
    let mut out = SHARD_TAG.to_vec();
    out.extend(2u64.to_le_bytes());
    out.extend(0u64.to_le_bytes());
    // the file: a term a xorb, each term's check, and the sha256 (the two top flags say both are there)
    row(&mut out, &keyed(&[0; 32], &root(&all)), [0xc000_0000, xorbs.len() as u32, 0, 0]);
    for x in xorbs {
        row(&mut out, &x.hash, [0, bytes(x), 0, x.chunks.len() as u32]);
    }
    for x in xorbs {
        row(&mut out, &keyed(&TERM_KEY, &x.chunks.iter().flat_map(|c| c.0).collect::<Vec<u8>>()), [0; 4]);
    }
    row(&mut out, &turned(sha), [0; 4]);
    row(&mut out, &[0xff; 32], [0; 4]);
    // the xorbs, one sent twice listed once
    for (_, x) in xorbs.iter().enumerate().filter(|(i, x)| xorbs[..*i].iter().all(|o| o.hash != x.hash)) {
        row(&mut out, &x.hash, [0, x.chunks.len() as u32, bytes(x), x.sent as u32]);
        let mut at = 0;
        for (h, n) in &x.chunks {
            row(&mut out, h, [at, *n as u32, 0, 0]);
            at += *n as u32;
        }
    }
    row(&mut out, &[0xff; 32], [0; 4]);
    out
}

/// Where xorbs and shards go, and the key for it (good for about 15 minutes).
struct Door {
    url: String,
    key: String,
}

impl Store {
    /// The door for commits to `rev` (as the commit's own URL has it: a new PR's is `main?create_pr=1`).
    async fn xet_door(&self, token: &str, rev: &str) -> Result<Door, String> {
        let r = self.call(self.client.get(format!("{}/api/datasets/{REPO}/xet-write-token/{rev}", self.base)).bearer_auth(token)).await?;
        let s = |k: &str| r[k].as_str().map(str::to_string).ok_or("Hugging Face sent no place to upload to");
        Ok(Door { url: s("casUrl")?.trim_end_matches('/').to_string(), key: s("accessToken")? })
    }

    /// `b` (its sha256 `oid`) into the store's files, for a commit to `rev` to name.
    pub(super) async fn xet_put(&self, token: &str, rev: &str, oid: &str, b: &Blob, path: &str, tell: &(dyn Fn(String) + Sync)) -> Result<(), String> {
        let file = path.rsplit('/').next().unwrap_or(path);
        // the store's own client gives a request 60 s to be answered, its body's sending included: too
        // short for a xorb on a slow line
        #[cfg(not(target_arch = "wasm32"))]
        let client = reqwest::Client::builder().connect_timeout(Duration::from_secs(20)).timeout(Duration::from_secs(15 * 60)).build().map_err(|e| e.to_string())?;
        #[cfg(target_arch = "wasm32")]
        let client = self.client.clone();
        let mut door = self.xet_door(token, rev).await?;
        let (mut at, mut sha, mut xorbs) = (0u64, Sha256::new(), Vec::new());
        while at < b.len() {
            tell(format!("Uploading {file}: {} / {} MB", at >> 20, b.len().div_ceil(1 << 20)));
            let part = b.read(at, XORB)?;
            let (xorb, body, used) = xorb_of(&part, at + part.len() as u64 >= b.len());
            sha.update(&part[..used]);
            at += used as u64;
            let to = format!("/v1/xorbs/default/{}", name_of(&xorb.hash));
            if !self.xet_has(&client, token, rev, &mut door, &to).await {
                self.xet_send(&client, token, rev, &mut door, &to, body, file, tell).await?;
            }
            xorbs.push(xorb);
        }
        let sha: Hash = sha.finalize().into();
        if hex(&sha) != oid {
            return Err(format!("{file} changed while uploading: Upload again to retry"));
        }
        tell(format!("Finishing {file}"));
        self.xet_send(&client, token, rev, &mut door, "/v1/shards", shard_of(&xorbs, &sha), file, tell).await
    }

    /// F129: whether the store has the xorb at `to`. No when it does not say: it is then sent, which is
    /// never wrong. (The length it answers is not the one sent: it adds a footer of its own.)
    async fn xet_has(&self, client: &reqwest::Client, token: &str, rev: &str, door: &mut Door, to: &str) -> bool {
        for _ in 0..2 {
            let r = client.head(format!("{}{to}", door.url)).bearer_auth(&door.key).timeout(ASK).send().await;
            match r.map(|r| r.status()) {
                Ok(status) if status.as_u16() == 401 => match self.xet_door(token, rev).await {
                    Ok(d) => *door = d,
                    Err(_) => return false,
                },
                Ok(status) => return status.is_success(),
                Err(_) => return false,
            }
        }
        false
    }

    /// One POST through `door`, sent again when it is cut short or the server is busy, and through a new
    /// door when its key has run out.
    #[allow(clippy::too_many_arguments)]
    async fn xet_send(&self, client: &reqwest::Client, token: &str, rev: &str, door: &mut Door, to: &str, body: Vec<u8>, file: &str, tell: &(dyn Fn(String) + Sync)) -> Result<(), String> {
        let mut tries = 0;
        loop {
            tries += 1;
            let sent = client.post(format!("{}{to}", door.url)).bearer_auth(&door.key).header("Content-Type", "application/octet-stream").body(body.clone()).send().await;
            let (status, why) = match sent {
                Ok(r) if r.status().is_success() => return Ok(()),
                Ok(r) => {
                    let status = r.status().as_u16();
                    let said = r.text().await.unwrap_or_default();
                    (Some(status), format!("upload refused: {status} {}", plain_text(&said, 200)).trim_end().to_string())
                }
                Err(e) => (None, format!("upload cut short: {e}")),
            };
            if !matches!(status, None | Some(401 | 429 | 500..)) {
                return Err(why);
            }
            if tries >= TRIES {
                return Err(format!("{why}, {TRIES} times: Upload again to retry"));
            }
            // no new key yet (the line is cut): the next try asks again
            if status == Some(401) && let Ok(d) = self.xet_door(token, rev).await {
                *door = d;
                continue;
            }
            tell(format!("Uploading {file}: cut short, sending it again"));
            #[cfg(not(target_arch = "wasm32"))]
            tokio::time::sleep(Duration::from_millis(250 << tries)).await;
        }
    }
}

#[cfg(test)]
#[path = "modstore_xet_tests.rs"]
pub(super) mod tests;
