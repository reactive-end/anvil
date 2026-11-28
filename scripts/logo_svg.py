# Regenerates docs/anvil-logo.svg from the CLI banner art:
#   python scripts/logo_svg.py crates/anvil-cli/src/ui.rs docs/anvil-logo.svg
import re, sys
src = open(sys.argv[1], encoding='utf-8').read()
block = src.split('const ANVIL_ART_LINES')[1].split('];')[0]
lines = re.findall(r'^\s*"(.*)",\s*$', block, re.M)
# xterm-256 greys of the CLI gradient, by row
def grey(n): v = 8 + 10 * (n - 232); return f'#{v:02x}{v:02x}{v:02x}'
shade = lambda i: grey(255) if i <= 2 else grey(252) if i <= 5 else grey(249) if i <= 8 else grey(246) if i <= 12 else grey(243) if i <= 15 else grey(240)
bits = [(0x01,0,0),(0x02,0,1),(0x04,0,2),(0x08,1,0),(0x10,1,1),(0x20,1,2),(0x40,0,3),(0x80,1,3)]
S = 6.0; R = 2.0; PAD = 28
dots = {}
minc = min(len(l) - len(l.lstrip(' ')) for l in lines)
maxc = 0
for row, line in enumerate(lines):
    for col, ch in enumerate(line):
        cp = ord(ch)
        if not (0x2800 <= cp <= 0x28FF): continue
        maxc = max(maxc, col)
        for bit, dx, dy in bits:
            if (cp - 0x2800) & bit:
                dots.setdefault(shade(row), []).append(((col - minc) * 2 + dx, row * 4 + dy))
art_w = (maxc - minc + 1) * 2 * S
art_h = len(lines) * 4 * S
W = art_w + 2 * PAD
H = PAD + art_h + 92
out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W:.0f} {H:.0f}" width="{W:.0f}" height="{H:.0f}" role="img" aria-label="Anvil">',
       f'<rect width="100%" height="100%" rx="12" fill="#0d1117"/>']
for color, pts in dots.items():
    d = ''.join(f'M{PAD + x * S + S/2 - R:g} {PAD + y * S + S/2:g}a2 2 0 1 0 4 0a2 2 0 1 0-4 0' for x, y in pts)
    out.append(f'<path fill="{color}" d="{d}"/>')
ty = PAD + art_h + 40
font = "ui-monospace,SFMono-Regular,Menlo,Consolas,monospace"
out.append(f'<text x="{PAD}" y="{ty:.0f}" font-family="{font}" font-size="17" font-weight="700" xml:space="preserve">'
           f'<tspan fill="#ff8700">◆</tspan><tspan fill="#ffaf00">  A N V I L</tspan>'
           f'<tspan fill="#8b949e" font-weight="400">  —  </tspan><tspan fill="#f0f6fc">Native AI Engineering Harness</tspan></text>')
out.append(f'<text x="{PAD + 27}" y="{ty + 28:.0f}" font-family="{font}" font-size="14" fill="#8b949e">Powered by Apilynk</text>')
out.append('</svg>')
open(sys.argv[2], 'w', encoding='utf-8', newline='\n').write('\n'.join(out) + '\n')
print(len(lines), 'rows', sum(len(p) for p in dots.values()), 'dots', f'{W:.0f}x{H:.0f}')
