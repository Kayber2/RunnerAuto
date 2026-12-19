"""Gera os fundos dos cards da Home (assets/cards/*.png). Requer: pillow e numpy."""
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

W, H = 744, 556  # 3x a proporção do card de referência
OUT = Path(__file__).resolve().parent.parent / "assets" / "cards"
yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
rng = np.random.default_rng(7)

def rgb(h):
    return np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)], np.float32)

def vertical(stops):
    t = yy[:, 0] / (H - 1)
    pos = [p for p, _ in stops]
    col = np.stack([np.interp(t, pos, [rgb(c)[k] for _, c in stops]) for k in range(3)], -1)
    return np.repeat(col[:, None, :], W, 1).astype(np.float32)

def blend(img, color, alpha):
    a = np.clip(alpha, 0, 1)[..., None]
    return img * (1 - a) + rgb(color) * a

def glow(cx, cy, rx, ry):
    return np.exp(-(((xx - cx) / rx) ** 2 + ((yy - cy) / ry) ** 2))

def save(name, img):
    noisy = img + rng.normal(0, 0.9, (H, W, 1))  # evita faixas no degradê
    Image.fromarray(np.clip(noisy, 0, 255).astype(np.uint8)).save(OUT / f"{name}.png", optimize=True)

# ---------- LarpCity: céu índigo + skyline ----------
def skyline(towers, blur):
    m = Image.new("L", (W, H), 0)
    d = ImageDraw.Draw(m)
    for x0, x1, top, roof in towers:
        w, mid = x1 - x0, (x0 + x1) / 2
        if roof == "round":
            d.rounded_rectangle([x0, top, x1, H], radius=w * 0.38, fill=255)
            d.rectangle([x0 - 4, top + 55, x1 + 4, H], fill=255)
        elif roof == "point":
            d.polygon([(x0, H), (x0, top + 45), (x0 + w * .22, top + 22), (mid, top),
                       (x1 - w * .22, top + 22), (x1, top + 45), (x1, H)], fill=255)
        elif roof == "spire":
            d.rectangle([mid - 2, top - 28, mid + 2, top + 10], fill=255)
            d.polygon([(x0, H), (x0, top + 34), (x0 + w * .25, top + 30), (x0 + w * .3, top),
                       (x1 - w * .3, top), (x1 - w * .25, top + 30), (x1, top + 34), (x1, H)], fill=255)
        else:
            d.rectangle([x0, top, x1, H], fill=255)
            d.rectangle([x0 + w * .3, top - 10, x1 - w * .3, top], fill=255)
    return np.asarray(m.filter(ImageFilter.GaussianBlur(blur)), np.float32) / 255

img = vertical([(0, "2b2c5c"), (.2, "30306a"), (.45, "1d1e34"), (.7, "131319"), (1, "101015")])
img = blend(img, "3a3b7d", glow(340, 40, 260, 150) * .45)
back = [(x, x + int(rng.integers(24, 46)), int(rng.integers(115, 200)), "flat") for x in range(0, W, 31)]
fade = np.interp(yy, [0, 200, 330], [1, .8, 0])
img = blend(img, "1d1e3e", skyline(back, 2.2) * fade * .65)
front = [
    (0, 24, 165, "flat"), (28, 78, 25, "round"), (84, 108, 170, "flat"), (121, 173, 42, "round"),
    (180, 215, 185, "flat"), (225, 276, 36, "point"), (280, 312, 150, "flat"), (322, 352, 135, "flat"),
    (354, 408, 95, "spire"), (414, 448, 160, "flat"), (453, 488, 105, "flat"), (496, 526, 175, "flat"),
    (533, 588, 55, "spire"), (598, 638, 110, "point"), (650, 690, 100, "flat"), (698, 733, 130, "round"),
]
fade = np.interp(yy, [0, 190, 340], [1, .85, 0])
img = blend(img, "161729", skyline(front, 1.4) * fade * .94)
img = blend(img, "35366a", glow(372, 235, 420, 55) * .13)  # névoa
save("larpcity", img)

# ---------- LarpCity Neo: rede orgânica violeta ----------
pts = []
for j in range(-1, 8):
    for i in range(-1, 10):
        pts.append((i * 94 + (j % 2) * 47 + rng.uniform(-30, 30), j * 86 + rng.uniform(-28, 28)))
