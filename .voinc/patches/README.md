# Patches

Hand-made source changes applied after `.voinc/rebrand.sh` on every upstream
sync. The sync workflow (P2) regenerates the `voinc` branch as:

1. `git checkout -B sync-upstream <newest vX.Y.Z tag>`
2. restore `.voinc/` from the previous `voinc` tip
3. `./.voinc/rebrand.sh` (mechanical branding; also deletes `android/` and
   upstream's release/deploy/iOS/installer workflows by filename, renames
   the embedded `site/public/skill.md` commands, and copies this fork's
   README, NOTICE, CONTRIBUTING and brand assets)
4. `git apply` P1–P6 and P14 in numeric (`sort -V`) order — never a bare glob, which
   would apply P10/P11 before P6
5. `cargo metadata` (refreshes `Cargo.lock` for P6's dependencies; P6 carries
   no lock hunk) and a best-effort `VOINC_UPDATE_LABS_JSON=1` labs.json
   regeneration
6. `cargo fmt --all` (there is no fmt patch any more)
7. `git apply` P9–P13 in numeric order, then `cargo fmt --all` again

Goldens are not a patch either: before merging a sync PR, regenerate them on
Linux (`VOINC_UPDATE_GOLDENS=1 cargo test --locked --bin voinc rune_ui`),
look at every changed image, commit the PNGs on the sync branch, and refresh
`docs/images/history.png` / `docs/images/output.png` from the matching
golden renders (`rune-history-light.png` / `rune-output-light.png`).

Generating a patch: make the change by hand on the rebranded tree, then

```sh
git diff -- <paths> > .voinc/patches/<name>.patch
git checkout -- <paths>
git apply .voinc/patches/<name>.patch   # verify it round-trips
```

Patches are diffs against the state the workflow applies them in (see the
table), so regenerate P9/P10/P11 against a tree that already has P1–P6 and
the fmt pass, in a throwaway worktree, and verify the whole set round-trips:
fresh worktree at the tag → restore `.voinc/` → rebrand → patches in workflow
order → `diff -rq` against the branch (excluding `.git .voinc target
tests/golden site/src/labs.json Cargo.lock`).

