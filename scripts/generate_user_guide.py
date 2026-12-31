"""
Generator Panduan Pengguna Resmi (Client-Facing User Guide Book .docx)
untuk Trinity Live Studio — Edisi Trinity Rise Agency.

CATATAN PENTING PEMELIHARAAN:
- Dokumen ini ditujukan 100% untuk KLIEN & OPERATOR STUDIO.
- DILARANG mencantumkan kode program, nama bahasa pemrograman, framework,
  arsitektur internal, perintah protokol mentah, atau kredensial sensitif.
- Perbarui dokumen ini setiap kali fitur atau antarmuka aplikasi bertambah
  di fase pengembangan berikutnya, lalu jalankan ulang skrip ini.
"""

from pathlib import Path
from docx import Document
from docx.enum.table import WD_TABLE_ALIGNMENT, WD_ALIGN_VERTICAL as CELL_VALIGN
from docx.enum.text import WD_ALIGN_PARAGRAPH
from docx.oxml import OxmlElement, parse_xml
from docx.oxml.ns import nsdecls, qn
from docx.shared import Inches, Pt, RGBColor


ROOT_DIR = Path(__file__).resolve().parent.parent
LOGO_PATH = ROOT_DIR / "assets" / "logo.png"
SHOTS_DIR = ROOT_DIR / "docs" / "client" / "guide_screenshots"
OUTPUT_PATH = ROOT_DIR / "docs" / "client" / "Trinity_Live_Studio_User_Guide.docx"
DIST_OUTPUT_PATH = (
    ROOT_DIR
    / "dist"
    / "TrinityLiveStudio-v3.0.0-win64"
    / "Trinity_Live_Studio_User_Guide.docx"
)

# Palet Warna Profesional (Obsidian Velvet & Champagne Gold Print & Digital Edition)
HEX_OBSIDIAN = "12100E"
HEX_SLATE_DARK = "1E1A15"
HEX_SLATE_MUTED = "6E6558"
HEX_CYAN = "A5874F"
HEX_CYAN_LIGHT = "FBF7EE"
HEX_CYAN_BORDER = "C9AC74"
HEX_MAGENTA = "C93844"
HEX_ROSE_LIGHT = "FDF2F3"
HEX_AMBER = "B45309"
HEX_AMBER_LIGHT = "FFFBEB"
HEX_ROW_ALT = "FAF8F4"
HEX_BORDER_SOFT = "DDD5C7"
HEX_CARD_BG = "F5F1EA"

RGB_OBSIDIAN = RGBColor(0x12, 0x10, 0x0E)
RGB_BODY = RGBColor(0x26, 0x22, 0x1C)
RGB_MUTED = RGBColor(0x6E, 0x65, 0x58)
RGB_CYAN = RGBColor(0x96, 0x77, 0x3E)
RGB_MAGENTA = RGBColor(0xC9, 0x38, 0x44)
RGB_AMBER = RGBColor(0xB4, 0x53, 0x09)
RGB_WHITE = RGBColor(0xFF, 0xFF, 0xFF)

FONT_PRIMARY = "Segoe UI"


def set_cell_shading(cell, fill_hex: str):
    shading = parse_xml(f'<w:shd {nsdecls("w")} w:fill="{fill_hex}"/>')
    cell._tc.get_or_add_tcPr().append(shading)


def set_cell_margins(cell, top=100, bottom=100, left=140, right=140):
    tc_pr = cell._tc.get_or_add_tcPr()
    tc_mar = OxmlElement("w:tcMar")
    for side, val in (("top", top), ("bottom", bottom), ("left", left), ("right", right)):
        node = OxmlElement(f"w:{side}")
        node.set(qn("w:w"), str(val))
        node.set(qn("w:type"), "dxa")
        tc_mar.append(node)
    tc_pr.append(tc_mar)


def set_cell_borders(cell, top=None, bottom=None, left=None, right=None):
    tc_pr = cell._tc.get_or_add_tcPr()
    tc_borders = OxmlElement("w:tcBorders")
    for side, spec in (("top", top), ("bottom", bottom), ("left", left), ("right", right)):
        el = OxmlElement(f"w:{side}")
        if spec is None:
            el.set(qn("w:val"), "none")
        else:
            val, sz, color = spec
            el.set(qn("w:val"), val)
            el.set(qn("w:sz"), str(sz))
            el.set(qn("w:space"), "0")
            el.set(qn("w:color"), color)
        tc_borders.append(el)
    tc_pr.append(tc_borders)


def set_table_borders(table, color=HEX_BORDER_SOFT, sz=4):
    tbl_pr = table._tbl.tblPr
    borders = parse_xml(
        f'<w:tblBorders {nsdecls("w")}>'
        f'<w:top w:val="single" w:sz="{sz}" w:space="0" w:color="{color}"/>'
        f'<w:bottom w:val="single" w:sz="{sz}" w:space="0" w:color="{color}"/>'
        f'<w:insideH w:val="single" w:sz="{sz}" w:space="0" w:color="{color}"/>'
        f'<w:left w:val="none"/>'
        f'<w:right w:val="none"/>'
        f'<w:insideV w:val="none"/>'
        f"</w:tblBorders>"
    )
    tbl_pr.append(borders)


def set_paragraph_bottom_border(paragraph, color=HEX_CYAN, sz=12):
    p_pr = paragraph._p.get_or_add_pPr()
    p_bdr = parse_xml(
        f'<w:pBdr {nsdecls("w")}>'
        f'<w:bottom w:val="single" w:sz="{sz}" w:space="4" w:color="{color}"/>'
        f"</w:pBdr>"
    )
    p_pr.append(p_bdr)


def add_page_number_field(run):
    fld_begin = parse_xml(f'<w:fldChar {nsdecls("w")} w:fldCharType="begin"/>')
    instr = parse_xml(f'<w:instrText {nsdecls("w")} xml:space="preserve"> PAGE </w:instrText>')
    fld_sep = parse_xml(f'<w:fldChar {nsdecls("w")} w:fldCharType="separate"/>')
    fld_end = parse_xml(f'<w:fldChar {nsdecls("w")} w:fldCharType="end"/>')
    run._r.append(fld_begin)
    run._r.append(instr)
    run._r.append(fld_sep)
    run._r.append(fld_end)


def configure_styles(doc: Document):
    normal = doc.styles["Normal"]
    normal.font.name = FONT_PRIMARY
    normal.font.size = Pt(10)
    normal.font.color.rgb = RGB_BODY
    normal.paragraph_format.space_after = Pt(6)
    normal.paragraph_format.line_spacing = 1.18


def add_chapter_heading(doc: Document, chapter_num: str, title: str, page_break=True):
    eyebrow = doc.add_paragraph()
    eyebrow.paragraph_format.page_break_before = page_break
    eyebrow.paragraph_format.space_before = Pt(2)
    eyebrow.paragraph_format.space_after = Pt(2)
    eyebrow.paragraph_format.keep_with_next = True
    r_eye = eyebrow.add_run(f"BAB {chapter_num}")
    r_eye.font.name = FONT_PRIMARY
    r_eye.font.size = Pt(9)
    r_eye.font.bold = True
    r_eye.font.color.rgb = RGB_CYAN

    h = doc.add_paragraph()
    h.paragraph_format.space_before = Pt(0)
    h.paragraph_format.space_after = Pt(8)
    h.paragraph_format.keep_with_next = True
    r_title = h.add_run(title)
    r_title.font.name = FONT_PRIMARY
    r_title.font.size = Pt(16.5)
    r_title.font.bold = True
    r_title.font.color.rgb = RGB_OBSIDIAN
    set_paragraph_bottom_border(h, color=HEX_CYAN, sz=10)


def add_section_heading(doc: Document, title: str, page_break=False):
    p = doc.add_paragraph()
    p.paragraph_format.page_break_before = page_break
    p.paragraph_format.space_before = Pt(10)
    p.paragraph_format.space_after = Pt(4)
    p.paragraph_format.keep_with_next = True
    r = p.add_run(title)
    r.font.name = FONT_PRIMARY
    r.font.size = Pt(11.5)
    r.font.bold = True
    r.font.color.rgb = RGB_OBSIDIAN
    return p


def add_body(doc: Document, text: str, bold_prefix: str = None, space_after: float = 6):
    p = doc.add_paragraph()
    p.paragraph_format.space_after = Pt(space_after)
    p.paragraph_format.line_spacing = 1.18
    if bold_prefix:
        rb = p.add_run(bold_prefix)
        rb.font.name = FONT_PRIMARY
        rb.font.size = Pt(10)
        rb.font.bold = True
        rb.font.color.rgb = RGB_OBSIDIAN
    r = p.add_run(text)
    r.font.name = FONT_PRIMARY
    r.font.size = Pt(10)
    r.font.color.rgb = RGB_BODY
    return p


def add_bullet(doc: Document, bold_lead: str, text: str):
    p = doc.add_paragraph()
    p.paragraph_format.left_indent = Inches(0.28)
    p.paragraph_format.first_line_indent = Inches(-0.16)
    p.paragraph_format.space_after = Pt(3)
    p.paragraph_format.line_spacing = 1.15

    dot = p.add_run("▪  ")
    dot.font.name = FONT_PRIMARY
    dot.font.size = Pt(9)
    dot.font.color.rgb = RGB_CYAN

    if bold_lead:
        rb = p.add_run(bold_lead)
        rb.font.name = FONT_PRIMARY
        rb.font.size = Pt(10)
        rb.font.bold = True
        rb.font.color.rgb = RGB_OBSIDIAN

    r = p.add_run(text)
    r.font.name = FONT_PRIMARY
    r.font.size = Pt(10)
    r.font.color.rgb = RGB_BODY
    return p


