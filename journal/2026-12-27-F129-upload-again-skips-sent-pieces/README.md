# F129 — an upload again skips the pieces the store already has

A second upload after a late failure no longer sends the whole mod.zip again. The uploader asks the store about each xorb first and leaves out the ones it has. The shard and the commit are still sent. Follow-up of B181.

## Why

- After a late failure, the upload sent the whole mod.zip again, even though most of its xorbs were already on the store.
- Packing the same mod again gives the same bytes. `pack_telling` writes fixed 1980 dates and sorts the files, so the xorbs come out the same.

## What changed

- `crates/openmx/src/modstore_xet.rs`: before each xorb (a piece of up to 16 MiB), the uploader sends `HEAD /v1/xorbs/default/{hash}`. Hugging Face's CAS API docs call this "Head Xorb" (huggingface.co/docs/xet/api).
  - Answer 200: the xorb is on the store, so it is not sent.
  - Answer 401 (key ran out): the uploader gets a new key and asks again, once.
  - Any other answer, or no answer in 20 s: the xorb is sent as before. So the ask can never fail an upload.
- Cost: one small request per 16 MiB on a first upload.
- Not used: the chunk deduplication query. The docs say it answers for chunks "tracked by global deduplication". I think in practice that means chunks from registered shards (my guess, not tested). A late failure leaves xorbs with no shard, so it would miss them. Upload grants (`POST /v1/xorb-grants`) also say when a xorb exists, but they need a CRC-64 and a second upload path. More than this needed.
- Tried and dropped: taking a xorb's length for the shard from the HEAD reply's Content-Length. Live, it said 10144 for 10008 sent. I take the extra 136 bytes to be a footer the server adds. So the uploader keeps its own length.

## Tests

- `crates/openmx/src/modstore_up_tests.rs`, new `a_second_upload_sends_only_the_xorbs_the_store_lacks`, on a fake store:
  - A 40 MiB file. The shard is refused, so the first upload fails late.
  - Upload again: no xorb is sent, with one 401 on an ask.
  - With one xorb removed from the fake store, only that one is sent.
  - The bytes are the same each time.
- `a_big_zip_goes_up_by_xet_from_the_file` now empties the fake store's xorbs before its busy-store part. Otherwise those xorbs would be skipped.

## Live checks on the store (2026-12-27)

- Read only:
  - HEAD on a xorb of `mods/elev_glamis`: 200.
  - HEAD on a made-up hash: 404.
- As mxunleashed, a 10,008-byte xorb of random bytes, sent with no shard:
  - HEAD before the send: 404. After: 200.
  - Bad key: 401.
- No commit was made. PR #1 is unchanged. The small unreferenced xorb stays on the store.

## Results

- `cargo test -p openmx --bins modstore -- --include-ignored --skip the_reference_files`: 42 passed, 0 failed.
- With the ask made to always say no, the new test fails, as it should.

## Not verified

- A whole upload on the real store that fails late and is uploaded again. Only the ask and the xorb send were run live. The shard sent is the same as before.
