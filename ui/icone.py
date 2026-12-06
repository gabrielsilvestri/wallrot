# Gera ui/icone.ico (atalho e janela) e ui/icone.png (favicon): três monitores, em pé, deitado, em pé.
# Rodar: python ui/icone.py
from pathlib import Path
from PIL import Image, ImageDraw

AQUI = Path(__file__).parent
FUNDO = (17, 17, 17, 255)        # --color-surface escuro
BORDA = (20, 211, 191, 255)      # --color-primary
TELA_ALTO = (20, 211, 191, 255)
TELA_BAIXO = (6, 65, 59, 255)    # --color-on-primary


def tela(img, caixa):
    """Preenche a caixa com degradê vertical do turquesa pro verde escuro."""
    x0, y0, x1, y1 = caixa
    d = ImageDraw.Draw(img)
    for y in range(y0, y1):
        t = (y - y0) / max(1, y1 - y0 - 1)
        cor = tuple(round(a + (b - a) * t) for a, b in zip(TELA_ALTO, TELA_BAIXO))
        d.line([(x0, y), (x1 - 1, y)], fill=cor)


def desenhar(lado):
    s = 8  # supersampling
    L = lado * s
    img = Image.new("RGBA", (L, L), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, L - 1, L - 1], radius=round(L * 0.2), fill=FUNDO)

    u = L / 32  # grade de 32 unidades
    borda = max(round(u * 1.2), s)
    meio = 15 * u  # linha de centro dos três monitores, como estão na mesa
    caixas = [
        (2.5 * u, meio - 5.35 * u, 8.5 * u, meio + 5.35 * u),    # em pé, 9:16
        (9.5 * u, meio - 3.65 * u, 22.5 * u, meio + 3.65 * u),   # deitado, 16:9
        (23.5 * u, meio - 5.35 * u, 29.5 * u, meio + 5.35 * u),  # em pé, 9:16
    ]
    base = meio + 3.65 * u
    for x0, y0, x1, y1 in caixas:
        x0, y0, x1, y1 = round(x0), round(y0), round(x1), round(y1)
        d.rounded_rectangle([x0, y0, x1, y1], radius=round(u * 1.2), fill=BORDA)
        tela(img, (x0 + borda, y0 + borda, x1 - borda + 1, y1 - borda + 1))
    # pé do monitor do meio
    d.rectangle([round(14.5 * u), round(base), round(17.5 * u), round(base + 3 * u)], fill=BORDA)
    d.rectangle([round(12 * u), round(base + 3 * u), round(20 * u), round(base + 4.3 * u)], fill=BORDA)
    return img.resize((lado, lado), Image.LANCZOS)


tamanhos = [16, 24, 32, 48, 64, 128, 256]
imgs = [desenhar(t) for t in tamanhos]
imgs[-1].save(AQUI / "icone.ico", sizes=[(t, t) for t in tamanhos], append_images=imgs[:-1])
desenhar(64).save(AQUI / "icone.png")
print("ok")
