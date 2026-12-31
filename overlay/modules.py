import csv
import io
import json
import pathlib
import urllib.request

ASSETS = pathlib.Path(__file__).resolve().parent / "assets"
FDEVIDS = "https://raw.githubusercontent.com/EDCD/FDevIDs/master/"
BLUEPRINTS = "https://raw.githubusercontent.com/EDCD/coriolis-data/master/modifications/blueprints.json"
UA = {"User-Agent": "elite-explorer-companion/1.0"}
RENAMED_SALE = "mercgear"


def fetch(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=120) as r:
        return r.read().decode("utf-8-sig")


def table(name):
    return list(csv.DictReader(io.StringIO(fetch(FDEVIDS + name))))


def write(name, header, rows):
    if any("," in str(cell) for row in rows for cell in row):
        raise SystemExit(f"{name}: a cell holds a comma, which the overlay's reader splits on")
    with open(ASSETS / name, "w", encoding="utf-8", newline="") as f:
        out = csv.writer(f, lineterminator="\n")
        out.writerow(header)
        out.writerows(rows)
    print(f"{name}: {len(rows)} rows")


def main():
    modules = {}
    for r in sorted(table("outfitting.csv"), key=lambda r: r["category"] == RENAMED_SALE):
        modules.setdefault(r["symbol"].lower(), [r["name"], r["mount"], r["class"], r["rating"]])
    ships = {r["symbol"].lower(): r["name"] for r in table("shipyard.csv")}
    blueprints = {k.lower(): v["name"] for k, v in json.loads(fetch(BLUEPRINTS)).items()}
    write("modules.csv", ["symbol", "name", "mount", "class", "rating"], [[k, *v] for k, v in sorted(modules.items())])
    write("ships.csv", ["symbol", "name"], sorted(ships.items()))
    write("blueprints.csv", ["blueprint", "name"], sorted(blueprints.items()))


if __name__ == "__main__":
    main()
