"""앱 아이콘(icon.icns)을 만든다: 둥근 사각형 위에 쌓인 외장하드 3개."""
import os
import shutil
import subprocess
import sys

import pymupdf

out = sys.argv[1] if len(sys.argv) > 1 else "icon.icns"
iconset = "icon.iconset"
os.makedirs(iconset, exist_ok=True)
page = pymupdf.open().new_page(width=1024, height=1024)
sh = page.new_shape()
sh.draw_rect(pymupdf.Rect(100, 100, 924, 924), radius=0.22)
sh.finish(fill=(0.99, 0.99, 0.98), color=None)
for i, shade in enumerate(((0.165, 0.47, 0.84), (0.36, 0.40, 0.46), (0.36, 0.40, 0.46))):
    y = 262 + i * 175
    sh.draw_rect(pymupdf.Rect(230, y, 794, y + 145), radius=0.2)
    sh.finish(fill=shade, color=None)
    sh.draw_line((290, y + 72), (520, y + 72))
    sh.finish(color=(1, 1, 1), width=18, lineCap=1)
    sh.draw_circle((720, y + 72), 20)
    sh.finish(fill=(0.45, 0.88, 0.55) if i == 0 else (0.75, 0.78, 0.82), color=None)
sh.commit()
for size in (16, 32, 128, 256, 512):
    for scale in (1, 2):
        px = size * scale
        pix = page.get_pixmap(matrix=pymupdf.Matrix(px / 1024, px / 1024), alpha=True)
        pix.save(os.path.join(iconset, f"icon_{size}x{size}{'@2x' if scale == 2 else ''}.png"))
subprocess.run(["iconutil", "-c", "icns", iconset, "-o", out], check=True)
shutil.rmtree(iconset)
print("만듦:", out)
