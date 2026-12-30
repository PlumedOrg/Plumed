# Bundled French medical data (Plumed fork)

## regex-fixes/

Drug-name and medical-term fix rules (59,673 regexes, release in `regex-fixes/PROVENANCE`, mined from the errors of the UltiMed v1, v2 and v2.1 models), applied by `src-tauri/src/medical/drug_rules.rs` in this order: `drug_fix_rules.jsonl` (4,803 rules), `dictionary_fix_rules.jsonl` (47,283), `parhaf_fix_rules.jsonl` (5,052), `parrot_fix_rules.jsonl` (311), `acronyms_fix_rules.jsonl` (110), then `manual_fix_rules.jsonl` (2,114, hand-written, last so its spelling conventions also respell what a learned rule wrote).

- Byte for byte copies of the `rules/` folder of https://github.com/UltiMed-Org/UltiMed-ASR-FR-v2-regex-fixes (plus its `confusion_groups.jsonl`, which is not a rule file: the decoder's second pass, `src-tauri/src/engine/confusion.rs`, re-scores on the audio the decoded words listed there, keeping only the 68 genuinely ambiguous groups of the 415 (v2.0.1 dropped the candidates that only differ by a silent plural or feminine ending)). The commit and SHA-256 of each file are in `regex-fixes/PROVENANCE`. Do not edit them here: users change rules from the app (their edits are stored on top, see below), and rule improvements go to the rules repo.
- How the rules are built: https://github.com/UltiMed-Org/UltiMed-ASR-FR-v2-regex-fixes/tree/main/scripts
- License: AGPL-3.0-or-later, like the rules repo. Drug names come from French open data (Licence Ouverte / Etalab 2.0: OPEN_MEDIC, RETROCEDAM, BDPM); medical terms come from public French sources (terms only, no definitions). See the rules repo README for the attribution.

## plumed-rules/

`plumed_fix_rules.jsonl`: Plumed's own fix rules, for fixes that should not (or not yet) go to the UltiMed rules repo. Same JSONL shape as UltiMed's `manual_fix_rules.jsonl` (`pattern`, `replacement`, `variant`), applied after every UltiMed file. One rule for now: the app's own name as the model hears it (`plumed`, `plumède`, `plumaide`, `plume(s) med`, `plume(s) méd`, `plume(s) mède`, `plume(s) aide`, `plus mède`, `plus med`, with a space, a dash or nothing in between) becomes `Plumed` (test `plumed_rules_spell_the_app_name`). The test `every_plumed_rule_compiles` checks each line. ParakeetWeb does not have these rules: so the parity check against ParakeetWeb (below) differs on texts they change (here: texts naming the app).

User edits made in the app (disabled, changed or added rules) are stored in `medical_rules.json` in the app data folder, separate from the user's formatting rules. Deleting them ("Back to the original list") goes back to exactly these files. The phrase list and the confusion groups get the same overlay (disabled entries by key, added entries) in `medical_phrases.json` and `medical_confusion_groups.json` (`src-tauri/src/medical/list_overlay.rs`, written with Claude Code).

### Refresh

```bash
# from a local clone of the rules repo (default: ../../../ASR_parakeet_finetuning_ultimed_nemo/UltiMed-ASR-FR-v2-regex-fixes)
./sync-regex-fixes.sh [path/to/UltiMed-ASR-FR-v2-regex-fixes]
```

Then check that the Rust port still gives exactly ParakeetWeb's output (`app/ui/src/lib/drugRules.js`, which compiles the same JSONL files):

```bash
# in ParakeetWeb: one {"in", "out"} JSON line per text of a corpus, through compileDrugRuleSource + applyDrugRules
# then, in src-tauri/:
PLUMED_DRUG_PARITY=/path/to/parity.jsonl cargo test --release --lib medical -- --ignored
```

That also checks that every rule still parses and compiles.

## regex-fixes/dictation_rules.csv

