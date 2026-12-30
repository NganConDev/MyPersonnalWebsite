#!/usr/bin/env python3
"""Deterministic generator for the 005 media upload corpus (T016). Python stdlib only.

    python3 generate.py            # (re)writes every fixture and manifest.json next to this file
    python3 generate.py --check    # fails if the committed files differ from what would be generated
    python3 generate.py --oversize PATH   # writes the 10 MB + 1 byte file (never committed)

Everything is synthetic: no real person, place, camera or document. Metadata markers all start
with "NNK-FIXTURE" so a test can assert their absence after ingest.
"""
import base64
import json
import struct
import sys
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
MAX_BYTES = 10 * 1024 * 1024

# Strings that must NOT survive ingest (accepted set) — asserted absent in stored bytes.
MARK_EXIF = b"NNK-FIXTURE-CAMERA"
MARK_GPS_LAT = (12, 34, 56)  # synthetic coordinates, 12°34'56"N 98°45'12"E
MARK_PNG_TEXT = b"NNK-FIXTURE-PNG-AUTHOR"
MARK_PDF_AUTHOR = b"NNK-FIXTURE-AUTHOR"
MARK_PDF_PRODUCER = b"NNK-FIXTURE-PRODUCER"
MARK_PDF_XMP = b"NNK-FIXTURE-XMP"


# ---------------------------------------------------------------- PNG
def _chunk(tag: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(tag + data) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)


