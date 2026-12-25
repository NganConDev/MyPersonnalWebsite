# Media upload corpus (005, T016)

Synthetic files for the upload-security tests (T017 sniff, T018 ingest, T020 routes, SC-003).
No real person, place, camera or document is involved. Everything is produced by the committed,
deterministic, stdlib-only script:

```sh
python3 -I generate.py           # rewrite every file + manifest.json
python3 -I generate.py --check   # exit 1 if the committed files are stale
python3 -I generate.py --oversize /tmp/x.bin   # the 10 MB + 1 byte file (never committed)
```

`manifest.json` is the machine-readable form of the tables below (`file`, `outcome`, `reason`,
`mustNotSurvive`); tests should iterate it so a new fixture is covered automatically. Reasons are the
`media-refused` values of `contracts/cms-api.md`: `type | size | dimensions | pdf-unsafe | corrupt`.
The committed total is about 100 KB (the two `objstm-*` bombs are about 35 KB each).

## Refused (`refused/`) — every one: no row, no bytes on disk, one `media_upload_refused` event

| File | How it is built | Reason |
|---|---|---|
| `image.svg` | SVG with a `<script>` | type |
| `svg-named.png` | the same SVG under a `.png` name (declared type and name are ignored, R7) | type |
| `page.html` | HTML with a `<script>` | type |
| `script.js` | one line of JavaScript | type |
| `polyglot-jpeg-html.jpg` | valid JPEG signature and headers (comment segment holds `<script>`), then HTML instead of a scan | corrupt |
| `polyglot-html-jpeg.jpg` | HTML first, a valid JPEG after it; first bytes are not an image | type |
| `js.pdf` | `/OpenAction` → `/S /JavaScript /JS`, plus a `/Names /JavaScript` tree | pdf-unsafe |
| `encrypted.pdf` | trailer `/Encrypt` with a Standard handler dictionary (never decryptable; must be refused *before* parsing the rest) | pdf-unsafe |
| `xfa.pdf` | `/AcroForm /XFA` whose XML holds a `<script>`; no `/JS` name anywhere (F1) | pdf-unsafe |
| `attachment.pdf` | `/EmbeddedFiles` name tree with an `/EmbeddedFile` HTML stream (F1) | pdf-unsafe |
| `file-attachment-annot.pdf` | `/FileAttachment` annotation (F1) | pdf-unsafe |
| `richmedia.pdf` | `/RichMedia` annotation (F1) | pdf-unsafe |
| `submit-form.pdf`, `import-data.pdf`, `gotor.pdf`, `gotoe.pdf`, `launch.pdf` | a link whose action is `/SubmitForm`, `/ImportData`, `/GoToR`, `/GoToE` or `/Launch` (F1) | pdf-unsafe |
| `hex-escaped-js.pdf` | `/OpenAction` → `/S /JavaScr#69pt /J#53`: `#xx`-escaped names (F9) | pdf-unsafe |
| `objstm-bomb.pdf` | one object stream that inflates to 33 MiB (> 32 MiB per stream, F3) | pdf-unsafe |
| `objstm-total.pdf` | three object streams of 12 MiB each: 36 MiB > 32 MiB total (F3) | pdf-unsafe |
| `bomb-30000px.png` | ~100 bytes; IHDR declares 30,000 × 30,000 (900 MP), 4 scanlines stored. The header-only check must refuse it before any decode | dimensions |
| `bomb-7000x7000.png` | IHDR 7,000 × 7,000 = 49 MP: under 8,000 px per edge but over the 40 MP limit | dimensions |
| `edge-8001.png` | valid 8,001 × 1 PNG | dimensions |
| `truncated-scan.jpg` | valid headers, scan data halved, no EOI | corrupt |
| `truncated-header.jpg` | cut inside the SOS header | corrupt |
| *(generated at test time)* | `generate.py --oversize PATH`: a JPEG prefix padded with zeros to exactly 10 MB + 1 byte; refused while streaming, before buffering more | size |

## Accepted (`accepted/`) — stored, re-encoded or rewritten

| File | Contents | Expected after ingest |
|---|---|---|
| `exif-gps.jpg` | 64 × 64 JPEG with APP1 EXIF: Make `NNK-FIXTURE-CAMERA`, Model, Software, and a GPS IFD (12°34′56″N 98°45′12″E, synthetic) | master and every WebP variant contain none of `mustNotSurvive` and no `Exif` / GPS block |
| `text-chunk.png` | 64 × 48 RGB PNG with `tEXt Author=NNK-FIXTURE-PNG-AUTHOR` | text chunk gone |
| `edge-8000.png` | valid 8,000 × 1 PNG (boundary) | accepted; variants never wider than 8,000 and never upscaled |
| `pixel.webp` | 1 × 1 lossless WebP | accepted; no variant wider than 1 px (never upscaled) |
| `incremental.pdf` | two revisions; revision 1's Info (object 5, Author `NNK-FIXTURE-REV1-AUTHOR`, a Windows path) is orphaned by revision 2's Info (object 12) (F2) | both Info dictionaries pruned; no marker in the bytes |
| `rich-metadata.pdf` | page `/PieceInfo`, `/Thumb`, a `/Subtype /XML` stream, a Text annotation with `/T` `/M` `/CreationDate`, a form field with `/T` (F2) | all removed except the form field's name |
| `openaction-uri.pdf` | catalog `/OpenAction` and page `/AA` with `/URI` actions (F1) | accepted; both keys and actions removed |
| `objstm-small.pdf` | two 64 KiB object streams | accepted: the inflate budget does not refuse ordinary files |
| `metadata.pdf` | one page; `/Info` Author `NNK-FIXTURE-AUTHOR`, Producer `NNK-FIXTURE-PRODUCER`; catalog `/Metadata` XMP stream with `NNK-FIXTURE-XMP` | saved PDF has no `/Info` and no `/Metadata`; none of the markers appear in the bytes |

## Notes for implementers

- Grayscale baseline JPEGs here use single-code Huffman tables (legal, minimal). If a decoder
  rejects `exif-gps.jpg`, that is a decoder-strictness finding to report, not a reason to edit the
  accepted set silently — change `generate.py` and re-run it.
- A *valid, decodable* JPEG with HTML inside a comment segment is not refused: re-encoding drops the
  comment, so it is safe. It is deliberately not in the refused set.
- Generated bytes are fixed by the script: CI can run `generate.py --check`.