| Patch | What it does |
| --- | --- |
| `P1-disable-upstream-updater.patch` | The inherited self-updater checks Anomaly's release service manifest, which serves Hex releases. Its checks now stay off unless `VOINC_RELEASE_BASE_URL` (HTTPS only) names an origin that serves a Voinc manifest; without it the app reports updates unavailable and updates arrive through GitHub releases instead. |
| `P2-own-workflows.patch` | Adds only `.github/workflows/sync-upstream.yml` (daily cron, also dispatchable: finds the newest upstream `vX.Y.Z` tag, regenerates the `voinc` branch as above, fast-forwards `main` only after the PR exists, opens a PR). Upstream-only workflow *deletions* live in `rebrand.sh` by filename — never as patch hunks, which drift. Kept as-is: `compile.yml` (PR compile check), `check-{linux,macos,windows}.yml`, `build-desktop.yml` (workflow_call, reused by P3), `agent-policy.yml`. The repository's default branch must be `voinc`: scheduled workflows read the default branch's copy of the file, and the pristine `main` mirror carries no workflows. |
| `P3-release-workflow.patch` | Adds `.github/workflows/release.yml` and widens `scripts/set-crate-version.sh`. The release workflow publishes one GitHub release per tag `v<upstream>-voinc.<n>` (e.g. `v3.8.0-voinc.1`): `plan` validates the tag and resolves the commit it points at (peels annotated tags); `build` reuses `build-desktop.yml` for Linux x64/ARM64 (executables + `.deb` + `.rpm`) and Windows x64/ARM64 (`.exe`/`.com`); `build-macos` builds an ad-hoc-signed `Voinc.app` on `macos-26` (unsigned v1: no Developer ID, no DMG, no sign job); `publish` downloads every artifact, verifies the digests its jobs reported, renames the app zip to `voinc-<version>-macos-arm64.zip`, writes one `SHA256SUMS` over all assets, and runs `gh release create --latest` with notes covering the unsigned builds (Gatekeeper/SmartScreen), the upstream release link, and Hugging Face model downloads. `workflow_dispatch` rehearses: it builds the dispatched commit and publishes only when the `publish` input is set (then it targets the built commit when the tag does not exist yet). `set-crate-version.sh` accepts the fork's `X.Y.Z-voinc.N` (and keeps `0.0.0-dev-N` and upstream's `X.Y.Z-beta.N`); without this the release builds could not stamp their version, and the strict-semver counter (`0|[1-9][0-9]*`) rejects leading zeros. The same widening applies to the version validators in `scripts/build-linux.sh` and `scripts/build-windows.sh`, which re-check the stamped version (the first `v3.8.0-voinc.1` release died there). No macOS build in GitHub Actions for now (this account's macOS runner quota stopped assigning runners in Dec 2026): there is no build-macos job, publish needs only plan+build, and the notes omit the macOS zip — restore the job from git history when macOS runners assign again. The binaries stay unsigned on Windows (no Authenticode); the updater itself stays off (P1) since no manifest origin is configured. |
| `P4-fork-identity.patch` | Fork-facing metadata the mechanical rebrand deliberately leaves pointing upstream (it protects anoma.ly URLs, the word "Anomaly", and upstream conversation links): `packaging/linux/nfpm.yaml` (maintainer and vendor are the fork, homepage is the fork repository, and the package-managed-install comment no longer promises an update command from the release service); `packaging/windows/voinc.iss` (a fresh AppId GUID so the fork never collides with an installed upstream Hex in Apps & Features, fork publisher, and fork support URL); `packaging/aur/PKGBUILD` (fork maintainer, description names the community fork and disambiguates against the AUR `hex` dump tool, and the comment says the release's asset URLs instead of the release service's); `.github/ISSUE_TEMPLATE/config.yml` (the contact link points at the fork README, and the `blob/dev/` links — a branch this fork does not have — point at `voinc`). `CONTRIBUTING.md` is not a patch: upstream deleted theirs, so the fork's lives in `.voinc/CONTRIBUTING.md` and the rebrand copies it. |
| `P6-google-transcribe.patch` | Google Transcribe: Google's Gemini speech models in the cloud behind the person's own Gemini API key, as a Labs feature (`labs.google_transcribe`, off by default, Models group; key setting `google_transcribe.api_key`, else `VOINC_GOOGLE_API_KEY`, entered on the Labs card). A catalog entry that never downloads ("Google Transcribe (Gemini)", every language, streams, never recommended, available only with the lab on and a key answering; a saved choice survives and the listener runs its usual fallback). Dictation rides one Gemini Live WebSocket per capture through the engine's stream machinery, generalized to `transcription::stream_feed::StreamFeed` with `&mut dyn` at the drive sites, so every stream rule — deadlines, interim text, whole-clip fallback — is the GGUF streams'; batch REST over the Interactions API (`store: false`, word-timed annotations, client-side 30-minute segment splitting because Google truncates past it silently while reporting completed) serves fallback whole clips, meeting chunks, and `voinc transcribe` files. The saved vocabulary rides as `customVocabulary` only while the vocabulary boost is on (`dictation::vocabulary::biasing_terms`, the same gate Parakeet's bias keeps). Skip live streaming (`google_transcribe.batch_only`, off by default, on the card while the feature is on) leaves the live session out of dictation: the engine opens no stream and each capture transcribes the whole clip by batch, and saving the choice tells the engine to re-read its streams (`Command::PublishStreams`). The cloud runtime's installs are the key, not a download: Linux's model worker and the shared preparation gate their verify/download on a GGUF runtime, the download bail names each runtime truthfully, and a pending Linux listen retries with new settings, so saving the key starts it. The picker lists Google Transcribe while its lab is on even before a key answers — the row names the key in amber and takes no action button, and the General pane's Speech-model row names the key instead of offering a download — with the render reading `labs::google_transcribe_in(&settings)` rather than the applied labs state, so fixture scenes stay race-free beside the goldens and accessibility tests; scenes `picker-google` and `google-settings` pin both renders. The card's key field saves through the shared draft mechanism behind an `api_key_open` gate (`labs::Store`): an unopened store projects nothing, so another editor's draft save never touches the key, a first key pasted into the field commits once typing pauses, and a cleared field clears it — the original seed sentinel conflated "no saved key" with "unopened", so a first key could never be saved through the field (`the_labs_api_key_draft_saves_and_clears` in `src/rune_ui/tests.rs`). The key is stored in the OS keychain (`transcription::gemini::key_store`, keyring 3.6.3: apple-native, windows-native, and the Secret Service via zbus plus Rust crypto on Linux — no system dbus library), never in settings.json: the `google-key-in-keychain` migration moves a first key in once, saves leave it out unless the keychain is unavailable (then it self-heals), every load re-seeds the in-memory field from the store, and `voinc settings get`/`list` answer "saved in your system's keychain" instead of the key; the card's field shows dots (`.secure()`) and is sized to the card at 280. New dependencies: `tungstenite` 0.28 (handshake over `native-tls`), `base64` 0.22, and `keyring` 3.6.3 (the lock is refreshed by the workflow, not carried here). Docs: `docs/google-transcribe.md`, linked from `docs/README.md` (upstream deleted the old `docs/features/` tree in 3.5). Fork-owned code that upstream growth pushed over the code-shape file cap lives in its own submodules (`transcription::local_transcriber::wrapper`, `rune_ui::labs::google_transcribe`, `app_settings::google_transcribe`); `scripts/file-size-exceptions.txt` carries deliberate ceilings for `app_settings.rs` and the three monolithic i18n tables. |
| `P9-test-repairs.patch` | Finishes the rebrand where its rename rules have known gaps, so `scripts/check` is green on the fork: test literals the mechanical pass left half-renamed (`src/rune_ui/capture_capsule/feed.rs`'s `ses_HEX` session, `src/rune_ui/capture_capsule/flow.rs`'s typed `["v","o","i","n","c"]` search letters and caret), the sidebar footer accessibility test (the fork's wider "Quit Voinc" wraps under the version at upstream 3.9's sidebar width) and the settings-search catalog entry for the GNOME-without-portal shortcuts row (upstream never registered it; it only renders on a GNOME session), and binary hunks marking the 8 hicolor icons with the `X-Hex-Managed=true` tEXt chunk `linux::icons::managed()` and `install-linux.sh` both grep for. Its hunks are diffs against base+P1–P6+fmt, so regenerate it in a throwaway worktree at that state: copy the changed files over from the `voinc` branch, run `python3 .voinc/managed-mark.py packaging/linux/icons/hicolor/*/apps/*.png`, then `git diff --binary > .voinc/patches/P9-test-repairs.patch`. Re-derive the repair list by running the test suite on the rebranded tree — half-renamed literals are a moving class (the scene-script `\nhex` gap is fixed in `rebrand.sh` itself, not here). |
| `P10-live-text-lines.patch` | Labs › Live text's plate wraps over up to ten lines instead of one: the whole in-progress transcription is one paragraph (committed words in the text colour, speculative ones faint through a text span), past `WORD_BUDGET` (600) characters the oldest words give way with "…" cut between words — CJK prose, with no separators, cuts between characters, and a remnant too small to show a word (`MIN_TAIL`) gives way entirely — while the pill grows with the text and hugs the side the HUD is on (`Plate::hug_bottom`, from `Spot::hugs_bottom()`), with Rune's `max_lines` (its line-clamp, "…" ending the last line) as the visual safety clamp. Code only: upstream deleted the docs it used to update. Its hunks are diffs against base+P1–P6+P9+fmt (`src/rune_ui/live_text.rs` only). |
| `P11-google-live-cumulative.patch` | Google Transcribe's Live session asks for SMART mode, where Google's finalized `inputTranscription` is the complete updated document for the session so far, not a per-turn fragment. `State::hear` now replaces that document instead of appending to it; joining turns duplicated a longer capture's opening ("A. B. A. B. C." — history entry 39, and entries 26/29/31). Interim text still replaces the current hypothesis, an unfinalized turn's speculation still commits at the turn end (a later finalization replaces it), and an empty finalization is ignored so a spurious empty turn cannot wipe a dictation. Adds fixture-event regression tests in `src/transcription/gemini/live.rs` and updates `docs/google-transcribe.md`. Its hunks are a plain diff against the branch after P6..P10. |

| `P12-racing-connect.patch` | Socket connects race their addresses (`src/net/connect.rs`): ureq's geometric per-address budget let a blackholed IPv6 family (DNS often answers IPv6 first) spend the whole connect timeout before IPv4 was tried, and the Gemini Live socket tried only the first address, so Google Transcribe dictation timed out on such networks while curl (which races) worked. Attempts start 250 ms apart with families interleaved, first success wins; the batch agent, loopback agent, downloads, and the Live socket all race, through a local mirror of ureq's unexported `TcpTransport`. Since upstream 3.9 the agents keep upstream's interleaved address resolver (`src/net/families.rs`) and, on Windows, its proxy sign-in connector, with racing TCP in their place in the chain. Diffed against the branch after P6..P11; the sync workflow applies it in Phase 2 (post-fmt). |
| `P13-linux-clipboard-secret.patch` | Linux transient pastes carry the secret marker (`x-kde-passwordManagerHint=secret`) wherever Voinc owns the selection itself, so clipboard managers (CopyQ, Klipper) do not record the transcript during the restore window (`src/linux/clipboard.rs`, `src/linux/paste.rs`, `docs/linux.md`). Distilled from direct voinc commit `99043b424`, which no patch carried — regeneration silently dropped it until the v3.9.1 merge restored it. Diffed against the branch after P6..P12; Phase 2. |
| `P14-compile-no-macos.patch` | Removes compile.yml's macOS leg while macOS builds are disabled in GitHub Actions (Blacksmith macOS runners queue indefinitely for this repo); the Linux and Windows compile legs remain. Diffed against the rebranded tree; applied in Phase 1. |

Deleted in the v3.8.0 sync: `P7-rebrand-fmt.patch` (the workflow's
`cargo fmt --all` passes replaced it) and `P8-rebrand-goldens.patch` (goldens
are regenerated wholesale on Linux and committed on the sync branch; a
149-file binary patch cannot survive an upstream release). The old P5
(brand assets) was absorbed into `rebrand.sh` §3b long ago.

The fork's brand assets are not a patch: `.voinc/rebrand.sh` section 3b copies
the logo and the derived icon set (Linux hicolor sizes, Windows `.ico`/tray
raster, the macOS Icon Composer layer, `.github/assets/voinc-icon.png`)
from `.voinc/assets/` over upstream's artwork on every sync. Derivation rules
and the regeneration recipe live in [`.voinc/assets/README.md`](../assets/README.md).
The same goes for the fork's README, NOTICE and CONTRIBUTING: they are
maintained as `.voinc/README.md`, `.voinc/NOTICE.md` and
`.voinc/CONTRIBUTING.md` and copied to the tree root by the rebrand
(`.voinc/` itself is restored from the previous tip, never patched), so
edit them there — a patch hunk on a root copy would be overwritten by the
next sync.

## Deferred (not patched yet)

- `.github/release/install-linux.sh` and `scripts/release-aur.sh` /
  `packaging/homebrew/voinc.rb` still read the upstream release service
  (anoma.ly manifest and ed25519 signature). Nothing in the fork calls them
  today (P2 deleted the workflows that did); rewrite them for GitHub
  releases before advertising a one-line install or an AUR/Homebrew package.
- The Inno Setup installer is not wired to any workflow in v1; P4 fixed its
  identity for later.
- macOS/Windows code signing, and a P1-style updater origin if the fork ever
  serves a manifest.
- `android/` is deleted by the rebrand (the fork ships desktop only);
  `ios/`, `tools/` and `crates/hex-typing/` stay pristine-excluded. Revisit
  only if the fork ever ships a mobile build.
