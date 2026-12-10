#!/usr/bin/env bash
# Plumed fork (written with Claude Code): publish a set currently in
# src-tauri/medical-data/ as a signed online update (see the "Online updates"
# section of src-tauri/medical-data/SOURCE.md and docs/ARCHITECTURE.md). Two
# sets, each in its own GitHub release:
#   medical    the drug and medical term rules, release "medical-data",
#              manifest.json, version BUNDLED_VERSION of data_set/mod.rs
#   dictation  the dictation rules (dictation_rules.csv), release
#              "dictation-rules", dictation_rules_manifest.json, version
#              BUNDLED_DICTATION_VERSION of data_set/dictation.rs
#
# Compresses each file (gzip -9 -n, uploaded as <name>.gz), builds the
# manifest (sha256 and size of each file and of its .gz, the model id of
# MODEL_ID in src-tauri/src/medical/data_set/mod.rs, min_app_version = the
# package.json version), signs it with minisign, and uploads the .gz files,
# the manifest and its signature as assets of the set's GitHub release of
# PlumedOrg/Plumed. Each file must stay under 100 MiB, compressed or not
# (MAX_FILE_SIZE in data_set/manifest.rs). That release is created as a prerelease that is never
# "latest": the app updater reads releases/latest/download/latest.json, which
# must keep pointing at the real app release.
#
# Usage (from anywhere in the repo):
#   scripts/publish-medical-data.sh [medical|dictation] [<version> ["<short French release notes>"]]
#   scripts/publish-medical-data.sh 2026.12.03 "Corrections de noms de médicaments"
#   scripts/publish-medical-data.sh
#   scripts/publish-medical-data.sh dictation
# The set defaults to medical. Without a version, it is the set's bundled
# version (bumped by each sync) and the notes are "Règles UltiMed <tag>", the
# tag read from regex-fixes/PROVENANCE.
# Refuses to publish files identical to the ones already online.
# <version> is YYYY.MM.DD or YYYY.MM.DD.N and must be newer than the version
# the apps already have, or they will not offer it.
#
# Requirements: minisign, gh (logged in, allowed to edit releases), python,
# gzip, sha256sum or shasum.
#
# One-time key setup (keep the secret key off the repo and backed up):
#   minisign -G -p plumed-rules.pub -s ~/.minisign/plumed-rules.key
# then put the base64 line of plumed-rules.pub (the second line) in the
# PLUMED_RULES_PUBKEY repository secret, so release builds embed it.
#
# Environment:
#   PLUMED_RULES_KEY     secret key path (default ~/.minisign/plumed-rules.key)
#   PLUMED_RULES_PUBKEY  if set, the signature is checked against it before upload
set -eu

repo="PlumedOrg/Plumed"
root="$(git rev-parse --show-toplevel)"
data="$root/src-tauri/medical-data"
data_set="$root/src-tauri/src/medical/data_set"

set_kind=medical
case "${1:-}" in
medical | dictation)
    set_kind="$1"
    shift
    ;;
esac
if [ "$#" -gt 2 ]; then
    sed -n '2,42p' "$0"
    exit 1
fi

# Same names, and for the medical rules the same order, as the set's Spec and
# files in src-tauri/src/medical/data_set/ (mod.rs: RULE_FILES,
# CONFUSION_FILE, PHRASE_FILE, DCI_FILE, BRANDS_FILE; dictation.rs:
# DICTATION_FILE).
case "$set_kind" in
medical)
    tag="medical-data"
    what="medical data"
    title="Medical data"
    manifest="manifest.json"
    version_const="BUNDLED_VERSION"
    version_file="$data_set/mod.rs"
    files="
regex-fixes/drug_fix_rules.jsonl
regex-fixes/dictionary_fix_rules.jsonl
regex-fixes/parhaf_fix_rules.jsonl
regex-fixes/parrot_fix_rules.jsonl
regex-fixes/acronyms_fix_rules.jsonl
regex-fixes/manual_fix_rules.jsonl
plumed-rules/plumed_fix_rules.jsonl
regex-fixes/confusion_groups.jsonl
phrase-boosting/french_medical.txt
drug-names/dci.txt
drug-names/brands.tsv
"
    ;;
dictation)
    tag="dictation-rules"
    what="dictation rules"
    title="Dictation rules"
    manifest="dictation_rules_manifest.json"
    version_const="BUNDLED_DICTATION_VERSION"
    version_file="$data_set/dictation.rs"
    files="regex-fixes/dictation_rules.csv"
    ;;
esac

version="${1:-$(sed -n "s/^pub const $version_const: &str = \"\(.*\)\";\$/\1/p" "$version_file")}"
notes="${2:-Règles UltiMed $(sed -n 's/^# tag //p' "$data/regex-fixes/PROVENANCE")}"

if ! printf '%s' "$version" | grep -Eq '^[0-9]{4}\.(0[1-9]|1[0-2])\.(0[1-9]|[12][0-9]|3[01])(\.[0-9]{1,4})?$'; then
    echo "Invalid version '$version' (expected YYYY.MM.DD or YYYY.MM.DD.N)" >&2
    exit 1
fi

