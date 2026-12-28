"""Fabrique toutes les icones utilisees par le logiciel, dans data/icons/ (ignore par Git).
Entree : data/extracted/ (voir docs/icones.md)."""
import json, os, subprocess, tempfile
from PIL import Image
from make_sample import CHARM, COLORS, JEWEL_LV1, OUT, PIECES, RARE_01, ROOT, latest, palette, patterns, tint

HERE = os.path.dirname(os.path.abspath(__file__))
# Reconnues a l'oeil sur la planche du jeu.
WEAPONS = {"sword-shield": 6, "great-sword": 7, "long-sword": 8, "dual-blades": 9, "lance": 10, "gunlance": 11,
           "hammer": 12, "hunting-horn": 13, "switch-axe": 14, "charge-blade": 15, "insect-glaive": 16,
           "light-bowgun": 17, "heavy-bowgun": 18, "bow": 19}

def main():
    os.makedirs(OUT, exist_ok=True)
    colors = palette()
    items, equips = patterns("uvs000201.uvs.8")[:2]
    names = ["tex000201_0_IMLM4", "tex000201_1_IMLM4"]
    monsters = json.load(open(f"{HERE}/monsters.json", encoding="utf-8"))
    emblems = {n: f"tex_EmIcon_{code}_IMLM4" for n, code in monsters.items()}
    sheets = {}
    with tempfile.TemporaryDirectory() as tmp:
        files = [latest(n + ".tex.") for n in names + list(emblems.values())]
        subprocess.run(["node", f"{HERE}/tex2dds.js", tmp, *files], check=True)
        for n in names + list(emblems.values()):
            with Image.open(f"{tmp}/{n}.dds") as im:
                sheets[n] = im.convert("RGBA")

    def cut(pattern):
        left, top, right, bottom, texture = pattern
        sheet = sheets[names[texture]]
        w, h = sheet.size
        return sheet.crop((round(left * w), round(top * h), round(right * w), round(bottom * h)))

    count = 0
    def save(image, name):
        nonlocal count
        image.save(f"{OUT}/{name}.png")
        count += 1

    for n, emblem in emblems.items():
        save(sheets[emblem].resize((256, 256), Image.LANCZOS), f"monster-{n}")
    equipment = {f"weapon-{kind}": i for kind, i in WEAPONS.items()}
    equipment |= {f"armor-{piece}": i for i, piece in enumerate(PIECES)} | {"charm": CHARM}
    for name, index in equipment.items():
        white = cut(equips[index])
        save(white, name)
        for rarity in range(1, 13):
            save(tint(white, colors[RARE_01 + rarity - 1]), f"{name}-r{rarity}")
    for level in range(1, 5):
        white = cut(items[JEWEL_LV1 + level - 1])
        for color, position in COLORS.items():
            save(tint(white, colors[position]), f"jewel-{level}-{color}")
    print(count, "icones")

if __name__ == "__main__":
    main()
