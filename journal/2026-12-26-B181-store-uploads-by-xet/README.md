# B181 — store uploads now use Hugging Face's xet transfer

Mod uploads work again for players without write access to the store. The uploader now speaks Hugging Face's xet protocol, which the store requires for those uploads. Tested against a fake store, and on the real one with a test mod on PR #1, which was taken off again.

## Why it broke

- Since some time after 2026-12-01, Hugging Face refuses a git-lfs upload for a pull request from an account that cannot write to FIZL0/openmx-mods. That is every player.
- P383a first saw it on 2026-12-26.
- F88's check did not miss it. Its uploads worked on 2026-12-01; Hugging Face changed the rule after that.
- Reproduced, failing on main before the fix (dabea3a41, debug build): `openmx --mod-store-admin --token FILE upload MODS b181_xet_test` got `Upload test not uploaded: 400`, "Pull request LFS uploads without write access require the xet transfer adapter", and `1 of 1 failed`.

## What changed

- New `crates/openmx/src/modstore_xet.rs`: the xet upload, written by hand from Hugging Face's xet docs. The official hf-xet crates bring a large runtime, so they were not used.
- Removed the old git-lfs upload code (`lfs_put`, `Blob::body`).
- Dependencies: added `gearhash` 0.1.4; `blake3` was already in the lock. In reqwest, the `stream` feature was dropped. In tokio, `fs` was dropped and `time` was added.
- A file is read 16 MiB at a time. The bytes read are checked against the packed sha256 before the file is registered.
- A request is tried up to 4 times when it is cut short, on 429 or 5xx, and with a fresh key on 401.
- Not done: deduplication lookup and compression. Both are optional, and a mod.zip is already packed.
- Two details the docs leave out (the first from xet-core-structures 1.8.2, the second seen in the reference shard):
  - The hash tree groups its nodes: up to 9 per group, and a group ends at a node whose last 64-bit number divides by 4, from the third node on.
  - The sha256 in a shard is stored with each 8 bytes reversed.

## Tests

- `modstore_up_tests.rs`: the fake store now refuses git-lfs with the 400 and accepts xet uploads. It checks hashes, lengths and the sha256 of the rebuilt file.
  - A 40 MiB file goes up in 3 xorbs, with a key that runs out on the way.
  - A changed file and an always-busy store each end in one plain error line.
- `modstore_xet_tests.rs`: file hashes match those hf_xet 1.8.2 makes for three files.
- An ignored test builds Hugging Face's reference shard byte for byte (dataset xet-team/xet-spec-reference-files, 63 MB, not kept). Run by hand with `XET_REFERENCE`; it passes.
- Store tests with `--include-ignored`: 42 passed, 0 failed.
- The web build compiles: `WEB_FAST=1 tools/web.sh`.

Tried and wrong: the reference test first failed because it filled in the xorb's length as sent. The reference leaves that field at 0, since the xorb was never uploaded. The test was wrong, not the code. The docs say the field is the uploaded length.

## Live check on the store

Run with `--mod-store-admin` and a temporary copy of the mxunleashed token. The copy was deleted afterwards.

- Upload of `b181_xet_test` (1 MB): "is up on your pull request #1". Downloaded back from PR #1, 312,132 bytes, sha256 matches the store's list.
- Re-upload with a second song (21 MB): "updated (21 MB) on your pull request #1". Went up as two xorbs. Downloaded back, sha256 matches.
- Taken off with a commit on PR #1 that deletes only `mods/b181_xet_test`. Done with huggingface_hub as mxunleashed, because `--mod-store-admin` has no take-down command.
  - The store went from 115 mods to 114. Only that one is gone. PR #1 is still open.
  - PR #1's history keeps those commits.

## Seen, left alone

- Hugging Face puts some refusals in `message`. The uploader reads only `error`, so a player would see raw JSON for those.

## Not verified

- An upload from the web page in a browser. Only the web build was compiled, and the upload server asked whether another site's page may post to it (a CORS preflight): it says yes.
- An upload from the game's own upload screen. Only `--mod-store-admin` was run, which uses the same upload code.
- An upload that opens a new pull request on the real store. Only the key for it was asked for and given. The fake store covers the rest.
- A real slow or broken connection. Only the fake store's refusals were tried.
