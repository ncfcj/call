#!/usr/bin/env python3
"""Mede paletas de interface: contraste, degraus de fundo e daltonismo. Só a biblioteca padrão.

    python3 paletas.py medir                     todas as paletas do paletas.json
    python3 paletas.py medir grafite-e-brasa     uma, com todos os números
    python3 paletas.py par "#ede6dc" "#171513"   o contraste entre duas cores
    python3 paletas.py rampa 60 0.012            degraus escuros e claros a partir de matiz e croma
    python3 paletas.py previa saida.html         as paletas numa tela de exemplo, para olhar

`medir` sai com código 1 se alguma paleta reprova. `--arquivo outro.json` mede outro arquivo.
"""

import argparse
import html
import json
import math
import re
import sys
from pathlib import Path

PADRAO = Path(__file__).with_name("paletas.json")
FUNDOS = ["fundo", "painel", "elevado", "realce", "flutuante"]
TEXTO, GRAFICO = 4.5, 3.0  # WCAG 2.2, critérios 1.4.3 e 1.4.11
# Distância mínima entre cores de estado no Oklab. Limite nosso, não de norma: abaixo dele, duas
# bolinhas pequenas se confundem.
DISTANCIA = 0.10

# (frente, fundos, mínimo). O que não é texto (borda, anel, bolinha) pede 3:1.
REGRAS = [
    ("texto", FUNDOS, TEXTO),
    ("atenuado", FUNDOS, TEXTO),
    ("destaque_texto", FUNDOS, TEXTO),
    ("perigo", FUNDOS, TEXTO),
    ("aviso", FUNDOS, TEXTO),
    ("sobre_destaque", ["destaque"], TEXTO),
    ("sobre_perigo", ["perigo_cheio"], TEXTO),
    ("falando", FUNDOS, GRAFICO),
    ("foco", FUNDOS, GRAFICO),
    ("borda_campo", FUNDOS[:3], GRAFICO),
]
ESTADOS = ["destaque", "falando", "perigo", "aviso"]

# Machado, Oliveira e Fernandes (2009), severidade 1,0, em RGB linear.
DALTONISMO = {
    "protanopia": (
        (0.152286, 1.052583, -0.204868),
        (0.114503, 0.786281, 0.099216),
        (-0.003882, -0.048116, 1.051998),
    ),
    "deuteranopia": (
        (0.367322, 0.860646, -0.227968),
        (0.280085, 0.672501, 0.047413),
        (-0.011820, 0.042940, 0.968881),
    ),
    "tritanopia": (
        (1.255528, -0.076749, -0.178779),
        (-0.078411, 0.930809, 0.147602),
        (0.004733, 0.691367, 0.303900),
    ),
}


def cor_valida(texto):
    """Confere o formato do que vem da linha de comando."""
    if not re.fullmatch(r"#?[0-9a-fA-F]{6}", texto):
        raise argparse.ArgumentTypeError(f"use o formato #rrggbb, e não {texto}")
    return texto


def linear(cor):
    """A cor "#rrggbb" em RGB linear, de 0 a 1."""
    cor = cor.lstrip("#")
    canais = [int(cor[i : i + 2], 16) / 255 for i in (0, 2, 4)]
    return [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in canais]


def para_hex(rgb):
    def canal(c):
        c = min(max(c, 0.0), 1.0)
        c = c * 12.92 if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055
        return round(c * 255)

    return "#" + "".join(f"{canal(c):02x}" for c in rgb)


def contraste(a, b):
    def luminancia(cor):
        r, g, b = linear(cor)
        return 0.2126 * r + 0.7152 * g + 0.0722 * b

    la, lb = luminancia(a), luminancia(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)


def oklab(rgb):
    r, g, b = rgb
    l = math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
    m = math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
    s = math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
    return (
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    )


def oklch(cor):
    l, a, b = oklab(linear(cor))
    return l, math.hypot(a, b), math.degrees(math.atan2(b, a)) % 360