def png(width, height, *, rows=None, extra=(), color=0):
    """Grayscale (color=0) / RGB (2) PNG. `rows` limits how many scanlines are really stored."""
    ch = 1 if color == 0 else 3
    stored = height if rows is None else rows
    raw = b"".join(
        b"\x00" + bytes(((x * 255 // max(width - 1, 1)) + y) % 256 for x in range(width) for _ in range(ch))
        for y in range(stored)
    )
    out = b"\x89PNG\r\n\x1a\n"
    out += _chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, color, 0, 0, 0))
    for tag, data in extra:
        out += _chunk(tag, data)
    out += _chunk(b"IDAT", zlib.compress(raw, 9))
    out += _chunk(b"IEND", b"")
    return out


# ---------------------------------------------------------------- JPEG
def _seg(marker: int, payload: bytes) -> bytes:
    return bytes([0xFF, marker]) + struct.pack(">H", len(payload) + 2) + payload


def _exif_with_gps() -> bytes:
    """APP1 payload: little-endian TIFF with Make/Model/Software and a GPS IFD."""
    le = "<"
    make = MARK_EXIF + b"\x00"
    model = b"NNK-FIXTURE-MODEL\x00"
    software = b"NNK-FIXTURE-SOFTWARE\x00"
    # Layout: header(8) | IFD0 | strings | GPS IFD | GPS data
    ifd0_count = 4
    ifd0_size = 2 + ifd0_count * 12 + 4
    off = 8 + ifd0_size
    make_off, model_off, soft_off = off, off + len(make), off + len(make) + len(model)
    off = soft_off + len(software)
    gps_off = off
    gps_count = 4
    gps_size = 2 + gps_count * 12 + 4
    lat_off = gps_off + gps_size
    lon_off = lat_off + 24

    def entry(tag, typ, count, value):
        return struct.pack(le + "HHII", tag, typ, count, value)

    ifd0 = struct.pack(le + "H", ifd0_count)
    ifd0 += entry(0x010F, 2, len(make), make_off)
    ifd0 += entry(0x0110, 2, len(model), model_off)
    ifd0 += entry(0x0131, 2, len(software), soft_off)
    ifd0 += entry(0x8825, 4, 1, gps_off)
    ifd0 += struct.pack(le + "I", 0)

    def ref(c):
        return struct.unpack(le + "I", c + b"\x00\x00\x00")[0]

    gps = struct.pack(le + "H", gps_count)
    gps += entry(0x0001, 2, 2, ref(b"N"))
    gps += entry(0x0002, 5, 3, lat_off)
    gps += entry(0x0003, 2, 2, ref(b"E"))
    gps += entry(0x0004, 5, 3, lon_off)
    gps += struct.pack(le + "I", 0)

    def dms(d, m, s):
        return struct.pack(le + "IIIIII", d, 1, m, 1, s, 1)

    tiff = b"II*\x00" + struct.pack(le + "I", 8) + ifd0 + make + model + software
    tiff += gps + dms(*MARK_GPS_LAT) + dms(98, 45, 12)
    return b"Exif\x00\x00" + tiff


def _jpeg_parts(width=64, height=64, *, with_exif=False, comment=None):
    """Baseline grayscale JPEG with custom 1-code Huffman tables (flat mid-gray MCUs)."""
    head = b"\xff\xd8"
    if with_exif:
        head += _seg(0xE1, _exif_with_gps())
    if comment is not None:
        head += _seg(0xFE, comment)
    head += _seg(0xDB, b"\x00" + bytes([16] * 64))
    head += _seg(0xC0, struct.pack(">BHHB", 8, height, width, 1) + b"\x01\x11\x00")
    head += _seg(0xC4, b"\x00" + bytes([1] + [0] * 15) + b"\x00")  # DC: category 0 -> '0'
    head += _seg(0xC4, b"\x10" + bytes([1] + [0] * 15) + b"\x00")  # AC: EOB -> '0'
    head += _seg(0xDA, b"\x01\x01\x00\x00\x3f\x00")
    mcus = ((width + 7) // 8) * ((height + 7) // 8)
    nbits = mcus * 2  # each MCU = DC '0' + EOB '0'
    scan = bytearray(b"\x00" * (nbits // 8))
    if nbits % 8:
        scan.append(0xFF >> (nbits % 8))  # pad with 1-bits
    return head, bytes(scan)


def jpeg(**kw):
    head, scan = _jpeg_parts(**kw)
    return head + scan + b"\xff\xd9"


# ---------------------------------------------------------------- WebP
# Well-known 1x1 lossless WebP (VP8L).
WEBP_1X1 = base64.b64decode("UklGRhoAAABXRUJQVlA4TA0AAAAvAAAAEAcQERGIiP4HAA==")


# ---------------------------------------------------------------- PDF
def pdf(*, info=True, xmp=False, js=False, encrypt=False):
    objs = {}
    catalog = "<< /Type /Catalog /Pages 2 0 R"
    if xmp:
        catalog += " /Metadata 6 0 R"
    if js:
        catalog += " /OpenAction 7 0 R /Names << /JavaScript 8 0 R >>"
    catalog += " >>"
    objs[1] = catalog.encode()
    objs[2] = b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>"
    objs[3] = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R >>"
    content = b"BT /F1 12 Tf 20 100 Td (NNK fixture) Tj ET"
    objs[4] = b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream"
    if info:
        objs[5] = (
            b"<< /Author (" + MARK_PDF_AUTHOR + b") /Producer (" + MARK_PDF_PRODUCER
            + b") /Title (Fixture) >>"
        )
    if xmp:
        x = b"<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?><x:xmpmeta xmlns:x='adobe:ns:meta/'>" \
            + MARK_PDF_XMP + b"</x:xmpmeta><?xpacket end='w'?>"
        objs[6] = b"<< /Type /Metadata /Subtype /XML /Length %d >>\nstream\n" % len(x) + x + b"\nendstream"
    if js:
        objs[7] = b"<< /S /JavaScript /JS (app.alert\\('NNK fixture'\\);) >>"
        objs[8] = b"<< /Names [(a) 7 0 R] >>"
    if encrypt:
        objs[9] = (
            b"<< /Filter /Standard /V 1 /R 2 /P -4 /O <" + b"00" * 32 + b"> /U <" + b"11" * 32 + b"> >>"
        )
    out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n"
    offsets = {}
    for n in sorted(objs):
        offsets[n] = len(out)
        out += b"%d 0 obj\n" % n + objs[n] + b"\nendobj\n"
    size = max(objs) + 1
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % size
    for n in range(1, size):
        out += (b"%010d 00000 n \n" % offsets[n]) if n in offsets else b"0000000000 65535 f \n"
    trailer = b"<< /Size %d /Root 1 0 R" % size
    if info:
        trailer += b" /Info 5 0 R"
    if encrypt:
        trailer += b" /Encrypt 9 0 R /ID [<00112233445566778899aabbccddeeff><00112233445566778899aabbccddeeff>]"
    out += b"trailer\n" + trailer + b" >>\nstartxref\n%d\n%%%%EOF\n" % xref
    return out


def _stream(dict_body: bytes, data: bytes) -> bytes:
    return b"<< " + dict_body + b" /Length %d >>\nstream\n" % len(data) + data + b"\nendstream"


def _write_pdf(objs, trailer_extra=b""):
    """Classic xref table PDF from {number: body}; object 1 is the catalog."""
    out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n"
    offsets = {}
    for n in sorted(objs):
        offsets[n] = len(out)
        out += b"%d 0 obj\n" % n + objs[n] + b"\nendobj\n"
    size = max(objs) + 1
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % size
    for n in range(1, size):
        out += (b"%010d 00000 n \n" % offsets[n]) if n in offsets else b"0000000000 65535 f \n"
    out += b"trailer\n<< /Size %d /Root 1 0 R" % size + trailer_extra + b" >>\nstartxref\n%d\n%%%%EOF\n" % xref
    return out


def pdf_with(*, catalog=b"", page=b"", objs=None, trailer=b""):
    """One-page PDF with extra catalog/page entries and extra objects (numbered from 10)."""
    content = b"BT /F1 12 Tf 20 100 Td (NNK fixture) Tj ET"
    base = {
        1: b"<< /Type /Catalog /Pages 2 0 R " + catalog + b">>",
        2: b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        3: b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R " + page + b">>",
        4: _stream(b"", content),
    }
    base.update(objs or {})
    return _write_pdf(base, trailer)


MARK_REV1_AUTHOR = b"NNK-FIXTURE-REV1-AUTHOR"
MARK_REV2_AUTHOR = b"NNK-FIXTURE-REV2-AUTHOR"


def pdf_incremental():
    """Two revisions. Revision 1 has Info object 5 (REV1 author); the incremental update adds a
    new Info object 12 and points the trailer at it, so object 5 is orphaned but still loaded."""
    first = pdf_with(objs={5: b"<< /Author (" + MARK_REV1_AUTHOR + b") /Creator (C:\\\\Users\\\\NNK-FIXTURE-PATH) >>"},
                     trailer=b" /Info 5 0 R")
    prev = int(first.rsplit(b"startxref\n", 1)[1].split(b"\n", 1)[0])
    out = first
    off12 = len(out)
    out += b"12 0 obj\n<< /Author (" + MARK_REV2_AUTHOR + b") /Title (Second revision) >>\nendobj\n"
    xref = len(out)
    out += b"xref\n0 1\n0000000000 65535 f \n12 1\n%010d 00000 n \n" % off12
    out += b"trailer\n<< /Size 13 /Root 1 0 R /Info 12 0 R /Prev %d >>\nstartxref\n%d\n%%%%EOF\n" % (prev, xref)
    return out


MARK_PIECEINFO = b"NNK-FIXTURE-PIECEINFO"
MARK_THUMB = b"NNK-FIXTURE-THUMB"
MARK_ANNOT_AUTHOR = b"NNK-FIXTURE-ANNOT-AUTHOR"
MARK_ANNOT_DATE = b"D:19990101000000Z"
MARK_XML_STREAM = b"NNK-FIXTURE-XML-STREAM"
MARK_FIELD_NAME = b"nnk-field-name"  # a form field's /T is its name, and must be kept


def pdf_rich_metadata():
    return pdf_with(
        page=b"/PieceInfo << /Illustrator << /Private 10 0 R /LastModified (D:2024) >> >> /Thumb 11 0 R "
             b"/Annots [12 0 R 14 0 R] /XMLData 13 0 R ",
        catalog=b"/AcroForm << /Fields [14 0 R] >> ",
        objs={
            10: b"<< /NNKPrivate (" + MARK_PIECEINFO + b") >>",
            11: _stream(b"/Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8", MARK_THUMB),
            12: b"<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /Contents (note) /T (" + MARK_ANNOT_AUTHOR
                + b") /M (" + MARK_ANNOT_DATE + b") /CreationDate (" + MARK_ANNOT_DATE + b") >>",
            13: _stream(b"/Subtype /XML", b"<x:xmpmeta xmlns:x='adobe:ns:meta/'>" + MARK_XML_STREAM + b"</x:xmpmeta>"),
            14: b"<< /Type /Annot /Subtype /Widget /FT /Tx /Rect [0 20 10 30] /T (" + MARK_FIELD_NAME + b") >>",
        },
    )


MARK_OPENACTION = b"NNK-FIXTURE-OPENACTION"
MARK_PAGE_AA = b"NNK-FIXTURE-PAGE-AA"


def pdf_openaction_uri():
    return pdf_with(
        catalog=b"/OpenAction 10 0 R ",
        page=b"/AA << /O 11 0 R >> ",
        objs={
            10: b"<< /S /URI /URI (https://" + MARK_OPENACTION + b".invalid/) >>",
            11: b"<< /S /URI /URI (https://" + MARK_PAGE_AA + b".invalid/) >>",
        },
    )


def _link(action: bytes) -> dict:
    return {10: b"<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << " + action + b" >> >>"}


def pdf_objstm(inflated_sizes):
    """Object streams that each inflate to the given size (whitespace padding after one member),
    to exercise the per-stream and total decompression limits. Members use numbers 20, 21, ..."""
    objs = {}
    for i, size in enumerate(inflated_sizes):
        member = b"%d 0 " % (20 + i)
        body = (member + b"<< /NNK %d >>" % i).ljust(size, b" ")
        data = zlib.compress(body, 9)
        objs[10 + i] = _stream(b"/Type /ObjStm /N 1 /First %d /Filter /FlateDecode" % len(member), data)
    return pdf_with(objs=objs)


MIB = 1024 * 1024
XFA_XML = b"<xdp:xdp xmlns:xdp='http://ns.adobe.com/xdp/'><template><script contentType='application/x-javascript'>app.alert(1)</script></template></xdp:xdp>"


# ---------------------------------------------------------------- corpus
SVG = b'<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><script>alert(1)</script><rect width="10" height="10"/></svg>\n'
HTML = b"<!doctype html><html><body><script>alert(1)</script></body></html>\n"
JS = b"alert('NNK fixture');\n"


def build():
    """name -> (bytes, outcome, reason, note)"""
    f = {}
    # refused
    f["refused/image.svg"] = (SVG, "refuse", "type", "SVG (FR-016)")
    f["refused/svg-named.png"] = (SVG, "refuse", "type", "SVG content, .png name, image/png would be declared")
    f["refused/page.html"] = (HTML, "refuse", "type", "HTML")
    f["refused/script.js"] = (JS, "refuse", "type", "JavaScript")
    head, _ = _jpeg_parts(comment=b"<script>alert(1)</script>")
    f["refused/polyglot-jpeg-html.jpg"] = (head + HTML, "refuse", "corrupt",
                                           "JPEG magic + headers, then HTML where the scan should be; no decodable image")
    f["refused/polyglot-html-jpeg.jpg"] = (HTML + jpeg(), "refuse", "type", "HTML first, valid JPEG after it; first bytes are not an image")
    f["refused/js.pdf"] = (pdf(js=True), "refuse", "pdf-unsafe", "/OpenAction + /JavaScript + /JS")
    f["refused/encrypted.pdf"] = (pdf(encrypt=True), "refuse", "pdf-unsafe", "trailer /Encrypt")
    # F1: document-level automation and embedded content
    f["refused/xfa.pdf"] = (pdf_with(catalog=b"/AcroForm << /Fields [] /XFA 10 0 R >> ", objs={10: _stream(b"", XFA_XML)}),
                            "refuse", "pdf-unsafe", "AcroForm /XFA whose XML holds a <script>; no /JS name anywhere")
    f["refused/attachment.pdf"] = (
        pdf_with(catalog=b"/Names << /EmbeddedFiles 10 0 R >> ", objs={
            10: b"<< /Names [(invoice.html) 11 0 R] >>",
            11: b"<< /Type /Filespec /F (invoice.html) /EF << /F 12 0 R >> >>",
            12: _stream(b"/Type /EmbeddedFile", HTML)}),
        "refuse", "pdf-unsafe", "/EmbeddedFiles name tree with an /EmbeddedFile HTML stream")
    f["refused/file-attachment-annot.pdf"] = (
        pdf_with(page=b"/Annots [10 0 R] ", objs={
            10: b"<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 10 10] /FS 11 0 R >>",
            11: b"<< /Type /Filespec /F (setup.exe) >>"}),
        "refuse", "pdf-unsafe", "/FileAttachment annotation")
    f["refused/richmedia.pdf"] = (
        pdf_with(page=b"/Annots [10 0 R] ", objs={10: b"<< /Type /Annot /Subtype /RichMedia /Rect [0 0 10 10] >>"}),
        "refuse", "pdf-unsafe", "/RichMedia annotation")
    f["refused/submit-form.pdf"] = (
        pdf_with(page=b"/Annots [10 0 R] ", objs=_link(b"/S /SubmitForm /F (https://collect.invalid/)")),
        "refuse", "pdf-unsafe", "link with a /SubmitForm action")
    f["refused/import-data.pdf"] = (
        pdf_with(page=b"/Annots [10 0 R] ", objs=_link(b"/S /ImportData /F (data.fdf)")),
        "refuse", "pdf-unsafe", "link with an /ImportData action")
    f["refused/gotor.pdf"] = (
        pdf_with(page=b"/Annots [10 0 R] ", objs=_link(b"/S /GoToR /F (other.pdf) /D [0 /Fit]")),
        "refuse", "pdf-unsafe", "link with a /GoToR (remote document) action")
    f["refused/gotoe.pdf"] = (
        pdf_with(page=b"/Annots [10 0 R] ", objs=_link(b"/S /GoToE /T << /R /C /N (x) >>")),
        "refuse", "pdf-unsafe", "link with a /GoToE (embedded document) action")
    f["refused/launch.pdf"] = (
        pdf_with(page=b"/Annots [10 0 R] ", objs=_link(b"/S /Launch /F (calc.exe)")),
        "refuse", "pdf-unsafe", "link with a /Launch action")
    # F9: '#xx' escapes in names must not hide them from the raw scan or the parsed check
    f["refused/hex-escaped-js.pdf"] = (
        pdf_with(catalog=b"/OpenAction 10 0 R ", objs={10: b"<< /S /JavaScr#69pt /J#53 (app.alert\\(1\\)) >>"}),
        "refuse", "pdf-unsafe", "/JavaScr#69pt and /J#53: '#xx'-escaped /JavaScript and /JS")
    # F3: decompression limits (32 MiB per stream and in total)
    f["refused/objstm-bomb.pdf"] = (pdf_objstm([33 * MIB]), "refuse", "pdf-unsafe",
                                    "one object stream inflating to 33 MiB (> 32 MiB per stream)")
    f["refused/objstm-total.pdf"] = (pdf_objstm([12 * MIB] * 3), "refuse", "pdf-unsafe",
                                     "three object streams of 12 MiB each: every one under the per-stream limit, 36 MiB > 32 MiB in total")
    f["refused/bomb-30000px.png"] = (png(30000, 30000, rows=4), "refuse", "dimensions",
                                     "decompression-bomb shape: ~100 bytes, declares 900 MP; header-only check must refuse before any decode")
    f["refused/bomb-7000x7000.png"] = (png(7000, 7000, rows=4), "refuse", "dimensions",
                                       "within 8,000 px per edge but 49 MP > 40 MP limit (R7)")
    f["refused/edge-8001.png"] = (png(8001, 1), "refuse", "dimensions", "valid image, long edge 8,001 px")
    head, scan = _jpeg_parts()
    f["refused/truncated-scan.jpg"] = (head + scan[: len(scan) // 2], "refuse", "corrupt", "valid headers, scan cut in half, no EOI")
    f["refused/truncated-header.jpg"] = (head[: len(head) - 20], "refuse", "corrupt", "cut inside the SOS header")
    # accepted
    f["accepted/exif-gps.jpg"] = (jpeg(with_exif=True), "accept", "", "64x64 JPEG with EXIF Make/Model/Software + GPS; all must be gone after ingest")
    f["accepted/text-chunk.png"] = (
        png(64, 48, color=2, extra=[(b"tEXt", b"Author\x00" + MARK_PNG_TEXT)]),
        "accept", "", "64x48 RGB PNG with a tEXt Author chunk; must be gone after ingest")
    f["accepted/edge-8000.png"] = (png(8000, 1), "accept", "", "boundary: long edge exactly 8,000 px")
    f["accepted/pixel.webp"] = (WEBP_1X1, "accept", "", "1x1 lossless WebP; variants are never upscaled")
    f["accepted/metadata.pdf"] = (pdf(info=True, xmp=True), "accept", "", "/Info Author+Producer and catalog /Metadata XMP; all must be gone after ingest")
    f["accepted/incremental.pdf"] = (pdf_incremental(), "accept", "",
                                     "incremental update: revision 1 Info (object 5) is orphaned by revision 2 Info (object 12); both must be gone")
    f["accepted/rich-metadata.pdf"] = (pdf_rich_metadata(), "accept", "",
                                       "page /PieceInfo, /Thumb, /Subtype /XML stream, markup annotation /T /M /CreationDate; all gone, form field /T kept")
    f["accepted/openaction-uri.pdf"] = (pdf_openaction_uri(), "accept", "",
                                        "catalog /OpenAction and page /AA with /URI actions; both are removed, not refused")
    f["accepted/objstm-small.pdf"] = (pdf_objstm([64 * 1024] * 2), "accept", "",
                                      "two small object streams: the decompression budget does not refuse ordinary files")
    return f


def oversize() -> bytes:
    """A JPEG-prefixed file of exactly 10 MB + 1 byte (refused: size; never committed)."""
    body = jpeg()
    return body + b"\x00" * (MAX_BYTES + 1 - len(body))


def manifest(files):
    markers = {
        "accepted/exif-gps.jpg": [MARK_EXIF.decode(), "NNK-FIXTURE-MODEL", "NNK-FIXTURE-SOFTWARE", "Exif", "GPS"],
        "accepted/text-chunk.png": [MARK_PNG_TEXT.decode()],
        "accepted/metadata.pdf": [MARK_PDF_AUTHOR.decode(), MARK_PDF_PRODUCER.decode(), MARK_PDF_XMP.decode()],
        "accepted/incremental.pdf": [MARK_REV1_AUTHOR.decode(), MARK_REV2_AUTHOR.decode(), "NNK-FIXTURE-PATH",
                                     "Second revision"],
        "accepted/rich-metadata.pdf": [MARK_PIECEINFO.decode(), MARK_THUMB.decode(), MARK_ANNOT_AUTHOR.decode(),
                                       MARK_ANNOT_DATE.decode(), MARK_XML_STREAM.decode(), "/PieceInfo", "/Thumb"],
        "accepted/openaction-uri.pdf": [MARK_OPENACTION.decode(), MARK_PAGE_AA.decode(), "/OpenAction", "/AA"],
    }
    rows = []
    for name, (_, outcome, reason, note) in sorted(files.items()):
        row = {"file": name, "outcome": outcome, "note": note}
        if reason:
            row["reason"] = reason
        if name in markers:
            row["mustNotSurvive"] = markers[name]
        rows.append(row)
    rows.append({"file": "(generated at test time) oversize", "outcome": "refuse", "reason": "size",
                 "note": "generate.py --oversize PATH: exactly 10 MB + 1 byte; refused while streaming"})
    return json.dumps(rows, indent=2) + "\n"


def main(argv):
    files = build()
    expected = {n: d for n, (d, *_) in files.items()}
    expected["manifest.json"] = manifest(files).encode()
    if argv[:1] == ["--oversize"]:
        Path(argv[1]).write_bytes(oversize())
        return 0
    if argv[:1] == ["--check"]:
        bad = [n for n, d in expected.items() if not (HERE / n).exists() or (HERE / n).read_bytes() != d]
        print("stale: " + ", ".join(bad) if bad else "fixtures up to date")
        return 1 if bad else 0
    for n, d in expected.items():
        p = HERE / n
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(d)
    total = sum(len(d) for d in expected.values())
    print(f"wrote {len(expected)} files, {total} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
