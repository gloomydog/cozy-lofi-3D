#!/bin/sh
# キャラを選ぶ画面の絵 (assets/pick.png) を、アプリ自身の描画から作る: tools/build_pick.sh [実行ファイル]。作ったら再ビルドする
set -e; cd "$(dirname "$0")/.."; W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
"${1:-target/release/cozy-room}" --shot 1024 "$W/0.png" hour=12 char=claude solo=1 , "$W/1.png" char=fish solo=1
python3 - "$W" <<'P'
import sys
from PIL import Image, ImageDraw, ImageFont, ImageFilter
W = sys.argv[1]; S = 2; font = lambda n: ImageFont.truetype('/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc', n*S)
im = Image.new('RGBA', (768*S, 608*S)); d = ImageDraw.Draw(im)  # 上 512: 2人 (384x512 ずつ)、下 96: 見出し
for i, (name, col) in enumerate((('Claude', '#c9562f'), ('Deepseek', '#3b4a8f'))):
    c = Image.open(f'{W}/{i}.png'); k = 452*S/c.height; c = c.resize((round(c.width*k), 452*S), Image.LANCZOS); x = (384*i+192)*S
    cell = Image.new('RGBA', (384*S, 512*S)); cell.alpha_composite(c.crop((max(0, (c.width-384*S)//2), 0, min(c.width, (c.width+384*S)//2), c.height)), (max(0, (384*S-c.width)//2), 0)); im.paste(cell, (384*i*S, 0))
    d.rounded_rectangle((x-104*S, 456*S, x+104*S, 504*S), 24*S, '#fbf1de', col, 3*S); d.text((x, 479*S), name, col, font(25), 'mm')
t = Image.new('RGBA', im.size); ImageDraw.Draw(t).text((384*S, 560*S), 'Who are you staying with?', '#fbf1de', font(40), 'mm', stroke_width=5*S, stroke_fill='#4a2f25'); im.alpha_composite(t)
im.resize((768, 608), Image.LANCZOS).quantize(255, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).convert('RGBA').save('assets/pick.png', optimize=True)
P
ls -l assets/pick.png
