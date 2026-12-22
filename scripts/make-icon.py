"""Draws rexplorer's icon (a ribbon folded into an R, blue with a teal face) into crates/app/app.ico.

    python -I scripts/make-icon.py [dest.ico]

Standard library only. From 32 px up the shapes are outlines on a 256-unit grid, filled by even-odd scan lines with a
vertical colour ramp and averaged down, so every size is drawn directly. 16, 20 and 24 px (the title bar and taskbar
at 100 to 150 % display scale) are hand-placed pixel maps that keep the R's counter and gaps open by at least one
pixel. Sizes 16-64 are 32-bit BMP entries, 256 is PNG.
"""
from math import cos, sin, pi, ceil
import struct
import sys
import zlib

SIZES = (16, 20, 24, 32, 40, 48, 64, 256)


def shape(*nodes):
    """Move, lines and cubic curves on a 256 unit grid."""
    pts = [nodes[0]]
    for p in nodes[1:]:
        if len(p) == 2:
            pts.append(p)
        else:
            a, b = pts[-1]
            c, d, e, f, g, h = p
            for k in range(1, 25):
                v = k / 24
                u = 1 - v
                pts.append((a*u**3 + 3*c*u*u*v + 3*e*u*v*v + g*v**3,
                            b*u**3 + 3*d*u*u*v + 3*f*u*v*v + h*v**3))
    return pts


def box(x, y, w, h, r):
    return [(cx + r*cos(k*pi/32), cy + r*sin(k*pi/32))
            for cx, cy, start in [(x+w-r, y+h-r, 0), (x+r, y+h-r, 16),
                                  (x+r, y+r, 32), (x+w-r, y+r, 48)]
            for k in range(start, start+17)]


def render(n):
    # Even-odd scan conversion with vertical colour ramps, then area-average RGBA.
    samples = 8 if n < 64 else 4
    side = n*samples
    scale = side/256
    canvas = [[None]*side for _ in range(side)]

    def ink(colors, *paths):
        rgb = [bytes.fromhex(c) for c in colors.split()]
        edges = [[] for _ in range(side)]
        for path in paths:
            for (x, y), (xx, yy) in zip(path, path[1:] + path[:1]):
                if y == yy:
                    continue
                start, stop = sorted((ceil(y*scale-.5), ceil(yy*scale-.5)))
                for j in range(max(start, 0), min(side, stop)):
                    cross = x*scale + (xx-x)*(j+.5-y*scale)/(yy-y)
                    edges[j].append(max(0, min(side, ceil(cross-.5))))
        active = [j for j, row in enumerate(edges) if row]
        if not active:
            return
        for j in active:
            t = (j-active[0])/max(1, active[-1]-active[0])*(len(rgb)-1)
            lo = min(int(t), len(rgb)-2)
            color = rgb[0] if len(rgb) == 1 else bytes(
                round(a+(b-a)*(t-lo)) for a, b in zip(rgb[lo], rgb[lo+1]))
            xs = sorted(edges[j])
            for left, right in zip(xs[::2], xs[1::2]):
                canvas[j][left:right] = [color]*(right-left)

    paint(ink, n)
    rows = []
    for y in range(0, side, samples):
        row = []
        for x in range(0, side, samples):
            block = [p for line in canvas[y:y+samples] for p in line[x:x+samples] if p]
            count = len(block)
            row.append(tuple(round(sum(c)/count) for c in zip(*block)) +
                       (round(255*count/samples**2),) if count else (0, 0, 0, 0))
        rows.append(row)
    return rows


def png(n, rows):
    def chunk(tag, body):
        return struct.pack('>I', len(body)) + tag + body + struct.pack('>I', zlib.crc32(tag+body))
    raw = b''.join(b'\0' + bytes(v for p in row for v in p) for row in rows)
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', n, n, 8, 6, 0, 0, 0)) +
            chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b''))


