"""Decoupe et colore l'echantillon d'icones, puis ecrit docs/apercu-icones.html
(ignore par Git : la page contient les images).
Entree : data/extracted/ (voir docs/icones.md). Sortie : data/icons/ (ignore par Git)."""
import base64, glob, html, json, os, re, struct, subprocess, tempfile
from PIL import Image, ImageChops

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(ROOT, "data", "icons")

def latest(name):
    """Le fichier du patch le plus recent."""
    found = glob.glob(f"{ROOT}/data/extracted/*/natives/STM/GUI/**/{name}*", recursive=True)
    if not found:
        raise SystemExit(f"fichier absent : {name}")
    return max(found, key=lambda f: int((re.search(r"patch_(\d+)", f) or [0, 0])[1]))

def palette():
    b = open(latest("colorPreset.gcp.2"), "rb").read()
    return [tuple(b[16 + 40 * i:20 + 40 * i]) for i in range(struct.unpack("<I", b[8:12])[0])]

def patterns(name):
    """Rectangles de chaque sequence d'un fichier .uvs : (gauche, haut, droite, bas, n° de texture)."""
    b = open(latest(name), "rb").read()
    _, _, seq_count, _ = struct.unpack("<4sIII", b[:16])
    _, seqs, pats = struct.unpack("<3Q", b[24:48])
    out = []
    for i in range(seq_count):
        count, first = struct.unpack("<II", b[seqs + 8 * i:seqs + 8 * i + 8])
        out.append([struct.unpack("<4fi", b[pats + 32 * j + 8:pats + 32 * j + 28]) for j in range(first, first + count)])
    return out

def tint(icon, color):
    r, g, b, a = icon.split()
    return Image.merge("RGBA", [ImageChops.multiply(c, Image.new("L", icon.size, v)) for c, v in zip((r, g, b), color)] + [a])

def encode(file):
    return base64.b64encode(open(f"{OUT}/{file}", "rb").read()).decode()

def load(name):
    return json.load(open(f"{ROOT}/data/database/{name}.json", encoding="utf-8"))

def by_number(rows, number):
    return next(r for r in rows if r["number"] == number)

# Position des couleurs dans la palette, confirmee par leur nom (I_WHITE, RARE_01...).
COLORS = {"white": 1, "gray": 2, "rose": 3, "pink": 4, "red": 5, "vermilion": 6, "orange": 7, "brown": 8, "ivory": 9,
          "yellow": 10, "lemon": 11, "sage-green": 12, "moss-green": 13, "green": 14, "emerald": 15, "sky": 16,
          "blue": 17, "ultramarine": 18, "blue-purple": 19, "purple": 20, "dark-purple": 21}
RARE_01 = 22
PIECES = ["head", "chest", "arms", "waist", "legs"]
CHARM = 5
JEWEL_LV1 = 56  # quatre montures de suite, tailles 1 a 4