def add_step(doc: Document, number: int, lead: str, text: str, keep_with_next: bool = False):
    p = doc.add_paragraph()
    p.paragraph_format.left_indent = Inches(0.32)
    p.paragraph_format.first_line_indent = Inches(-0.24)
    p.paragraph_format.space_before = Pt(3)
    p.paragraph_format.space_after = Pt(4)
    p.paragraph_format.line_spacing = 1.16
    p.paragraph_format.keep_with_next = keep_with_next

    num = p.add_run(f"{number}.  ")
    num.font.name = FONT_PRIMARY
    num.font.size = Pt(10)
    num.font.bold = True
    num.font.color.rgb = RGB_CYAN

    if lead:
        rb = p.add_run(lead)
        rb.font.name = FONT_PRIMARY
        rb.font.size = Pt(10)
        rb.font.bold = True
        rb.font.color.rgb = RGB_OBSIDIAN

    r = p.add_run(text)
    r.font.name = FONT_PRIMARY
    r.font.size = Pt(10)
    r.font.color.rgb = RGB_BODY
    return p


def add_framed_screenshot(
    doc: Document,
    filename: str,
    caption: str,
    width_in: float = 5.75,
    space_after: float = 8,
):
    """Menyisipkan tangkapan layar aplikasi nyata dalam bingkai tipis elegan (gaya Modul Langkah Kerja)."""
    img_path = SHOTS_DIR / filename
    if not img_path.exists():
        raise FileNotFoundError(f"Screenshot panduan tidak ditemukan: {img_path}")

    tbl = doc.add_table(rows=1, cols=1)
    tbl.alignment = WD_TABLE_ALIGNMENT.CENTER
    tbl.autofit = False

    # Cegah pemotongan gambar lintas halaman
    tr_pr = tbl.rows[0]._tr.get_or_add_trPr()
    tr_pr.append(OxmlElement("w:cantSplit"))

    cell = tbl.cell(0, 0)
    cell.width = Inches(width_in + 0.16)
    set_cell_shading(cell, "FFFFFF")
    set_cell_margins(cell, top=55, bottom=55, left=75, right=75)
    border_spec = ("single", 6, HEX_CYAN_BORDER)
    set_cell_borders(cell, top=border_spec, bottom=border_spec, left=border_spec, right=border_spec)

    p_img = cell.paragraphs[0]
    p_img.alignment = WD_ALIGN_PARAGRAPH.CENTER
    p_img.paragraph_format.space_before = Pt(0)
    p_img.paragraph_format.space_after = Pt(0)
    p_img.paragraph_format.keep_with_next = True
    p_img.add_run().add_picture(str(img_path), width=Inches(width_in))

    cap = doc.add_paragraph()
    cap.alignment = WD_ALIGN_PARAGRAPH.CENTER
    cap.paragraph_format.space_before = Pt(3)
    cap.paragraph_format.space_after = Pt(space_after)
    rc = cap.add_run(caption)
    rc.font.name = FONT_PRIMARY
    rc.font.size = Pt(8.5)
    rc.font.italic = True
    rc.font.color.rgb = RGB_MUTED


def add_step_with_screenshot(
    doc: Document,
    number: int,
    lead: str,
    text: str,
    filename: str,
    caption: str,
    width_in: float = 5.75,
):
    """Pola langkah kerja bergambar seperti bagian IV. LANGKAH KERJA modul praktikum:
    langkah bernomor yang terkunci (keep_with_next) tepat di atas screenshot aplikasi nyatanya."""
    add_step(doc, number, lead, text, keep_with_next=True)
    add_framed_screenshot(doc, filename, caption, width_in=width_in)


def add_callout(doc: Document, title: str, body: str, kind: str = "tip", add_spacer: bool = True):
    palette = {
        "tip": (HEX_CYAN_LIGHT, HEX_CYAN_BORDER, RGB_CYAN),
        "warn": (HEX_ROSE_LIGHT, HEX_MAGENTA, RGB_MAGENTA),
        "note": (HEX_AMBER_LIGHT, "D97706", RGB_AMBER),
    }
    fill_hex, border_hex, title_rgb = palette.get(kind, palette["tip"])

    tbl = doc.add_table(rows=1, cols=1)
    tbl.alignment = WD_TABLE_ALIGNMENT.CENTER
    tbl.autofit = False
    cell = tbl.cell(0, 0)
    cell.width = Inches(6.5)
    set_cell_shading(cell, fill_hex)
    set_cell_margins(cell, top=90, bottom=90, left=160, right=150)
    set_cell_borders(
        cell,
        top=("single", 4, border_hex),
        bottom=("single", 4, border_hex),
        left=("single", 24, border_hex),
        right=("single", 4, border_hex),
    )

    p = cell.paragraphs[0]
    p.paragraph_format.space_before = Pt(0)
    p.paragraph_format.space_after = Pt(2)
    rt = p.add_run(title)
    rt.font.name = FONT_PRIMARY
    rt.font.size = Pt(9.5)
    rt.font.bold = True
    rt.font.color.rgb = title_rgb

    p2 = cell.add_paragraph()
    p2.paragraph_format.space_before = Pt(0)
    p2.paragraph_format.space_after = Pt(0)
    p2.paragraph_format.line_spacing = 1.14
    rb = p2.add_run(body)
    rb.font.name = FONT_PRIMARY
    rb.font.size = Pt(9.2)
    rb.font.color.rgb = RGB_BODY

    if add_spacer:
        spacer = doc.add_paragraph()
        spacer.paragraph_format.space_before = Pt(0)
        spacer.paragraph_format.space_after = Pt(2)


def add_styled_table(
    doc: Document,
    headers: list[str],
    rows: list[list[str]],
    col_widths: list[float],
    add_spacer: bool = True,
):
    tbl = doc.add_table(rows=1 + len(rows), cols=len(headers))
    tbl.alignment = WD_TABLE_ALIGNMENT.CENTER
    tbl.autofit = False
    set_table_borders(tbl)

    # Header row
    hdr_row = tbl.rows[0]
    tr_pr = hdr_row._tr.get_or_add_trPr()
    tr_pr.append(parse_xml(f'<w:tblHeader {nsdecls("w")}/>'))
    tr_pr.append(parse_xml(f'<w:cantSplit {nsdecls("w")}/>'))

    for idx, text in enumerate(headers):
        cell = hdr_row.cells[idx]
        cell.width = Inches(col_widths[idx])
        cell.vertical_alignment = CELL_VALIGN.CENTER
        set_cell_shading(cell, HEX_OBSIDIAN)
        set_cell_margins(cell, top=80, bottom=80, left=105, right=105)
        p = cell.paragraphs[0]
        p.paragraph_format.space_before = Pt(0)
        p.paragraph_format.space_after = Pt(0)
        r = p.add_run(text)
        r.font.name = FONT_PRIMARY
        r.font.size = Pt(9)
        r.font.bold = True
        r.font.color.rgb = RGB_WHITE

    for row_idx, values in enumerate(rows):
        row = tbl.rows[row_idx + 1]
        row._tr.get_or_add_trPr().append(parse_xml(f'<w:cantSplit {nsdecls("w")}/>'))
        fill = HEX_ROW_ALT if row_idx % 2 == 1 else "FFFFFF"
        for col_idx, val in enumerate(values):
            cell = row.cells[col_idx]
            cell.width = Inches(col_widths[col_idx])
            cell.vertical_alignment = CELL_VALIGN.TOP
            set_cell_shading(cell, fill)
            set_cell_margins(cell, top=64, bottom=64, left=105, right=105)
            p = cell.paragraphs[0]
            p.paragraph_format.space_before = Pt(0)
            p.paragraph_format.space_after = Pt(0)
            p.paragraph_format.line_spacing = 1.13
            r = p.add_run(val)
            r.font.name = FONT_PRIMARY
            r.font.size = Pt(8.8)
            if col_idx == 0:
                r.font.bold = True
                r.font.color.rgb = RGB_OBSIDIAN
            else:
                r.font.color.rgb = RGB_BODY

    if add_spacer:
        spacer = doc.add_paragraph()
        spacer.paragraph_format.space_before = Pt(0)
        spacer.paragraph_format.space_after = Pt(2)


