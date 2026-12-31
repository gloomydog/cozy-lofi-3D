#!/bin/sh
# 部屋の箱と家具をすべて作り直す (assets/items.bin): tools/build_items.sh。作ったらアプリを再ビルドする
set -e; cd "$(dirname "$0")/.."
blender -b --factory-startup --python-exit-code 1 -P tools/build_items.py -- assets/items.bin 2>&1 | grep -E '三角形|Error|^  File'
