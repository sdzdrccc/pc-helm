"""生成 PC Helm 图标：黑底 + 白色切角方块 + 黑色 H。

纯标准库实现（zlib / struct），不依赖 Pillow。
运行：python scripts/gen-icons.py
"""

import struct
import zlib
from pathlib import Path

OUT_DIR = Path(__file__).resolve().parent.parent / "src-tauri" / "icons"

BLACK = (0x0A, 0x0A, 0x0A, 0xFF)
WHITE = (0xFA, 0xFA, 0xFA, 0xFF)


def pixel(x: int, y: int, size: int) -> tuple[int, int, int, int]:
    nx, ny = (x + 0.5) / size, (y + 0.5) / size

    # 切角矩形：右下角斜切，呼应界面的标志性切角
    in_plate = (
        0.16 <= nx <= 0.84
        and 0.16 <= ny <= 0.84
        and nx + ny <= 1.40
    )
    if not in_plate:
        return BLACK

    # 镂空 H：两竖一横
    left_bar = 0.30 <= nx <= 0.38 and 0.32 <= ny <= 0.68
    right_bar = 0.62 <= nx <= 0.70 and 0.32 <= ny <= 0.68
    cross_bar = 0.30 <= nx <= 0.70 and 0.47 <= ny <= 0.53
    if left_bar or right_bar or cross_bar:
        return BLACK

    return WHITE


def png_bytes(size: int) -> bytes:
    raw = bytearray()
    for y in range(size):
        raw.append(0)  # filter: none
        for x in range(size):
            raw.extend(pixel(x, y, size))

    def chunk(tag: bytes, data: bytes) -> bytes:
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def ico_bytes(sizes: list[int]) -> bytes:
    images = [(s, png_bytes(s)) for s in sizes]
    out = bytearray(struct.pack("<HHH", 0, 1, len(images)))
    offset = 6 + 16 * len(images)
    for size, data in images:
        out.extend(
            struct.pack(
                "<BBBBHHII",
                size % 256,
                size % 256,
                0,
                0,
                1,
                32,
                len(data),
                offset,
            )
        )
        offset += len(data)
    for _, data in images:
        out.extend(data)
    return bytes(out)


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    for name, size in [
        ("32x32.png", 32),
        ("128x128.png", 128),
        ("128x128@2x.png", 256),
    ]:
        (OUT_DIR / name).write_bytes(png_bytes(size))
    (OUT_DIR / "icon.ico").write_bytes(ico_bytes([16, 32, 48, 64, 128, 256]))
    print(f"图标已生成：{OUT_DIR}")


if __name__ == "__main__":
    main()
