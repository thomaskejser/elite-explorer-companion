---
name: install-deploy
description: Build, check and publish the Explorers Companion installer - the MSI with the app and its reference data - as a GitHub release with a SHA256SUMS file. Use when asked to release, publish, upload, ship or deploy the installer or a new version, or to put a new seed (reference data) in players' hands.
---

# Publish the installer

The installer is distributed as a release on the public GitHub repo, `thomaskejser/elite-explorer-companion`.
Step 5 is the only one that knows the site: to distribute somewhere else, change that step.

- The release holds two files: `ExplorersCompanion-<version>.msi` and `SHA256SUMS`.
- The MSI is not signed, so Windows warns the player; the checksum is how they verify the download.
- GitHub refuses a release file of 2 GiB or more. The MSI is about 530 MB.
- **Publishing is public and cannot be fully taken back.**
  Run steps 1 to 4 freely, then show the user the version, the commit, the seed's date, the size and the notes, and publish only after they say yes.

Run everything in Git Bash from the repo root.

## 1. Check what will be released

```bash
git fetch
git status -sb
gh auth status
grep -m1 '^version' overlay/Cargo.toml
gh release list
ls -l seed/elite_mapping_seed.duckdb
```

- **The tree must be clean and level with `origin/main`**: the MSI is built from the files on disk, so another session's half-finished edit would ship.
  If it is not, ask its owner (`ListAgents`) to commit; never stash or commit their work.
- **The version must be new.**
  If `v<version>` is already released, raise `version` in `overlay/Cargo.toml`, run `(cd overlay && cargo update -p explorers-companion --offline)` so `Cargo.lock` follows, then commit and push both.
  A release with only new data needs a new version too.
- **The seed must be as new as the data the user wants to ship.**
  If the model was refreshed since the seed was built, run `python etl/build_seed.py`; it needs the model free of other handles.

The seed must hold nothing of the commander's. Every count here must be 0:

```bash
python - <<'EOF'
import duckdb
con = duckdb.connect("seed/elite_mapping_seed.duckdb", read_only=True)
for (t,) in con.execute("SELECT table_name FROM duckdb_tables() WHERE schema_name = 'main'").fetchall():
    print(t, con.execute(f'SELECT count(*) FROM main."{t}"').fetchone()[0])
print(con.execute("SELECT id, built_utc::VARCHAR FROM model.seed_info").fetchall())
EOF
```

## 2. Build

```bash
./build-app.sh --installer
```

- It takes about seven minutes, most of it compressing the seed, and five more when DuckDB has to compile first, so run it in the background.
- It leaves `overlay/target/release` alone, so the overlay may keep running.
- The result is `overlay/target/dist/installer/ExplorersCompanion-<version>.msi`.

## 3. Check it as a player's machine would run it

This unpacks the MSI without installing it, then runs the packed exe against a copy of the packed seed with an empty user profile and no way to download anything.
Set `WORK` to a new, empty folder in the scratchpad, written as `C:/...`.
The outer parentheses matter: they stop the check at its first failure.

```bash
(
set -euo pipefail
WORK=<scratchpad>/release-check
VERSION=$(grep -m1 '^version' overlay/Cargo.toml | cut -d'"' -f2)
MSI=overlay/target/dist/installer/ExplorersCompanion-$VERSION.msi
mkdir -p "$WORK/home"
powershell -NoProfile -Command "\$p = Start-Process msiexec -Wait -PassThru -ArgumentList '/a \"$(cygpath -w "$PWD/$MSI")\" /qn TARGETDIR=\"$(cygpath -w "$WORK/unpacked")\"'; exit \$p.ExitCode"
APP=$(dirname "$(find "$WORK/unpacked" -name explorers-companion.exe)")
cp "$APP/elite_mapping_seed.duckdb" "$WORK/state.duckdb"
USERPROFILE=$(cygpath -w "$WORK/home") HTTP_PROXY=http://127.0.0.1:9 HTTPS_PROXY=http://127.0.0.1:9 \
  "$APP/explorers-companion.exe" --dump --state "$WORK/state.duckdb" --log "$WORK/check.log" --pos 0 0 0 > "$WORK/dump.json"
wc -c "$WORK/dump.json"; find "$WORK/home" -type f
); echo "exit $?"
```

- Pass: exit 0, a dump of a few hundred KB, and no file under `home`.
- `Extension Autoloading Error` means the MSI lacks a DuckDB extension the app needs: add its name to `overlay/installer/fetch-extensions.ps1` and its file to `overlay/installer/Package.wxs`.
- Any failure stops the release.

Delete the work folder afterwards: it holds more than 2 GB.

## 4. Checksums and notes

```bash
VERSION=$(grep -m1 '^version' overlay/Cargo.toml | cut -d'"' -f2)
(cd overlay/target/dist/installer && sha256sum "ExplorersCompanion-$VERSION.msi" > SHA256SUMS && cat SHA256SUMS)
git log --oneline "$(git describe --tags --abbrev=0 2>/dev/null || git rev-list --max-parents=0 HEAD | tail -1)"..HEAD
```

Write the notes to `notes.md` in the scratchpad, for players rather than developers:

- what is new, from the commits since the last tag, in plain words;
- the date of the reference data, from `model.seed_info`;
- how to install: download the `.msi`, open it, and at the blue SmartScreen box choose *More info*, then *Run anyway*;
- that Windows 11's Smart App Control blocks the app when it is on, and can make the installer sit at "Preparing to install" for a few minutes while it is evaluating;
- that updating keeps the commander's history and settings;
- the disk space it needs: about 3 GB, and another 1.2 GB for each update, because the previous state file is kept.

No commander name, ship name or path from this machine goes into the notes.

**Now ask the user to confirm the release.**

## 5. Publish

Upload as a draft, check it, then make it public:

```bash
VERSION=$(grep -m1 '^version' overlay/Cargo.toml | cut -d'"' -f2)
gh release create "v$VERSION" --draft --target "$(git rev-parse HEAD)" \
  --title "Explorers Companion $VERSION" --notes-file <scratchpad>/notes.md \
  "overlay/target/dist/installer/ExplorersCompanion-$VERSION.msi" overlay/target/dist/installer/SHA256SUMS
gh release view "v$VERSION" --json isDraft,targetCommitish,assets \
  --jq '.isDraft, .targetCommitish, (.assets[] | "\(.name) \(.size) \(.digest)")'
```

The MSI's size and `sha256:` digest must equal the local file's. Then:

```bash
VERSION=$(grep -m1 '^version' overlay/Cargo.toml | cut -d'"' -f2)
gh release edit "v$VERSION" --draft=false --latest
```

- A failed upload leaves a draft: finish it with `gh release upload "v$VERSION" <file> --clobber`, rather than creating a second one.
- Never replace the files of a published release: players have its checksum. Publish a new version instead.

## 6. Afterwards

- Report the release link, <https://github.com/thomaskejser/elite-explorer-companion/releases/latest>, with the version and the seed's date.
- On the first release, rewrite *Getting started* in `README.md`, which says no release is published yet, to point at that link.
