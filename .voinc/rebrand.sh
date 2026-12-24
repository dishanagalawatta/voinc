#!/usr/bin/env bash
# .voinc/rebrand.sh - regenerate voinc branding from a pristine upstream tree.
#
# Branch model:
#   main  = pristine mirror of anomalyco/hex (fast-forward only, no local commits)
#   voinc = main + one generated rebrand commit (this script) + small hand patches
#           (.voinc/patches/*.patch, applied by the sync workflow)
#
# Regeneration used by .github/workflows/sync-upstream.yml:
#   git checkout -B voinc main
#   git checkout <previous voinc tip> -- .voinc    # restore this tooling
#   ./.voinc/rebrand.sh
#
# The script is idempotent on the tree it itself produces (except the
# README/NOTICE copies, which are overwritten from .voinc/). It must run
# BEFORE .voinc/patches/*.patch, as the recipe above does: the content pass
# cannot tell upstream Hex references inside fork-authored files (the P1-P4
# updater.rs, workflows, and packaging identity) from mechanical leftovers,
# so an in-place re-run on a patched tree rewrites them. On a patched tree,
# restore those files from git before running this script again.
set -euo pipefail
cd "$(dirname "$0")/.."

say() { printf '%s\n' "$*"; }

# ---------------------------------------------------------------------------
# 1. Rename tracked files whose names carry the product identity.
# ---------------------------------------------------------------------------
say "== file renames =="
renamed=0

# The fork ships desktop only (macOS, Windows, Linux): upstream's Android
# tree (added in Hex 3.5) is not carried. Its only references outside the
# tree are in crates/hex-typing and tools/typing-lm, which stay pristine
# (excluded below) and are not built by the desktop workspace. iOS stays:
# desktop code include_str!s two of its Swift files (cleanup tests).
if [ -d android ]; then
  git rm -rq android
  say "  (deleted android/: the fork ships desktop only)"
fi

# Upstream-only workflows the fork replaces or never runs: its release and
# deploy pipelines (the fork releases through P3's release.yml on
# v<upstream>-voinc.<n> tags and does not deploy the site), the iOS release,
# and the Windows installer workflows (P3 ships plain executables). Deleting
# by filename here -- not by patch hunk -- so upstream edits to these files
# can never break a sync. Kept: compile.yml, check-*.yml, build-desktop.yml
# (reused by P3), agent-policy.yml.
for wf in aur-check deploy release release-ios release-typescript \
          test-builds windows-installer windows-installers \
          windows-setup-engine; do
  git rm -rq --ignore-unmatch ".github/workflows/$wf.yml"
done
say "  (deleted upstream-only workflows; kept compile/check-*/build-desktop/agent-policy)"

# anomaly.hex* -> io.voinc.voinc* (desktop entries, icons, service units, ...)
while IFS= read -r -d '' f; do
  d="${f//anomaly.hex/io.voinc.voinc}"
  if [ "$f" != "$d" ] && [ ! -e "$d" ]; then
    mkdir -p "$(dirname "$d")"
    git mv "$f" "$d"
    say "  $f -> $d"
    renamed=$((renamed + 1))
  fi
done < <(git ls-files -z | grep -zZ 'anomaly\.hex' || true)

# term-hex-N.wav vocabulary fixtures -> term-voinc-N.wav
while IFS= read -r -d '' f; do
  d="${f//term-hex-/term-voinc-}"
  if [ "$f" != "$d" ] && [ ! -e "$d" ]; then
    mkdir -p "$(dirname "$d")"
    git mv "$f" "$d"
    say "  $f -> $d"
    renamed=$((renamed + 1))
  fi
done < <(git ls-files -z | grep -zZ 'term-hex-' || true)

# artifact-hex-*.json capture fixtures -> artifact-voinc-*.json (the include_str
# paths in look.rs follow the general rename, the file names must too; their
# contents hold no product name).
while IFS= read -r -d '' f; do
  d="${f//artifact-hex-/artifact-voinc-}"
  if [ "$f" != "$d" ] && [ ! -e "$d" ]; then
    mkdir -p "$(dirname "$d")"
    git mv "$f" "$d"
    say "  $f -> $d"
    renamed=$((renamed + 1))
  fi
