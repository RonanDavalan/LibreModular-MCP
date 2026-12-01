# Ce que la lecture d'un formulaire et le script du modèle partagent : le repère d'une page et le
# calque posé sur elle. Le Hub met ce texte devant les limites : il ne fait que définir, et chaque
# import attend l'appel, quand le répertoire courant ne fournit plus aucun module.
#
# Le repère d'une page est celui d'un lecteur de PDF : des points, l'origine en haut à gauche de la
# page affichée (recadrée et tournée), y vers le bas.


class Refused(Exception):
    def __init__(self, kind, message):
        super().__init__(message)
        self.kind = kind


def resolved(value):
    return value.get_object() if hasattr(value, "get_object") else value


def opened(path):
    import os

    try:
        from pypdf import PdfReader
    except ImportError:
        raise Refused("MissingLibrary", "pypdf is not installed: it comes with the package python3-pypdf")
    if os.path.getsize(path) == 0:
        raise Refused("EmptyDocument", "the working document is empty: a script copies the form into LMM_DOCUMENT")
    reader = PdfReader(path)
    if reader.is_encrypted and not reader.decrypt(""):
        raise Refused("PasswordProtected", "the document asks for a password to be opened")
    return reader


def acroform(reader):
    """Le dictionnaire du formulaire, ou rien ; un formulaire XFA est refusé."""
    form = resolved(reader.trailer["/Root"].get("/AcroForm"))
    if form and "/XFA" in form:
        raise Refused(
            "XfaForm",
            "this is an XFA form: its fields and its appearance are defined by an XML layer that pypdf does not "
            "fill and the page images do not show; ask the operator for an AcroForm version",
        )
    return form


def corners(box):
    left, bottom, right, top = (float(value) for value in (box.left, box.bottom, box.right, box.top))
    return min(left, right), min(bottom, top), max(left, right), max(bottom, top)


def frame(page):
    """La page entière (MediaBox), sa partie affichée (CropBox) et sa rotation."""
    media = corners(page.mediabox)
    crop = corners(page.cropbox)
    shown = (max(media[0], crop[0]), max(media[1], crop[1]), min(media[2], crop[2]), min(media[3], crop[3]))
    if shown[0] >= shown[2] or shown[1] >= shown[3]:
        shown = media
    turn = page.rotation % 360
    return media, shown, turn if turn in (90, 180, 270) else 0


def size_of(page):
    _, (left, bottom, right, top), turn = frame(page)
    width, height = right - left, top - bottom
    return (height, width) if turn in (90, 270) else (width, height)


def turned(x, y, box, turn):
    """Un point de la page, vu dans la boîte `box` après la rotation, origine en haut à gauche."""
    left, bottom, right, top = box
    if turn == 90:
        return y - bottom, x - left
    if turn == 180:
        return right - x, y - bottom
    if turn == 270:
        return top - y, right - x
    return x - left, top - y


def shown_origin(page):
    """La position de la partie affichée dans la page entière tournée, d'où compte `pdftotext -bbox`."""
    media, (left, bottom, right, top), turn = frame(page)
    first, second = turned(left, bottom, media, turn), turned(right, top, media, turn)
    return min(first[0], second[0]), min(first[1], second[1])


def placement(page):
    """La matrice qui porte un calque dessiné à la taille affichée sur la page."""
    _, (left, bottom, right, top), turn = frame(page)
    return {
        0: (1, 0, 0, 1, left, bottom),
        90: (0, 1, -1, 0, right, bottom),
        180: (-1, 0, 0, -1, right, top),
        270: (0, -1, 1, 0, left, top),
    }[turn]


def writer_of(reader):
    """Une copie modifiable du document."""
    from pypdf import PdfWriter

    try:
        return PdfWriter(clone_from=reader)
    except TypeError:
        # pypdf 3, celui de Debian 12 : sa copie par clone rend des pages sans leurs méthodes.
        writer = PdfWriter()
        writer.append(reader)
        return writer


def stamped(writer, drawings):
    """Pose sur les pages de `writer` ce que `drawings` dessine : numéro de page vers des fonctions
    `(canvas, largeur, hauteur)`, dans le repère de reportlab, origine en bas à gauche."""
    import io

    from pypdf import PdfReader, Transformation
    from reportlab.pdfgen import canvas

    numbers = sorted(drawings)
    if not numbers:
        return
    buffer = io.BytesIO()
    sheet = canvas.Canvas(buffer)
    for number in numbers:
        width, height = size_of(writer.pages[number - 1])
        sheet.setPageSize((width, height))
        for draw in drawings[number]:
            sheet.saveState()
            draw(sheet, width, height)
            sheet.restoreState()
        sheet.showPage()
    sheet.save()
    buffer.seek(0)
    for number, layer in zip(numbers, PdfReader(buffer).pages):
        page = writer.pages[number - 1]
        page.merge_transformed_page(layer, Transformation(ctm=placement(page)), over=True)


# La police de remplacement, pour les caractères que Helvetica n'a pas : Debian, Fedora, openSUSE, Arch.
UNICODE_FONTS = (
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
)
# En dessous, un texte réduit pour tenir dans sa largeur ne se lit plus.
SMALLEST_SIZE = 5.0


