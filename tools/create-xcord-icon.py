"""Generate X-Cord's original glass ribbon icon. Requires Pillow."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

root = Path(__file__).resolve().parents[1]
N = 1024
im = Image.new('RGBA', (N, N))
mask = Image.new('L', (N, N))
ImageDraw.Draw(mask).rounded_rectangle((48, 48, 976, 976), radius=245, fill=255)
pixels = im.load()
for y in range(N):
    for x in range(N):
        light = max(0, 1 - ((x - 250)**2 + (y - 120)**2)**0.5 / 850)
        pixels[x, y] = (int(24 + 49*light), int(23 + 43*light), int(63 + 95*light), 255)
im.putalpha(mask)
draw = ImageDraw.Draw(im)
draw.rounded_rectangle((53, 53, 971, 971), radius=240, outline=(175, 168, 255, 190), width=7)
def ribbon(points, colors):
    global im
    m = Image.new('L', (N, N))
    ImageDraw.Draw(m).polygon(points, fill=255)
    layer = Image.new('RGBA', (N, N))
    p = layer.load()
    for y in range(160, 870):
        t = (y-160)/710
        c = tuple(int(a*(1-t)+b*t) for a,b in zip(*colors))
        for x in range(160, 865): p[x,y] = (*c, 255)
    layer.putalpha(m)
    glow = Image.new('RGBA', (N,N), (115, 100, 255, 0))
    glow.putalpha(m.filter(ImageFilter.GaussianBlur(24)).point(lambda a: a//2))
    im = Image.alpha_composite(im, glow)
    im = Image.alpha_composite(im, layer)

ribbon([(190,255),(286,166),(835,755),(740,850)], [(179,223,255),(92,95,238)])
ribbon([(740,166),(835,255),(286,850),(190,755)], [(231,206,255),(117,105,255)])
draw = ImageDraw.Draw(im)
draw.line([(740,166),(190,755)], fill=(248,235,255,255), width=8)
draw.line([(190,255),(286,166)], fill=(225,245,255,255), width=7)
out = root / 'assets/xcord'
out.mkdir(parents=True, exist_ok=True)
im.save(out / 'icon.png')
im.save(root / 'packaging/windows/xcord.ico', sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
for p in (root / 'packaging/linux/hicolor').glob('*/apps/xcord.png'):
    size = int(p.parts[-3].split('x')[0])
    im.resize((size,size), Image.Resampling.LANCZOS).save(p)
im.save(root / 'packaging/macos/X-Cord.icns')
tray = Image.new('RGBA', (72, 72))
tray_draw = ImageDraw.Draw(tray)
tray_draw.polygon([(0,10),(10,0),(71,61),(61,71)], fill='black')
tray_draw.polygon([(61,0),(71,10),(10,71),(0,61)], fill='black')
tray.save(out / 'tray.png')
