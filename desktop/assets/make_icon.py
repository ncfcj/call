"""Gera o ícone do app: icon.ico (exe, atalhos e instalador), icon-64.rgba (janela) e icon-256.png.

O desenho está em icon.svg e, para os tamanhos pequenos, em icon-small.svg. O do Android
(ic_launcher_foreground.xml) é uma cópia à mão. Sem bibliotecas: o PNG e o ICO são escritos à mão.

Uso: python desktop/assets/make_icon.py
"""

import math
import struct
import xml.etree.ElementTree as ET
import zlib
from pathlib import Path

HERE = Path(__file__).parent


def rects(name):
    """O lado do desenho e os retângulos dele, do fundo para a frente."""
    svg = ET.parse(HERE / name).getroot()
    shapes = [
        (*(float(r.get(k)) for k in ("x", "y", "width", "height", "rx")), bytes.fromhex(r.get("fill")[1:]))
        for r in svg.iter("{http://www.w3.org/2000/svg}rect")
    ]
    return float(svg.get("viewBox").split()[2]), shapes


LARGE = rects("icon.svg")
SMALL = rects("icon-small.svg")


def coverage(d):
    """Distância assinada (em pixels) para cobertura de 0 a 1, com 1 px de suavização."""
    return max(0.0, min(1.0, 0.5 - d))


def pixel(x, y, n, drawing):
    side, shapes = drawing
    px = side / n  # tamanho de um pixel no desenho
    u, v = (x + 0.5) * px, (y + 0.5) * px
    color, alpha = (0, 0, 0), 0.0
    for left, top, w, h, r, fill in shapes:
        # Distância até a borda do retângulo de cantos redondos.
        qx = abs(u - left - w / 2) - w / 2 + r
        qy = abs(v - top - h / 2) - h / 2 + r
        a = coverage((math.hypot(max(qx, 0), max(qy, 0)) + min(max(qx, qy), 0) - r) / px)
        if alpha == 0:
            color, alpha = fill, a  # o fundo
        else:
            color = tuple(round(b + (f - b) * a) for b, f in zip(color, fill))
    return (*color, round(255 * alpha))


def rgba(n, drawing):
    return bytes(b for y in range(n) for x in range(n) for b in pixel(x, y, n, drawing))


def png(n):
    raw = rgba(n, SMALL if n <= 24 else LARGE)
    rows = b"".join(b"\x00" + raw[y * n * 4:(y + 1) * n * 4] for y in range(n))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


def ico(sizes):
    images = [png(n) for n in sizes]
    out = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    for n, data in zip(sizes, images):
        out += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    return out + b"".join(images)


if __name__ == "__main__":
    (HERE / "icon.ico").write_bytes(ico([16, 24, 32, 48, 64, 128, 256]))
    # O Windows encolhe este para a barra de título (16) e a de tarefas (24 ou 32).
    (HERE / "icon-64.rgba").write_bytes(rgba(64, SMALL))
    (HERE / "icon-256.png").write_bytes(png(256))
    print("icon.ico, icon-64.rgba e icon-256.png gerados")
