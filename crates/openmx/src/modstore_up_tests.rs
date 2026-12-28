//! The upload side's tests (P199): the token read from a paste and kept owner-only, the player's own
//! mods found (a disc-made one among them), a mod folder packed into a zip Install's checks take, the
//! re-upload plan, and a fake Hugging Face on localhost that takes commits (preupload, B181's xet
//! uploads, the commit's NDJSON, a PR's status): an upload opens a PR another player's Browse
//! lists and installs, a re-upload and a second mod go onto that PR, the same zip is skipped, My
//! public mods lists them, and take-down takes one out of the PR and then closes it.

use super::*;
use std::collections::{BTreeMap, HashMap};
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TOKEN_OK: &str = "hf_testtesttesttesttesttesttesttest01";
const TOKEN_READ: &str = "hf_readreadreadreadreadreadreadread01";

fn unbase64(s: &str) -> Vec<u8> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let mut out = Vec::new();
    for q in s.as_bytes().chunks(4) {
        let n = q.iter().filter(|&&c| c != b'=').count();
        let v = q.iter().take(n).fold(0u32, |a, &c| a << 6 | val(c) as u32) << (6 * (4 - n));
        out.extend(&v.to_be_bytes()[1..n]);
    }
    out
}

#[derive(Default)]
struct Pr {
    author: String,
    open: bool,
    files: BTreeMap<String, Vec<u8>>,
    head: u32,
}

/// The fake Hub's repo: `main`'s files, the PRs, the xorbs sent (each one's chunks), the files their
/// shards made (by sha256), and every commit as (where, summary).
#[derive(Default)]
struct Hub {
    main: BTreeMap<String, Vec<u8>>,
    prs: BTreeMap<u32, Pr>,
    lfs: HashMap<String, Vec<u8>>,
    xorbs: HashMap<String, Vec<Vec<u8>>>,
    commits: Vec<(String, String)>,
    /// P241: this many xorbs are refused (503), as a cut or a busy store.
    fail_xorbs: usize,
    /// This many xorbs are refused as sent with a key that has run out (401).
    stale_keys: usize,
    /// F129: this many asks whether a xorb is there are refused the same way (401).
    stale_asks: usize,
    /// F129: shards are refused (503): an upload that fails late.
    fail_shards: bool,
    /// Every request, as `METHOD path`.
    asked: Vec<String>,
}

struct Fake {
    base: String,
    hub: Arc<Mutex<Hub>>,
}

fn reply(status: u16, body: &[u8]) -> Vec<u8> {
    let mut out = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nETag: \"e{}\"\r\nConnection: close\r\n\r\n", body.len(), body.len()).into_bytes();
    out.extend(body);
    out
}

fn ok(v: Value) -> (u16, Vec<u8>) {
    (200, v.to_string().into_bytes())
}

