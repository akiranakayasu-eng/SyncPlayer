# Footage sharing (still protocol 1)

Draft for `docs/protocol.md`, after "Show sharing". The master hands its footage (the movie files themselves) to every follower that lacks it or has an older copy, so a show can be moved to new boxes by switching them on. Decided by Akira 2026-12-02 ("マスターが素材を送る").

Status: **the protocol of record is `docs/protocol.md` "Footage sharing" of SyncPlayer (PR #29, the Mac master)**; this file is SyncBox's side of it. SyncBox's own master (`box/footage.py`, tested between two boxes) serves the same endpoints, and a SyncBox follower takes footage from either: from a Mac master by the show port, from a SyncBox master also by the beacon's `fs`.

Where SyncBox differs from the Mac master (2026-12-02, reconciled):
- **`fs` is a SyncBox extra.** The Mac master does not send it. A follower without `fs` in the beacon asks the beacon's source address on `dv` (else `sh.port`), 47802, and looks at the list every ~5 s. `fs.rev` only saves that polling.
- **`sha256` may be absent** in the list (the Mac master hashes in the background). A follower treats such a file as *waiting* (state `waiting`, not a `warn`), asks again in ~3 s, and fetches nothing until the hash is there.
- Same limits as the Mac master: 4 file transfers at once, `503` above, 10 s without progress closes. The Mac also answers `HEAD`, `Accept-Ranges` and `X-SHA256`; a SyncBox follower does not need them (it takes the hash from the list).
- The Mac master offers only the movies and masks of its open show; a SyncBox master offers every plain file of its footage folder. SyncBox settings: `shareDir`, `footagePort`, `fetch`, `fetchAll`, `fetchMBps`, `fetchReserveMB` (see README).

## Same rules as Show sharing
Same TCP port (the beacon's `sh.port` / `dv`, 47802), HTTP/1.0 `GET`, read only, **no key** (a closed exhibition network), answers closed after sending. Nothing is written on the master.

## Beacon
- **Field `fs`** (optional): `{ "rev": first 16 hex chars of the SHA-256 of the manifest bytes, "n": number of files, "port": 47802 }`. Present only while the master has a footage folder to share (off by default; the master's setting turns it on). Old followers ignore it.

## Manifest
`GET /footage HTTP/1.0` → `200`, `Content-Type: application/json`, `Content-Length`, the JSON, close. At most 64 KB and 500 files; the same 4-connection limit and 3 s deadline as `/show`.

```json
{ "v": 1, "files": [ { "name": "movie.mp4", "size": 26967488, "sha256": "<64 hex>" } ] }
```

- `name` is a plain file name: no `/`, no `\`, no `..`, not starting with `.`, at most 200 bytes, UTF-8. A follower refuses any other name.
- Only regular files directly in the footage folder are listed (no sub-folders).
- The master hashes a file once and remembers the hash with its size and modification time, so a manifest is cheap. A file that is still being written (size or time changed in the last 2 s) is left out.

## File
`GET /footage/<percent-encoded name> HTTP/1.0` → `200` (or `206` for `Range: bytes=<from>-`, so an interrupted transfer continues), `Content-Type: application/octet-stream`, `Content-Length`, the bytes, close. Unknown or invalid name: `404`. A name that changed since the manifest: the follower notices by the hash and fetches again.

- At most **4 file transfers at once** (as the Mac master) (a third gets `503`); no 3 s deadline, instead **10 s without a byte in either direction** closes the connection.
- The master may send slowly: it keeps at least one beacon and clock reply in every 0.2 s (the sync traffic has priority over the files).

## Follower
Which files: the movie names this machine plays (SyncBox: its `movie`; a show: every movie and mask name in the show). Optionally every file in the manifest (`fetchAll`).

1. When `fs.rev` differs from the last one taken from this master, fetch the manifest (not more than once a second, retry after 2 s).
2. For each wanted name: if there is no local file of that name, or its size or SHA-256 differs from the manifest, it is **fetched**; if the manifest does not have the name, the ping's `warn` says `素材がない: name`.
3. Check free space first: `size` + 1 GB must fit, else `warn` = `容量不足: name`, nothing is written.
4. Write to `<name>.part` in the footage folder, **continue** it with `Range` when `<name>.part` is from the same manifest entry, hash the finished file, and only if it matches `rename` it over the old file (atomic). A mismatch deletes the `.part` and tries again later (`warn` = `素材が壊れている: name`).
5. **Do not disturb a show that is playing.** A missing movie is fetched at full speed (there is nothing to play). A newer copy of a movie that is playing is fetched slowly (a limit in MB/s, default 8) and swapped in **at the next loop point**, with a re-seek to the schedule.
6. The follower keeps what it has when the master goes away, and never deletes a file because the master does not list it.

## Limits and safety
- The master serves only its footage folder; names are checked on both sides (no path can leave the folder).
- A file larger than 64 GB is not offered. The follower stops a transfer that runs past the size in `Content-Length`.
- No key: anyone on the network can read the footage. Use a closed network; a later version may sign the beacon with a shared key (see "Open points").

## What the ping tells (no new fields)
`warn` carries the problems above (`素材がない`, `容量不足`, `素材が壊れている`). Progress is not a problem and is not in `warn`; SyncBox shows it on its own status page (and a master that wants to show it may ask `GET /devices` in a later version).