model="$(sed -n 's/^pub const MODEL_ID: &str = "\(.*\)";$/\1/p' "$data_set/mod.rs")"
# PLUMED_MIN_APP_VERSION lowers min_app_version below package.json's version,
# so already released apps get a set whose format they read (data-only change,
# e.g. PLUMED_MIN_APP_VERSION=1.6.0 while package.json says 1.7.0-beta.2).
app_version="${PLUMED_MIN_APP_VERSION:-$(python -c 'import json, sys; print(json.load(open(sys.argv[1]))["version"])' "$root/package.json")}"
# Compressed files (the manifest's "gzip" entries) are read from Plumed 1.12.0
# on: an older app would look for the plain assets, which are not uploaded.
# Older apps seeing such a set tell their user to update Plumed first.
min_gzip_app="1.12.0"
if ! python - "$app_version" "$min_gzip_app" <<'EOF'
import re, sys
def key(v):
    core = re.match(r"(\d+)\.(\d+)\.(\d+)", v)
    return tuple(int(x) for x in core.groups()) if core else (0, 0, 0)
sys.exit(0 if key(sys.argv[1]) >= key(sys.argv[2]) else 1)
EOF
then
    echo "min_app_version $app_version is below $min_gzip_app, the first Plumed reading compressed files" >&2
    exit 1
fi
if [ -z "$model" ]; then
    echo "MODEL_ID not found in src-tauri/src/medical/data_set/mod.rs" >&2
    exit 1
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
for file in $files; do
    cp "$data/$file" "$work/"
    # GitHub rejects 0-byte assets ("Bad Content-Length"); a lone newline
    # parses as an empty list (blank lines are skipped)
    name="$(basename "$file")"
    [ -s "$work/$name" ] || printf '\n' >"$work/$name"
    # -n leaves out the name and time, so the same file gives the same .gz
    gzip -9 -n -c "$work/$name" >"$work/$name.gz"
done
cd "$work"

sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d' ' -f1
    else
        shasum -a 256 "$1" | cut -d' ' -f1
    fi
}

listing="$work/listing.tsv"
: >"$listing"
for file in $files; do
    name="$(basename "$file")"
    printf '%s\t%s\t%s\t%s\t%s\n' "$name" "$(sha256 "$name")" "$(wc -c <"$name" | tr -d ' ')" \
        "$(sha256 "$name.gz")" "$(wc -c <"$name.gz" | tr -d ' ')" >>"$listing"
done

python - "$version" "$model" "$app_version" "$notes" "$listing" >"$manifest" <<'EOF'
import json, sys
version, model, app_version, notes, listing = sys.argv[1:6]
MAX_FILE_SIZE = 100 * 1024 * 1024  # data_set/manifest.rs, both sizes
files = []
with open(listing, encoding="utf-8") as f:
    for line in f:
        name, sha256, size, gz_sha256, gz_size = line.rstrip("\n").split("\t")
        for what, n in (("", int(size)), (".gz", int(gz_size))):
            if n > MAX_FILE_SIZE:
                sys.exit(f"{name}{what} is {n} bytes, over the {MAX_FILE_SIZE} bytes apps accept")
        files.append({
            "name": name,
            "sha256": sha256,
            "size": int(size),
            "gzip": {"sha256": gz_sha256, "size": int(gz_size)},
        })
print(json.dumps({
    "version": version,
    "model": model,
    "min_app_version": app_version,
    "notes": notes,
    "files": files,
}, ensure_ascii=False, indent=2))
EOF
rm "$listing"

# Nothing new: the apps would download the same files under a new version.
online="$(curl -fsSL "https://github.com/$repo/releases/download/$tag/$manifest" || true)"
if [ -n "$online" ] && python - "$online" "$manifest" <<'EOF'
import json, sys
online = {f["name"]: f["sha256"] for f in json.loads(sys.argv[1])["files"]}
local = {f["name"]: f["sha256"] for f in json.load(open(sys.argv[2]))["files"]}
sys.exit(0 if online == local else 1)
EOF
then
    echo "The $what files are the same as the online ones, nothing to publish." >&2
    exit 1
fi

echo "Manifest:"
cat "$manifest"

minisign -S -s "${PLUMED_RULES_KEY:-$HOME/.minisign/plumed-rules.key}" -m "$manifest"
if [ -n "${PLUMED_RULES_PUBKEY:-}" ]; then
    minisign -V -P "$PLUMED_RULES_PUBKEY" -m "$manifest"
fi

if ! gh release view "$tag" -R "$repo" >/dev/null 2>&1; then
    gh release create "$tag" -R "$repo" --latest=false --prerelease \
        --title "$title (not an app release)" \
        --notes "Signed $what updates fetched by Plumed (see src-tauri/medical-data/SOURCE.md). Not an app release."
fi

# Data files first, the manifest and its signature last: an app checking in
# between sees the old manifest, or a manifest whose files do not match yet
# (refused, nothing installed).
data_files=""
for file in $files; do
    data_files="$data_files $(basename "$file").gz"
done
# shellcheck disable=SC2086
gh release upload "$tag" $data_files --clobber -R "$repo"
gh release upload "$tag" "$manifest.minisig" "$manifest" --clobber -R "$repo"

echo "Published $what $version for $model (min app $app_version)."