French medical dictation rules (81 regexes: units, vital signs, dictated punctuation and layout), the dictation list `rules/dictation_rules.csv` of [UltiMed-ASR-FR-v2-regex-fixes](https://github.com/UltiMed-Org/UltiMed-ASR-FR-v2-regex-fixes), copied with the fix rules by `sync-regex-fixes.sh` (same tag, same SHA256SUMS check, same `regex-fixes/PROVENANCE`). It is published as its own signed set, the `dictation-rules` release (see "Dictation rules set" below): `src-tauri/src/medical/dictation_rules.rs` reads the set in use (downloaded, else this bundled file) and seeds the rules as the user's formatting rules on a fresh install. From then on they are ordinary user rules: editable, removable, exported and imported like any other. At each startup, `src-tauri/src/formatting_rules/default_rules.rs` brings the seeded rules the user never edited up to the version in use, and does it again live when a newer set is installed (new rules are added in place, edited or deleted ones are left alone). It remembers what was offered in the `offered_default_rules` key of `formatting_rules.json`; installs from before that key are compared to `regex-fixes/past_dictation_rules.json`, every rule shipped earlier (frozen, generated once from the git history).

- Format: `id,remplacement,regex,example_pre,example_post`, optional `name` and `after_number_conversion` columns, blank and `#` lines ignored. A flagged rule skips the ordinary pass and runs only after number conversion, in a phase that also runs when conversion is disabled or changes nothing. `\n` is a newline. Plumed skips the rows its formatter cannot run: lookarounds, and a replacement ending in `\u` (uppercase the next letter). No bundled rule uses either, and the rules repo tests that.
- Rule ids are a uuid5 of the examples, hashed exactly as the murmure-regex converter these rules used to go through did (name `regex.csv`), so they did not change when that dependency was dropped. Each rule keeps its example, and the Rust tests check that every example gives the expected text, alone and with all the rules together.
- License: AGPL-3.0 (the rules were written by the Plumed maintainer).

## phrase-boosting/

French medical phrase boosting list (~77,000 phrases: drugs, medical terms, LoRN bacteria names, dosage units), loaded into the decoder at model load by `src-tauri/src/medical/phrase_list.rs`. During decoding it nudges the model toward these phrases (ParakeetWeb's trie engine, `src-tauri/src/engine/phrase_boost/`), on top of the user dictionary.

- Byte for byte copy of ParakeetWeb's `phrase_boosting/french_medical.txt` (https://github.com/thiswillbeyourgithub/parakeet_web), which carries its own tuning for UltiMed v1: non-drug lines under `*:0.5::fhpn` (weight 0.5), drug lines (ending in `:::fph`) under `*:1.5::` (weight 1.5), app default min-p and commitment (benchmark in `docs/ARCHITECTURE.md`). The source commit and SHA-256 are in `phrase-boosting/PROVENANCE`. Do not edit it here: list improvements go to ParakeetWeb.
- License: AGPL-3.0, like ParakeetWeb, except the bacterial names merged in from LPSN (List of Prokaryotic names with Standing in Nomenclature, https://lpsn.dsmz.de/), which stay under CC BY-SA 4.0 (see ParakeetWeb's `ATTRIBUTION.md`). Required attribution: Parte, A.C., Sardà Carbasse, J., Meier-Kolthoff, J.P., Reimer, L.C. & Göker, M. (2020). List of Prokaryotic names with Standing in Nomenclature (LPSN) moves to the DSMZ. International Journal of Systematic and Evolutionary Microbiology 70, 5607-5612. https://doi.org/10.1099/ijsem.0.004332

### Refresh

```bash
# from a local clone of ParakeetWeb (default: ../../../parakeet_web)
./sync-phrase-list.sh [path/to/parakeet_web]
cd .. && cargo test --lib phrase_list
```

## drug-names/

Drug name lists of the "Drug names" clean-up options (`src-tauri/src/medical/drug_names.rs`, run after grammar): `dci.txt` (1,586 active substances, one per line, uppercase with accents, the spelling Plumed writes: "PARACÉTAMOL") and `brands.tsv` (2,313 lines `BRAND<TAB>SUBSTANCES<TAB>words`: the brand, the composition shared by most of its products, and the words after which the brand is left alone because another composition follows, as in "DAFALGAN CODEINE").

- Built from the BDPM (Base de données publique des médicaments, ANSM, https://base-donnees-publique.medicaments.gouv.fr/telechargement: `CIS_bdpm.txt` and `CIS_COMPO_bdpm.txt`) by `scripts/build-drug-names.py` (written with Claude Code). Left out: names that are also everyday French (a frequent word per wordfreq 3.1.1, an entry of LibreOffice's Hunspell `fr.dic`, a first name), cations and salts (FER, SODIUM...), endogenous or everyday substances (DOPAMINE, GLUCOSE, CAFÉINE, EAU...), and brands that are places. wordfreq and Hunspell are only used to build the lists, never shipped.
- License: Licence Ouverte / Etalab 2.0 (BDPM data); the selection is AGPL-3.0 like Plumed.
- Part of the signed medical data set (see "Online updates"), so a refreshed list reaches users with the next medical data publish, without an app release. Plumed 1.11.0 is the first version that knows these files.

### Refresh

```bash
uv run scripts/build-drug-names.py --bdpm <folder with the BDPM files> --hunspell <fr.dic> --review $TMPDIR/review.txt
cd src-tauri && cargo test --lib drug_names
```

## Online updates (signed)

The rule files, the confusion groups and the phrase list can be updated without an app release (code in `src-tauri/src/medical/data_set/` and `src-tauri/src/medical/data_update.rs`, section written with Claude Code). The bundled files above stay the fallback.

Version of the bundled data: `BUNDLED_VERSION` in `src-tauri/src/medical/data_set/mod.rs` (bump it when the bundled files change, so a downloaded set older than the bundled one is ignored). Model the rules are for: `MODEL_ID` in the same file (`ultimed-v2`, the model the rules were mined from; the default v1 model uses the same rules).

### Release layout

Everything is an asset of the GitHub release with the fixed tag `medical-data` on `PlumedOrg/Plumed`, a prerelease that must never be the "latest" release (the app updater reads `releases/latest/download/latest.json`):

- `https://github.com/PlumedOrg/Plumed/releases/download/medical-data/manifest.json`
- `https://github.com/PlumedOrg/Plumed/releases/download/medical-data/manifest.json.minisig`: its minisign signature
- each file of the manifest, same URL prefix + file name, or + file name + `.gz` when the manifest gives it a `gzip` entry (`dictionary_fix_rules.jsonl.gz`)

### manifest.json

```json
{
  "version": "2026.11.21",
  "model": "ultimed-v2",
  "min_app_version": "0.1.4",
  "notes": "Texte court en français",
  "files": [
    {
      "name": "drug_fix_rules.jsonl",
      "sha256": "<64 lowercase hex>",
      "size": 123,
      "gzip": { "sha256": "<64 lowercase hex>", "size": 45 }
    }
  ]
}
```

- `version`: `YYYY.MM.DD` or `YYYY.MM.DD.N`, compared numerically (`2026.11.21.10` is newer than `2026.11.21.9`). Only a version newer than the one in use is offered.
- `model`: must equal the app's `MODEL_ID`, otherwise the whole manifest is refused (the rules fix the errors of one model).
- `min_app_version`: semver; refused when above the app version. `scripts/publish-medical-data.sh` writes the `package.json` version, or `PLUMED_MIN_APP_VERSION` when set (a data-only change older apps can read). The script refuses a value under 1.12.0, since it always publishes compressed files. An app older than `min_app_version` treats the set as no update (logged at info, no error toast); Plumed 1.11.2 and older show an error asking to update Plumed instead.
- `notes`: shown in the update dialog (2,000 characters at most).
- `files`: only these names are accepted, any other name refuses the whole manifest: the seven rule files (`drug_fix_rules.jsonl`, `dictionary_fix_rules.jsonl`, `parhaf_fix_rules.jsonl`, `parrot_fix_rules.jsonl`, `acronyms_fix_rules.jsonl`, `manual_fix_rules.jsonl`, `plumed_fix_rules.jsonl`, all required), `confusion_groups.jsonl`, `french_medical.txt`, `dci.txt` and `brands.tsv` (optional: missing means the bundled one is kept; the last two are only known from Plumed 1.11.0 on, so a set listing them needs `min_app_version` 1.11.0 or above). Each file is at most 100 MiB (`MAX_FILE_SIZE` in `data_set/manifest.rs`), decompressed and compressed.
- `gzip` (optional, known from Plumed 1.12.0 on): the file is published gzip-compressed as `<name>.gz`, with the SHA-256 and size of the compressed file; `sha256` and `size` stay those of the decompressed file. Both are signed, so the app checks the compressed stream while downloading and the decompressed output while writing it, and stops as soon as the output goes past the signed size (zip bomb guard, `utils/verified_gzip.rs`). Apps up to 1.11.2 ignore the field and download `<name>`, which a compressed set does not publish, so a set with `gzip` entries needs `min_app_version` 1.12.0 or above. Plumed 1.11.2 and older also cap each file at 50 MiB.

### What the app checks

1. The minisign signature of `manifest.json`, against the public key compiled into the app (`PLUMED_RULES_PUBKEY` at build time). Builds without it never check, download or show anything.
2. The manifest content as above.
3. Each downloaded file's size and SHA-256 (compressed and decompressed for a gzip file), before anything is moved into place (download into a staging folder, then a rename).
4. That the new set parses (at most 5% unusable rule lines, a non-empty phrase list and confusion groups when present; drug name lists with at most 5% lines that cannot match and at least half the bundled entries). Otherwise it is deleted and the previous data stays.

The same checks and install code apply when the user installs a set by hand ("Offline update"): the release assets downloaded with a browser (`manifest.json`, `manifest.json.minisig` and the data files, compressed `.gz` or not, matched by size and SHA-256 whatever their name) are verified and copied into a staging folder, then installed like a download. The startup check itself only runs once the user agreed to it on the first launch question.

Installed sets live in `medical-data/<version>/` in the app data folder (files + signed manifest), and `medical-data/active.json` names the one in use. At every start the signature and hashes are checked again; a missing, corrupt or unparsable set, or one not newer than the bundled data, falls back to the bundled data with a warning in the log. The user's changes (`medical_rules.json`, `medical_phrases.json`, `medical_confusion_groups.json`) are never touched; changes to entries that no longer exist are kept and listed in their tab.

### Dictation rules set

`regex-fixes/dictation_rules.csv` is distributed the same way, as a second set with its own release, tag `dictation-rules` (code in `src-tauri/src/medical/data_set/dictation.rs`). Everything above applies, with these differences:

- the manifest is `dictation_rules_manifest.json` (and `dictation_rules_manifest.json.minisig`), so files picked by hand tell which set they belong to;
- `files` holds `dictation_rules.csv` only, required;
- version of the bundled file: `BUNDLED_DICTATION_VERSION` in `data_set/dictation.rs` (bump it when `dictation_rules.csv` changes); `model` is the same `MODEL_ID`;
- failsafe: refused when more than 5% of its regexes do not compile, or when it has under half the bundled rules;
- installed sets live in `dictation-rules/<version>/` in the app data folder.

The same opt-in covers both sets: one check, one update dialog listing each newer set with its notes, one "Skip this version" (it skips the versions shown), and "Return to the bundled data" resets both.

### Publishing

`scripts/publish-medical-data.sh [medical|dictation] <version> "<notes>"` builds the manifest from the files currently in this folder, signs it and uploads everything (see the comment at its top, including how to create the key pair).

Set up with Claude Code.

## text-templates/templates.jsonl

Bundled text templates (Corrections > Text templates tab, written with Claude Code): one JSON object per line with a spoken `trigger` and the `text` it expands to (line breaks as `\n`). The bundled example, a normal clinical examination, is written by hand, system by system, and is turned off by default (the user turns it on in the tab). Not part of the online data updates: it ships with the app.