def build_cover_page(doc: Document):
    # Banner gelap di atas halaman sampul
    banner = doc.add_table(rows=1, cols=1)
    banner.alignment = WD_TABLE_ALIGNMENT.CENTER
    banner.autofit = False
    bcell = banner.cell(0, 0)
    bcell.width = Inches(6.5)
    set_cell_shading(bcell, HEX_OBSIDIAN)
    set_cell_margins(bcell, top=140, bottom=140, left=180, right=180)
    set_cell_borders(bcell, bottom=("single", 24, HEX_CYAN))
    bp = bcell.paragraphs[0]
    bp.alignment = WD_ALIGN_PARAGRAPH.CENTER
    bp.paragraph_format.space_after = Pt(0)
    br = bp.add_run("TRINITY RISE AGENCY  ·  LIVE INTERACTIVE STUDIO")
    br.font.name = FONT_PRIMARY
    br.font.size = Pt(9.5)
    br.font.bold = True
    br.font.color.rgb = RGB_WHITE

    # Spasi sebelum logo
    sp1 = doc.add_paragraph()
    sp1.paragraph_format.space_before = Pt(36)
    sp1.paragraph_format.space_after = Pt(10)
    sp1.alignment = WD_ALIGN_PARAGRAPH.CENTER
    if LOGO_PATH.exists():
        sp1.add_run().add_picture(str(LOGO_PATH), width=Inches(1.65))

    eyebrow = doc.add_paragraph()
    eyebrow.alignment = WD_ALIGN_PARAGRAPH.CENTER
    eyebrow.paragraph_format.space_before = Pt(8)
    eyebrow.paragraph_format.space_after = Pt(4)
    re = eyebrow.add_run("PANDUAN PENGGUNA RESMI  ·  OFFICIAL USER GUIDE")
    re.font.name = FONT_PRIMARY
    re.font.size = Pt(10)
    re.font.bold = True
    re.font.color.rgb = RGB_CYAN

    title = doc.add_paragraph()
    title.alignment = WD_ALIGN_PARAGRAPH.CENTER
    title.paragraph_format.space_before = Pt(2)
    title.paragraph_format.space_after = Pt(6)
    rt = title.add_run("TRINITY LIVE STUDIO")
    rt.font.name = FONT_PRIMARY
    rt.font.size = Pt(28)
    rt.font.bold = True
    rt.font.color.rgb = RGB_OBSIDIAN

    sub = doc.add_paragraph()
    sub.alignment = WD_ALIGN_PARAGRAPH.CENTER
    sub.paragraph_format.space_before = Pt(0)
    sub.paragraph_format.space_after = Pt(28)
    rs = sub.add_run(
        "Buku Panduan Operasional Aplikasi Kontrol Perangkat Interaktif\n"
        "untuk Produksi Siaran Langsung TikTok LIVE"
    )
    rs.font.name = FONT_PRIMARY
    rs.font.size = Pt(12)
    rs.font.color.rgb = RGB_MUTED

    # Kartu Metadata Edisi Klien
    meta_tbl = doc.add_table(rows=4, cols=2)
    meta_tbl.alignment = WD_TABLE_ALIGNMENT.CENTER
    meta_tbl.autofit = False
    set_table_borders(meta_tbl, color=HEX_BORDER_SOFT, sz=4)
    meta_rows = [
        ("Edisi Klien", "Trinity Rise Agency"),
        ("Versi Aplikasi", "Trinity Live Studio v3.0.0 (Mode Terang & Gelap · Hybrid)"),
        ("Versi Panduan", "Edisi 3.0 — Panduan Langkah Kerja Bergambar"),
        ("Target Pembaca", "Operator Studio, Host / Crew LIVE, dan Teknisi Perangkat Rig"),
    ]
    for i, (k, v) in enumerate(meta_rows):
        c0 = meta_tbl.rows[i].cells[0]
        c1 = meta_tbl.rows[i].cells[1]
        c0.width = Inches(2.1)
        c1.width = Inches(4.4)
        set_cell_shading(c0, HEX_CARD_BG)
        set_cell_shading(c1, "FFFFFF")
        set_cell_margins(c0, top=95, bottom=95, left=140, right=120)
        set_cell_margins(c1, top=95, bottom=95, left=140, right=120)
        p0 = c0.paragraphs[0]
        p0.paragraph_format.space_after = Pt(0)
        r0 = p0.add_run(k)
        r0.font.name = FONT_PRIMARY
        r0.font.size = Pt(9.5)
        r0.font.bold = True
        r0.font.color.rgb = RGB_OBSIDIAN

        p1 = c1.paragraphs[0]
        p1.paragraph_format.space_after = Pt(0)
        r1 = p1.add_run(v)
        r1.font.name = FONT_PRIMARY
        r1.font.size = Pt(9.5)
        r1.font.color.rgb = RGB_BODY

    # Spasi menuju footer sampul
    foot_space = doc.add_paragraph()
    foot_space.paragraph_format.space_before = Pt(70)
    foot_space.alignment = WD_ALIGN_PARAGRAPH.CENTER
    rf1 = foot_space.add_run("Disiapkan khusus untuk operasional Trinity Rise Agency\n")
    rf1.font.name = FONT_PRIMARY
    rf1.font.size = Pt(9)
    rf1.font.color.rgb = RGB_MUTED
    rf2 = foot_space.add_run("Powered by QHIRAN Studio  ·  Hak Cipta Perangkat Lunak © 2026 QHIRAN Studio")
    rf2.font.name = FONT_PRIMARY
    rf2.font.size = Pt(8.5)
    rf2.font.bold = True
    rf2.font.color.rgb = RGB_OBSIDIAN


def setup_headers_and_footers(doc: Document):
    section = doc.sections[0]
    section.different_first_page_header_footer = True
    section.top_margin = Inches(0.70)
    section.bottom_margin = Inches(0.70)
    section.left_margin = Inches(0.95)
    section.right_margin = Inches(0.95)

    # Header halaman isi
    header = section.header
    hp = header.paragraphs[0]
    hp.alignment = WD_ALIGN_PARAGRAPH.RIGHT
    hp.paragraph_format.space_after = Pt(4)
    hr = hp.add_run("TRINITY LIVE STUDIO  ·  Panduan Pengguna Resmi")
    hr.font.name = FONT_PRIMARY
    hr.font.size = Pt(8.5)
    hr.font.color.rgb = RGB_MUTED
    set_paragraph_bottom_border(hp, color=HEX_BORDER_SOFT, sz=4)

    # Footer halaman isi
    footer = section.footer
    fp = footer.paragraphs[0]
    fp.alignment = WD_ALIGN_PARAGRAPH.LEFT
    fp.paragraph_format.space_before = Pt(4)
    fr_left = fp.add_run("Trinity Rise Agency  |  Powered by QHIRAN Studio\t\tHalaman ")
    fr_left.font.name = FONT_PRIMARY
    fr_left.font.size = Pt(8.5)
    fr_left.font.color.rgb = RGB_MUTED
    fr_num = fp.add_run()
    fr_num.font.name = FONT_PRIMARY
    fr_num.font.size = Pt(8.5)
    fr_num.font.bold = True
    fr_num.font.color.rgb = RGB_OBSIDIAN
    add_page_number_field(fr_num)


