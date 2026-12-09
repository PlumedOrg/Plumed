# /// script
# requires-python = ">=3.10"
# dependencies = ["wordfreq==3.1.1"]
# ///
"""Build the drug name lists of `src-tauri/medical-data/drug-names/` from the BDPM.

The BDPM (Base de données publique des médicaments, ANSM) is downloaded from
https://base-donnees-publique.medicaments.gouv.fr/telechargement : the files
`CIS_bdpm.txt` and `CIS_COMPO_bdpm.txt` (ISO-8859-1, tab separated). The
French Hunspell word list is LibreOffice's `fr_FR/dictionaries/fr.dic`
(https://github.com/LibreOffice/dictionaries).

Usage:
    uv run scripts/build-drug-names.py --bdpm <folder> --hunspell <fr.dic> \
        [--out src-tauri/medical-data/drug-names] [--review review.txt]

Outputs:
- `dci.txt`: one active substance (DCI) per line, uppercase with accents
  ("PARACÉTAMOL", "ACIDE VALPROÏQUE"), the form Plumed writes.
- `brands.tsv`: `BRAND<TAB>SUBSTANCE, SUBSTANCE<TAB>word word`, the brand in
  uppercase, its active substances (the composition shared by most of its
  products), then the words that follow the brand in the names of its other
  products ("DAFALGAN CODEINE"): Plumed leaves the brand alone before them,
  since the composition is then another one.

Words that are also everyday French (a frequent word, a Hunspell entry, or a
first name) are left out, as are the stoplists below: Plumed must never turn
"le fer" into "le FER" or "Diane" into "Diane® (...)".
"""

import argparse
import collections
import re
import unicodedata
from pathlib import Path

from wordfreq import zipf_frequency

# Metals named first by the BDPM ("SODIUM (VALPROATE DE)").
CATIONS = {"ALUMINIUM", "CALCIUM", "FER", "LITHIUM", "MAGNÉSIUM", "POTASSIUM", "SODIUM", "ZINC"}
# Substances that are everyday words in a report ("bilan du potassium",
# "glycémie", "sous oxygène", "dépendance à la nicotine"), whatever their
# frequency: elements, nutrients, lab values, plants, endogenous molecules
# talked about as physiology ("antagoniste de la dopamine").
DCI_STOPLIST = {
    "ACÉTYLCHOLINE", "ACÉTYLÈNE", "ACIDE LACTIQUE", "AIR", "ALCOOL", "ALUMINIUM", "AMIDON",
    "ANGIOTENSINE II", "ANTIMOINE", "ARGENT", "AZOTE", "BARYUM", "BICARBONATE DE SODIUM",
    "BORAX", "CAFÉINE", "CALCIUM", "CAMPHRE", "CARBONE", "CHARBON", "CHLORE",
    "CHLORURE DE SODIUM", "CITRATE", "COBALT", "CUIVRE", "DOPAMINE", "EAU", "ESTRADIOL",
    "ESTRIOL", "ÉTHANOL", "FER", "FLAVONOÏDES", "FLUOR", "FRUCTOSE", "GLUCOSE", "GLUTATHION",
    "GLYCÉROL", "GRAPHITE", "GUÊPE", "GÉLATINE", "HÉLIUM", "HISTAMINE", "HUILE", "INSULINE",
    "IODE", "LACTOSE", "LANTHANE", "LEVURE", "MAGNÉSIUM", "MANGANÈSE", "MENTHOL", "MÉTHANE",
    "MÉTHYLE", "MIEL", "MONOXYDE D'AZOTE", "MONOXYDE DE CARBONE", "MYRTILLE", "NICOTINE",
    "NORADRÉNALINE", "OR", "OXYGÈNE", "PHOSPHATE", "PHOSPHORE", "POTASSIUM", "PROGESTÉRONE",
    "PROTOXYDE D'AZOTE", "RHUBARBE", "ROMARIN", "SACCHAROSE", "SEL", "SÉLÉNIUM", "SODIUM",
    "SOMATOSTATINE", "SOUFRE", "TALC", "TAURINE", "TESTOSTÉRONE", "THYM", "THYROXINE",
    "TITANE", "URÉE", "VASELINE", "XÉNON", "XYLÈNE", "ZINC",
}
# Amino acids are nutrients and lab values, with or without their L- or DL-.
AMINO_ACIDS = {
    "ALANINE", "ARGININE", "CYSTÉINE", "CYSTINE", "GLUTAMINE", "GLYCINE", "HISTIDINE",
    "ISOLEUCINE", "LEUCINE", "LYSINE", "MÉTHIONINE", "ORNITHINE", "PHÉNYLALANINE", "PROLINE",
    "SÉRINE", "THRÉONINE", "TRYPTOPHANE", "TYROSINE", "VALINE",
}
# A substance starting with one of these words is a preparation, a
# concentration or a plant part, not a name a doctor writes as a DCI.
DCI_FIRST_WORDS = {
    "BAUME", "BLEU", "DIOXYDE", "HUILE", "HYDROXYDE", "KAOLIN", "LIERRE", "OXYDE", "PARAFFINE",
    "PETIT", "POUDRE", "PROTÉINE", "PROTÉINES", "SÉRUM", "TEINTURE",
}
# Words after a brand that only name a release form ("OXYCONTIN LP 10 mg").
RELEASE_QUALIFIERS = {"chrono", "l.p", "l.p.", "lp", "lyoc", "oro", "retard"}
# Brands Hunspell lists as proper names (or wordfreq sees often) but that are
# only drug names.
BRAND_ALLOWLIST = {"GARDENAL", "LEVOTHYROX", "NEOSYNEPHRINE", "VIAGRA"}
# Brands that are also first names or places Hunspell and wordfreq miss.
BRAND_STOPLIST = {"FEMI", "MARGA", "MODANE", "THAIS", "TOBI"}