def font_for(text):
    """Helvetica pour le jeu d'Europe de l'Ouest, sinon DejaVu Sans, qui doit avoir chaque caractère."""
    import os

    if any(ord(character) < 32 or 127 <= ord(character) < 160 for character in text):
        raise ValueError("the text holds a control character (a tab, for example)")
    try:
        text.encode("cp1252")
        return "Helvetica"
    except UnicodeEncodeError:
        pass
    from reportlab.pdfbase import pdfmetrics
    from reportlab.pdfbase.ttfonts import TTFont

    if "LmmUnicode" not in pdfmetrics.getRegisteredFontNames():
        path = next((path for path in UNICODE_FONTS if os.path.isfile(path)), None)
        if path is None:
            raise ValueError("this text needs the DejaVu Sans font, which is not installed (fonts-dejavu-core)")
        pdfmetrics.registerFont(TTFont("LmmUnicode", path))
    glyphs = pdfmetrics.getFont("LmmUnicode").face.charToGlyph
    missing = sorted({character for character in text if ord(character) not in glyphs})
    if missing:
        raise ValueError("no available font draws these characters: %s" % " ".join(missing))
    return "LmmUnicode"


class Overlay:
    """Text and ticks laid over the pages of a PDF, which stay what they were.

    Coordinates are those of `get_state`: points, origin at the top left of the displayed page, y
    downward. Nothing is written before `save()`.
    """

    sheets = []

    def __init__(self, path=None):
        import os

        self.path = path or os.environ["LMM_DOCUMENT"]
        try:
            reader = opened(self.path)
            acroform(reader)
            import reportlab  # noqa: F401
        except Refused as error:
            raise ValueError("%s: %s" % (error.kind, error)) from None
        except ImportError:
            raise ValueError(
                "MissingLibrary: reportlab is not installed: it comes with the package python3-reportlab"
            ) from None
        self._sizes = [size_of(page) for page in reader.pages]
        self._pending = {}
        Overlay.sheets.append(self)

    def size(self, page):
        """The width and height of a page, in points, as it is displayed."""
        if isinstance(page, bool) or not isinstance(page, int) or not 1 <= page <= len(self._sizes):
            raise ValueError("page %r: the document has pages 1 to %d" % (page, len(self._sizes)))
        return self._sizes[page - 1]

    def text(self, page, x, y, text, size=11, max_width=None, align="left"):
        """Writes `text` at `x`, its baseline at `y`. A line break starts a line 1.2 sizes lower.
        `align` says what `x` is for each line: `left` its start, `center` its middle, `right` its end.

        With `max_width`, the size shrinks until the longest line fits. Returns the size used and the
        width of the longest line.
        """
        from reportlab.pdfbase import pdfmetrics

        width, height = self.size(page)
        if not isinstance(text, str) or not text.strip():
            raise ValueError("the text to write is empty or is not a string")
        shift = {"left": 0.0, "center": 0.5, "right": 1.0}.get(align)
        if shift is None:
            raise ValueError("align is left, center or right, not %r" % (align,))
        lines = text.splitlines()
        font = font_for("".join(lines))
        longest = max(pdfmetrics.stringWidth(line, font, size) for line in lines)
        if max_width is not None and longest > max_width:
            fitted = int(size * max_width / longest * 10) / 10
            if fitted < SMALLEST_SIZE:
                raise ValueError(
                    "%r does not fit in %s points, even at size %s: shorten it or write it on two lines"
                    % (text, max_width, SMALLEST_SIZE)
                )
            longest, size = longest * fitted / size, fitted
        last = y + 1.2 * size * (len(lines) - 1)
        if x - shift * longest < -0.01 or x + (1 - shift) * longest > width + 0.01 or y - 0.7 * size < 0 or last > height:
            raise ValueError(
                "%r at x=%s, y=%s, size %s leaves page %d, which is %.1f by %.1f points"
                % (text, x, y, size, page, width, height)
            )

        def draw(sheet, width, height):
            sheet.setFont(font, size)
            for index, line in enumerate(lines):
                start = x - shift * pdfmetrics.stringWidth(line, font, size)
                sheet.drawString(start, height - y - 1.2 * size * index, line)

        self._pending.setdefault(page, []).append(draw)
        return {"size": size, "width": round(longest, 1)}

    def tick(self, page, box):
        """Draws a cross inside the box `(x0, y0, x1, y1)`: its top left and bottom right corners."""
        width, height = self.size(page)
        x0, y0, x1, y1 = box
        if not (0 <= x0 < x1 <= width and 0 <= y0 < y1 <= height):
            raise ValueError(
                "box %r: expected (x0, y0, x1, y1) with x0 < x1 and y0 < y1 inside page %d, %.1f by %.1f points"
                % (tuple(box), page, width, height)
            )

        def draw(sheet, width, height):
            across, down = 0.18 * (x1 - x0), 0.18 * (y1 - y0)
            left, right = x0 + across, x1 - across
            top, bottom = height - y0 - down, height - y1 + down
            sheet.setLineWidth(max(0.8, min(x1 - x0, y1 - y0) / 10))
            sheet.setLineCap(1)
            sheet.line(left, bottom, right, top)
            sheet.line(left, top, right, bottom)

        self._pending.setdefault(page, []).append(draw)

    def save(self):
        """Merges what was prepared into the document."""
        import os
        import tempfile

        if not self._pending:
            raise ValueError("nothing to write: call text() or tick() before save()")
        writer = writer_of(opened(self.path))
        stamped(writer, self._pending)
        folder = os.path.dirname(os.path.abspath(self.path))
        handle, temporary = tempfile.mkstemp(prefix=".overlay-", suffix=".pdf", dir=folder)
        try:
            with os.fdopen(handle, "wb") as out:
                writer.write(out)
            os.replace(temporary, self.path)
        finally:
            if os.path.exists(temporary):
                os.unlink(temporary)
        self._pending = {}


def provided_names():
    """Les noms que le script du moteur reçoit."""
    return {"Overlay": Overlay}


def script_ended():
    """Après un script qui a fini sans erreur : ce qu'il a préparé et jamais enregistré se dit."""
    import sys

    for sheet in Overlay.sheets:
        if sheet._pending:
            sys.stderr.write("Overlay: save() was not called, nothing was written on %s\n" % sheet.path)