def dib(n, rows):
    head = struct.pack('<IiiHHIIiiII', 40, n, n*2, 1, 32, 0, 0, 0, 0, 0, 0)
    bits = b''.join(bytes((b, g, r, a)) for line in reversed(rows) for r, g, b, a in line)
    mask = b''.join(sum((a == 0) << (32*((n+31)//32)-1-x)
                        for x, (_, _, _, a) in enumerate(line)).to_bytes(4*((n+31)//32), 'big')
                    for line in reversed(rows))
    return head + bits + mask


def main(dst):
    table = bytearray(struct.pack('<HHH', 0, 1, len(SIZES)))
    data = bytearray()
    for n in SIZES:
        rows = small(n) if n in GRIDS else render(n)
        entry = png(n, rows) if n == 256 else dib(n, rows)
        table.extend(struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(entry), 6 + 16*len(SIZES) + len(data)))
        data.extend(entry)
    with open(dst, 'wb') as f:
        f.write(table + data)
    print(f'{dst}: sizes {list(SIZES)}, {len(table) + len(data)} bytes')


def paint(ink, n):
    # A bent ribbon forms the bowl and leg of an R. The low stroke doubles as a page fold.
    ink('2878F2 234BC5', shape((27, 221), (27, 51), (27, 31, 39, 18, 59, 18),
         (143, 18), (232, 18, 253, 111, 188, 153), (237, 225),
         (242, 232, 239, 239, 230, 239), (166, 239), (111, 155),
         (89, 155), (89, 217), (89, 231, 82, 239, 67, 239), (45, 239),
         (34, 239, 27, 232, 27, 221)), box(89, 71, 76, 46, 20))
    ink('53EADC 10BDDB 0C7AE5', shape((27, 122), (27, 51),
        (27, 31, 39, 18, 59, 18), (143, 18), (196, 18, 220, 46, 225, 76),
        (199, 60, 178, 67, 156, 73), (89, 91), (89, 103)))
    ink('1742CA 2458E4', shape((89, 117), (142, 117), (157, 117, 165, 109, 165, 94),
        (165, 83, 160, 77, 151, 74), (176, 63, 203, 59, 225, 76),
        (233, 109, 215, 136, 188, 153), (113, 173), (89, 173)))
    ink('68F2DA 21C4ED 0084E5', shape((89, 117), (142, 117), (159, 117, 167, 123, 175, 135),
        (237, 225), (242, 232, 239, 239, 230, 239), (166, 239)))


# Hand-placed grids: t the teal face, u the blue ribbon. Preserve the counters and gaps at one device pixel or more.
GRIDS = {
    16: """................
..ttttttttt.....
.tttttttttttt...
.tttttttttttuu..
.ttttttttuuuuu..
.uuuu.....uuuu..
.uuuu.....uuuu..
.uuuutttttuuuu..
.uuuuttttttuu...
.uuuuutttttt....
.uuuu..ttttt....
.uuuu...ttttt...
.uuuu....ttttt..
.uuuu.....ttttt.
..uu......ttttt.
................""",
    20: """....................
..ttttttttttt.......
.tttttttttttttt.....
.ttttttttttttttt....
.tttttttttttttuuu...
.tttttttttuuuuuuu...
.uuuuu......uuuuu...
.uuuuu......uuuuu...
.uuuuu......uuuuu...
.uuuuutttttttuuuu...
.uuuuuttttttttuu....
.uuuuuutttttttt.....
.uuuuu.tttttt.......
.uuuuu..tttttt......
.uuuuu...tttttt.....
.uuuuu....tttttt....
.uuuuu.....tttttt...
.uuuuu......tttttt..
..uuu.......tttttt..
....................""",
    24: """........................
...ttttttttttttt........
..tttttttttttttttt......
.tttttttttttttttttt.....
.tttttttttttttttttuu....
.ttttttttttttttuuuuu....
.ttttttttttuuuuuuuuu....
.uuuuuu.......uuuuuu....
.uuuuuu.......uuuuuu....
.uuuuuu.......uuuuuu....
.uuuuuu.......uuuuuu....
.uuuuuuttttttttuuuuu....
.uuuuuutttttttttuuu.....
.uuuuuuuttttttttt.......
.uuuuuu.ttttttt.........
.uuuuuu..ttttttt........
.uuuuuu...ttttttt.......
.uuuuuu....ttttttt......
.uuuuuu.....ttttttt.....
.uuuuuu......ttttttt....
.uuuuuu.......ttttttt...
.uuuuuu........ttttttt..
..uuuu.........ttttttt..
........................""",
}


def small(n):
    lines = GRIDS[n].splitlines()
    assert len(lines) == n and all(len(line) == n for line in lines), f'{n} px grid is not {n} by {n}'
    colors = {'t': '14D6DC', 'u': '295ADB'}
    return [[(*bytes.fromhex(colors[c]), 255) if c != '.' else (0, 0, 0, 0)
             for c in line] for line in lines]


if __name__ == '__main__':
    main(sys.argv[1] if len(sys.argv) > 1 else 'crates/app/app.ico')