def de_oklch(l, c, h):
    """OKLCH para hex. Fora do sRGB, diminui o croma até caber: claridade e matiz ficam."""
    while True:
        a, b = c * math.cos(math.radians(h)), c * math.sin(math.radians(h))
        l_ = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3
        m_ = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3
        s_ = (l - 0.0894841775 * a - 1.2914855480 * b) ** 3
        rgb = [
            4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_,
            -1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_,
            -0.0041960863 * l_ - 0.7034186147 * m_ + 1.7076147010 * s_,
        ]
        if c < 0.002 or all(-0.0005 <= x <= 1.0005 for x in rgb):
            return para_hex(rgb)
        c -= 0.002


def distancia(a, b, visao=None):
    """Distância no Oklab, com a visão comum ou com um tipo de daltonismo."""

    def ver(cor):
        rgb = linear(cor)
        if visao:
            rgb = [sum(p * c for p, c in zip(linha, rgb)) for linha in DALTONISMO[visao]]
        return oklab([min(max(c, 0.0), 1.0) for c in rgb])

    return math.dist(ver(a), ver(b))


def medir(cores):
    """Devolve (pares medidos, reprovações, avisos) de uma paleta."""
    pares, erros, avisos = [], [], []
    for frente, fundos, minimo in REGRAS:
        for fundo in fundos:
            razao = contraste(cores[frente], cores[fundo])
            pares.append((frente, fundo, razao, minimo))
            if razao < minimo:
                erros.append(f"{frente} sobre {fundo}: {razao:.2f}:1, pede {minimo}:1")
    for i, a in enumerate(ESTADOS):
        for b in ESTADOS[i + 1 :]:
            comum = distancia(cores[a], cores[b])
            if comum < DISTANCIA:
                erros.append(f"{a} e {b} são parecidos demais ({comum:.2f})")
            pior, tipo = min((distancia(cores[a], cores[b], v), v) for v in DALTONISMO)
            if pior < DISTANCIA <= comum:
                avisos.append(f"{a} e {b} se confundem na {tipo} ({pior:.2f}): use forma ou texto")
    pessoas = cores.get("pessoas", [])
    for i, cor in enumerate(pessoas, 1):
        razao = contraste(cores["sobre_pessoa"], cor)
        if razao < TEXTO:
            erros.append(f"iniciais sobre a cor {i} de pessoa: {razao:.2f}:1")
    return pares, erros, avisos


def comando_medir(paletas, nome):
    if nome and nome not in paletas:
        sys.exit(f"não achei '{nome}'. Há: {', '.join(paletas)}")
    reprovou = False
    for chave, paleta in paletas.items():
        if nome and chave != nome:
            continue
        pares, erros, avisos = medir(paleta["cores"])
        reprovou |= bool(erros)
        print(f"{'REPROVA' if erros else 'passa  '} {chave} ({paleta['modo']})")
        if nome:
            for frente, fundo, razao, minimo in pares:
                print(f"    {frente:15} sobre {fundo:13} {razao:5.2f}:1  (mínimo {minimo})")
        for linha in erros:
            print(f"    erro: {linha}")
        for linha in avisos:
            print(f"    aviso: {linha}")
    return reprovou


def comando_rampa(matiz, croma):
    for modo, degraus in (
        ("escuro", (0.195, 0.23, 0.27, 0.32)),
        ("claro", (0.965, 0.935, 0.90, 0.86)),
    ):
        cores = [de_oklch(l, croma, matiz) for l in degraus]
        print(modo, " ".join(f"{n}={c}" for n, c in zip(FUNDOS, cores)))


CELULA = """<section style="{variaveis}"><h2>{nome} <small>{modo}</small></h2><p>{ideia}</p>
<div class=app><nav><b>Conversas</b><a class=on>Ana Lima <i class=n>3</i></a><a>Bruno</a>
<b>Turma</b><a>Sala geral</a><a class=p><i class=av style="background:var(--p1)">AL</i>Ana
<i class=voz></i></a><a class=p><i class=av style="background:var(--p2)">BR</i>Bruno</a><a>avisos</a>
</nav><main><h3>avisos</h3><p><i class=av style="background:var(--p3)">CA</i><span><b>Carla</b>
<small>21:14</small><br>A chamada de hoje fica para as nove.</span></p>
<p class=erro>A mensagem não foi enviada. Confira a internet.</p>
<p class=aviso>A internet está instável.</p><div class=campo>Mensagem para avisos</div>
<div class=bs><button class=k>Entrar na sala</button><button>Silenciar</button>
<button class=x>Sair</button><button class=f>Com foco</button></div></main></div>
<div class=cores>{amostras}</div></section>"""