# Parts of a substance name that only describe its salt or hydration:
# "CHLORHYDRATE DE SERTRALINE" and "SERTRALINE" are the same DCI.
HYDRATION = r"(?:ANHYDRE|(?:HÉMI|MONO|DI|TRI|TÉTRA|PENTA|HEXA|HEPTA|SESQUI)?HYDRATÉ(?:E)?S?)"
SALT_ADJECTIVES = r"(?:SODIQUE|DISODIQUE|POTASSIQUE|DIPOTASSIQUE|CALCIQUE|MAGNÉSIQUE|LYSINÉ|MONOSODIQUE|TRISODIQUE)"
SALT_PREFIXES = (
    r"(?:(?:DI|MONO|SESQUI)?(?:CHLORHYDRATE|BROMHYDRATE|SULFATE|MALÉATE|FUMARATE|TARTRATE|"
    r"CITRATE|SUCCINATE|MÉSILATE|MÉSYLATE|BÉSILATE|BÉSYLATE|ACÉTATE|LACTATE|PHOSPHATE|"
    r"NITRATE|OXALATE|TOSILATE|CHLORURE|BROMURE|IODURE|HYDROGÉNOSULFATE|HÉMIFUMARATE|"
    r"HÉMITARTRATE|GLUCONATE|PROPIONATE|VALÉRATE|DIPROPIONATE|FUROATE|PIVALATE|"
    r"ARGININE|LYSINE|SEL DE SODIUM|SEL SODIQUE) D[E'] ?)"
)


def fold(text: str) -> str:
    """Lowercase without accents, as Plumed matches."""
    decomposed = unicodedata.normalize("NFD", text.lower())
    return "".join(c for c in decomposed if unicodedata.category(c) != "Mn")


def normalize_substance(name: str) -> str | None:
    """The DCI of a BDPM substance name, or None when it is not a plain DCI."""
    name = name.upper()
    # "SODIUM (VALPROATE DE)": the cation comes first, the anion is the drug.
    salt = re.fullmatch(r"([A-ZÀ-Ÿ]+) \(([A-ZÀ-Ÿ ]+?) (DE|D')\s*\)", name)
    if salt and salt[1] in CATIONS:
        joiner = " DE " if salt[3] == "DE" else " D'"
        name = salt[2] + joiner + salt[1]
    name = re.sub(r"\s*\([^)]*\bD(?:E|')\s*\)\s*", " ", name)
    name = re.sub(rf"^{SALT_PREFIXES}", "", name)
    name = re.sub(rf"\b{HYDRATION}\b", "", name)
    name = re.sub(rf"\b{SALT_ADJECTIVES}\b", "", name)
    # "PAROXÉTINE BASE" is PAROXÉTINE, "MACROGOL 4000" is MACROGOL.
    name = re.sub(r"\b(?:BASE|ÉLÉMENT)\b|(?<=MACROGOL) \d+\b", "", name)
    name = re.sub(r"\s+", " ", name).strip(" ,")
    if not name or re.search(r"[()\d/%]|POUR PRÉPARATIONS", name):
        return None
    return name


def read(path: Path) -> list[list[str]]:
    with open(path, encoding="latin-1") as f:
        return [line.rstrip("\r\n").split("\t") for line in f]


def hunspell_words(path: Path) -> set[str]:
    """Every entry of the Hunspell list, folded (lowercase words and names)."""
    words = set()
    with open(path, encoding="utf-8") as f:
        next(f)
        for line in f:
            word = line.split("/", 1)[0].strip()
            if word:
                words.add(fold(word))
    return words


