"""Prépare les données et les dessins de la barre de vie à partir du code de HunterPie.

python -I tools/monster-bar/make.py <code source de HunterPie> <dossier du projet> <en-us.xml>
Le dernier fichier est dans le dossier Languages d'un HunterPie installé.

Crée data/database/monster_traits.json et ailments.json, et crates/app/ui/monsters/*.svg.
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


def paint(color):
    alpha = int(color[1:3], 16) / 255
    return f'fill="#{color[3:]}"' + ("" if alpha == 1 else f' fill-opacity="{alpha:.3f}"')


def draw(node):
    """Convertit un dessin de HunterPie en SVG."""
    tag = node.tag.removeprefix(WPF)
    if tag == "DrawingGroup":
        assert node.get("Opacity", "1") == "1"
        inside = "".join(map(draw, node))
        matrix = node.get("Transform")
        return f'<g transform="matrix({matrix})">{inside}</g>' if matrix else inside
    assert tag == "GeometryDrawing", tag
    brush = paint(node.get("Brush"))
    path = node.get("Geometry")
    if path:
        rule, path = re.fullmatch(r"F([01]) M[\d.,]+z M0,0z (.*)", path).groups()
        return f'<path {brush} fill-rule="{"nonzero" if rule == "1" else "evenodd"}" d="{path}"/>'
    ellipse = node.find(f".//{WPF}EllipseGeometry")
    x, y = ellipse.get("Center").split(",")
    return f'<ellipse {brush} cx="{x}" cy="{y}" rx="{ellipse.get("RadiusX")}" ry="{ellipse.get("RadiusY")}"/>'


for file, prefix, size in (("Abnormalities", "ELEMENT_", 128), ("Icons", "CROWN_", 64)):
    for image in ET.parse(source / f"HunterPie.UI/Resources/{file}.xaml").getroot():
        key = image.get(KEY, "")
        if key.startswith(prefix) and image.tag == f"{WPF}DrawingImage":
            body = "".join(map(draw, image[0]))
            name = key.lower().replace("_", "-")
            svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}">{body}</svg>\n'
            (project / f"crates/app/ui/monsters/{name}.svg").write_text(svg, encoding="utf-8", newline="\n")
            print(name)