# leve distorção para as arestas não ficarem retas
def warp(scale):
    n = Image.fromarray((rng.random((H // scale, W // scale)) * 255).astype(np.uint8))
    return (np.asarray(n.resize((W, H), Image.BICUBIC), np.float32) / 255 - .5) * 12
wx, wy = xx + warp(26), yy + warp(26)
d1 = np.full((H, W), 1e9, np.float32); d2 = d1.copy()
for px, py in pts:
    d = np.hypot(wx - px, wy - py).astype(np.float32)
    near = d < d1
    d2 = np.where(near, d1, np.minimum(d2, d)); d1 = np.where(near, d, d1)
edge = d2 - d1
img = vertical([(0, "1a1224"), (.5, "131118"), (1, "101013")])
side = np.clip(np.abs(xx - W / 2) / (W / 2), 0, 1) ** 2
mask = np.clip(np.interp(yy, [0, 130, 300, H], [1, .75, .18, .12]) + side * .55, 0, 1)
mask *= 1 - .65 * glow(W / 2, 260, 220, 160)
img = blend(img, "4a1668", np.exp(-(edge / 9.0) ** 2) * mask * .28)
img = blend(img, "55197a", np.exp(-(edge / 2.4) ** 2) * mask * .62)
save("larpcity_neo", img)

# ---------- Faixas diagonais (AMD, MiniXS, VODKA) ----------
def stripe(img, p0, p1, width, color, alpha, soft=3.0, halo=.3, tail=.28):
    p0, p1 = np.array(p0, np.float32) * 1.535, np.array(p1, np.float32) * 1.525
    width *= 1.53
    v = p1 - p0; length = np.linalg.norm(v); u = v / length
    t = ((xx - p0[0]) * u[0] + (yy - p0[1]) * u[1]) / length
    dist = np.abs((xx - p0[0]) * -u[1] + (yy - p0[1]) * u[0])
    along = np.interp(t, [-tail, .1, .45, .85, 1 + tail], [0, .75, 1, .65, 0])
    core = np.clip((width / 2 - dist) / soft + .5, 0, 1)
    aura = np.exp(-(dist / width) ** 2)
    return blend(img, color, (core * (1 - halo) + aura * halo) * along * alpha)

# coordenadas medidas sobre o print (card de ~486 x 366)
img = vertical([(0, "1f1117"), (.55, "151014"), (1, "100f12")])
img = blend(img, "35121a", glow(W, 0, 380, 300) * .6)
img = stripe(img, (-15, 100), (75, -10), 15, "6a101d", .75)
img = stripe(img, (-5, 160), (135, -5), 30, "640f1c", .70)
img = stripe(img, (30, 195), (150, 55), 12, "4d0e19", .55, soft=6)
img = stripe(img, (355, 55), (415, -10), 13, "8a1020", .65)
img = stripe(img, (385, 140), (500, 5), 28, "520e19", .55, soft=14)
img = stripe(img, (320, 380), (480, 195), 24, "5c0e1b", .70)
img = stripe(img, (385, 390), (500, 255), 14, "6d101e", .60)
save("larp_amd", img)

img = vertical([(0, "0e1827"), (.55, "0b131e"), (1, "0b0f15")])
img = blend(img, "07305f", glow(W, 0, 300, 230) * .65)
img = stripe(img, (-5, 140), (110, -5), 17, "0a4d9c", .80)
img = stripe(img, (0, 235), (165, 20), 30, "0866cf", .94, halo=.35)
img = stripe(img, (5, 305), (80, 205), 15, "0a4a92", .55, soft=7)
img = stripe(img, (400, 95), (495, -15), 36, "0955a8", .60, soft=22)
img = stripe(img, (400, 385), (500, 262), 24, "0a3566", .30, soft=18)
save("minixs", img)

img = vertical([(0, "102012"), (.55, "0e1511"), (1, "0d1212")])
img = blend(img, "1d5207", glow(W, 20, 270, 250) * .55)
img = stripe(img, (-10, 125), (95, -8), 29, "2b7d06", .82, halo=.35)
img = stripe(img, (0, 232), (62, 152), 14, "1d5509", .60, soft=7)
img = stripe(img, (318, 362), (482, 36), 31, "34900a", .84, halo=.4)
img = stripe(img, (255, 385), (440, 110), 21, "256b0c", .55, soft=9)
img = stripe(img, (405, 385), (500, 215), 16, "1c500a", .45, soft=10)
save("vodka", img)


# VODKA RDNA — variação Radeon do fundo VODKA, com faixas nos cantos.
img = vertical([(0, "361122"), (.55, "1b101c"), (1, "100f18")])
img = blend(img, "ae092a", glow(W, 20, 340, 235) * .55)
for a,b,w,c,opacity in [
    ((-12,138),(102,-12),24,"eb1639",.93),
    ((-4,202),(63,113),9,"942447",.78),
    ((312,382),(504,128),31,"e4133d",.85),
    ((262,392),(451,141),9,"ff5124",.69),
    ((399,394),(507,250),16,"8c153d",.66)]:
    img = stripe(img,a,b,w,c,opacity,halo=.32)
save("vodka_rdna",img)

# Larp Zer0 AMD
img = vertical([(0, "42221a"), (.55, "1c1416"), (1, "100f19")])
img = blend(img, "cd4b10", glow(W, 20, 340, 235) * .6)
for offset, width, color in [(0, 32, "ef5316"), (51, 7, "ffa552"), (89, 14, "99320d")]:
    img = stripe(img, (-15, 178+offset), (130+offset, -14), width, color, .86, halo=.32)
    img = stripe(img, (333-offset, 396), (507, 140-offset), width, color, .82, halo=.31)
save("larp_zer0_amd", img)
