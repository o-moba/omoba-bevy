"""Create a single local HTML file. Optional captures stay outside the repository."""
import argparse
from base64 import b64encode
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
TYPES = {".ttf": "font/ttf", ".jpg": "image/jpeg", ".jpeg": "image/jpeg",
         ".png": "image/png", ".webp": "image/webp", ".txt": "text/plain;charset=utf-8"}


def uri(file):
    return "data:" + TYPES[file.suffix] + ";base64," + b64encode(file.read_bytes()).decode("ascii")


def bundle(directory=None):
    captures = {}
    if directory:
        routes = (HERE / "screens.js").read_text().partition("const flows =")[0]
        for name in re.findall(r'^  "([\w-]+)": ', routes, re.M):
            for suffix in (".png", ".webp", ".jpg", ".jpeg"):
                file = directory / (name + suffix)
                if file.is_file():
                    captures[name] = uri(file)
                    break

    def script(match):
        name = match[1]
        text = (HERE / name).read_text()
        if name == "assets.js":
            text = re.sub(r'"((?:art/|\.\./\.\./client/)[^"]+)"',
                          lambda asset: json.dumps(uri(HERE / asset[1])), text)
        if name == "mirror.js":
            text = text.replace("const evidence = {};", f"const evidence = {json.dumps(captures)};")
            if captures and "data:image/" not in text:
                raise ValueError("Capture insertion point is missing")
        return "<script>" + text.replace("</script", "<\\/script") + "</script>"

    def css(match):
        text = (HERE / match[1]).read_text()
        text = re.sub(r"""url\(['"]?([./\w@-]+)['"]?\)""",
                      lambda asset: "url(" + uri(HERE / asset[1]) + ")", text)
        return "<style>" + text + "</style>"

    html = (HERE / "index.html").read_text()
    html = re.sub(r'<link rel="stylesheet" href="(.*?)"\s*/?>', css, html)
    html = re.sub(r'<script src="(.*?)"></script>', script, html)
    return html.replace('href="licenses.txt"', 'download="licenses.txt" href="' + uri(HERE / "licenses.txt") + '"')


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file", type=Path)
    parser.add_argument("--captures", type=Path, help="Private screenshots named <screen-id>.png or .webp")
    args = parser.parse_args()
    if args.captures and not args.captures.is_dir():
        parser.error("Missing captures directory")
    if args.file.resolve() == HERE / "index.html" or args.file.suffix != ".html":
        parser.error("Choose a new HTML output path")
    args.file.write_text(bundle(args.captures), encoding="utf-8")