ESTILO = """body{margin:0;font:14px/20px system-ui,sans-serif;background:#777;display:grid;
grid-template-columns:1fr 1fr;gap:12px;padding:12px}section{background:var(--fundo);
color:var(--texto);padding:16px;border-radius:8px}h2,h3{margin:0;font-size:18px}small{
color:var(--atenuado);font-weight:400;font-size:12px}p{margin:8px 0}.app{display:grid;
grid-template-columns:180px 1fr;border:1px solid var(--divisoria);border-radius:8px;overflow:hidden}
nav{background:var(--painel);padding:8px}nav b{display:block;color:var(--atenuado);font-size:13px;
margin:8px 8px 4px}nav a{display:flex;align-items:center;gap:8px;padding:4px 8px;border-radius:8px;
color:var(--atenuado)}nav .on{background:var(--realce);color:var(--texto);font-weight:600}
nav .p{padding-left:16px}i{font-style:normal}.n{margin-left:auto;background:var(--destaque);
color:var(--sobre_destaque);font-size:12px;line-height:18px;padding:0 6px;border-radius:9px}
.av{width:22px;height:22px;line-height:22px;border-radius:6px;text-align:center;font-size:11px;
color:var(--sobre_pessoa);flex:none}.voz{width:10px;height:10px;border-radius:5px;margin-left:auto;
background:var(--falando)}main{padding:12px 16px}main p{display:flex;gap:8px}.erro{
color:var(--perigo)}.aviso{color:var(--aviso)}.campo{border:1px solid var(--borda_campo);
border-radius:8px;padding:8px 12px;color:var(--atenuado)}.bs{display:flex;gap:8px;margin-top:12px;
flex-wrap:wrap}button{font:inherit;border:0;border-radius:8px;padding:6px 14px;
background:var(--realce);color:var(--texto)}.k{background:var(--destaque);
color:var(--sobre_destaque);font-weight:600}.x{background:var(--perigo_cheio);
color:var(--sobre_perigo)}.f{outline:2px solid var(--foco);outline-offset:2px}
.cores{display:flex;margin-top:12px}.cores i{flex:1;height:28px}"""


def comando_previa(paletas, saida):
    blocos = []
    for paleta in paletas.values():
        cores = dict(paleta["cores"])
        pessoas = cores.pop("pessoas")
        variaveis = [f"--{n}:{c}" for n, c in cores.items()]
        variaveis += [f"--p{i}:{c}" for i, c in enumerate(pessoas, 1)]
        amostras = [f'<i style="background:{c}"></i>' for c in [*cores.values(), *pessoas]]
        blocos.append(
            CELULA.format(
                variaveis=";".join(variaveis),
                amostras="".join(amostras),
                **{k: html.escape(paleta[k]) for k in ("nome", "modo", "ideia")},
            )
        )
    pagina = f"<!doctype html><meta charset=utf-8><title>Paletas</title><style>{ESTILO}</style>"
    Path(saida).write_text(pagina + "".join(blocos), encoding="utf-8")


def main():
    ler = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ler.add_argument("--arquivo", type=Path, default=PADRAO)
    comandos = ler.add_subparsers(dest="comando", required=True)
    comandos.add_parser("medir").add_argument("nome", nargs="?")
    par = comandos.add_parser("par")
    par.add_argument("a", type=cor_valida)
    par.add_argument("b", type=cor_valida)
    rampa = comandos.add_parser("rampa")
    rampa.add_argument("matiz", type=float)
    rampa.add_argument("croma", type=float)
    comandos.add_parser("previa").add_argument("saida")
    args = ler.parse_args()

    if args.comando == "par":
        print(f"{contraste(args.a, args.b):.2f}:1")
        return
    if args.comando == "rampa":
        comando_rampa(args.matiz, args.croma)
        return
    paletas = json.loads(args.arquivo.read_text(encoding="utf-8"))
    if args.comando == "previa":
        comando_previa(paletas, args.saida)
    else:
        sys.exit(comando_medir(paletas, args.nome))


if __name__ == "__main__":
    main()
