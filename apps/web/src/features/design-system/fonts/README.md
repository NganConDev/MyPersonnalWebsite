# Local typefaces

The [source manifest](../../../../../../specs/002-design-system/research.md) identifies the three
normal variable fonts and input hashes. Each file keeps its original family and
accompanying SIL Open Font License. Package once offline with Python 3.12,
FontTools 4.60.1 and Brotli 1.1.0 using `fontTools.ttLib.woff2 compress`.
Keep the source timestamps, complete axes and glyph sets. No download at build time.

Run this Python check in this folder and repeat on the browser response bodies
with their matching file names and notices.

```python
from pathlib import Path
from unicodedata import normalize, combining
from hashlib import sha256
from fontTools.ttLib import TTFont

letters = {normalize("NFC",v+t) for v in "aăâeêioôơuưy" for t in ("","\u0300","\u0301","\u0309","\u0303","\u0323")} | set("bcdđghklmnpqrstvx")
letters |= {s.upper() for s in letters}
marks = {s for t in letters for s in normalize("NFD",t) if combining(s)}
assert (len(letters),len(marks)) == (178,8)
for name in ("newsreader","geist","jetbrainsmono"):
    path = Path(name+".woff2")
    assert path.exists() and Path(name+"-OFL.txt").exists(), name
    font = TTFont(path)
    assert font.flavor == "woff2"
    coverage = font.getBestCmap()
    for c in letters | marks | {chr(i) for i in range(32,127)}:
        assert font.getGlyphID(coverage[ord(c)]) > 0, (name, c)
    data = path.read_bytes()
    print(name, len(data), sha256(data).hexdigest())
```

## WOFF2 checksums

```text
2ffebe993e969069a9789d15164b7715d42491b5835516c5e3b935d5f81b05f1  geist.woff2
7b7f3419196f675a973d30cb70078749120caddea86c8547ebf54a8db2ca13af  jetbrainsmono.woff2
52f54c34206c51e23e2907bfda4f04fb11ac6ba7f75f8021b2d0075b091d1308  newsreader.woff2
```
