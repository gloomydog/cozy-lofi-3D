#!/bin/sh
# 編集画面の文字と丸の絵 (assets/ui.png, ui.json) を作る: tools/build_ui.sh。要 Pillow と NotoSansCJK-Bold
set -e; cd "$(dirname "$0")/.."
python3 - <<'P'
import json
from PIL import Image, ImageDraw, ImageFont
f = ImageFont.truetype('/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc', 26); C = [chr(i) for i in range(32, 127)]; W, H = 32, 48
im = Image.new('L', (W*16, H*6+64)); d = ImageDraw.Draw(im)
for i, c in enumerate(C): d.text((i % 16*W+2, i//16*H+H//2), c, 255, f, 'lm')
b = Image.new('L', (256, 256)); ImageDraw.Draw(b).ellipse((4, 4, 251, 251), 255); im.paste(b.resize((64, 64), Image.LANCZOS), (0, H*6)); d.rectangle((80, H*6, 143, H*6+63), 255)
Image.merge('LA', (Image.new('L', im.size, 255), im)).save('assets/ui.png', optimize=True)
json.dump([round(f.getlength(c), 2) for c in C], open('assets/ui.json', 'w'))
P
ls -l assets/ui.png
