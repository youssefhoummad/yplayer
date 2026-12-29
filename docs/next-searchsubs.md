# SearchSubs (dialogs/SearchSubs.qml) — what to build, and the rule it is held to

Parent's rule, verbatim: "keep the original's rule exactly. The key comes from OPENSUBTITLES_API_KEY, else keys.json
beside the binary; with neither, the dialog shows the same 'Online subtitle search is not available in this build.'
state with the account field hidden. Do not invent a key, do not stub a fake search, and do not make it look like it
works."

## The reference's pieces (all of them, so nothing is invented)
- `qt/src/subtitles.cpp:45-70` — the key: `qEnvironmentVariable("OPENSUBTITLES_API_KEY")`, else
  `applicationDirPath()/keys.json`. `online` is false when neither gives a key.
- `qt/qml/dialogs/SearchSubs.qml` — the dialog: title "Search subtitles online", maxWidth 720, one Close button.
  - `.osbar`: the title field (width = row - 130 - 8 - search button - 8), a 130px languages field, the primary
    Search button. The title comes from `subs.query(it.name)`; the languages field starts from
    `langCodes(Settings.subLang)` joined with ", ", or the locale's two letters.
  - the two-letter-codes hint line, then the status line, then `.osresults`: rows 52 tall, radius 6, panel2 on hover,
    name in Theme.text, a muted line "LANG · title (year) · N downloads", an accentSoft "Fits this file" pill when
    `match`, a panel3 "HI" pill when `hi`, and a primary Download button (Downloading… while that row runs, disabled
    while any row runs).
  - the account block, `visible: subs.online`: either "Logged in to OpenSubtitles as %1." or the 20-downloads line,
    then Username/Password (Password uses echoMode Password) and a primary Log in, or a ghost Log out when logged in,
    then the login message line.
  - the eight error strings in `errors` (nokey, auth, limit, login, expired, busy, network, server, write) - use the
    reference's words exactly.
- `panels.js searchSubtitles` opens it; `subtitles.cpp` does search/download/login over QNetworkAccessManager.

## What this port has
- `ureq` 2 (tls + gzip) is already a dependency, so an HTTP client exists; nothing calls it yet.
- `src/subtitles.rs` has `lang_codes`, `lang_name`, `siblings`, `sibling_text`, `parse_vtt`, `load_async` — everything
  the dialog needs after a download lands.
- `subLang` already exists in both row tables (quick panel and settings).
- No dialog is registered for it and no "Search subtitles" row exists in the subtitles menu yet.

## Order of work
1. `src/ui/search_subs.rs` on the `NewPlaylist` pattern (`open`, `focus`, `Out::{None,Close}`), with the frame the
   other dialogs draw (DialogBox head 50 / body 18 / foot 56).
2. The key rule in `src/subtitles.rs` (or a small `os` module): env var, then `keys.json` beside the binary; expose
   `online()` and the user/token state. With no key: status = the nokey string, the account block hidden, and the
   search fields still drawn (the reference draws them; only the account block is hidden).
3. The subtitle menu row that opens it, in the reference's position.
4. Search, then download, then login, each a background thread that posts its result back the way the other worker
   threads in this port do (no new pattern).
5. Prove it with frames in this order: no key (the nokey state), a key present but a search that returns results, and a
   download that lands and plays. The last two need a real key, so they wait for one; do not fake them.