impl Fake {
    fn start() -> Fake {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let hub = Arc::new(Mutex::new(Hub::default()));
        let (h, b) = (hub.clone(), base.clone());
        std::thread::spawn(move || {
            for c in l.incoming() {
                let Ok(mut c) = c else { continue };
                let (h, b) = (h.clone(), b.clone());
                std::thread::spawn(move || {
                    let _ = c.set_read_timeout(Some(Duration::from_secs(10)));
                    let mut head = Vec::new();
                    let mut one = [0u8; 1];
                    while !head.ends_with(b"\r\n\r\n") && c.read(&mut one).map_or(false, |n| n == 1) {
                        head.push(one[0]);
                    }
                    let text = String::from_utf8_lossy(&head).to_string();
                    let mut words = text.lines().next().unwrap_or("").split(' ');
                    let (method, path) = (words.next().unwrap_or("").to_string(), words.next().unwrap_or("").to_string());
                    let header = |name: &str| text.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string()));
                    let len: usize = header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
                    let mut body = vec![0; len];
                    let _ = c.read_exact(&mut body);
                    let who = match header("authorization").as_deref() {
                        Some(a) if a == format!("Bearer {TOKEN_OK}") => Some("tester"),
                        Some(a) if a == format!("Bearer {TOKEN_READ}") => Some("reader"),
                        Some("Bearer xet_key") => Some("xet"),
                        _ => None,
                    };
                    let (status, out) = Fake::route(&mut h.lock().unwrap(), &b, &method, &path, &body, who);
                    let mut out = reply(status, &out);
                    if method == "HEAD" {
                        // its head alone, the length still the whole answer's
                        out.truncate(out.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4);
                    }
                    let _ = c.write_all(&out);
                });
            }
        });
        Fake { base, hub }
    }

    /// A rev's files: `main`, or `refs%2Fpr%2F<n>`.
    fn files<'a>(hub: &'a mut Hub, rev: &str) -> Option<&'a mut BTreeMap<String, Vec<u8>>> {
        match rev.strip_prefix("refs%2Fpr%2F").and_then(|n| n.parse::<u32>().ok()) {
            Some(n) => hub.prs.get_mut(&n).map(|p| &mut p.files),
            None if rev == "main" => Some(&mut hub.main),
            None => None,
        }
    }

    fn route(hub: &mut Hub, base: &str, method: &str, path: &str, body: &[u8], who: Option<&str>) -> (u16, Vec<u8>) {
        hub.asked.push(format!("{method} {path}"));
        let api = format!("/api/datasets/{REPO}");
        let missing = (404, b"{\"error\":\"not found\"}".to_vec());
        let refused = (401, b"{\"error\":\"Invalid credentials in Authorization header\"}".to_vec());
        match method {
            "GET" if path == "/api/whoami-v2" => match who {
                Some(name) => ok(json!({ "name": name, "auth": { "accessToken": { "role": if name == "reader" { "read" } else { "write" } } } })),
                None => refused,
            },
            "GET" if path.starts_with(&format!("{api}/discussions?")) => {
                let list: Vec<Value> = hub.prs.iter().rev().map(|(n, p)| json!({ "num": n, "isPullRequest": true, "status": if p.open { "open" } else { "closed" }, "author": { "name": p.author } })).collect();
                if path.contains("&p=0") { ok(json!({ "discussions": list, "count": list.len() })) } else { ok(json!({ "discussions": [], "count": list.len() })) }
            }
            "GET" if path == format!("{api}/refs?include_prs=1") => ok(json!({ "pullRequests": hub.prs.iter().map(|(n, p)| json!({ "name": n.to_string(), "targetCommit": format!("c{n}-{}", p.head) })).collect::<Vec<_>>() })),
            "GET" if path.starts_with(&format!("{api}/tree/")) => {
                let rev = path[api.len() + 6..].trim_end_matches("/mods");
                let Some(files) = Fake::files(hub, rev) else { return missing };
                let mut ids: Vec<String> = files.keys().filter_map(|k| Some(k.strip_prefix("mods/")?.split_once('/')?.0.to_string())).collect();
                ids.dedup();
                if ids.is_empty() {
                    return missing;
                }
                ok(Value::Array(ids.iter().map(|id| json!({ "type": "directory", "path": format!("mods/{id}") })).collect()))
            }
            "GET" if path.starts_with(&format!("/datasets/{REPO}/resolve/")) => {
                let rest = &path[format!("/datasets/{REPO}/resolve/").len()..];
                let Some((rev, file)) = rest.split_once('/') else { return missing };
                Fake::files(hub, rev).and_then(|f| f.get(file).cloned()).map_or(missing, |b| (200, b))
            }
            _ if who.is_none() => refused,
            "POST" if path.starts_with(&format!("{api}/preupload/")) => {
                let ask: Value = serde_json::from_slice(body).unwrap();
                let files: Vec<Value> = ask["files"].as_array().unwrap().iter().map(|f| {
                    let p = f["path"].as_str().unwrap();
                    json!({ "path": p, "uploadMode": if p.ends_with(".zip") || p.ends_with(".webp") { "lfs" } else { "regular" } })
                }).collect();
                ok(json!({ "files": files }))
            }
            // as Hugging Face answers the git-lfs way since December 2026
            "POST" if path == format!("/datasets/{REPO}.git/info/lfs/objects/batch") => (400, b"{\"message\":\"Pull request LFS uploads without write access require the xet transfer adapter.\"}".to_vec()),
            "GET" if path.starts_with(&format!("{api}/xet-write-token/")) => {
                let rev = &path[api.len() + 17..];
                if rev != "main?create_pr=1" && Fake::files(hub, rev).is_none() {
                    return missing;
                }
                ok(json!({ "casUrl": format!("{base}/cas"), "accessToken": "xet_key", "exp": 1 }))
            }
            _ if path.starts_with("/cas/") && who != Some("xet") => refused,
            "HEAD" if path.starts_with("/cas/v1/xorbs/default/") && hub.stale_asks > 0 => {
                hub.stale_asks -= 1;
                refused
            }
            "HEAD" if path.starts_with("/cas/v1/xorbs/default/") => match hub.xorbs.get(path.rsplit('/').next().unwrap()) {
                Some(chunks) => (200, vec![0; chunks.iter().map(|c| c.len() + 8).sum()]),
                None => missing,
            },
            "POST" if path == "/cas/v1/shards" && hub.fail_shards => (503, b"{\"error\":\"slow down\"}".to_vec()),
            "POST" if path.starts_with("/cas/v1/xorbs/default/") && hub.stale_keys > 0 => {
                hub.stale_keys -= 1;
                refused
            }
            "POST" if path.starts_with("/cas/v1/xorbs/default/") && hub.fail_xorbs > 0 => {
                hub.fail_xorbs -= 1;
                (503, b"{\"error\":\"slow down\"}".to_vec())
            }
            "POST" if path.starts_with("/cas/v1/xorbs/default/") => match xorb_in(body) {
                Some((name, chunks)) if path.ends_with(&format!("/{name}")) => {
                    hub.xorbs.insert(name, chunks);
                    ok(json!({ "was_inserted": true }))
                }
                _ => (400, b"{\"error\":\"not that xorb\"}".to_vec()),
            },
            "POST" if path == "/cas/v1/shards" => match file_in(body, &hub.xorbs) {
                Some(file) => {
                    hub.lfs.insert(hex(&Sha256::digest(&file)), file);
                    ok(json!({ "result": 1 }))
                }
                None => (400, b"{\"error\":\"a shard that does not check\"}".to_vec()),
            },
            "POST" if path.starts_with(&format!("{api}/commit/")) => {
                let rev = &path[api.len() + 8..];
                let lines: Vec<Value> = body.split(|&c| c == b'\n').filter(|l| !l.is_empty()).map(|l| serde_json::from_slice(l).unwrap()).collect();
                let summary = lines[0]["value"]["summary"].as_str().unwrap().to_string();
                let who = who.unwrap().to_string();
                let n = if rev == "main?create_pr=1" {
                    let n = hub.prs.keys().max().map_or(1, |n| n + 1);
                    hub.prs.insert(n, Pr { author: who.clone(), open: true, files: hub.main.clone(), head: 0 });
                    Some(n)
                } else if rev == "main" {
                    if who != "tester" {
                        return (403, b"{\"error\":\"not a member\"}".to_vec());
                    }
                    None
                } else {
                    let n: u32 = rev.trim_start_matches("refs%2Fpr%2F").parse().unwrap();
                    match hub.prs.get(&n) {
                        Some(p) if p.open && p.author == who => Some(n),
                        _ => return (403, b"{\"error\":\"not your open pull request\"}".to_vec()),
                    }
                };
                let mut files = match n {
                    Some(n) => std::mem::take(&mut hub.prs.get_mut(&n).unwrap().files),
                    None => std::mem::take(&mut hub.main),
                };
                for l in &lines[1..] {
                    let v = &l["value"];
                    let p = v["path"].as_str().unwrap().to_string();
                    match l["key"].as_str().unwrap() {
                        "file" => {
                            files.insert(p, unbase64(v["content"].as_str().unwrap()));
                        }
                        "lfsFile" => {
                            let Some(b) = hub.lfs.get(v["oid"].as_str().unwrap()) else { return (400, b"{\"error\":\"no LFS object\"}".to_vec()) };
                            files.insert(p, b.clone());
                        }
                        "deletedFolder" => files.retain(|k, _| !k.starts_with(&format!("{p}/"))),
                        other => panic!("a commit line {other}"),
                    }
                }
                match n {
                    Some(n) => {
                        let pr = hub.prs.get_mut(&n).unwrap();
                        pr.files = files;
                        pr.head += 1;
                    }
                    None => hub.main = files,
                }
                hub.commits.push((rev.to_string(), summary));
                let mut out = json!({ "commitUrl": format!("{base}/datasets/{REPO}/commit/x"), "commitOid": "x" });
                if rev == "main?create_pr=1" {
                    out["pullRequestUrl"] = json!(format!("{base}/datasets/{REPO}/discussions/{}", n.unwrap()));
                }
                ok(out)
            }
            "POST" if path.starts_with(&format!("{api}/discussions/")) && path.ends_with("/status") => {
                let n: u32 = path[api.len() + 13..].trim_end_matches("/status").parse().unwrap();
                let v: Value = serde_json::from_slice(body).unwrap();
                match hub.prs.get_mut(&n) {
                    Some(p) if p.author == who.unwrap() => {
                        p.open = v["status"] != "closed";
                        ok(json!({}))
                    }
                    _ => (403, b"{\"error\":\"not yours\"}".to_vec()),
                }
            }
            _ => missing,
        }
    }
}

/// A sent xorb's name and chunks, if it reads: a header (version 0, not packed) and its bytes, each.
fn xorb_in(mut b: &[u8]) -> Option<(String, Vec<Vec<u8>>)> {
    let mut chunks = Vec::new();
    while !b.is_empty() {
        let n = u32::from_le_bytes([*b.get(1)?, *b.get(2)?, *b.get(3)?, 0]) as usize;
        if b.get(..8)? != [0, b[1], b[2], b[3], 0, b[1], b[2], b[3]] {
            return None;
        }
        chunks.push(b.get(8..8 + n)?.to_vec());
        b = &b[8 + n..];
    }
    let leaves: Vec<_> = chunks.iter().map(|c| (xet::chunk_hash(c), c.len() as u64)).collect();
    Some((xet::name_of(&xet::root(&leaves)), chunks))
}