def main():
    os.makedirs(OUT, exist_ok=True)
    colors = palette()
    items, equips = patterns("uvs000201.uvs.8")[:2]
    names = ["tex000201_0_IMLM4", "tex000201_1_IMLM4"]
    monsters = {16: "EM0150_00_0", 19: "EM0152_00_0", 26: "EM0159_00_0"}
    emblems = {n: f"tex_EmIcon_{code}_IMLM4" for n, code in monsters.items()}
    sheets = {}
    with tempfile.TemporaryDirectory() as tmp:
        files = [latest(n + ".tex.") for n in names + list(emblems.values())]
        subprocess.run(["node", os.path.join(os.path.dirname(os.path.abspath(__file__)), "tex2dds.js"), tmp, *files], check=True)
        for n in names + list(emblems.values()):
            with Image.open(f"{tmp}/{n}.dds") as im:
                sheets[n] = im.convert("RGBA")

    def cut(pattern):
        left, top, right, bottom, texture = pattern
        sheet = sheets[names[texture]]
        w, h = sheet.size
        return sheet.crop((round(left * w), round(top * h), round(right * w), round(bottom * h)))

    sections = []
    def add(section, slug, name, ident, note, white, color=None):
        entry = {"name": name, "id": ident, "note": note, "files": []}
        for suffix, image in [("", tint(white, color) if color else white)] + ([("-white", white)] if color else []):
            image.save(f"{OUT}/{slug}{suffix}.png")
            entry["files"].append(f"{slug}{suffix}.png")
        if not sections or sections[-1][0] != section:
            sections.append((section, []))
        sections[-1][1].append(entry)

    rows = load("monsters")
    for n in monsters:
        add("Monstres", f"monster-{n}", by_number(rows, n)["name"], f"monstre n° {n} · {monsters[n]}", "déjà en couleur", sheets[emblems[n]])
    rows = load("weapons")
    # Les icones ont ete reconnues a l'oeil. Numeros : armes lues le 28 decembre 2026.
    for kind, number, index in [("dual-blades", 91, 9), ("bow", 98, 19), ("switch-axe", None, 14)]:
        weapon = next((w for w in rows if w["kind"] == kind and w["number"] == number), None)
        label = kind.replace("-", " ").title()
        rarity = weapon["rarity"] if weapon else None
        add("Types d'arme", f"weapon-{kind}", label, f"icône d'équipement n° {index}",
            f"couleur de rareté {rarity} ({weapon['name']})" if weapon else "blanche", cut(equips[index]), colors[RARE_01 + rarity - 1] if weapon else None)
    rows = load("armors")
    for i, (piece, series) in enumerate(zip(PIECES, [100, 169, 96, 168, 227])):
        armor = by_number(rows, series)
        name = next(p["name"] for p in armor["pieces"] if p["kind"] == piece)
        add("Armures", f"armor-{piece}", piece.title(), f"icône d'équipement n° {i}", f"couleur de rareté {armor['rarity']} ({name})",
            cut(equips[i]), colors[RARE_01 + armor["rarity"] - 1])
    rank = by_number(load("charms"), 191)["ranks"][0]
    add("Charm", "charm", rank["name"], f"icône d'équipement n° {CHARM} · charm n° 191", f"couleur de rareté {rank['rarity']}",
        cut(equips[CHARM]), colors[RARE_01 + rank["rarity"] - 1])
    rows = load("jewels")
    for n in (8, 68, 126, 167, 169):
        jewel = by_number(rows, n)
        add("Jewels", f"jewel-{n}", jewel["name"], f"jewel n° {n} · icône d'objet n° {JEWEL_LV1 + jewel['level'] - 1}",
            f"couleur « {jewel['color']} »", cut(items[JEWEL_LV1 + jewel["level"] - 1]), colors[COLORS[jewel["color"]]])

    body = ""
    for title, entries in sections:
        body += f"<h2>{html.escape(title)}</h2>\n<div class=grid>\n"
        for e in entries:
            images = "".join(f'<img src="data:image/png;base64,{encode(f)}" alt="">' for f in e["files"])
            body += f"<figure>{images}<figcaption><b>{html.escape(e['name'])}</b><br>{html.escape(e['id'])}<br><i>{html.escape(e['note'])}</i></figcaption></figure>\n"
        body += "</div>\n"
    page = f"""<!DOCTYPE html>
<html lang="fr"><head><meta charset="utf-8"><title>Aperçu des icônes</title>
<style>body{{background:#1b1c22;color:#eee;font:16px Barlow,sans-serif;margin:32px}}h2{{margin:28px 0 10px}}
.grid{{display:flex;flex-wrap:wrap;gap:14px}}figure{{margin:0;padding:14px;background:#292b34;border-radius:8px;width:230px;text-align:center}}
img{{height:96px;margin:0 6px}}figcaption{{margin-top:8px;font-size:14px;line-height:1.4}}i{{color:#aaa}}</style></head><body>
<h1>Aperçu des icônes : échantillon</h1>
<p>À gauche, l'icône colorée. À droite, l'icône blanche d'origine. Images : Capcom, usage personnel.</p>
{body}</body></html>
"""
    open(f"{ROOT}/docs/apercu-icones.html", "w", encoding="utf-8", newline="\n").write(page)
    print(sum(len(e) for _, e in sections), "icônes")

if __name__ == "__main__":
    main()