def is_everyday_word(phrase: str, lexicon: set[str], threshold: float) -> bool:
    return zipf_frequency(phrase.lower(), "fr") >= threshold or fold(phrase) in lexicon


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--bdpm", type=Path, required=True)
    parser.add_argument("--hunspell", type=Path, required=True)
    parser.add_argument("--out", type=Path, default=Path("src-tauri/medical-data/drug-names"))
    parser.add_argument("--review", type=Path, help="write the left out words here")
    args = parser.parse_args()

    products = {
        row[0]: row[1].strip()
        for row in read(args.bdpm / "CIS_bdpm.txt")
        if row[4].strip() == "Autorisation active"
        and row[6].strip() == "Commercialisée"
        and not row[5].startswith("Enreg")
    }

    # Substances per product: an FT (therapeutic fraction) line wins over the
    # SA (active substance) line of the same element and link number.
    by_product: dict[str, dict[tuple[str, str], str]] = collections.defaultdict(dict)
    for row in read(args.bdpm / "CIS_COMPO_bdpm.txt"):
        cis, element, _code, name, _dose, _ref, nature, link = (row + [""] * 8)[:8]
        if cis not in products:
            continue
        key = (element, link)
        if nature == "FT" or key not in by_product[cis]:
            by_product[cis][key] = name.strip()
    compositions: dict[str, frozenset[str] | None] = {}
    for cis, names in by_product.items():
        dcis = {normalize_substance(n) for n in names.values()}
        compositions[cis] = None if None in dcis else frozenset(dcis)
    # The BDPM spells some substances with and without accents (FEXOFENADINE,
    # FEXOFÉNADINE): keep one spelling per folded name, the most accented, so
    # the app finds one canonical form and a second pass changes nothing.
    spellings: dict[str, set[str]] = collections.defaultdict(set)
    for c in compositions.values():
        for d in c or ():
            spellings[fold(d)].add(d)
    canonical = {
        d: max(group, key=lambda s: (sum(not ch.isascii() for ch in s), s))
        for group in spellings.values()
        for d in group
    }
    compositions = {
        cis: c and frozenset(canonical[d] for d in c) for cis, c in compositions.items()
    }

    lexicon = hunspell_words(args.hunspell)
    left_out: list[str] = []

    every_dci = {d for c in compositions.values() if c for d in c}
    dcis = []
    for dci in sorted(every_dci):
        words = dci.split()
        bare = re.sub(r"^D?L-| L$", "", dci)
        if len(dci) < 4 or len(words) > 3:
            left_out.append(f"dci shape\t{dci}")
        elif dci in DCI_STOPLIST or bare in AMINO_ACIDS or words[0] in DCI_STOPLIST | DCI_FIRST_WORDS:
            left_out.append(f"dci stoplist\t{dci}")
        elif zipf_frequency(dci.lower(), "fr") >= 3.5:
            left_out.append(f"dci frequent ({zipf_frequency(dci.lower(), 'fr')})\t{dci}")
        else:
            dcis.append(dci)

    dci_words = {fold(w) for d in every_dci for w in re.split(r"[ '-]", d)}
    brand_products: dict[str, list[str]] = collections.defaultdict(list)
    # Next word after the brand -> products named so ("DAFALGAN CODEINE").
    continued: dict[str, dict[str, list[str]]] = collections.defaultdict(
        lambda: collections.defaultdict(list)
    )
    for cis, name in products.items():
        match = re.match(r"^([A-ZÀ-Ÿ][A-ZÀ-Ÿ'-]*[A-ZÀ-Ÿ])(?=[\s,]|$)(.*)$", name)
        if not match:
            continue
        brand, rest = match.groups()
        rest = rest.lstrip()
        next_word = re.match(r"[^\s,]+", rest)
        if rest == "" or rest.startswith(",") or re.match(r"[\d.,]", rest):
            brand_products[brand].append(cis)
        elif next_word and fold(next_word.group(0)) in RELEASE_QUALIFIERS:
            brand_products[brand].append(cis)
        elif next_word:
            continued[brand][fold(next_word.group(0))].append(cis)

    brands = []
    for brand in sorted(brand_products):
        folded = fold(brand)
        sets = collections.Counter(
            compositions[c] for c in brand_products[brand] if compositions.get(c)
        )
        if not sets:
            left_out.append(f"brand no plain composition\t{brand}")
            continue
        (best, count), total = sets.most_common(1)[0], sum(sets.values())
        if len(brand) < 4 or brand in BRAND_STOPLIST:
            left_out.append(f"brand stoplist/short\t{brand}")
        elif folded in dci_words:
            left_out.append(f"brand is a substance word\t{brand}")
        elif brand not in BRAND_ALLOWLIST and is_everyday_word(brand, lexicon, 3.0):
            left_out.append(f"brand everyday word ({zipf_frequency(brand.lower(), 'fr')})\t{brand}")
        elif count * 2 <= total:
            left_out.append(f"brand no majority composition\t{brand}\t{dict(sets)}")
        elif len(best) > 3:
            left_out.append(f"brand more than 3 substances\t{brand}\t{sorted(best)}")
        else:
            # "ABILIFY MAINTENA" is still aripiprazole: only a next word naming
            # another composition ("DAFALGAN CODEINE") stops the annotation.
            stops = sorted(
                word
                for word, named in continued[brand].items()
                if any(compositions.get(c) != best for c in named)
            )
            brands.append((brand, ", ".join(sorted(best)), " ".join(stops)))

    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / "dci.txt").write_text("".join(f"{d}\n" for d in dcis), encoding="utf-8")
    (args.out / "brands.tsv").write_text(
        "".join(f"{b}\t{s}\t{c}\n" for b, s, c in brands), encoding="utf-8"
    )
    if args.review:
        args.review.write_text("\n".join(left_out) + "\n", encoding="utf-8")
    print(f"{len(dcis)} DCI, {len(brands)} brands, {len(left_out)} left out")


if __name__ == "__main__":
    main()