/// The file a sent shard makes of the `xorbs` the store has, if every row checks: the file's own hash,
/// each term and its check, the sha256, then each xorb with where its chunks are.
fn file_in(b: &[u8], xorbs: &HashMap<String, Vec<Vec<u8>>>) -> Option<Vec<u8>> {
    let rows: Vec<(xet::Hash, [u32; 4])> = b.chunks(48).map(|r| Some((r.get(..32)?.try_into().ok()?, std::array::from_fn(|i| u32::from_le_bytes(r[32 + 4 * i..][..4].try_into().unwrap()))))).collect::<Option<_>>()?;
    let terms = rows[1].1[1] as usize;
    let (mut file, mut leaves, mut stored) = (Vec::new(), Vec::new(), Vec::new());
    for (i, (hash, [_, bytes, from, to])) in rows[2..2 + terms].iter().enumerate() {
        let xorb = xorbs.get(&xet::name_of(hash))?;
        let part = xorb.get(*from as usize..*to as usize)?;
        let hashes: Vec<xet::Hash> = part.iter().map(|c| xet::chunk_hash(c)).collect();
        let check = *blake3::keyed_hash(&xet::TERM_KEY, &hashes.concat()).as_bytes();
        if part.concat().len() != *bytes as usize || rows[2 + terms + i].0 != check {
            return None;
        }
        leaves.extend(hashes.into_iter().zip(part.iter().map(|c| c.len() as u64)));
        file.extend(part.concat());
        if !stored.iter().any(|(h, _)| h == hash) {
            stored.push((*hash, xorb));
        }
    }
    let end = ([0xff; 32], [0; 4]);
    let mut want = vec![end];
    for (hash, xorb) in stored {
        let bytes = xorb.concat().len() as u32;
        want.push((hash, [0, xorb.len() as u32, bytes, bytes + 8 * xorb.len() as u32]));
        let mut at = 0;
        for c in xorb {
            want.push((xet::chunk_hash(c), [at, c.len() as u32, 0, 0]));
            at += c.len() as u32;
        }
    }
    want.push(end);
    let own = *blake3::keyed_hash(&[0; 32], &xet::root(&leaves)).as_bytes();
    let sha = xet::name_of(&rows[2 + 2 * terms].0);
    (rows[0].1 == [2, 0, 0, 0] && rows[1] == (own, [0xc000_0000, terms as u32, 0, 0]) && rows[3 + 2 * terms..] == want && sha == hex(&Sha256::digest(&file))).then_some(file)
}

