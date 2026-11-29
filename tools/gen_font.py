#!/usr/bin/env python3
"""Генерирует src/engine/font.rs: растровый шрифт 8×16 для 94 печатных ASCII-символов.

Нужен для эффекта «камера влетает в буквы»: при сильном зуме каждый символ
рисуется крупно, по точкам этого растра.

Исходный шрифт: DejaVu Sans Mono (свободная лицензия Bitstream Vera / DejaVu).
Запуск (нужен Pillow):

    python3 tools/gen_font.py путь/к/DejaVuSansMono.ttf > src/engine/font.rs
"""

import sys

from PIL import Image, ImageDraw, ImageFont

W, H = 8, 16          # размер растра одного символа
SCALE = 9             # рисуем крупно, потом усредняем
THRESHOLD = 0.28      # доля закрашенной площади, с которой точка считается «чернилами»


def raster(font, ch):
    big_w, big_h = W * SCALE, H * SCALE
    img = Image.new("L", (big_w, big_h), 0)
    d = ImageDraw.Draw(img)
    d.text((big_w / 2, big_h * 0.78), ch, font=font, fill=255, anchor="ms")
    rows = []
    for y in range(H):
        bits = 0
        for x in range(W):
            box = img.crop((x * SCALE, y * SCALE, (x + 1) * SCALE, (y + 1) * SCALE))
            ink = sum(box.tobytes()) / (255 * SCALE * SCALE)
            if ink > THRESHOLD:
                bits |= 1 << (W - 1 - x)
        rows.append(bits)
    return rows


def main():
    font = ImageFont.truetype(sys.argv[1], int(H * SCALE * 0.78))
    print("//! Растровый шрифт 8×16 для печатных ASCII-символов `!`..`~`.")
    print("//! Сгенерировано `tools/gen_font.py` из DejaVu Sans Mono, руками не править.")
    print()
    print("pub const W: usize = 8;")
    print("pub const H: usize = 16;")
    print()
    print("/// Строки растра, старший бит слева. Индекс: код символа минус 33.")
    print("pub const GLYPHS: [[u8; H]; 94] = [")
    for code in range(33, 127):
        ch = chr(code)
        rows = ", ".join(f"0x{r:02x}" for r in raster(font, ch))
        label = {"\\": "обратный слеш", "'": "апостроф"}.get(ch, ch)
        print(f"    [{rows}], // {label}")
    print("];")
    print()
    print("/// Есть ли «чернила» у символа `ch` в точке растра `(x, y)`.")
    print("#[inline]")
    print("pub fn ink(ch: char, x: usize, y: usize) -> bool {")
    print("    let code = ch as usize;")
    print("    if !(33..127).contains(&code) || x >= W || y >= H {")
    print("        return false;")
    print("    }")
    print("    GLYPHS[code - 33][y] & (0x80 >> x) != 0")
    print("}")


if __name__ == "__main__":
    main()
