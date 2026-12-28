"""Prépare les données et les dessins de la barre de vie et du DPS meter à partir du code de HunterPie.

python -I tools/monster-bar/make.py <code source de HunterPie> <dossier du projet> <en-us.xml>
Le dernier fichier est dans le dossier Languages d'un HunterPie installé.

Crée monster_traits.json, ailments.json et npcs.json dans data/database/, et les SVG de
crates/app/ui/monsters/ et crates/app/ui/meter/.
"""
import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

source, project, language = map(Path, sys.argv[1:4])
WPF = "{http://schemas.microsoft.com/winfx/2006/xaml/presentation}"
KEY = "{http://schemas.microsoft.com/winfx/2006/xaml}Key"

strings = ET.parse(language).getroot()
names = {node.get("Id"): node.get("String") for node in strings.iter() if node.get("String")}
data = ET.parse(source / "HunterPie/Game/Wilds/Data/MonsterData.xml").getroot()


def write(name, rows):
    lines = ",\n".join(json.dumps(row, sort_keys=True) for row in rows)
    path = project / "data/database" / f"{name}.json"
    path.write_text(f"[\n{lines}\n]\n", encoding="utf-8", newline="\n")
    print(name, len(rows))


def part_name(key):
    # « unk… » et les rares parties sans nom anglais dans HunterPie restent inconnues.
    return None if key == "PART_UNKNOWN" else names.get(key)


write("ailments", [
    {"number": int(node.get("Id")), "name": names[node.get("String")],
     "color": node.get("String").removeprefix("AILMENT_").lower()}
    for node in data.find("Ailments")
    # Les altérations que HunterPie ne connaît pas (« unk… ») restent inconnues.
    if node.get("String") in names
])
write("monster_traits", [
    {"number": int(node.get("Id")),
     # Tailles à partir desquelles le monstre a une couronne. Absentes pour quelques monstres.
     "crowns": None if node.find("Crowns") is None else
     {key.lower(): int(node.find("Crowns").get(key)) for key in ("Gold", "Silver", "Mini")},
     "capturable": node.get("IsNotCapturable") != "True",
     "types": [names[item.get("Name")] for item in node.findall("Types/Type")],
     # Dans l'ordre du jeu. null : partie que HunterPie ne connaît pas.
     "parts": [part_name(item.get("String")) for item in node.findall("Parts/Part")],
     "weaknesses": [item.get("Name") for item in node.findall("Weaknesses/Weakness")]}
    for node in data.find("Monsters")
])

# Chasseurs de soutien.
write("npcs", [{"number": int(node.get("Id")), "name": node.get("String")}
               for node in strings.findall("Npcs/Wilds/Npc")])


def paint(color, what="fill", opacity=1.0):
    # Les icônes d'une seule couleur sont teintées par le thème : White@400 de HunterPie.
    color = "#FF929495" if color.startswith("{") else color
    alpha = int(color[1:3], 16) / 255 * opacity
    return f'{what}="#{color[3:]}"' + ("" if alpha == 1 else f' {what}-opacity="{alpha:.3f}"')


def style(node):
    """Remplissage et contour d'un dessin."""
    brush, solid = node.get("Brush"), node.find(f"{WPF}GeometryDrawing.Brush/{WPF}SolidColorBrush")
    if solid is not None:
        fill = paint(solid.get("Color"), opacity=float(solid.get("Opacity", 1)))
    else:
        fill = paint(brush) if brush else 'fill="none"'
    pen = node.find(f"{WPF}GeometryDrawing.Pen/{WPF}Pen")
    if pen is None:
        return fill
    cap = {"Flat": "butt"}.get(pen.get("StartLineCap"), pen.get("StartLineCap").lower())
    return f'{fill} {paint(pen.get("Brush"), "stroke")} stroke-width="{pen.get("Thickness")}" stroke-linecap="{cap}"'


def draw(node):
    """Convertit un dessin de HunterPie en SVG."""
    tag = node.tag.removeprefix(WPF)
    if tag == "DrawingGroup":
        assert node.get("Opacity", "1") == "1"
        inside = "".join(map(draw, node))
        matrix = node.get("Transform")
        return f'<g transform="matrix({matrix})">{inside}</g>' if matrix else inside
    assert tag == "GeometryDrawing", tag
    brush = style(node)
    path = node.get("Geometry")
    if path:
        rule, path = re.fullmatch(r"F([01]) M[\d.,]+z M0,0z (.*)", path).groups()
        return f'<path {brush} fill-rule="{"nonzero" if rule == "1" else "evenodd"}" d="{path}"/>'
    ellipse = node.find(f".//{WPF}EllipseGeometry")
    x, y = ellipse.get("Center").split(",")
    return f'<ellipse {brush} cx="{x}" cy="{y}" rx="{ellipse.get("RadiusX")}" ry="{ellipse.get("RadiusY")}"/>'


WEAPONS = {
    "GREATSWORD": "great-sword", "SWORDANDSHIELD": "sword-shield", "DUALBLADES": "dual-blades",
    "LONGSWORD": "long-sword", "HAMMER": "hammer", "HUNTINGHORN": "hunting-horn", "LANCE": "lance",
    "GUNLANCE": "gunlance", "SWITCHAXE": "switch-axe", "CHARGEBLADE": "charge-blade",
    "INSECTGLAIVE": "insect-glaive", "BOW": "bow", "HEAVYBOWGUN": "heavy-bowgun", "LIGHTBOWGUN": "light-bowgun",
}
METER = {f"ICON_{key}": f"weapon-{name}" for key, name in WEAPONS.items()}
METER |= {"ICON_STOPWATCH": "stopwatch", "ICON_SKULL": "skull"}
# Windows cadre ces dessins selon leur contour. Centres mesurés dans un navigateur (getBBox), taille
# réglée sur une image du DPS meter dessinée par HunterPie.
CENTERS = {
    "great-sword": (20, 31.5), "sword-shield": (32.5, 32), "dual-blades": (22.5, 32.5), "long-sword": (32, 31.5),
    "hammer": (21, 33), "hunting-horn": (28, 32), "lance": (32.5, 32), "gunlance": (27, 32.5),
    "switch-axe": (29, 32.5), "charge-blade": (25, 32), "insect-glaive": (32.5, 32.5), "bow": (33, 32),
    "heavy-bowgun": (27, 31.5), "light-bowgun": (27, 32),
}
FRAMES = {f"weapon-{name}": f"{x - 30.5} {y - 30.5} 61 61" for name, (x, y) in CENTERS.items()}
FRAMES["stopwatch"] = "64 48 384 416"

for file in ("Abnormalities", "Icons"):
    for image in ET.parse(source / f"HunterPie.UI/Resources/{file}.xaml").getroot():
        key = image.get(KEY, "")
        if image.tag != f"{WPF}DrawingImage":
            continue
        if key.startswith(("ELEMENT_", "CROWN_")):
            path = f"monsters/{key.lower().replace('_', '-')}"
        elif key in METER:
            path = f"meter/{METER[key]}"
        else:
            continue
        height, width = re.match(r"M0,0 V(\d+) H(\d+)", image[0][0].get("ClipGeometry")).groups()
        frame = FRAMES.get(METER.get(key), f"0 0 {width} {height}")
        svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{frame}">'
               f'{"".join(map(draw, image[0]))}</svg>\n')
        file_path = project / f"crates/app/ui/{path}.svg"
        file_path.parent.mkdir(exist_ok=True)
        file_path.write_text(svg, encoding="utf-8", newline="\n")
        print(path)