/// A scratch settings folder and mods folder.
fn scratch(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("openmx-modstore-up-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("mods")).unwrap();
    (dir.clone(), dir.join("mods"))
}

/// Events until `done` says one is the last, or 30 s.
fn until(s: &Store, done: impl Fn(&Event) -> bool) -> Vec<Event> {
    let (end, mut out) = (Instant::now() + Duration::from_secs(30), Vec::new());
    while Instant::now() < end {
        let got = s.take();
        let last = got.iter().any(&done);
        out.extend(got);
        if last {
            return out;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no last event in 30 s: {out:?}");
}

/// A music pack of the player's own in `mods`: its `mod.json` (with `permission`) and one song.
fn music(mods: &Path, id: &str, permission: &str, version: &str, song: &[u8]) -> Local {
    let dir = mods.join("music").join(id);
    std::fs::create_dir_all(dir.join("Aud")).unwrap();
    let json = format!(r#"{{"standard": 1, "kind": "music", "id": "{id}", "name": "Songs {id}", "version": "{version}", "author": "me", "permission": "{permission}", "source": {{"game": "Made by me"}}, "songs": [{{"file": "Aud/one.ogg", "title": "One"}}]}}"#);
    std::fs::write(dir.join("mod.json"), json).unwrap();
    std::fs::write(dir.join("Aud/one.ogg"), song).unwrap();
    local_of(&dir, "music").unwrap()
}

fn upload(s: &Store, l: &Local) -> Up {
    s.upload(vec![l.clone()]);
    let got = until(s, |e| matches!(e, Event::Upload(id, up) if *id == l.id && up.over()));
    got.into_iter().rev().find_map(|e| if let Event::Upload(_, up) = e { Some(up) } else { None }).unwrap()
}

fn mine(s: &Store) -> Vec<Entry> {
    s.mine();
    match until(s, |e| matches!(e, Event::Mine(_))).into_iter().find_map(|e| if let Event::Mine(m) = e { Some(m) } else { None }) {
        Some(Ok(m)) => m,
        other => panic!("{other:?}"),
    }
}

fn take_down(s: &Store, e: &Entry, all: &[Entry]) -> Result<String, String> {
    s.take_down(e, all);
    until(s, |ev| matches!(ev, Event::TakenDown(..))).into_iter().find_map(|ev| if let Event::TakenDown(_, r) = ev { Some(r) } else { None }).unwrap()
}

fn sign_in(s: &Store, pasted: &str) -> Result<String, String> {
    s.sign_in(pasted);
    until(s, |e| matches!(e, Event::Signed(_))).into_iter().find_map(|e| if let Event::Signed(r) = e { Some(r) } else { None }).unwrap()
}

#[test]
fn a_token_is_found_in_a_paste_and_kept_owner_only() {
    assert_eq!(token_in(&format!("  {TOKEN_OK}\n")).as_deref(), Some(TOKEN_OK));
    assert_eq!(token_in(&format!("token: \"{TOKEN_OK}\",")).as_deref(), Some(TOKEN_OK));
    assert_eq!(token_in("hf_short"), None);
    assert_eq!(token_in("no token here"), None);
    assert_eq!(account_in(&format!("FIZL0\n{TOKEN_OK}\n")), Some(("FIZL0".into(), TOKEN_OK.into())));
    assert_eq!(account_in(""), None, "signed out");
    assert_eq!(account_in(&format!("\n{TOKEN_OK}")), None, "no name");

    let fake = Fake::start();
    let (dir, mods) = scratch("token");
    let s = Store::new(&fake.base, &dir, &mods);
    // an older file left readable by others is tightened before the token goes in
    std::fs::write(dir.join(TOKEN), "old").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.join(TOKEN), std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    assert!(sign_in(&s, "nothing pasted").unwrap_err().contains("No Hugging Face token"));
    assert!(sign_in(&s, "hf_000000000000000000000000000000000").unwrap_err().contains("didn't take that token"));
    assert!(sign_in(&s, TOKEN_READ).unwrap_err().contains("can only read"));
    assert_eq!(std::fs::read_to_string(dir.join(TOKEN)).unwrap(), "old", "a refused token is never kept");
    assert_eq!(sign_in(&s, &format!("{TOKEN_OK}\n")), Ok("tester".into()));
    assert_eq!(s.signed_in().as_deref(), Some("tester"));
    assert_eq!(account(&dir), Some(("tester".into(), TOKEN_OK.into())));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(dir.join(TOKEN)).unwrap().permissions().mode() & 0o777, 0o600);
    }
    s.sign_out();
    assert_eq!(s.signed_in(), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_players_mods_are_listed_and_a_store_install_is_not_theirs() {
    let (dir, mods) = scratch("locals");
    let own = music(&mods, "disc_music", "own-disc", "1.0.0", b"OggS disc");
    music(&mods, "my_music", "public-domain", "1.0.0", b"OggS mine");
    music(&mods, "bare_music", "", "1.0.0", b"OggS bare");
    let installed = music(&mods, "store_music", "public-domain", "1.0.0", b"OggS store");
    std::fs::write(installed.dir.join(STAMP), "{}").unwrap();
    // a folder whose mod.json is another kind's, and one not a mod at all
    std::fs::create_dir_all(mods.join("music/stray")).unwrap();
    let ids: Vec<String> = locals(&mods).into_iter().map(|l| l.id).collect();
    assert_eq!(ids, ["bare_music", "disc_music", "my_music"], "by name, the store's install left out");
    assert_eq!(own.source, "Made by me");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_packed_mod_passes_installs_checks_and_bad_folders_are_refused() {
    let (dir, mods) = scratch("pack");
    let l = music(&mods, "my_music", "public-domain", "1.0.0", &[9; 5000]);
    std::fs::write(l.dir.join("Aud/notes.txt"), "made at home").unwrap();
    std::fs::write(l.dir.join(".DS_Store"), "junk").unwrap();
    let p = package(&mods, &l, "tester").unwrap();
    let Blob::File(zip, size, sha) = p.zip.clone() else { panic!() };
    let z = std::fs::read(&zip).unwrap();
    assert_eq!((z.len() as u64, hex(&Sha256::digest(&z))), (size, sha.clone()));
    assert_eq!((p.meta.author.as_str(), p.meta.kind, p.meta.sha256.as_str(), p.meta.standard), ("tester", Kind::Music, sha.as_str(), 1));
    assert!(p.preview.is_none(), "a music pack has no picture");
    // the zip as Install reads it: every file back, byte for byte
    let mut read = |at: u64, n: usize| z.get(at as usize..at as usize + n).map(<[u8]>::to_vec).ok_or_else(|| "cut short".to_string());
    let d = ZipDir::read(size, &mut read).unwrap();
    let mut got = Vec::new();
    d.each(&mut read, |n, b| {
        got.push((n.to_string(), b));
        Ok(())
    })
    .unwrap();
    assert_eq!(got.iter().map(|g| g.0.as_str()).collect::<Vec<_>>(), ["Aud/notes.txt", "Aud/one.ogg", "mod.json"]);
    assert_eq!(got[1].1, vec![9; 5000]);
    drop(p);
    assert!(!zip.exists(), "the upload's zip goes with it");

    // what Install would refuse is refused here first
    std::fs::write(l.dir.join("setup.exe"), "MZ").unwrap();
    assert!(package(&mods, &l, "tester").err().unwrap().contains(".exe"));
    std::fs::remove_file(l.dir.join("setup.exe")).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/etc/passwd", l.dir.join("Aud/two.ogg")).unwrap();
        assert!(package(&mods, &l, "tester").err().unwrap().contains("a link"));
        std::fs::remove_file(l.dir.join("Aud/two.ogg")).unwrap();
    }
    // a mod.json whose kind is not its folder's is not a mod of that folder
    std::fs::write(l.dir.join("mod.json"), r#"{"standard": 1, "kind": "music", "id": "other_id", "name": "x", "permission": "public-domain"}"#).unwrap();
    assert_eq!(local_of(&l.dir, "music"), None);
    assert!(!mods.join(".upload-my_music.zip").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_track_preview_goes_up_as_webp() {
    let (dir, mods) = scratch("preview");
    let still = crate::track_previews::still(&mods, "my_track");
    std::fs::create_dir_all(still.parent().unwrap()).unwrap();
    let mut png = Vec::new();
    {
        let mut e = png::Encoder::new(&mut png, 960, 540);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&vec![200; 960 * 540 * 4]).unwrap();
    }
    std::fs::write(&still, &png).unwrap();
    let l = Local { id: "my_track".into(), kind: Kind::Track, name: "Mine".into(), version: String::new(), source: String::new(), category: String::new(), dir: mods.join("tracks/my_track") };
    let w = preview_of(&mods, &l).unwrap();
    assert!(w.starts_with(b"RIFF") && &w[8..12] == b"WEBP");
    let p = decode_preview(&w).unwrap();
    assert_eq!((p.width, p.height), (480, 270), "Browse's width");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_re_upload_is_planned_over_the_players_own_pr() {
    let m = |v: &str, sha: &str| Meta { id: "x".into(), version: v.into(), sha256: sha.into(), ..Meta::default() };
    let e = |v: &str, sha: &str, rev: &str| Entry { meta: m(v, sha), rev: rev.into(), verified: rev == "main" };
    assert_eq!(plan(None, &m("1", "a")), Plan::New);
    assert!(matches!(plan(Some(&e("1", "a", "refs/pr/3")), &m("1", "a")), Plan::Skip(_)), "the same zip");
    assert!(matches!(plan(Some(&e("1.10", "a", "refs/pr/3")), &m("1.9", "b")), Plan::Skip(_)), "an older version");
    assert_eq!(plan(Some(&e("1.0", "a", "refs/pr/3")), &m("1", "b")), Plan::Onto(3), "1.0 is 1");
    assert_eq!(plan(Some(&e("1", "a", "main")), &m("2", "b")), Plan::New, "merged: a new upload");
    assert_eq!(newest_pr(&[e("1", "a", "main"), e("1", "a", "refs/pr/3"), e("1", "a", "refs/pr/7")]), Some(7));
    assert_eq!(pr_in(&json!({ "pullRequestUrl": "https://huggingface.co/datasets/FIZL0/openmx-mods/discussions/12" })), Some(12));
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    assert_eq!(unbase64(&base64(&(0..=255).collect::<Vec<u8>>())), (0..=255).collect::<Vec<u8>>());
}

#[test]
fn an_upload_is_listed_installed_re_uploaded_and_taken_down() {
    let fake = Fake::start();
    let (dir, mods) = scratch("e2e");
    let s = Store::new(&fake.base, &dir, &mods);
    let song = |n: u8| (0..3000u32).map(|i| (i * 7 + n as u32) as u8).collect::<Vec<u8>>();
    let a = music(&mods, "a_music", "public-domain", "1.0.0", &song(1));
    let b = music(&mods, "b_music", "Made by its uploader", "1.0.0", &song(2));

    // signed out: nothing goes
    assert_eq!(upload(&s, &a), Up::Failed("Sign in first".into()));
    assert_eq!(sign_in(&s, TOKEN_OK), Ok("tester".into()));

    // the first upload opens a pull request, its zip by xet; the kept listing goes stale, and the
    // line says others see it once their Browse reads the store again (it keeps its listing an hour)
    s.list(true);
    until(&s, |e| matches!(e, Event::Listing(_)));
    let kept_at = || serde_json::from_slice::<serde_json::Value>(&std::fs::read(dir.join(CACHE)).unwrap()).unwrap()["at"].as_u64();
    assert_ne!(kept_at(), Some(0));
    let up = upload(&s, &a);
    assert!(matches!(&up, Up::Done(l) if l.contains("pull request #1") && l.contains("after Start on Browse")), "{up:?}");
    assert_eq!(kept_at(), Some(0), "an upload done marks Browse's listing stale");
    {
        let hub = fake.hub.lock().unwrap();
        let pr = &hub.prs[&1];
        assert_eq!((pr.author.as_str(), pr.open), ("tester", true));
        assert_eq!(pr.files.keys().collect::<Vec<_>>(), ["mods/a_music/meta.json", "mods/a_music/mod.zip"]);
        assert_eq!(hub.xorbs.len(), 1);
        assert!(hub.asked.iter().any(|a| a.ends_with("/xet-write-token/main?create_pr=1")), "the new PR's own door");
        assert!(!mods.join(".upload-a_music.zip").exists(), "the upload's zip is gone");
    }

    // another player's Browse lists it as tester's, unreviewed, and installs it
    let (dir2, mods2) = scratch("e2e-other");
    let other = Store::new(&fake.base, &dir2, &mods2);
    other.list(true);
    let listed = match until(&other, |e| matches!(e, Event::Listing(_))).into_iter().find_map(|e| if let Event::Listing(l) = e { Some(l) } else { None }) {
        Some(Ok(l)) => l,
        x => panic!("{x:?}"),
    };
    assert_eq!(listed.iter().map(|e| (e.key(), e.rev.as_str(), e.verified)).collect::<Vec<_>>(), [("tester/a_music".to_string(), "refs/pr/1", false)]);
    other.install(&listed[0]);
    let got = until(&other, |e| matches!(e, Event::Installed(..)));
    assert!(got.iter().any(|e| matches!(e, Event::Installed(_, Ok(_)))), "{got:?}");
    assert_eq!(std::fs::read(mods2.join("music/a_music/Aud/one.ogg")).unwrap(), song(1));

    // a new version goes over the copy on the same PR; a second mod joins that PR; the same zip again is skipped
    std::fs::write(a.dir.join("Aud/one.ogg"), song(3)).unwrap();
    let up = upload(&s, &a);
    assert!(matches!(&up, Up::Done(l) if l.contains("updated") && l.contains("#1")), "{up:?}");
    let up = upload(&s, &b);
    assert!(matches!(&up, Up::Done(l) if l.contains("#1")), "{up:?}");
    let up = upload(&s, &b);
    assert!(matches!(&up, Up::Skipped(l) if l.contains("on the store already")), "{up:?}");
    {
        let hub = fake.hub.lock().unwrap();
        assert_eq!(hub.prs.len(), 1, "one PR for the player, not one a mod");
        assert_eq!(hub.commits.len(), 3, "one commit a mod: {:?}", hub.commits);
        assert!(hub.commits[1].1.starts_with("Update mod"), "{:?}", hub.commits);
        let meta: Meta = serde_json::from_slice(&hub.prs[&1].files["mods/a_music/meta.json"]).unwrap();
        assert_eq!(meta.sha256, hex(&Sha256::digest(&hub.prs[&1].files["mods/a_music/mod.zip"])));
        assert_eq!(meta.author, "tester");
    }

    // Upload all: in turn, a status line each
    s.upload(vec![b.clone(), a.clone()]);
    let got = until(&s, |e| matches!(e, Event::Upload(id, up) if id == "a_music" && up.over()));
    assert!(got.iter().any(|e| matches!(e, Event::Upload(id, Up::Skipped(_)) if id == "b_music")), "{got:?}");
    assert!(got.iter().any(|e| matches!(e, Event::Upload(id, Up::Skipped(_)) if id == "a_music")), "{got:?}");

    // My public mods: both, on PR #1
    let all = mine(&s);
    assert_eq!(all.iter().map(|e| (e.meta.id.as_str(), e.rev.as_str())).collect::<Vec<_>>(), [("a_music", "refs/pr/1"), ("b_music", "refs/pr/1")]);
    // not another account's to take down
    let mut theirs = all[0].clone();
    theirs.meta.author = "someone".into();
    assert!(take_down(&s, &theirs, &all).unwrap_err().contains("not yours"));
    // one of two: out of the PR, which stays open
    let said = take_down(&s, &all[0], &all).unwrap();
    assert!(said.contains("taken out of your pull request #1"), "{said}");
    {
        let hub = fake.hub.lock().unwrap();
        assert!(hub.prs[&1].open);
        assert!(!hub.prs[&1].files.keys().any(|k| k.starts_with("mods/a_music/")));
    }
    let left = mine(&s);
    assert_eq!(left.len(), 1);
    // the last: the PR is closed
    let said = take_down(&s, &left[0], &left).unwrap();
    assert!(said.contains("closed"), "{said}");
    assert!(!fake.hub.lock().unwrap().prs[&1].open);
    assert_eq!(mine(&s), []);

    // a merged mod's take-down is a PR deleting it, for a maintainer
    {
        let mut hub = fake.hub.lock().unwrap();
        let files = hub.prs[&1].files.clone();
        hub.main = files;
    }
    let on_main = mine(&s);
    assert_eq!(on_main.iter().map(|e| (e.meta.id.as_str(), e.rev.as_str(), e.verified)).collect::<Vec<_>>(), [("b_music", "main", true)]);
    let said = take_down(&s, &on_main[0], &on_main).unwrap();
    assert!(said.contains("merges pull request #2"), "{said}");
    assert!(!fake.hub.lock().unwrap().prs[&2].files.keys().any(|k| k.starts_with("mods/b_music/")));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

#[test]
fn the_maintainers_index_and_card_go_on_main() {
    let fake = Fake::start();
    let (dir, mods) = scratch("index");
    let s = Store::new(&fake.base, &dir, &mods);
    assert_eq!(sign_in(&s, TOKEN_OK), Ok("tester".into()));
    let a = music(&mods, "a_music", "public-domain", "1.0.0", b"OggS a");
    assert!(matches!(upload(&s, &a), Up::Done(_)));
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let ix = rt.block_on(s.index_now()).unwrap();
    let none = |_: String| {};
    rt.block_on(s.commit(TOKEN_OK, "index", &[("index.json".into(), Blob::Bytes(ix.to_string().into_bytes()))], &[], To::Main, &none)).unwrap();
    rt.block_on(s.commit(TOKEN_OK, "card", &[("README.md".into(), Blob::Bytes(b"# openMX mods\n".to_vec()))], &[], To::Main, &none)).unwrap();
    let hub = fake.hub.lock().unwrap();
    assert_eq!(hub.main["README.md"], b"# openMX mods\n");
    // the index Browse reads: PR #1 at the head it read, its mod as its author's
    let read: super::super::Index = serde_json::from_slice(&hub.main["index.json"]).unwrap();
    assert_eq!(read.pulls[&1].commit, "c1-1");
    let heads = BTreeMap::from([(1, "c1-1".to_string())]);
    let got = parts(Some(read), vec![(1, "tester".into())], &heads);
    match &got[1] {
        Part::Have(l) => assert_eq!(l.iter().map(|e| e.key()).collect::<Vec<_>>(), ["tester/a_music"]),
        other => panic!("{other:?}"),
    }
    drop(hub);
    let _ = std::fs::remove_dir_all(&dir);
}

/// B181: a file bigger than a xorb goes up by xet from the disk in several, a key that ran out on the way
/// got again, and the store holds exactly its bytes; a file that is not what was packed never reaches a
/// shard, and a store that stays busy ends the upload with a plain line.
#[test]
fn a_big_zip_goes_up_by_xet_from_the_file() {
    let fake = Fake::start();
    let (dir, mods) = scratch("xet");
    let s = Store::new(&fake.base, &dir, &mods);
    let bytes = xet::tests::noise(40 << 20);
    let path = dir.join("big.zip");
    std::fs::write(&path, &bytes).unwrap();
    let oid = hex(&Sha256::digest(&bytes));
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let said = Mutex::new(Vec::new());
    let tell = |l: String| said.lock().unwrap().push(l);
    let b = Blob::File(path.clone(), bytes.len() as u64, oid.clone());
    fake.hub.lock().unwrap().stale_keys = 1;
    rt.block_on(s.xet_put(TOKEN_OK, "main", &oid, &b, "x/big.zip", &tell)).unwrap();
    {
        let hub = fake.hub.lock().unwrap();
        assert!(hub.lfs[&oid] == bytes, "the same bytes");
        assert_eq!(hub.xorbs.len(), 3);
        assert_eq!(hub.asked.iter().filter(|a| a.contains("/xet-write-token/")).count(), 2, "a key, and a new one when it ran out");
    }
    assert!(said.lock().unwrap().iter().any(|l| l.starts_with("Uploading big.zip: 1") && l.ends_with(" / 40 MB")), "{said:?}");

    let other = Blob::File(path, 600, "f".repeat(64));
    let e = rt.block_on(s.xet_put(TOKEN_OK, "main", &"f".repeat(64), &other, "x/big.zip", &tell)).unwrap_err();
    assert!(e.contains("changed while uploading"), "{e}");
    assert_eq!(fake.hub.lock().unwrap().lfs.len(), 1);
    {
        let mut hub = fake.hub.lock().unwrap();
        hub.fail_xorbs = 99;
        // F129: what it has is not sent, so nothing would be refused
        hub.xorbs.clear();
    }
    let e = rt.block_on(s.xet_put(TOKEN_OK, "main", &oid, &b, "x/big.zip", &tell)).unwrap_err();
    assert_eq!(e, "upload refused: 503 slow down, 4 times: Upload again to retry");
    let _ = std::fs::remove_dir_all(&dir);
}

/// B182: a refusal shows only Hugging Face's plain words, whether it puts them in `error` or in
/// `message` (as its git-lfs refusal does), and an answer that is not JSON as it came.
#[test]
fn a_refusal_shows_only_its_plain_words() {
    let fake = Fake::start();
    let (dir, mods) = scratch("refusal");
    let s = Store::new(&fake.base, &dir, &mods);
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let e = rt.block_on(s.call(s.client.post(format!("{}/datasets/{REPO}.git/info/lfs/objects/batch", fake.base)).bearer_auth(TOKEN_OK))).unwrap_err();
    assert_eq!(e, "400: Pull request LFS uploads without write access require the xet transfer adapter.");
    for (body, want) in [
        (r#"{"error":"not yours"}"#, "not yours"),
        (r#"{"error":"not yours","message":"other"}"#, "not yours"),
        (r#"{"error":"","message":"no room"}"#, "no room"),
        ("Bad gateway", "Bad gateway"),
        (r#"{"code":7}"#, r#"{"code":7}"#),
    ] {
        assert_eq!(says(body.as_bytes()), want);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// F129: Upload again after a late failure (every xorb there, the shard refused) sends no xorb, one the
/// store lost is the only one sent, and a key that ran out before the ask is got again.
#[test]
fn a_second_upload_sends_only_the_xorbs_the_store_lacks() {
    let fake = Fake::start();
    let (dir, mods) = scratch("xet-again");
    let s = Store::new(&fake.base, &dir, &mods);
    let bytes = xet::tests::noise(40 << 20);
    let path = dir.join("big.zip");
    std::fs::write(&path, &bytes).unwrap();
    let oid = hex(&Sha256::digest(&bytes));
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let b = Blob::File(path, bytes.len() as u64, oid.clone());
    let put = || rt.block_on(s.xet_put(TOKEN_OK, "main", &oid, &b, "x/big.zip", &|_| {}));
    let asked = |what: &str| fake.hub.lock().unwrap().asked.iter().filter(|a| a.starts_with(what)).count();
    let sent = || asked("POST /cas/v1/xorbs/");

    fake.hub.lock().unwrap().fail_shards = true;
    let e = put().unwrap_err();
    assert!(e.contains("Upload again to retry"), "{e}");
    assert_eq!((sent(), fake.hub.lock().unwrap().lfs.len()), (3, 0), "all sent, no file made");

    {
        let mut hub = fake.hub.lock().unwrap();
        (hub.fail_shards, hub.stale_asks) = (false, 1);
        hub.asked.clear();
    }
    put().unwrap();
    assert_eq!((sent(), asked("HEAD /cas/v1/xorbs/"), asked("GET /api/datasets/")), (0, 4, 2), "none sent; one ask again with a new key");
    assert!(fake.hub.lock().unwrap().lfs[&oid] == bytes, "the same bytes");

    {
        let mut hub = fake.hub.lock().unwrap();
        let one = hub.xorbs.keys().next().unwrap().clone();
        hub.xorbs.remove(&one);
        hub.lfs.clear();
        hub.asked.clear();
    }
    put().unwrap();
    assert_eq!(sent(), 1, "the one it lacks");
    assert!(fake.hub.lock().unwrap().lfs[&oid] == bytes, "the same bytes");
    let _ = std::fs::remove_dir_all(&dir);
}

/// P230: a texture pack of the player's own in `mods/textures/<id>/` is one of their mods, packs into a
/// zip Install's checks (and `textures`' pack reader) take, and goes up with its biggest texture as its
/// picture; a pack with no key-named texture doesn't pack.
#[test]
fn a_texture_pack_uploads() {
    let (dir, mods) = scratch("textures");
    let pack = mods.join("textures/my_pack");
    std::fs::create_dir_all(pack.join("textures/bikes")).unwrap();
    std::fs::write(pack.join("mod.json"), r#"{"standard": 1, "kind": "textures", "id": "my_pack", "name": "My Pack", "version": "1.0.0", "source": {"game": "MX Unleashed"}}"#).unwrap();
    let png = |w: u32, h: u32| {
        let mut b = Vec::new();
        let mut e = png::Encoder::new(&mut b, w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&vec![90; (w * h * 4) as usize]).unwrap();
        b
    };
    std::fs::write(pack.join("textures/bikes/frame-00000000000000aa.png"), png(64, 32)).unwrap();
    std::fs::write(pack.join("textures/small-00000000000000bb.png"), png(4, 4)).unwrap();
    let l = locals(&mods).into_iter().find(|l| l.id == "my_pack").expect("the pack is one of the player's mods");
    assert_eq!((l.kind, l.name.as_str(), l.source.as_str()), (Kind::Textures, "My Pack", "MX Unleashed"));
    let p = package(&mods, &l, "tester").unwrap();
    assert_eq!((p.meta.kind, p.meta.id.as_str()), (Kind::Textures, "my_pack"));
    let w = p.preview.as_deref().expect("a pack's picture");
    assert_eq!(decode_preview(w).map(|p| (p.width, p.height)), Some((64, 32)), "its biggest texture");
    drop(p);

    std::fs::remove_file(pack.join("textures/bikes/frame-00000000000000aa.png")).unwrap();
    std::fs::rename(pack.join("textures/small-00000000000000bb.png"), pack.join("textures/00000000000000bb.png")).unwrap();
    let why = package(&mods, &l, "tester").err().unwrap();
    assert!(why.contains("no textures"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// F85: a machine pack in `mods/machines/<id>/` packs with its own `preview.png` as its picture, and
/// one whose model doesn't read is refused before anything is sent.
#[test]
fn a_machine_pack_uploads() {
    let (dir, mods) = scratch("machines");
    let pack = mods.join("machines/my_fliers");
    std::fs::create_dir_all(&pack).unwrap();
    std::fs::write(pack.join("mod.json"), r#"{"standard": 1, "kind": "machine", "id": "my_fliers", "name": "My Fliers", "version": "1.0.0", "machine": "flier", "source": {"game": "MX vs. ATV Unleashed"}, "skins": [{"machine": "biplane", "name": "Red", "psg": "Red.psg"}]}"#).unwrap();
    let mut psg = [b"psg\0".as_slice(), &5u32.to_le_bytes(), &[0; 4 + 4 + 36]].concat();
    std::fs::write(pack.join("Red.psg"), &psg).unwrap();
    let mut png = Vec::new();
    let mut e = png::Encoder::new(&mut png, 64, 32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&[90; 64 * 32 * 4]).unwrap();
    std::fs::write(pack.join("preview.png"), png).unwrap();
    let l = locals(&mods).into_iter().find(|l| l.id == "my_fliers").expect("the pack is one of the player's mods");
    assert_eq!((l.kind, l.name.as_str()), (Kind::Machine, "My Fliers"));
    let p = package(&mods, &l, "tester").unwrap();
    assert_eq!((p.meta.kind, p.meta.id.as_str()), (Kind::Machine, "my_fliers"));
    assert_eq!(p.preview.as_deref().and_then(decode_preview).map(|p| (p.width, p.height)), Some((64, 32)));
    drop(p);
    psg.truncate(30);
    std::fs::write(pack.join("Red.psg"), &psg).unwrap();
    let why = package(&mods, &l, "tester").err().unwrap();
    assert!(why.contains("Red.psg"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// F85: a handling mod as the physics editor saves it packages; without its bike file it does not.
#[test]
fn a_handling_mod_uploads() {
    let (dir, mods) = scratch("handling_up");
    let folder = crate::phy_editor::Editor::new("Bike\\Race125P.phy", b"[Engine]\r\n").save(&mods, "Moon").unwrap();
    let l = locals(&mods).into_iter().find(|l| l.id == "phy_moon").expect("the mod is one of the player's mods");
    let p = package(&mods, &l, "tester").unwrap();
    assert_eq!((p.meta.kind, p.meta.id.as_str(), p.meta.version.as_str()), (Kind::Handling, "phy_moon", "1.0.0"));
    drop(p);
    std::fs::remove_file(folder.join("race125p.phy")).unwrap();
    let why = package(&mods, &l, "tester").err().unwrap();
    assert!(why.contains("race125p.phy"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- P241: worlds ------------------------------------------------------------------------------

/// P241: a small world of the player's own in `mods/tracks/<id>`, as openmx-mods' stitch lays one
/// out: two generated tiles, the first named `tile` (as an installed track may be), and a join.
fn world(mods: &Path, id: &str, tile: &str) -> Local {
    use game_sim::tiles::generate;
    let dir = mods.join("tracks").join(id);
    let write = |rel: &str, b: &[u8]| {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b).unwrap();
    };
    let height = |x: u32, z: u32| 40.0 + f64::from((x * 7 + z * 3) % 11);
    let mut listed = Vec::new();
    for (i, (name, cells, spacing)) in [(tile, (4u32, 3u32), 9.0f32), ("w_two", (2, 2), 4.5)].into_iter().enumerate() {
        let stem = format!("T{i}");
        write(&format!("tiles/{name}/mod.json"), format!(r#"{{"standard": 1, "kind": "track", "id": "{name}", "name": "Tile {name}", "source": {{"game": "Made by me"}}, "version": "1.0.0", "author": "me", "permission": "public-domain", "todo": []}}"#).as_bytes());
        let scene = format!("[SceneInfo]\r\nSceneName=Tile {name}\r\nDefaultStartPosition=100.00,40.00,100.00\r\nDefaultStartDirection=1.00,0.00,0.00\r\n[Environment]\r\nTerrainFile={stem}.trn\r\nTerrainWidth={}\r\nTerrainBreadth={}\r\nTerrainWidthScale={spacing:.2}\r\nTerrainBreadthScale={spacing:.2}\r\n", cells.0, cells.1);
        write(&format!("tiles/{name}/Env/{stem}/{stem}.scn"), scene.as_bytes());
        write(&format!("tiles/{name}/Env/{stem}/{stem}.ps2.trn"), &generate::terrain(name, cells, spacing, height, |_, _| 1));
        listed.push(format!(r#"{{"tile": "{name}", "at": [{}.0, 0.0], "keep": [0, 0, {}, {}]}}"#, 1000 * i, cells.0 * 16 - 1, cells.1 * 16 - 1));
    }
    write("joins/j0/j0.ps2.trn", &generate::terrain("j0", (3, 1), 6.0, height, |_, _| 1));
    let json = format!(
        r#"{{"standard": 1, "kind": "world", "id": "{id}", "name": "World {id}", "category": "World", "source": {{"game": "Combined", "games": ["Made by me"]}}, "version": "1.0.0", "author": "me", "permission": "public-domain", "tiles": [{}], "joins": [{{"join": "j0", "at": [600.0, 0.0]}}], "drop": [], "sky": "{tile}", "spawn": {{"tile": "{tile}"}}, "todo": []}}"#,
        listed.join(", ")
    );
    write("mod.json", json.as_bytes());
    local_of(&dir, "tracks").expect("the world is one of the player's mods")
}

/// P241: a small made world packs, goes up by xet (its first xorb refused once and sent again), is in the
/// maintainer's index as a world, and another player's Browse lists it as a world with its size and
/// installs it into `mods/tracks/<id>`, where the shell's world reader reads it and Free Ride lists it
/// — beside an installed track of the same id as one of its tiles, each read from its own folder.
#[test]
fn a_made_world_goes_up_and_comes_back_a_world() {
    let fake = Fake::start();
    let (dir, mods) = scratch("world");
    let s = Store::new(&fake.base, &dir, &mods);
    assert_eq!(sign_in(&s, TOKEN_OK), Ok("tester".into()));
    let l = world(&mods, "my_world", "shared_tile");
    assert_eq!((l.kind, l.name.as_str(), l.category.as_str()), (Kind::World, "World my_world", "World"));
    assert_eq!(locals(&mods).iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), ["my_world"], "a world's tiles are not mods of their own");

    fake.hub.lock().unwrap().fail_xorbs = 1;
    s.upload(vec![l.clone()]);
    let got = until(&s, |e| matches!(e, Event::Upload(id, up) if id == "my_world" && up.over()));
    let up = got.iter().rev().find_map(|e| if let Event::Upload(_, up) = e { Some(up.clone()) } else { None }).unwrap();
    assert!(matches!(&up, Up::Done(line) if line.contains("pull request #1")), "{up:?}");
    let lines: Vec<&str> = got.iter().filter_map(|e| if let Event::Upload(_, Up::Working(l)) = e { Some(l.as_str()) } else { None }).collect();
    assert!(lines.iter().any(|l| l.contains("cut short, sending it again")), "{lines:?}");
    let zip = {
        let hub = fake.hub.lock().unwrap();
        assert_eq!((hub.xorbs.len(), hub.fail_xorbs), (1, 0), "the refused one sent again");
        let meta: Meta = serde_json::from_slice(&hub.prs[&1].files["mods/my_world/meta.json"]).unwrap();
        assert_eq!((meta.kind, meta.category.as_str()), (Kind::World, "World"));
        hub.prs[&1].files["mods/my_world/mod.zip"].clone()
    };

    // the maintainer's index lists it as a world
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let ix = rt.block_on(s.index_now()).unwrap();
    assert_eq!(ix["entries"][0]["meta"]["kind"], "world", "{ix}");

    // another player, who has a track of a tile's id installed already
    let (dir2, mods2) = scratch("world-other");
    let other = Store::new(&fake.base, &dir2, &mods2);
    let theirs = mods2.join("tracks/shared_tile");
    std::fs::create_dir_all(theirs.join("Env")).unwrap();
    std::fs::write(theirs.join("mod.json"), r#"{"standard": 1, "kind": "track", "id": "shared_tile", "name": "Their own", "source": {"game": "Made by them"}, "version": "1.0.0", "author": "them", "permission": "public-domain", "todo": []}"#).unwrap();
    std::fs::write(theirs.join("Env/THEIRS.scn"), "[SceneInfo]\r\nSceneName=Theirs\r\n").unwrap();
    other.list(true);
    let listed = match until(&other, |e| matches!(e, Event::Listing(_))).into_iter().find_map(|e| if let Event::Listing(l) = e { Some(l) } else { None }) {
        Some(Ok(l)) => l,
        x => panic!("{x:?}"),
    };
    assert_eq!(listed.len(), 1);
    let e = &listed[0];
    assert_eq!((e.meta.kind, e.meta.kind.tab(), e.meta.size, e.meta.category_word().as_str()), (Kind::World, Some(0), zip.len() as u64, "World"), "on Tracks, as a world, with its size");
    assert_eq!(Store::have(e, &other.stamps(), &other.own_ids()), crate::modstore::Have::No, "a tile's id is not the world's");
    other.install(e);
    let got = until(&other, |ev| matches!(ev, Event::Installed(..)));
    assert!(got.iter().any(|ev| matches!(ev, Event::Installed(_, Ok(_)))), "{got:?}");

    let w = crate::worlds::find(&mods2, "my_world").expect("the shell reads the installed world");
    assert_eq!((w.tile_count, w.pieces.len()), (2, 3));
    assert!(w.pieces.iter().all(|p| p.dir.starts_with(mods2.join("tracks/my_world"))), "every piece from the world's own folder");
    assert_eq!(crate::worlds::listed(&mods2), [("my_world".to_string(), "World my_world".to_string())], "Free Ride lists it");
    assert_eq!(crate::track_mods::find(&mods2, "shared_tile").map(|t| t.stem), Ok("THEIRS".into()), "their own track is left as it was");
    for rel in ["tiles/shared_tile/Env/T0/T0.ps2.trn", "joins/j0/j0.ps2.trn"] {
        assert_eq!(std::fs::read(mods2.join("tracks/my_world").join(rel)).unwrap(), std::fs::read(l.dir.join(rel)).unwrap(), "{rel}");
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

/// P282: a world going up with no picture of its own has the still the shell kept of it baked into its
/// folder as `previews/track.png`, so the zip carries it and whoever downloads it shoots none; one
/// with its own keeps it.
#[test]
fn an_upload_with_no_picture_carries_one() {
    let (dir, mods) = scratch("bake");
    let l = world(&mods, "pic_world", "pic_tile");
    let still = crate::track_previews::still(&mods, "pic_world");
    std::fs::create_dir_all(still.parent().unwrap()).unwrap();
    let png = game_render::png::encode_rgb(16, 9, &[90; 16 * 9 * 3]);
    std::fs::write(&still, &png).unwrap();
    let own = crate::track_previews::own(&mods, "pic_world");
    assert!(!own.exists());
    let p = package(&mods, &l, "tester").expect("packs");
    assert_eq!(std::fs::read(&own).unwrap(), png, "baked into the mod's folder");
    let zip = std::fs::read(mods.join(".upload-pic_world.zip")).unwrap();
    assert!(zip.windows(crate::track_previews::OWN.len()).any(|w| w == crate::track_previews::OWN.as_bytes()), "and in its zip");
    assert!(p.preview.is_some());
    drop(p);
    // its own is kept as it is, the still not put over it
    let mine = game_render::png::encode_rgb(4, 4, &[7; 48]);
    std::fs::write(&own, &mine).unwrap();
    assert_eq!(crate::track_previews::bake(&mods, "pic_world", None), Ok(false));
    assert_eq!(std::fs::read(&own).unwrap(), mine);
    // with no still and none to shoot, none, and nothing half-made left
    std::fs::remove_file(&own).unwrap();
    std::fs::remove_file(&still).unwrap();
    assert!(crate::track_previews::bake(&mods, "pic_world", None).is_err());
    assert!(!own.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// P241: MX Unleashed's worlds are built off each player's own disc: a copy of one in `tracks/` is
/// not offered for upload, and nor is the stitcher's `cache/`.
#[test]
fn the_disc_built_worlds_are_not_offered_for_upload() {
    let (dir, mods) = scratch("disc-worlds");
    world(&mods, "world_mxu", "mxu_free06");
    world(&mods, "world_mxu_free", "mxu_free07");
    let cache = crate::disc_worlds::cache_dir(&mods, "world_mxu").join("key");
    std::fs::create_dir_all(cache.join("joins")).unwrap();
    std::fs::copy(mods.join("tracks/world_mxu/mod.json"), cache.join("mod.json")).unwrap();
    world(&mods, "my_world", "my_tile");
    assert_eq!(locals(&mods).iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), ["my_world"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// P241: a world over the store's caps is refused before a byte is packed or sent, in plain words.
/// Its files are sparse: their sizes are what the caps read.
#[test]
fn a_world_over_the_caps_is_refused_before_upload() {
    let fake = Fake::start();
    let (dir, mods) = scratch("world-caps");
    let s = Store::new(&fake.base, &dir, &mods);
    assert_eq!(sign_in(&s, TOKEN_OK), Ok("tester".into()));
    let l = world(&mods, "big_world", "big_tile");
    for i in 0..4 {
        std::fs::File::create(l.dir.join(format!("tiles/big_tile/Env/T0/fill{i}.dat"))).unwrap().set_len(MAX_FILE).unwrap();
    }
    let asked = fake.hub.lock().unwrap().asked.len();
    let up = upload(&s, &l);
    assert!(matches!(&up, Up::Failed(why) if why.contains("too big for the store") && why.contains("3.8 GB")), "{up:?}");
    let hub = fake.hub.lock().unwrap();
    assert_eq!(hub.asked.len(), asked, "nothing asked of the store: {:?}", &hub.asked[asked..]);
    assert!(!mods.join(".upload-big_world.zip").exists(), "nothing packed");
    drop(hub);

    // one file over the most one may be
    for i in 0..4 {
        std::fs::remove_file(l.dir.join(format!("tiles/big_tile/Env/T0/fill{i}.dat"))).unwrap();
    }
    std::fs::File::create(l.dir.join("tiles/big_tile/Env/T0/fill.dat")).unwrap().set_len(MAX_FILE + 1).unwrap();
    let why = files_of(&l.dir).unwrap_err();
    assert!(why.contains("one file of a store mod is 1.0 GB at most"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}