done < <(git ls-files -z | grep -zZ 'artifact-hex-' || true)

# Explicit product-file renames (keep internal names like crates/capture/src/hex.rs).
while IFS='|' read -r src dst; do
  [ -z "$src" ] && continue
  if [ -e "$src" ] && [ ! -e "$dst" ]; then
    mkdir -p "$(dirname "$dst")"
    git mv "$src" "$dst"
    say "  $src -> $dst"
    renamed=$((renamed + 1))
  fi
done <<'EOF'
packaging/windows/hex.iss|packaging/windows/voinc.iss
skills/hex|skills/voinc
skills/hex-personal-commands|skills/voinc-personal-commands
.github/release/hex.entitlements|.github/release/voinc.entitlements
.github/assets/hex-icon.png|.github/assets/voinc-icon.png
docs/plans/capture-in-hex.md|docs/plans/capture-in-voinc.md
EOF

# Any remaining product-named files at a path-segment start: hex.<ext>, hex-<name>
# (crates/capture's internal hex.rs module, the rune-ui plan images, and the
# always-pristine trees — site, sdk, release-notes — stay).
while IFS= read -r -d '' f; do
  case "$f" in
    crates/capture/*) continue ;;
    crates/hex-typing/*) continue ;;
    docs/plans/rune-ui/*) continue ;;
    docs/releases/*) continue ;;
    docs/specs/hex-words.md) continue ;;
    .voinc/*) continue ;;
    site/*) continue ;;
    sdk/*) continue ;;
    ios/*) continue ;;
    tools/*) continue ;;
    release-notes/*) continue ;;
  esac
  d=$(printf '%s' "$f" | sed -E 's#(^|/)hex([.-])#\1voinc\2#g')
  if [ "$f" != "$d" ] && [ ! -e "$d" ]; then
    mkdir -p "$(dirname "$d")"
    git mv "$f" "$d"
    say "  $f -> $d"
    renamed=$((renamed + 1))
  fi
done < <(git ls-files -z | grep -zZ -E '(^|/)hex[.-]' || true)

say "  ($renamed files renamed)"

# ---------------------------------------------------------------------------
# 2. Content transforms on text files.
# ---------------------------------------------------------------------------
say "== content transforms =="

# Exclusions: upstream's site, release history, published SDK, locks, licenses,
# the pristine mobile/typing trees (ios/, tools/, crates/hex-typing/), and
# published release notes (docs/releases/ -- historical records upstream
# forbids rewriting; docs/specs/hex-words.md defines the mobile .hexwords
# format the pristine iOS tree still speaks).
# .github IS in scope so env names (HEX_* -> VOINC_*) stay consistent between
# workflows and build scripts; our sync patches replace workflows wholesale.
mapfile -d '' FILES < <(
  git ls-files -z |
    grep -zZv -E '(^|/)(site|release-notes|sdk|\.voinc|ios|tools)(/|$)' |
    grep -zZv -E '^(crates/hex-typing|docs/releases)/' |
    grep -zZv -E '^docs/specs/hex-words\.md$' |
    grep -zZv -E '^(Cargo\.lock|flake\.lock|LICENSE|LICENSE\.*)$' |
    grep -zZv -E '^THIRD_PARTY_NOTICES\.md$' |
    grep -zZv -E '\.(png|PNG|icns|ico|jpg|jpeg|webp|gif|svgz|woff2?|ttf|otf|eot|mp3|wav|ogg|flac|m4a|mp4|mov|heic|bin|dat|der|node|so|dylib|a|rlib|pdf|zip|gz|tgz|br|7z|jar|cur|ani|psd|blend)$' || true
)

if [ "${#FILES[@]}" -gt 0 ]; then
  printf '%s\0' "${FILES[@]}" | xargs -0 -r perl -0777 -i -pe '
    my %m; my $n = 0;
    # --- protect (mask) tokens that must keep their exact upstream spelling ---
    s{<!-- voinc-fork-banner start -->.*?<!-- voinc-fork-banner end -->\n?}{ $m{"B".++$n}=$&; "\x01B$n\x01" }sge;  # banner text written by this script
    s{(github\.com/anomalyco/hex/(?:issues|pull|discussions)\S*)}{ $m{"P".++$n}=$1; "\x01P$n\x01" }ge;  # upstream conversation links
    s{anomalyco/hex}{dishanagalawatta/voinc}g;                             # our repo replaces theirs
    s{(github\.com/anomalyco\S*)}{ $m{"G".++$n}=$1; "\x01G$n\x01" }ge;      # upstream deps: rune, transcribe.cpp, taps
    s{([\w.-]*anoma\.ly\S*)}{ $m{"A".++$n}=$1; "\x01A$n\x01" }ge;           # upstream service URLs and prose
    s{(com\.kitlangton\.[hH]ex\d?(?:\.[\w-]+)*)}{ $m{"K".++$n}=$1; "\x01K$n\x01" }ge;  # legacy bundle ids
    s{(downloads\.hex\.kitlangton\.[\w.-]+)}{ $m{"D".++$n}=$1; "\x01D$n\x01" }ge;      # legacy download host
    s{(\@kitlangton/hex\b)}{ $m{"T".++$n}=$1; "\x01T$n\x01" }ge;            # upstream npm package
    s{(x-hex-[a-z-]+)}{ $m{"X".++$n}=$1; "\x01X$n\x01" }ge;                 # local API header names
    s{(X-Hex-[A-Za-z-]+)}{ $m{"Y".++$n}=$1; "\x01Y$n\x01" }ge;              # icon PNG text chunk
    s{\b(Hexagon\w*)\b}{ $m{"H".++$n}=$1; "\x01H$n\x01" }ge;                # shape words, not the product
    s{^(\s*(?:pub\s+)?mod\s+)hex(\s*;)}{ $m{"M".++$n}=$&; "\x01M$n\x01" }gme;          # capture crate module name
    s{^(use\s+crate::hex;)}{ $m{"U".++$n}=$1; "\x01U$n\x01" }gme;
    s{(build-hex-microphone-driver\.sh)}{ $m{"D".++$n}=$1; "\x01D$n\x01" }ge;              # script keeps its upstream name
    # --- renames, most specific first ---
    s{anomaly\.hex}{io.voinc.voinc}g;                                      # app id / bundle id / portal id
    s{anomaly-hex-identity}{voinc-identity}g;                              # settings migration key
    s{\bANOMALY_}{VOINC_}g;                                                # const prefix
    s{\bHEX_}{VOINC_}g;                                                    # env var prefix
    s{hex:notes}{voinc:notes}g;                                            # meeting Markdown marker
    s{hex://}{voinc://}g;                                                  # deep-link scheme
    s{\bdefineHexConfig\b}{defineVoincConfig}g;                            # the exported config helper name
    s{\bHex\b}{Voinc}g;                                                    # display name
    s{\bHEX\b}{VOINC}g;                                                    # display name caps
    s{(?<![0-9A-Za-z_])hex(?![0-9A-Za-z_:])}{voinc}g;                      # binary name, paths, CLI, dirs
    s{"hex: }{"voinc: }g;                                                  # quoted error prefixes: the CLI and the console helper
    s{ find hex: }{ find voinc: }g;                                        # the same prefix mid-sentence
    # Fork additions. The onboarding scene DSL keyword is `voinc` (its .scene
    # fixtures and keyword arms follow the general rule above), so finish what
    # the `:` lookahead keeps in that one file: the struct-field declarations
    # and initializers it survives on, and the `\nhex` escape inside its Rust
    # string fixtures (the lookbehind reads the escape `n` as a word
    # character). The rune colour parser is library API and keeps its own
    # name: undo the general rule where it appears.
    if ($ARGV =~ m{/onboarding_kit/(scene_script|typing)\.rs$|/versus/stage_fx\.rs$}) {
      s{(?<![0-9A-Za-z_])hex: (?!f64)}{voinc: }g;
      s{(\\n)hex( )}{${1}voinc${2}}g;
    }
    if ($ARGV =~ m{/linux/gnome_shortcuts\.rs$}) {
      s{(fn install\(settings: &AppSettings, )hex: }{${1}voinc: }g;
    }
    if ($ARGV =~ m{/rune_ui/meeting_capsules/panel\.rs$}) {
      s{(fn agent_prompt\()hex: }{${1}voinc: }g;
    }
    if ($ARGV =~ m{/pause_casing\.rs$}) {
      s{    "hebrew",\n    "voinc",\n}{    "hebrew",\n};
      s{(    "vietnamese",\n)}{${1}    "voinc",\n};
    }
    if ($ARGV =~ m{/suppression/secure_input\.rs$}) {
      s{b"Voinc!"}{b"Voic"};
    }
    if ($ARGV =~ m{/windows/input/foreground\.rs$}) {
      s{(fn blocks_hooks\(foreground: Elevation, )hex: }{${1}voinc: }g;
    }
    if ($ARGV =~ m{/screenshots/system_shortcut/replacement\.rs$}) {
      s{\b(self|backup)\.voinc(\.change\b)}{$1.hex$2}g;
      s{^(\s*)voinc,$}{$1hex: voinc,}gm;
    }
    s{rune::color::voinc\(}{rune::color::hex(}g;
    # --- restore protected tokens ---
    s{\x01([ABGKPDTPXYHMU])(\d+)\x01}{ $m{$1.$2} }ge;
  '
fi
say "  (done: ${#FILES[@]} files)"

# site/public/skill.md is embedded by agent_install.rs and shipped to coding
# agents, so its `hex ...` command examples must name voinc even though
# site/ stays pristine. Same protections as the main pass (anoma.ly URLs and
# upstream conversation links keep their spelling; the bare repo URL becomes
# the fork's, as everywhere else).
if [ -f site/public/skill.md ]; then
  perl -0777 -i -pe '
    my %m; my $n = 0;
    s{(github\.com/anomalyco/hex/(?:issues|pull|discussions)\S*)}{ $m{"P".++$n}=$1; "\x01P$n\x01" }ge;
    s{anomalyco/hex}{dishanagalawatta/voinc}g;
    s{(github\.com/anomalyco\S*)}{ $m{"G".++$n}=$1; "\x01G$n\x01" }ge;
    s{([\w.-]*anoma\.ly\S*)}{ $m{"A".++$n}=$1; "\x01A$n\x01" }ge;
    s{\bHex\b}{Voinc}g;
    s{\bHEX\b}{VOINC}g;
    s{(?<![0-9A-Za-z_])hex(?![0-9A-Za-z_:])}{voinc}g;
    s{\x01([PGA])(\d+)\x01}{ $m{$1.$2} }ge;
  ' site/public/skill.md
  say "  (site/public/skill.md commands renamed for the fork)"
fi

# ---------------------------------------------------------------------------
# 2b. Cargo.lock: rename the workspace's own package entries.
# ---------------------------------------------------------------------------
# The lock stays byte-for-byte upstream everywhere else (dependency checksums
# keep their exact spelling), but the workspace's entries are the rebrand.
# The root package's block is the one named "hex" whose `version` line is
# followed by a `dependencies` list (the registry hex crate has a `source`
# line there instead); the console helper crate (crates/console) was renamed
# by the content pass above, so its entry follows. With a single registry hex
# crate in the graph, cargo stores its dependency edges without a version
# qualifier while upstream's lock qualifies them as "hex 0.4.3" — leaving
# that would make cargo rewrite the lock after every sync. Finally, cargo
# writes package blocks in ascending name order, so the renamed entries must
# land where cargo itself would put them, not where they sat upstream.
# Idempotent: after the renames no such entry remains.
say "== Cargo.lock workspace entries =="
if [ -f Cargo.lock ] \
  && grep -q '^name = "hex"$\|^name = "hex-console"$' Cargo.lock; then
  perl -0777 -i -e '
    $_ = <>;
    s{^name = "hex"\nversion = "([^"]*)"\ndependencies}{name = "voinc"\nversion = "$1"\ndependencies}mg;
    s{^name = "hex-console"$}{name = "voinc-console"}mg;
    my $hex_pkgs = () = /^name = "hex"$/mg;
    s{"hex 0\.4\.3"}{"hex"}g if $hex_pkgs == 1;
    my $at = index($_, "[[package]]");
    if ($at >= 0) {
      my $head = substr($_, 0, $at);
      my $body = substr($_, $at);
      my @blocks = split /(?=\[\[package\]\])/, $body;
      shift @blocks if @blocks && $blocks[0] eq "";
      @blocks = sort {
        (($a =~ /^name = "([^"]*)"/m)[0] // "")
          cmp (($b =~ /^name = "([^"]*)"/m)[0] // "")
      } @blocks;
      $_ = $head . join "", @blocks;
    }
    print;
  ' Cargo.lock
  grep -q '^name = "voinc"$' Cargo.lock \
    || { echo "Cargo.lock workspace rename failed" >&2; exit 1; }
  say "  (renamed the workspace entries and re-sorted)"
else
  say "  (nothing to rename)"
fi

# ---------------------------------------------------------------------------
# 3. Voinc-owned files that replace upstream counterparts.
# ---------------------------------------------------------------------------
cp .voinc/README.md README.md
cp .voinc/NOTICE.md NOTICE.md
cp .voinc/CONTRIBUTING.md CONTRIBUTING.md
say "== copied .voinc/README.md, .voinc/NOTICE.md and .voinc/CONTRIBUTING.md =="

# Fork banner at the top of AGENTS.md (idempotent). The markers delimit the
# block and the content transforms mask it, so a later run never rewrites the
# banner's own text.
if [ -f AGENTS.md ] && ! grep -q 'voinc-fork-banner start' AGENTS.md; then
  tmp=$(mktemp)
  {
    printf '<!-- voinc-fork-banner start -->\n'
    printf '# Voinc\n\n'
    printf '> **VOINC FORK NOTE.** Voinc is a community fork of Anomaly'"'"'s Hex (MIT).\n'
    printf '> `main` is a pristine mirror of upstream release tags; the `voinc` branch applies\n'
    printf '> `.voinc/rebrand.sh` (which also copies the fork'"'"'s brand assets from\n'
    printf '> `.voinc/assets/`) plus `.voinc/patches/*`. The architecture and invariant\n'
    printf '> sections below describe the inherited codebase and still apply; sections about\n'
    printf '> Hex'"'"'s own development process (PRs to `dev`, signing, the release service,\n'
    printf '> goldens policy) describe upstream, not this fork.\n'
    printf '>\n'
    printf '> Fork essentials: `scripts/check` (fmt, clippy, code-shape, nextest) is the\n'
    printf '> local gate; window changes regenerate goldens with\n'
    printf '> `VOINC_UPDATE_GOLDENS=1 cargo test --locked --bin voinc rune_ui` on Linux\n'
    printf '> in the same change. Releases are tagged `v<upstream>-voinc.<n>` on the\n'
    printf '> `voinc` branch and built by `.github/workflows/release.yml` (P3); the\n'
    printf '> daily sync lives in `sync-upstream.yml` (P2) + `.voinc/patches/`. GitHub\n'
    printf '> macOS builds are disabled for now (runner quota); releases are\n'
    printf '> Linux/Windows.\n'
    printf '> New or user-requested features land in Labs, off by default.\n'
    printf '<!-- voinc-fork-banner end -->\n\n'
    cat AGENTS.md
  } > "$tmp"
  mv "$tmp" AGENTS.md
  say "== AGENTS.md fork banner added =="
fi

# Fork note at the top of docs/releasing.md (idempotent, marker-delimited
# like the banner above): the document describes upstream's release-service
# pipeline, which the fork does not run (P3 publishes GitHub releases
# directly, Linux/Windows only while macOS CI builds are disabled).
if [ -f docs/releasing.md ] && ! grep -q 'voinc-fork-note' docs/releasing.md; then
  tmp=$(mktemp)
  {
    head -1 docs/releasing.md
    printf '\n> **VOINC FORK NOTE.** <!-- voinc-fork-note -->This document describes upstream Voinc'"'"'s release-service pipeline. The fork does not run it: `.github/workflows/release.yml` (P3) builds Linux/Windows and publishes a GitHub release directly, with no macOS build in GitHub Actions for now (runner quota, Dec 2026). Signing, the release service, and the package-manager jobs below are upstream-only.\n'
    tail -n +2 docs/releasing.md
  } > "$tmp"
  mv "$tmp" docs/releasing.md
  say "== docs/releasing.md fork note added =="
fi

# ---------------------------------------------------------------------------
# 3b. Fork brand assets: the logo and every icon asset derived from it.
# ---------------------------------------------------------------------------
# The fork's mark (a fountain-pen nib with a voice waveform) lives as canonical
# copies in .voinc/assets/ and is copied over the tree's image files on every
# sync, replacing upstream's hexagon artwork wherever it appears. The same
# bytes are committed on the voinc branch, so an in-place re-run changes
# nothing. Sizes below 64 px and the tray use the nib subpath alone: at those
# sizes the waveform bars merge into noise. Derivation rules and the
# regeneration recipe: .voinc/assets/README.md.
say "== fork brand assets =="
mkdir -p assets/logo resources/windows resources/linux app/AppIcon.icon/Assets .github/assets
for size in 16x16 24x24 32x32 48x48 64x64 128x128 256x256 512x512; do
  mkdir -p "packaging/linux/icons/hicolor/$size/apps"
  cp .voinc/assets/icons/hicolor/$size/apps/io.voinc.voinc.png \
    "packaging/linux/icons/hicolor/$size/apps/io.voinc.voinc.png"
done
for f in voinc.ico tray-32.rgba; do
  cp .voinc/assets/windows/$f "resources/windows/$f"
done
cp .voinc/assets/logo/logo.svg assets/logo/logo.svg
cp .voinc/assets/logo/logo-transparent.svg assets/logo/logo-transparent.svg
cp .voinc/assets/macos/AppIcon-Image.png app/AppIcon.icon/Assets/Image.png
cp .voinc/assets/voinc-icon.png .github/assets/voinc-icon.png
cp .voinc/assets/linux/tray-symbolic.svg resources/linux/tray-symbolic.svg
cp .voinc/assets/icons/menubar-idle@2x.png assets/icons/menubar-idle@2x.png
cp .voinc/assets/icons/menubar-recording@2x.png assets/icons/menubar-recording@2x.png
say "  (copied the logo and icon set from .voinc/assets/)"

# ---------------------------------------------------------------------------
# 4. Residual report (review input; not a hard gate).
# ---------------------------------------------------------------------------
say "== residual brand tokens in scope (should be explainable) =="
git grep -n 'anomaly\.hex' -- ':!site' ':!release-notes' ':!sdk' ':!.voinc' ':!Cargo.lock' ':!ios' ':!tools' ':!crates/hex-typing' ':!docs/releases' || true
git grep -nE '\bHex\b' -- ':!site' ':!release-notes' ':!sdk' ':!.voinc' ':!Cargo.lock' ':!ios' ':!tools' ':!crates/hex-typing' ':!docs/releases' | head -20 || true
git grep -nE '\bhex\b' -- ':!site' ':!release-notes' ':!sdk' ':!.voinc' ':!Cargo.lock' ':!ios' ':!tools' ':!crates/hex-typing' ':!docs/releases' | grep -vE 'hex_|hex::|Hexagon|kitlangton|x-hex-|X-Hex-|mod hex|use crate::hex' | head -30 || true

say "== rebrand complete =="