def build_document():
    doc = Document()
    configure_styles(doc)
    setup_headers_and_footers(doc)

    # =====================================================================
    # SAMPUL
    # =====================================================================
    build_cover_page(doc)

    # =====================================================================
    # HALAMAN 2: TENTANG PANDUAN & DAFTAR ISI
    # =====================================================================
    add_section_heading(doc, "Tentang Buku Panduan Ini", page_break=True)
    add_body(
        doc,
        "Buku panduan ini disusun untuk membantu tim produksi dan operator studio "
        "Trinity Rise Agency mengoperasikan aplikasi Trinity Live Studio secara tepat, "
        "aman, dan stabil selama siaran langsung TikTok LIVE. Seluruh penjelasan difokuskan pada "
        "penggunaan fitur aplikasi, pemilihan mode koneksi perangkat, pengaturan perangkat "
        "interaktif (valve, lampu, kipas, mesin gelembung, sprayer), hingga penanganan kendala "
        "lapangan secara cepat.",
    )
    add_callout(
        doc,
        "Dokumen Selalu Diperbarui",
        "Panduan ini diperbarui secara berkala mengikuti setiap penambahan atau penyempurnaan "
        "fitur terbaru pada aplikasi Trinity Live Studio. Pastikan tim Anda selalu menggunakan "
        "edisi panduan yang sesuai dengan versi aplikasi yang terpasang di komputer studio.",
        kind="tip",
    )

    add_section_heading(doc, "Daftar Isi Panduan")
    add_styled_table(
        doc,
        ["Bab", "Topik Utama", "Ringkasan Isi"],
        [
            ["Bab 1", "Pengenalan Trinity Live Studio", "Manfaat aplikasi, 6 fitur inti, dan mengenal area kerja 4 halaman."],
            ["Bab 2", "Persiapan & Mode Koneksi Perangkat", "Checklist perangkat, perbandingan mode Kabel USB, Wi-Fi, dan Hybrid Otomatis."],
            ["Bab 3", "Menjalankan Siaran LIVE", "Monitor LIVE, kelola daftar akun streamer, Deteksi LIVE, filter event, dan Stop Darurat."],
            ["Bab 4", "Mengatur Output & Keselamatan Pin", "Konfigurasi hingga 16 perangkat output, mode anti-spam, dan referensi 19 pin aman."],
            ["Bab 5", "Aturan Pemicu, Kombo & Gift Streak", "Membuat hingga 32 aturan koin/tap-tap/nama gift, kombo serentak, dan simulator uji."],
            ["Bab 6", "Template Siap Pakai & Profil", "Template Interactive Chaos (11 alat + 14 aturan), Starter, serta Ekspor & Impor profil."],
            ["Bab 7", "Pengaturan Wi-Fi & Monitor Perangkat", "Pindai perangkat USB otomatis, ganti Wi-Fi perangkat, cek info alat, dan monitor pesan."],
            ["Bab 8", "Pengaturan Aplikasi & Pembaruan Mandiri", "Preferensi otomasi, pembaruan konektor TikTok LIVE 1-klik, dan verifikasi keaslian."],
            ["Bab 9", "Mengatasi Masalah & Checklist Siaran", "Solusi cepat 8 kendala operasional dan daftar periksa 60 detik sebelum Go-LIVE."],
        ],
        [0.75, 2.25, 3.5],
        add_spacer=False,
    )

    # =====================================================================
    # BAB 1: PENGENALAN TRINITY LIVE STUDIO
    # =====================================================================
    add_chapter_heading(doc, "1", "Pengenalan Trinity Live Studio")
    add_body(
        doc,
        "Trinity Live Studio adalah aplikasi desktop khusus yang menghubungkan interaksi penonton "
        "TikTok LIVE — seperti Gift (Koin), Tap-Tap Like, Follow, Share, dan Komentar — secara "
        "langsung ke perangkat fisik interaktif di studio (seperti solenoid valve, mesin gelembung, "
        "pelontar bola, lampu sirene, kipas, maupun sprayer air). Semua pengaturan perangkat, jadwal "
        "durasi, dan skenario kombo dapat diatur langsung dari layar tanpa kerumitan teknis.",
    )

    add_section_heading(doc, "1.1 Enam Kemampuan Utama Aplikasi")
    add_styled_table(
        doc,
        ["Fitur Utama", "Manfaat bagi Operasional Siaran Studio"],
        [
            [
                "Monitor Interaksi Real-Time",
                "Membaca komentar, tap-tap like, kiriman gift, follow, dan share secara langsung "
                "dilengkapi ringkasan statistik, filter event, dan catatan aktivitas berwarna.",
            ],
            [
                "Koneksi Perangkat Pintar (USB / Wi-Fi / Hybrid)",
                "Mendukung koneksi kabel USB langsung yang super stabil dan bebas gangguan sinyal, "
                "koneksi nirkabel Wi-Fi untuk rig jarak jauh, serta mode Hybrid yang otomatis "
                "berpindah jalur jika kabel tersenggol saat siaran berlangsung.",
            ],
            [
                "Kontrol Hingga 16 Perangkat & 32 Aturan Kombo",
                "Setiap perangkat memiliki durasi, jeda istirahat, dan perlindungan anti-spam sendiri. "
                "Satu gift besar dapat memicu beberapa perangkat atau seluruh rig secara bersamaan.",
            ],
            [
                "Anti Double-Fire & Pelindung Perangkat",
                "Menghitung kiriman gift beruntun (streak) secara akurat agar alat tidak menyala "
                "ganda, dilengkapi tombol Stop Darurat 1-klik untuk keamanan kru di panggung.",
            ],
            [
                "Daftar Akun Streamer & Deteksi LIVE",
                "Menyimpan banyak akun talent/host studio dan memeriksa secara serentak akun mana "
                "yang sedang aktif siaran untuk langsung dihubungkan.",
            ],
            [
                "Pembaruan Konektor Mandiri (1-Klik)",
                "Jika layanan TikTok melakukan pembaruan, operator dapat memperbarui modul koneksi "
                "langsung dari halaman Pengaturan dalam satu klik tanpa perlu instal ulang.",
            ],
        ],
        [2.2, 4.3],
    )

    add_section_heading(doc, "1.2 Langkah Kerja A — Membuka Aplikasi & Mengenal Tampilan Hybrid", page_break=True)
    add_body(
        doc,
        "Ikuti langkah-langkah bergambar berikut untuk mengenal layar pembuka, antarmuka utama "
        "Mode Terang (bawaan sesuai logo putih-emas Trinity Rise Agency), pergantian Mode Gelap, "
        "serta notifikasi popup melayang:",
    )
    add_step_with_screenshot(
        doc,
        1,
        "Jalankan Aplikasi & Lihat Layar Pembuka Resmi: ",
        "Klik ganda ikon Trinity Live Studio di folder rilis. Layar pembuka resmi Trinity Rise "
        "Agency akan muncul sekitar 3 detik saat mesin studio menyiapkan koneksi (klik di mana "
        "saja atau tekan Esc untuk langsung masuk).",
        "00_splash_screen.png",
        "Gambar 1.1 — Layar pembuka resmi Trinity Rise Agency (Porcelain-White & Champagne Gold).",
        width_in=4.45,
    )
    add_step_with_screenshot(
        doc,
        2,
        "Kenali Tata Letak Utama (Mode Terang — Standar Bawaan): ",
        "Setelah masuk, tampil halaman Live Monitor dengan Menu Navigasi Kiri (4 halaman utama), "
        "Header Atas (sakelar Terang | Gelap, status LIVE & koneksi perangkat, tombol Stop Darurat), "
        "4 kartu metrik ringkas, serta konsol aktivitas real-time.",
        "01_live_monitor_light.png",
        "Gambar 1.2 — Tampilan utama halaman Live Monitor pada Mode Terang (Ivory Atelier & Gold).",
        width_in=5.75,
    )
    add_step_with_screenshot(
        doc,
        3,
        "Ubah Mode Terang ↔ Gelap (Hybrid) & Pahami Popup Notifikasi Melayang: ",
        "Untuk kondisi ruangan studio yang redup agar layar tidak menyilaukan kamera, klik tombol "
        "Gelap pada sakelar Terang | Gelap di kanan atas. Seluruh notifikasi status maupun "
        "peringatan tampil sebagai popup melayang di pojok kanan atas di atas layar utama sehingga "
        "tidak pernah menggeser tata letak tombol kerja Anda.",
        "03_live_monitor_dark_hybrid.png",
        "Gambar 1.3 — Tampilan Mode Gelap (Obsidian Velvet & Gold) beserta Popup Notifikasi Melayang.",
        width_in=5.75,
    )

    # =====================================================================
    # BAB 2: PERSIAPAN AWAL & KONEKSI PERANGKAT KONTROL
    # =====================================================================
    add_chapter_heading(doc, "2", "Persiapan Awal & Mode Koneksi Perangkat")
    add_body(
        doc,
        "Stabilitas siaran interaktif sangat ditentukan oleh kesiapan fisik dan pemilihan mode "
        "koneksi yang tepat antara komputer operator dan kotak kontrol perangkat studio.",
    )

    add_section_heading(doc, "2.1 Persiapan Perangkat & Menjalankan Aplikasi")
    add_bullet(
        doc,
        "Paket Aplikasi Siap Pakai (Portabel): ",
        "Ekstrak folder rilis resmi ke komputer Windows studio lalu klik ganda aplikasi Trinity Live "
        "Studio secara langsung tanpa perlu proses instalasi rumit. Pastikan seluruh berkas pendamping "
        "di dalam folder rilis tetap berada satu folder agar fitur pembaruan mandiri dan verifikasi keaslian bekerja optimal.",
    )
    add_bullet(
        doc,
        "Komputer Operator: ",
        "Gunakan komputer Windows dengan koneksi internet stabil untuk memantau siaran TikTok LIVE.",
    )
    add_bullet(
        doc,
        "Kabel USB Data Berkualitas: ",
        "Gunakan kabel USB data (bukan kabel khusus pengisi daya) dengan panjang ideal maksimal "
        "1,5 hingga 2 meter. Kabel yang dilengkapi cincin peredam gangguan (ferrite) sangat disarankan "
        "apabila rig menggunakan banyak valve atau pompa listrik.",
    )
    add_bullet(
        doc,
        "Sumber Daya Terpisah untuk Aktuator: ",
        "Pastikan modul relay dan perangkat 12V/220V (solenoid valve, mesin gelembung, sirene, pompa) "
        "menggunakan adaptor daya tersendiri yang memadai, bukan mengambil daya dari port USB komputer.",
    )

    add_section_heading(doc, "2.2 Memilih Mode Koneksi Perangkat (USB vs Wi-Fi vs Hybrid)")
    add_body(
        doc,
        "Trinity Live Studio menyediakan 3 pilihan mode koneksi yang dapat disesuaikan dengan "
        "tata letak studio Anda:",
    )
    add_styled_table(
        doc,
        ["Mode Koneksi", "Kapan Digunakan", "Keunggulan Operasional"],
        [
            [
                "Kabel USB Langsung\n(Direkomendasikan)",
                "Standar harian studio ketika kotak kontrol berjarak maksimal 2–3 meter dari PC operator.",
                "Stabilitas paling tinggi, respon paling cepat, radio Wi-Fi pada alat otomatis nonaktif "
                "sehingga lebih dingin, hemat daya, dan kebal terhadap gangguan sinyal Wi-Fi studio.",
            ],
            [
                "Wi-Fi Nirkabel",
                "Saat rig interaktif berada jauh dari komputer operator (> 5 meter) sehingga tidak "
                "memungkinkan penarikan kabel USB.",
                "Bebas kabel dari komputer ke rig. Pastikan komputer dan kotak kontrol berada dalam "
                "jaringan Wi-Fi 2.4 GHz yang sama dengan sinyal kuat.",
            ],
            [
                "Hybrid Otomatis\n(USB + Cadangan Wi-Fi)",
                "Untuk siaran penting berdurasi panjang yang membutuhkan jalur cadangan otomatis.",
                "Menggunakan kabel USB sebagai jalur utama. Apabila kabel USB tersenggol atau terlepas "
                "di tengah siaran, aplikasi otomatis mengalihkan perintah ke Wi-Fi tanpa menghentikan sesi LIVE.",
            ],
        ],
        [1.55, 2.2, 2.75],
    )

    add_callout(
        doc,
        "Rekomendasi Terbaik untuk Rig Banyak Valve",
        "Untuk rig dengan banyak solenoid valve atau kombo serentak, sangat disarankan menggunakan "
        "mode Kabel USB Langsung sebagai pengaturan utama. Mode ini menghilangkan masalah koneksi "
        "putus-sambung akibat gangguan sinyal nirkabel maupun lonjakan beban listrik saat kombo menyala.",
        kind="tip",
    )

    add_section_heading(doc, "2.3 Langkah Kerja B — Menghubungkan Perangkat Kontrol (USB / Wi-Fi)", page_break=True)
    add_step_with_screenshot(
        doc,
        1,
        "Buka Halaman Perangkat ESP32 & Pilih Mode Koneksi: ",
        "Colokkan kabel USB data dari kotak kontrol ke komputer, lalu buka menu Perangkat ESP32 di "
        "sidebar kiri. Pilih mode USB Wired Direct (Direkomendasikan) pada panel atas. Pada halaman "
        "yang sama tersedia panel konfigurasi Wi-Fi 2.4 GHz, telemetri alat, dan Serial Monitor.",
        "04_esp32_device_usb.png",
        "Gambar 2.1 — Halaman Perangkat ESP32: pemilihan Mode Smart Hybrid, toolbar USB, Wi-Fi & Serial Monitor.",
        width_in=4.55,
    )
    add_step_with_screenshot(
        doc,
        2,
        "Pindai Port Otomatis dengan Scan Board & Hubungkan: ",
        "Klik tombol Scan Board untuk membuka jendela pemindai otomatis (memperbarui daftar tiap "
        "1,2 detik). Perangkat kotak kontrol studio otomatis ditandai label hijau di urutan atas — "
        "cukup klik Pilih & Hubungkan.",
        "05_board_scanner_dialog.png",
        "Gambar 2.2 — Popup Pemindai Board USB (Auto-Scan Live) untuk mendeteksi dan menyambungkan alat.",
        width_in=4.55,
    )
    add_step(
        doc,
        3,
        "Pastikan Status Hijau di Header & Sidebar: ",
        "Setelah tersambung, pil status di kanan atas berubah menjadi hijau (USB Direct Aktif "
        "atau Wi-Fi TCP Aktif) dan kartu ringkas Transport di kiri bawah menampilkan port aktif.",
    )

    # =====================================================================
    # BAB 3: MENJALANKAN SIARAN LIVE (LIVE MONITOR)
    # =====================================================================
    add_chapter_heading(doc, "3", "Menjalankan Siaran LIVE (Live Monitor)")
    add_body(
        doc,
        "Halaman Live Monitor adalah pusat kendali harian selama siaran berlangsung. Dari sini "
        "operator memilih akun talent yang sedang LIVE, memantau statistik penonton, dan mengawasi "
        "setiap perangkat yang terpicu.",
    )

    add_section_heading(doc, "3.1 Memilih Akun & Mengelola Daftar Streamer")
    add_step(
        doc,
        1,
        "Masukkan Akun TikTok: ",
        "Ketik nama pengguna langsung (misalnya nama_talent atau @nama_talent) atau tempel tautan "
        "siaran TikTok LIVE pada kolom Username / Tautan LIVE.",
    )
    add_step(
        doc,
        2,
        "Simpan ke Daftar Akun Studio: ",
        "Klik tombol + Simpan agar akun tersimpan di daftar permanen aplikasi. Anda dapat memberi "
        "label (misalnya 'Studio A' atau 'Host Utama') dan menandai ikon bintang (★) sebagai akun utama.",
    )
    add_step(
        doc,
        3,
        "Deteksi LIVE Otomatis: ",
        "Jika agensi memiliki beberapa akun talent yang bergantian siaran, klik tombol Scan LIVE "
        "pada panel Akun Streamer. Aplikasi akan memeriksa seluruh akun secara serentak dan otomatis "
        "memilih akun yang sedang aktif siaran saat itu.",
    )

    add_section_heading(doc, "3.2 Memulai Pemantauan & Filter Interaksi")
    add_step(
        doc,
        1,
        "Cek Status LIVE (Opsional): ",
        "Klik Cek LIVE untuk memastikan akun target sudah benar-benar memulai siaran di TikTok.",
    )
    add_step(
        doc,
        2,
        "Mulai Pemantauan: ",
        "Klik tombol Mulai. Status akan berubah menjadi Terhubung ke Siaran dan setiap interaksi "
        "penonton mulai tampil secara langsung pada 4 kartu ringkasan (Komentar, Like, Gift, Follow/Share) "
        "serta layar catatan aktivitas.",
    )
    add_step(
        doc,
        3,
        "Atur Filter Event: ",
        "Gunakan 5 kotak centang Filter Event (Gift, Like, Follow, Share, Komentar) untuk menentukan "
        "jenis interaksi apa saja yang boleh diteruskan ke perangkat fisik. Secara standar, Komentar "
        "dimatikan agar perangkat tidak terus menyala saat obrolan ramai, namun dapat dinyalakan kapan saja.",
    )
    add_step_with_screenshot(
        doc,
        4,
        "Pantau Statistik, Notifikasi Melayang & Akhiri Sesi dengan Rapi: ",
        "Selama siaran berlangsung, setiap pemberitahuan penting (koneksi berhasil, akun ditemukan "
        "LIVE, atau peringatan) muncul sebagai kartu popup melayang di sudut kanan atas dengan "
        "tombol tutup (×) dan bilah hitung mundur otomatis. Setelah siaran selesai, klik tombol "
        "merah Berhenti.",
        "02_live_monitor_floating_toast.png",
        "Gambar 3.1 — Halaman Live Monitor aktif dengan Popup Notifikasi Melayang di sudut kanan atas.",
        width_in=5.75,
    )

    add_callout(
        doc,
        "Tombol Stop Darurat (STOP SEMUA)",
        "Jika terjadi kendala teknis di panggung — misalnya valve macet, air sprayer meluap, "
        "atau host meminta jeda mendadak — segera tekan tombol merah STOP SEMUA. Aplikasi akan "
        "langsung memerintahkan seluruh perangkat mati seketika dan mengosongkan antrean pemicu.",
        kind="warn",
    )

    # =====================================================================
    # BAB 4: MENGATUR OUTPUT AKTUATOR & KESELAMATAN PIN
    # =====================================================================
    add_chapter_heading(doc, "4", "Mengatur Output Aktuator & Keselamatan Pin")
    add_body(
        doc,
        "Pada halaman Aktuator & Aturan, pengaturan dibagi menjadi dua bagian yang terpisah agar "
        "rapi dan fleksibel: Bagian 1 untuk mendefinisikan perangkat fisik yang terpasang pada pin "
        "kotak kontrol, dan Bagian 2 untuk menentukan hadiah apa yang memicu perangkat tersebut.",
    )

    add_section_heading(doc, "4.1 Langkah Kerja D — Menambah & Mengatur Perangkat Output (Maks. 16 Channel)")
    add_step_with_screenshot(
        doc,
        1,
        "Buka Sub-tab 1 (Output & Pin), Atur Channel & Klik Simpan & Kirim: ",
        "Buka menu Aktuator & Kombo di sidebar kiri, lalu pilih sub-tab 1. Output & Pin. Klik "
        "Edit pada channel yang ada (atau + Channel Baru), sesuaikan Nama Alat, Pin GPIO Aman, "
        "Logika Relay (Active-HIGH / Active-LOW), Durasi, Cooldown, dan Mode Anti-Spam di panel "
        "kanan, lalu klik Simpan Perubahan diikuti tombol emas Simpan & Kirim di toolbar atas.",
        "06_actuator_outputs.png",
        "Gambar 4.1 — Halaman Aktuator & Kombo (Sub-tab 1: Daftar 12 Channel Output & Editor Pin).",
        width_in=4.45,
    )
    add_bullet(
        doc,
        "Nama Perangkat & Catatan: ",
        "Beri nama yang mudah dikenali kru (contoh: Valve 1, Mesin Gelembung, Lampu Sirene) beserta "
        "catatan singkat efek fisiknya (contoh: 'Menjatuhkan ember di Meja 1').",
    )
    add_bullet(
        doc,
        "Pin Output Aman: ",
        "Pilih nomor pin sesuai kabel yang terpasang di kotak kontrol. Aplikasi otomatis mencegah "
        "dua perangkat memakai nomor pin yang sama.",
    )
    add_bullet(
        doc,
        "Logika Relay (Active-LOW / Active-HIGH): ",
        "Sebagian besar modul relay standar menyala saat diberi sinyal Active-LOW (pengaturan bawaan). "
        "Jika saat diuji alat justru menyala terbalik, ubah pilihan ini ke Active-HIGH.",
    )
    add_bullet(
        doc,
        "Durasi Nyala & Jeda Istirahat (Cooldown): ",
        "Tentukan berapa lama alat menyala sekali picu (50 milidetik hingga 5 menit) dan waktu jeda "
        "istirahat setelah mati agar komponen mekanis tidak cepat panas.",
    )
    add_bullet(
        doc,
        "Perlindungan Anti-Spam (Saat Penonton Ramai): ",
        "Pilih salah satu dari 3 perilaku ketika hadiah masuk beruntun saat alat masih menyala:\n"
        "• Abaikan (Aman): Hadiah susulan selama alat aktif/istirahat diabaikan. Cocok untuk valve jatuh atau mekanisme sekali hentak.\n"
        "• Perpanjang Durasi: Waktu nyala ditambah hingga batas durasi maksimal. Cocok untuk mesin gelembung, lampu sirene, kipas, atau sprayer.\n"
        "• Antrekan: Pemicu dimasukkan ke daftar tunggu (dibatasi batas antrean maksimal) lalu dijalankan bergantian setelah jeda istirahat.",
    )
    add_bullet(
        doc,
        "Tombol Test Nyala: ",
        "Gunakan tombol uji ini untuk mengetes satu per satu alat secara fisik sebelum siaran "
        "dimulai tanpa perlu menunggu penonton mengirim gift.",
    )

    add_section_heading(doc, "4.2 Panduan Keselamatan Pin Perangkat Kontrol", page_break=True)
    add_step_with_screenshot(
        doc,
        2,
        "Periksa Panduan Keselamatan Pin & Rangkaian Rig 12V di Dalam Aplikasi: ",
        "Klik tombol Panduan Pin pada toolbar Aktuator & Kombo untuk membuka ringkasan langsung "
        "19 pin aman, 15 pin terlarang, serta tips keselamatan modul relay 12V dan 5V sebelum "
        "menyambungkan kabel di panggung.",
        "10_wiring_guide_dialog.png",
        "Gambar 4.2 — Popup Panduan Keselamatan Pin & Rangkaian Rig 12V di dalam aplikasi.",
        width_in=5.75,
    )
    add_callout(
        doc,
        "Perlindungan Otomatis Pin Terlarang",
        "Aplikasi hanya mengizinkan 19 pin yang aman untuk menggerakkan relay/aktuator. Pin sistem "
        "khusus (seperti pin 0, 1, 3, 6–11, dan 34–39) diblokir secara otomatis untuk mencegah "
        "kotak kontrol gagal menyala, restart sendiri, atau merusak memori internal perangkat.",
        kind="warn",
    )
    add_styled_table(
        doc,
        ["Kategori Keamanan", "Daftar Nomor Pin", "Saran Pemakaian di Rig Studio"],
        [
            [
                "Sangat Aman\n(Prioritas Utama)",
                "Pin 16, 17, 18, 19, 21, 22, 23, 25, 26, 27, 32, 33",
                "Gunakan 12 pin ini terlebih dahulu untuk semua valve utama, sprayer, sirene, "
                "pelontar bola, dan mesin gelembung.",
            ],
            [
                "Aman\n(Ekspansi)",
                "Pin 4, 13, 14",
                "Gunakan jika rig Anda membutuhkan lebih dari 12 perangkat output.",
            ],
            [
                "Cadangan Khusus",
                "Pin 2, 5, 12, 15",
                "Hanya digunakan jika seluruh 15 pin di atas sudah terpakai penuh. Hindari "
                "beban berat langsung pada pin 12 saat perangkat baru dinyalakan.",
            ],
        ],
        [1.5, 2.25, 2.75],
        add_spacer=False,
    )

    # =====================================================================
    # BAB 5: ATURAN PEMICU, KOMBO & GIFT STREAK
    # =====================================================================
    add_chapter_heading(doc, "5", "Aturan Pemicu, Kombo & Gift Streak")
    add_body(
        doc,
        "Sub-halaman 2. Aturan Pemicu & Kombo memungkinkan Anda menyusun skenario interaksi "
        "hingga 32 aturan berbeda. Satu perangkat fisik dapat dipicu oleh lebih dari satu aturan "
        "(misalnya oleh 50 Tap-Tap Like sekaligus oleh Gift 1 Koin), dan satu Gift besar dapat "
        "memicu beberapa perangkat atau seluruh perangkat sekaligus.",
    )

    add_section_heading(doc, "5.1 Lima Mode Pencocokan Aturan")
    add_styled_table(
        doc,
        ["Mode Pencocokan", "Cara Kerja", "Contoh Penggunaan Nyata"],
        [
            ["Tepat (= N Koin)", "Aktif hanya jika nilai koin sama persis dengan angka target.", "199 Koin memicu Valve 1; 200 Koin memicu Kombo Valve 2 + 3."],
            ["Minimal (≥ N Koin)", "Aktif jika nilai koin sama dengan atau lebih besar dari target.", "1000+ Koin memicu KOMBO SEMUA PERANGKAT."],
            ["Rentang (Min–Maks)", "Aktif jika koin berada di antara nilai batas bawah dan batas atas.", "50 sampai 98 Koin menyalakan Lampu Strobo."],
            ["Kelipatan (Tiap N)", "Menghitung akumulasi dan aktif setiap mencapai kelipatan N.", "Setiap kelipatan 50 Tap-Tap Like memicu Valve 6."],
            ["Nama Gift Tertentu", "Aktif apabila nama hadiah TikTok mengandung kata yang ditentukan.", "Setiap gift bernama 'Rose' menyalakan Mesin Gelembung."],
        ],
        [1.55, 2.35, 2.6],
    )

    add_section_heading(doc, "5.2 Mengatur Mode Perhitungan Gift Streak (Anti Double-Fire)")
    add_body(
        doc,
        "Saat penonton mengetuk gift yang sama berkali-kali secara cepat (misalnya mengirim 5 Rose "
        "berturut-turut), TikTok mengirimkan pembaruan berulang. Aplikasi menyediakan 2 pilihan "
        "perhitungan di menu Profil & Template:",
    )
    add_bullet(
        doc,
        "Total Koin Akhir Streak (Direkomendasikan): ",
        "Menunggu hingga rentetan ketukan penonton selesai, lalu menghitung total keseluruhan koin "
        "satu kali saja. Paling akurat untuk aturan kombo dan koin tepat agar alat tidak menyala berkali-kali.",
    )
    add_bullet(
        doc,
        "Respons Instan Per Unit: ",
        "Langsung merespons setiap tambahan unit gift saat penonton masih mengetuk, tanpa menghitung "
        "ulang paket yang sudah pernah diproses. Cocok untuk reaksi super cepat pada gift kecil.",
    )

    add_section_heading(doc, "5.3 Langkah Kerja E — Menyusun Aturan Kombo & Simulator Dry-Run", page_break=True)
    add_step_with_screenshot(
        doc,
        1,
        "Susun Aturan Pemicu & Kombo di Sub-tab 2: ",
        "Klik sub-tab 2. Aturan & Kombo di halaman Aktuator & Kombo. Pilih Event TikTok (Gift / "
        "Like / Follow / Share / Komentar), Mode Pencocokan, Nilai Target, serta centang satu atau "
        "beberapa channel output sekaligus untuk membentuk efek kombo serentak.",
        "07_actuator_rules.png",
        "Gambar 5.1 — Halaman Aktuator & Kombo (Sub-tab 2: Daftar Aturan Pemicu & Editor Kombo).",
        width_in=4.50,
    )
    add_step_with_screenshot(
        doc,
        2,
        "Uji Skenario Koin & Kombo di Simulator (Tanpa Perlu LIVE): ",
        "Klik tombol Simulasi di toolbar atas. Tekan chip cepat (misalnya 200 Kombo atau 1000 ALL) "
        "atau isi nilai kustom. Aplikasi langsung menampilkan daftar aturan dan perangkat yang cocok, "
        "lalu klik Eksekusi Fisik ke ESP32 Sekarang untuk menguji nyala fisik di rig panggung.",
        "09_simulator_dialog.png",
        "Gambar 5.2 — Popup Simulator Uji Aturan & Kombo (Dry-Run) dengan uji 200 Koin Kombo.",
        width_in=4.50,
    )
    add_step(
        doc,
        3,
        "Sinkronisasi ke Kotak Kontrol (Simpan & Kirim / Baca ESP32): ",
        "Setiap kali selesai mengubah channel pin, tekan Simpan & Kirim agar tersimpan permanen di "
        "memori perangkat. Bila berpindah komputer, klik Baca ESP32 untuk menarik daftar pin kembali.",
    )

    # =====================================================================
    # BAB 6: TEMPLATE SIAP PAKAI & CADANGAN PROFIL
    # =====================================================================
    add_chapter_heading(doc, "6", "Template Siap Pakai & Cadangan Profil")
    add_body(
        doc,
        "Agar operator tidak perlu mengisi puluhan perangkat dari nol, Trinity Live Studio "
        "menyediakan template siap pakai (Rig 12-Ch Aktual, Interactive Chaos, dan Starter) di "
        "jendela Profil & Preset. Seluruh isi template sepenuhnya dapat diedit, ditambah, atau "
        "dihapus sesuai kreativitas acara Anda.",
    )
    add_step_with_screenshot(
        doc,
        1,
        "Buka Menu Profil & Preset untuk Memuat Template & Mode Gift Streak: ",
        "Pada halaman Aktuator & Kombo, klik tombol Profil & Preset. Pilih Mode Gift Streak yang "
        "diinginkan, klik tombol template siap pakai (mis. Muat Rig 12-Ch Aktual), atau gunakan "
        "tombol Ekspor / Impor Profil (.json) untuk mencadangkan konfigurasi tiap tema acara.",
        "08_profile_presets_dialog.png",
        "Gambar 6.1 — Popup Profil, Template Siap Pakai (Rig 12-Ch / Chaos / Starter) & Ekspor-Impor.",
        width_in=5.75,
    )

    add_section_heading(doc, "6.1 Template Interactive Chaos (11 Perangkat + 14 Aturan)")
    add_body(
        doc,
        "Dirancang untuk konsep siaran interaktif berenergi tinggi lengkap dengan 2 kombo spesial:",
    )
    add_styled_table(
        doc,
        ["Pemicu Penonton", "Target Perangkat", "Pin Bawaan", "Durasi & Karakteristik"],
        [
            ["1 Koin / 50 Tap-Tap Like", "Valve 6 (Gelas / Mangkuk)", "Pin 22", "0,8 dtk · Mode Antre"],
            ["5 Koin", "Pelontar Pingpong", "Pin 25", "3 dtk · Perpanjang (maks 12 dtk)"],
            ["6 Koin", "Lampu Sirene", "Pin 32", "4 dtk · Perpanjang (maks 16 dtk)"],
            ["10 Koin", "Valve 5 (Magic Com)", "Pin 21", "0,8 dtk · Mode Antre"],
            ["15 Koin", "Valve 4 (Belanga)", "Pin 19", "0,8 dtk · Mode Antre"],
            ["20 Koin", "Valve 7 (Tiup Balon)", "Pin 23", "3 dtk · Perpanjang (maks 12 dtk)"],
            ["30 Koin", "Mesin Gelembung", "Pin 26", "4 dtk · Perpanjang (maks 16 dtk)"],
            ["99 Koin", "Valve 3 (Ember Meja 1)", "Pin 18", "1 dtk · Abaikan saat aktif"],
            ["100 Koin", "Valve 2 (Ember Meja 2)", "Pin 17", "1 dtk · Abaikan saat aktif"],
            ["149 Koin", "Sprayer / Efek Hujan", "Pin 27", "10 dtk · Perpanjang (maks 30 dtk)"],
            ["199 Koin", "Valve 1 (Meja 1 + Ember)", "Pin 16", "1 dtk · Abaikan saat aktif"],
            ["200 Koin (KOMBO)", "Valve 2 + Valve 3 Serentak", "Pin 17 & 18", "Mengikuti durasi tiap valve"],
            ["1000+ Koin (MEGA KOMBO)", "SEMUA 11 PERANGKAT", "Semua Pin", "Seluruh rig aktif bersamaan!"],
        ],
        [1.55, 1.95, 0.95, 2.05],
    )

    add_section_heading(doc, "6.2 Template Starter & Fitur Ekspor / Impor Profil")
    add_bullet(
        doc,
        "Template Starter (Pemula): ",
        "Berisi 2 perangkat contoh (Lampu Sirine untuk Gift dan Kipas/Strobo untuk kelipatan 10 Like) "
        "untuk uji coba cepat rig sederhana.",
    )
    add_bullet(
        doc,
        "Ekspor Profil (Simpan Cadangan): ",
        "Menyimpan seluruh daftar perangkat, aturan pemicu, dan mode Gift Streak menjadi satu file "
        "profil cadangan. Sangat berguna bila studio memiliki beberapa tema acara berbeda (mis. Tema "
        "Horor, Tema Komedi, Tema Tantangan).",
    )
    add_bullet(
        doc,
        "Impor Profil: ",
        "Memuat kembali file profil cadangan dalam hitungan detik. Aplikasi otomatis memeriksa "
        "keamanan pin dan kelengkapan aturan sebelum menerapkannya.",
    )

    # =====================================================================
    # BAB 7: PENGATURAN WIFI PERANGKAT & MONITOR PERANGKAT
    # =====================================================================
    add_chapter_heading(doc, "7", "Pengaturan Wi-Fi & Monitor Perangkat")
    add_body(
        doc,
        "Halaman Perangkat & Wi-Fi digunakan untuk mengelola koneksi kabel USB, mengubah jaringan "
        "Wi-Fi pada kotak kontrol (jika ingin memakai mode Wi-Fi atau Hybrid), memantau kondisi "
        "kesehatan perangkat, serta merestart alat secara aman.",
    )

    add_section_heading(doc, "7.1 Memindai & Menghubungkan Perangkat USB")
    add_step(
        doc,
        1,
        "Buka Pemindai Board USB: ",
        "Klik tombol Scan Board. Jendela pemindai otomatis mendeteksi perangkat yang baru "
        "dicolokkan atau dicabut setiap 1,2 detik dan menempatkan kotak kontrol studio di urutan paling atas.",
    )
    add_step(
        doc,
        2,
        "Pilih & Hubungkan: ",
        "Klik Pilih & Hubungkan langsung dari daftar pemindai, atau pilih perangkat pada menu Port USB "
        "dengan kecepatan standar (115200) lalu klik Hubungkan USB.",
    )
    add_step(
        doc,
        3,
        "Deteksi Pencabutan Otomatis: ",
        "Jika kabel USB tercabut mendadak, aplikasi mendeteksi pemutusan secara instan dalam "
        "setengah detik dan menampilkan pemberitahuan agar operator segera menyambungkan kembali.",
    )

    add_section_heading(doc, "7.2 Mengubah Jaringan Wi-Fi pada Kotak Kontrol")
    add_step(
        doc,
        1,
        "Pindai Jaringan Sekitar: ",
        "Pastikan kotak kontrol terhubung via USB, lalu klik tombol Scan Wi-Fi. Pilih nama jaringan "
        "Wi-Fi studio (2.4 GHz) dari daftar yang muncul beserta indikator kekuatan sinyalnya.",
    )
    add_step(
        doc,
        2,
        "Masukkan Kata Sandi & Terapkan: ",
        "Isi kata sandi Wi-Fi (minimal 8 karakter untuk jaringan berpassword, atau kosongkan untuk "
        "jaringan terbuka), gunakan tombol Lihat bila perlu memeriksa ejaan, lalu klik Simpan Wi-Fi.",
    )
    add_step(
        doc,
        3,
        "Perlindungan Gagal Sambung Otomatis: ",
        "Kotak kontrol akan menguji jaringan Wi-Fi baru terlebih dahulu sebelum menyimpannya. "
        "Jika kata sandi salah atau router tidak terjangkau, alat otomatis kembali ke jaringan "
        "Wi-Fi sebelumnya sehingga tidak kehilangan pengaturan.",
    )
    add_callout(
        doc,
        "Catatan Penting Mengenai Jaringan Wi-Fi",
        "Kotak kontrol studio hanya mendukung jaringan Wi-Fi frekuensi 2.4 GHz (bukan 5 GHz). "
        "Jika menggunakan mode Kabel USB Langsung, Anda tidak wajib mengatur Wi-Fi sama sekali.",
        kind="note",
    )

    # =====================================================================
    # BAB 8: PENGATURAN APLIKASI, PEMBARUAN MANDIRI & LISENSI
    # =====================================================================
    add_chapter_heading(doc, "8", "Pengaturan Aplikasi & Pembaruan Mandiri")

    add_section_heading(doc, "8.1 Langkah Kerja G — Pengaturan Protokol, Tema Hybrid & Pembaruan Mandiri")
    add_step_with_screenshot(
        doc,
        1,
        "Atur Parameter Koneksi, Mode Tampilan & Cek Pembaruan Konektor: ",
        "Buka menu Pengaturan di sidebar kiri. Kolom kiri mengatur parameter perangkat, pilihan "
        "Tampilan Aplikasi (Mode Terang / Gelap), dan 3 sakelar otomasi; kolom kanan atas "
        "mengelola Pembaruan Konektor TikTok LIVE 1-klik; kolom kanan bawah memuat informasi "
        "edisi klien Trinity Rise Agency dan tombol Verifikasi Tanda Tangan Digital.",
        "11_settings_page.png",
        "Gambar 8.1 — Halaman Pengaturan: Parameter Perangkat, Hybrid Mode, Updater Mandiri & Lisensi.",
        width_in=3.65,
    )
    add_bullet(
        doc,
        "Mode Koneksi Bawaan: ",
        "Pilih apakah aplikasi bekerja dalam mode Kabel USB Langsung (Direkomendasikan), Wi-Fi "
        "Nirkabel, atau Hybrid Otomatis.",
    )
    add_bullet(
        doc,
        "Sambung Ulang Otomatis: ",
        "Jika diaktifkan, aplikasi secara otomatis mencoba menyambungkan kembali kotak kontrol "
        "apabila koneksi sempat terputus.",
    )
    add_bullet(
        doc,
        "Deteksi LIVE Saat Aplikasi Dibuka: ",
        "Secara otomatis memeriksa daftar akun streamer agensi begitu aplikasi dijalankan.",
    )
    add_bullet(
        doc,
        "Cek Pembaruan Konektor Otomatis: ",
        "Memberi notifikasi ringan apabila tersedia pembaruan kompatibilitas layanan TikTok LIVE.",
    )

    add_section_heading(doc, "8.2 Memperbarui Konektor TikTok LIVE Secara Mandiri (1-Klik)")
    add_body(
        doc,
        "Layanan TikTok LIVE sesekali melakukan penyesuaian sistem di sisi platform mereka. "
        "Trinity Live Studio dilengkapi fitur Pembaruan Konektor Mandiri sehingga operator dapat "
        "memperbarui komponen koneksi secara langsung tanpa perlu menunggu pemasangan ulang aplikasi:",
    )
    add_step(
        doc,
        1,
        "Periksa Pembaruan: ",
        "Buka halaman Pengaturan lalu klik tombol Cek Pembaruan pada panel Pembaruan Konektor TikTok LIVE.",
    )
    add_step(
        doc,
        2,
        "Jalankan Pembaruan 1-Klik & Uji Otomatis: ",
        "Jika versi terbaru tersedia, klik Perbarui Konektor Sekarang. Aplikasi akan mengunduh paket, "
        "memeriksa keaslian digitalnya, serta menjalankan uji kelayakan otomatis sebelum diterapkan. "
        "Apabila unduhan tidak lengkap atau gagal uji, aplikasi otomatis mempertahankan versi lama "
        "sehingga jadwal siaran tetap aman.",
    )
    add_step(
        doc,
        3,
        "Pulihkan Versi Sebelumnya atau Bawaan (Jika Diperlukan): ",
        "Tersedia dua opsi pemulihan cepat: Pulihkan Versi Sebelumnya untuk kembali tepat ke "
        "versi sebelum pembaruan terakhir, atau Reset Bawaan untuk memulihkan ke pengaturan awal aplikasi.",
    )

    add_section_heading(doc, "8.3 Memeriksa Keaslian Aplikasi & Hak Cipta", page_break=True)
    add_step_with_screenshot(
        doc,
        2,
        "Buka Verifikasi Tanda Tangan Digital & Keaslian Aplikasi: ",
        "Klik tombol emas Verifikasi Tanda Tangan Digital di halaman Pengaturan (atau klik kredit "
        "halus di sudut kiri bawah sidebar) untuk memeriksa segel keaslian berkas, identitas "
        "lisensi Trinity Rise Agency, dan salin sidik jari verifikasi resmi.",
        "12_signature_dialog.png",
        "Gambar 8.2 — Popup Keaslian & Tanda Tangan Digital Aplikasi (Status Terverifikasi Resmi).",
        width_in=5.75,
    )
    add_styled_table(
        doc,
        ["Indikator Status", "Arti Pemeriksaan", "Tindakan Operator"],
        [
            [
                "Terverifikasi Asli",
                "Aplikasi utuh, tidak berubah, dan sesuai dengan segel resmi QHIRAN Studio.",
                "Aman digunakan untuk operasional siaran harian.",
            ],
            [
                "Terverifikasi Lokal",
                "Berkas aplikasi 100% utuh dan bertanda tangan pembuat resmi untuk edisi studio pribadi.",
                "Normal untuk aplikasi edisi khusus agensi; aman digunakan.",
            ],
            [
                "Peringatan Modifikasi",
                "Terdeteksi kerusakan berkas atau perubahan tidak sah setelah aplikasi dirilis.",
                "Hentikan pemakaian dan pasang ulang file instalasi resmi dari QHIRAN Studio.",
            ],
        ],
        [1.55, 2.55, 2.4],
        add_spacer=False,
    )

    # =====================================================================
    # BAB 9: TROUBLESHOOTING & CHECKLIST PRA-SIARAN
    # =====================================================================
    add_chapter_heading(doc, "9", "Mengatasi Masalah & Checklist Pra-Siaran")

    add_section_heading(doc, "9.1 Tabel Solusi Cepat Masalah Umum")
    add_styled_table(
        doc,
        ["Gejala / Masalah", "Kemungkinan Penyebab", "Langkah Perbaikan Cepat"],
        [
            [
                "Kotak kontrol tidak muncul di Scan USB Board",
                "Kabel hanya mendukung pengisian daya (tanpa jalur data) atau driver USB belum terpasang.",
                "Ganti dengan kabel USB data yang baik, pindahkan ke port USB lain di PC, lalu klik Segarkan.",
            ],
            [
                "Koneksi Wi-Fi sering putus-sambung saat kombo menyala",
                "Gangguan sinyal Wi-Fi atau lonjakan beban listrik saat banyak valve aktif bersamaan.",
                "Alihkan ke mode Kabel USB Langsung (Direkomendasikan) dan pastikan adaptor daya 12V untuk relay/valve terpisah dari USB PC.",
            ],
            [
                "Relay menyala terus / bekerja terbalik",
                "Pengaturan logika Active-LOW vs Active-HIGH tidak sesuai dengan tipe modul relay.",
                "Buka pengaturan perangkat tersebut di halaman Aktuator, ubah pilihan Active-LOW/HIGH, lalu klik Simpan & Kirim.",
            ],
            [
                "Gift masuk di layar tetapi alat tidak menyala",
                "Filter Event Gift belum dicentang, aturan koin tidak cocok, atau perangkat sedang nonaktif.",
                "Pastikan kotak centang Gift aktif di Live Monitor, uji nilai koin di tombol Simulasi, dan pastikan Simpan & Kirim sudah ditekan.",
            ],
            [
                "Satu gift menyala berulang kali saat streak",
                "Mode Gift Streak berada pada Respons Instan Per Unit atau penonton mengirim terpisah.",
                "Ubah Mode Gift Streak ke Total Koin Akhir Streak di menu Profil / Template.",
            ],
            [
                "Akun dinyatakan Offline padahal sudah LIVE",
                "Ejaan username keliru, akun baru saja mulai LIVE (< 10 detik), atau koneksi internet PC terganggu.",
                "Periksa kembali ejaan username/tautan, tunggu 10–15 detik setelah host menekan Go LIVE, lalu klik Cek LIVE lagi.",
            ],
            [
                "Koneksi TikTok LIVE tiba-tiba gagal terhubung",
                "Ada perubahan sistem dari pihak TikTok atau batas permintaan sementara tercapai.",
                "Buka Pengaturan → klik Cek Pembaruan Konektor. Jika diminta menunggu sesaat, jeda 30–60 detik lalu coba Mulai kembali.",
            ],
            [
                "Perangkat fisik macet menyala di panggung",
                "Gangguan mekanis pada relay atau antrean pemicu masih tersisa.",
                "Segera tekan tombol merah STOP SEMUA di layar. Jika tetap menyala secara mekanis, matikan sakelar daya adaptor 12V.",
            ],
        ],
        [1.7, 2.1, 2.7],
    )

    add_section_heading(doc, "9.2 Checklist 60 Detik Sebelum Go-LIVE", page_break=True)
    add_body(
        doc,
        "Lakukan 6 pemeriksaan cepat berikut sebelum host memulai siaran agar seluruh rangkaian "
        "acara berjalan lancar tanpa kendala:",
    )
    add_step(doc, 1, "Cek Daya & Kabel: ", "Adaptor 12V rig aktif dan kabel USB data terpasang kencang.")
    add_step(doc, 2, "Cek Status Hijau: ", "Indikator koneksi perangkat di bagian atas aplikasi berwarna hijau (USB Langsung atau Wi-Fi).")
    add_step(doc, 3, "Uji 1 Perangkat & Kombo: ", "Jalankan 1 kali Test Nyala atau uji Simulator Fisik untuk memastikan seluruh valve dan relay merespons normal.")
    add_step(doc, 4, "Cek Mode Gift Streak & Filter: ", "Pastikan Mode Gift Streak sesuai skenario acara dan kotak centang Filter Event yang diinginkan sudah aktif.")
    add_step(doc, 5, "Pastikan Akun Talent Tepat: ", "Pilih akun streamer target dari daftar lalu tekan Mulai sesaat setelah host resmi LIVE.")
    add_step(doc, 6, "Siapkan Tombol Stop Darurat: ", "Pastikan operator mengetahui posisi tombol merah STOP SEMUA untuk antisipasi darurat di panggung.")

    # Kartu penutup profesional
    sp_end = doc.add_paragraph()
    sp_end.paragraph_format.space_before = Pt(18)
    sp_end.paragraph_format.space_after = Pt(4)

    close_tbl = doc.add_table(rows=1, cols=1)
    close_tbl.alignment = WD_TABLE_ALIGNMENT.CENTER
    close_tbl.autofit = False
    cc = close_tbl.cell(0, 0)
    cc.width = Inches(6.5)
    set_cell_shading(cc, HEX_OBSIDIAN)
    set_cell_margins(cc, top=140, bottom=140, left=180, right=180)
    set_cell_borders(cc, top=("single", 18, HEX_CYAN))
    cp1 = cc.paragraphs[0]
    cp1.alignment = WD_ALIGN_PARAGRAPH.CENTER
    cp1.paragraph_format.space_after = Pt(4)
    cr1 = cp1.add_run("TRINITY LIVE STUDIO  ·  EDISI TRINITY RISE AGENCY")
    cr1.font.name = FONT_PRIMARY
    cr1.font.size = Pt(10)
    cr1.font.bold = True
    cr1.font.color.rgb = RGB_WHITE

    cp2 = cc.add_paragraph()
    cp2.alignment = WD_ALIGN_PARAGRAPH.CENTER
    cp2.paragraph_format.space_after = Pt(0)
    cr2 = cp2.add_run(
        "Simpan panduan ini di komputer operator studio sebagai referensi harian.\n"
        "Powered by QHIRAN Studio  ·  Hak Cipta Perangkat Lunak © 2026 QHIRAN Studio"
    )
    cr2.font.name = FONT_PRIMARY
    cr2.font.size = Pt(8.8)
    cr2.font.color.rgb = RGBColor(0xCB, 0xD5, 0xE1)

    OUTPUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    doc.save(str(OUTPUT_PATH))
    print(f"GENERATED_OK: {OUTPUT_PATH}")

    # Sinkronkan juga ke folder bundel dist/ agar paket distribusi langsung mutakhir
    if DIST_OUTPUT_PATH.parent.exists():
        import shutil
        shutil.copyfile(str(OUTPUT_PATH), str(DIST_OUTPUT_PATH))
        print(f"SYNCED_DIST_OK: {DIST_OUTPUT_PATH}")

    # Audit sterilisasi otomatis (CLEAN_ZERO_LEAKS) — pastikan nol istilah kode/sensitif bocor
    forbidden_terms = [
        "egui", "eframe", "pyinstaller", "tokio", "cargo", "rustc", "customtkinter",
        "c:\\users\\yoga", ".pfx", "private_key", "unwrap(", "serde",
    ]
    all_text = []
    for p in doc.paragraphs:
        all_text.append(p.text)
    for t in doc.tables:
        for row in t.rows:
            for cell in row.cells:
                all_text.append(cell.text)
    blob = "\n".join(all_text).lower()
    leaks = [term for term in forbidden_terms if term in blob]
    if leaks:
        raise RuntimeError(f"SENSITIVE_AUDIT_FAILED: ditemukan istilah sensitif: {leaks}")
    print("SENSITIVE_AUDIT: CLEAN_ZERO_LEAKS")


if __name__ == "__main__":
    build_document()
