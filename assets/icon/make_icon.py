"""產生 amo 的 app 圖標（需要 Python 與 Pillow）。

    python assets/icon/make_icon.py

輸出（都放在這個資料夾）：
- amo.ico            Windows 執行檔圖標（16～256 多種尺寸），由 crates/app/build.rs 嵌進 amo.exe
- amo-256.png        視窗左上角與工作列的圖標，由 crates/app/src/lib.rs 載入
- amo-32.png … amo-512@2x.png   macOS Amo.app 的圖標，由 cargo-bundle 轉成 .icns

設計：深藍圓角底、淡淡的格線、藍色面積＋一條上升的紅線（台股漲紅），終點一個白點。
顏色取自 app 的配色（ui/theme.rs 的 UP、TREND）。
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
SIZE = 1024
SCALE = 4  # 先畫 4 倍大再縮小，邊緣才平滑（反鋸齒）

UP = (230, 72, 72)  # theme::UP
TREND = (78, 140, 230)  # theme::TREND
BG_TOP = (36, 62, 104)
BG_BOTTOM = (16, 28, 52)


def s(v: float) -> int:
    """設計座標（1024 為基準）→ 放大後的像素。"""
    return round(v * SCALE)


def draw() -> Image.Image:
    n = SIZE * SCALE
    margin, radius = 40, 220

    # 背景：上淺下深的漸層，用圓角矩形當遮罩
    gradient = Image.new("RGBA", (n, n))
    g = ImageDraw.Draw(gradient)
    for y in range(n):
        t = y / (n - 1)
        color = tuple(round(a + (b - a) * t) for a, b in zip(BG_TOP, BG_BOTTOM))
        g.line([(0, y), (n, y)], fill=(*color, 255))
    mask = Image.new("L", (n, n), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [s(margin), s(margin), s(SIZE - margin), s(SIZE - margin)], radius=s(radius), fill=255
    )
    icon = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    icon.paste(gradient, (0, 0), mask)

    # 格線。半透明的東西都畫在獨立圖層再疊上去：
    # 直接在 RGBA 圖上畫半透明的線，Pillow 會「取代」像素而不是混色，底色會被挖成半透明
    grid = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    for y in (360, 560, 760):
        ImageDraw.Draw(grid).line([(s(170), s(y)), (s(854), s(y))], fill=(255, 255, 255, 22), width=s(6))
    icon = Image.alpha_composite(icon, grid)

    # 走勢：先跌一點再一路往上
    points = [(170, 700), (330, 600), (470, 650), (640, 450), (854, 270)]
    pts = [(s(x), s(y)) for x, y in points]

    # 線下的面積：藍色，往下漸漸變透明
    shape = Image.new("L", (n, n), 0)
    ImageDraw.Draw(shape).polygon(pts + [(s(854), s(840)), (s(170), s(840))], fill=255)
    fade = Image.new("L", (n, n), 0)
    top, bottom = s(270), s(840)
    for y in range(top, bottom):
        ImageDraw.Draw(fade).line([(0, y), (n, y)], fill=round(150 * (1 - (y - top) / (bottom - top))))
    alpha = Image.composite(fade, Image.new("L", (n, n), 0), shape)
    area = Image.new("RGBA", (n, n), (*TREND, 0))
    area.putalpha(alpha)
    icon = Image.alpha_composite(icon, area)

    # 紅線發一點光，小尺寸時比較搶眼
    glow = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    ImageDraw.Draw(glow).line(pts, fill=(*UP, 160), width=s(110), joint="curve")
    glow = glow.filter(ImageFilter.GaussianBlur(s(28)))
    icon = Image.alpha_composite(icon, glow)

    d = ImageDraw.Draw(icon)
    d.line(pts, fill=(*UP, 255), width=s(64), joint="curve")
    # 線的兩端畫成圓頭
    for x, y in pts[:1]:
        r = s(32)
        d.ellipse([x - r, y - r, x + r, y + r], fill=(*UP, 255))
    # 終點：白點紅框
    x, y = pts[-1]
    for r, color in ((s(66), UP), (s(38), (255, 255, 255))):
        d.ellipse([x - r, y - r, x + r, y + r], fill=(*color, 255))

    return icon.resize((SIZE, SIZE), Image.LANCZOS)


def main() -> None:
    icon = draw()
    icon.save(HERE / "amo.ico", sizes=[(v, v) for v in (16, 24, 32, 48, 64, 128, 256)])
    icon.resize((256, 256), Image.LANCZOS).save(HERE / "amo-256.png")
    # macOS：檔名的 @2x 讓 cargo-bundle 知道是 Retina 版本
    for name, px in (("amo-32", 32), ("amo-128", 128), ("amo-256", 256), ("amo-512", 512), ("amo-512@2x", 1024)):
        icon.resize((px, px), Image.LANCZOS).save(HERE / f"{name}.png")
    print("done:", sorted(p.name for p in HERE.iterdir() if p.suffix in {".png", ".ico"}))


if __name__ == "__main__":
    main()
