# scribus.inside.py — joué DANS l'interpréteur de Scribus, à la suite de `media.page.py`.
# Pourquoi : le script d'un modèle y est du Python ordinaire, mais Scribus détourne `print` vers une console qui n'existe
# pas sans fenêtre, avale `sys.exit` et sort à 0 après une exception, et il n'échoue ni pour une image absente ni
# pour un texte qui déborde de son cadre. Cette enveloppe rend au script une vraie sortie, lui donne les deux
# exports contrôlés et sort avec un code qui dit ce qui s'est passé.
import os
import traceback

# Taille d'une page exportée en PNG, en pixels de large.
WIDTH_FIRST, WIDTH_SMALLEST, WIDTH_LARGEST = 1240, 100, 4096
# La qualité d'un PNG de Qt est son contraste inverse : 100 n'est pas compressé (8,7 Mo pour une page de 1240 pixels).
PNG_QUALITY = 50
MOST_NAMES = 10
# Ce que vaut une unité de document en pouces, par le numéro de `scribus.getUnit()` (points, millimètres, pouces, picas,
# centimètres, ciceros) : `ImageExport` donne `largeur en pouces * dpi` pixels.
INCHES = {0: 1 / 72, 1: 1 / 25.4, 2: 1, 3: 1 / 6, 4: 1 / 2.54, 5: 4.5128 / 25.4}


def objects_of(scribus):
    """Les objets de toutes les pages, avec le nom, le type et la page : l'état du document que les contrôles lisent."""
    found = []
    for page in range(1, scribus.pageCount() + 1):
        scribus.gotoPage(page)
        found += [(item[0], item[1], page) for item in scribus.getPageItems()]
    return found


def guard_new_document(scribus):
    """`newDocument` lit la taille dans l'unité du document : `PAPER_A4` (595, 842) en millimètres donne une page de
    595 mm, que le PDF écrit sans rien dire. La constante passée telle quelle (la même, pas un nombre égal) est refusée."""
    original = scribus.newDocument
    in_millimetres = {id(getattr(scribus, name)) for name in dir(scribus) if name.startswith("PAPER_") and name.endswith("_MM")}
    in_points = {id(getattr(scribus, name)): name for name in dir(scribus)
                 if name.startswith("PAPER_") and not name.endswith("_MM") and id(getattr(scribus, name)) not in in_millimetres}

    def new_document(*arguments, **keywords):
        size = arguments[0] if arguments else keywords.get("size")
        unit = arguments[4] if len(arguments) > 4 else keywords.get("unit")
        if id(size) in in_points and unit != scribus.UNIT_POINTS:
            raise ValueError("%s is a size in points: with another unit than scribus.UNIT_POINTS use %s_MM or write "
                             "the size, for example (210, 297)" % (in_points[id(size)], in_points[id(size)]))
        return original(*arguments, **keywords)

    new_document.__doc__ = original.__doc__
    scribus.newDocument = new_document


def check_document(scribus, allow_overflow):
    """Ce que Scribus exporte sans rien dire : un document vide, une image qui ne s'est pas chargée, un texte qui
    ne tient pas dans ses cadres."""
    items = objects_of(scribus)
    if not items:
        raise RenderError("the document holds no object: create a frame (scribus.createText, createImage...) first")
    missing, cut = [], []
    for name, kind, _page in items:
        if kind == scribus.ITEMTYPE_IMAGEFRAME:
            file = scribus.getImageFile(name)
            if file and scribus.getImageColorSpace(name) < 0:
                missing.append("%s (%s)" % (name, file))
        elif kind == scribus.ITEMTYPE_TEXTFRAME and not allow_overflow and scribus.textOverflows(name, False):
            cut.append(name)
    if missing:
        raise RenderError(
            "no picture was loaded in %s: the file is absent, is not a picture Scribus reads (PNG, JPEG, TIFF, PDF; "
            "not SVG), or loadImage was called before the frame existed" % ", ".join(missing[:MOST_NAMES]))
    if cut:
        raise RenderError(
            "the text of %s does not fit in its frame and the rest is not shown: enlarge the frame, shorten the text, "
            "link a frame with scribus.linkTextFrames, or pass allow_overflow=True" % ", ".join(cut[:MOST_NAMES]))
    return items


def fonts_used(scribus, items):
    names = set()
    for name, kind, _page in items:
        if kind == scribus.ITEMTYPE_TEXTFRAME and scribus.getTextLength(name):
            names.add(scribus.getFont(name))
    return sorted(names)


def written(path, kind, name):
    """Le fichier que Scribus vient d'écrire est là, entier, du bon format ; sinon il est retiré avant de le dire."""
    problem = None
    if not os.path.isfile(path) or os.path.getsize(path) == 0:
        problem = "Scribus wrote no %s to %s" % (kind, name)
    else:
        with open(path, "rb") as handle:
            head = handle.read(8)
            handle.seek(max(0, os.path.getsize(path) - 1024))
            end = handle.read()
        if kind == "pdf" and (not head.startswith(b"%PDF-") or b"%%EOF" not in end):
            problem = "%s is not a complete PDF file" % name
        if kind == "png" and head != b"\x89PNG\r\n\x1a\n":
            problem = "%s is not a PNG image" % name
    if problem:
        remove_if_there(path)
        raise RenderError(problem)


def finish(scribus, temporary, path, kind, items, extra):
    written(temporary, kind, path)
    noted = dict(extra, kind=kind, pages=scribus.pageCount(), objects=len(items), fonts=fonts_used(scribus, items))
    publish(temporary, path, noted)
    return dict(noted, path=path, size_bytes=os.path.getsize(path))


def export_pdf(output="scribus.pdf", *, allow_overflow=False):
    """Writes the document to a PDF file, a relative name being taken in the exchange directory, after checking
    that it holds an object, that every picture is loaded and that no text is cut. Returns `path`, `pages`,
    `size_bytes`, `objects` and `fonts` (those of the text frames)."""
    import scribus

    if not scribus.haveDoc():
        raise RenderError("no document is open: call scribus.newDocument first")
    path = output_path(output)
    if os.path.splitext(path)[1].lower() != ".pdf":
        raise ValueError("a PDF file is named .pdf, not %r" % os.path.basename(path))
    items = check_document(scribus, allow_overflow)
    temporary = hidden_path(path)
    remove_if_there(temporary)
    pdf = scribus.PDFfile()
    pdf.file = temporary
    try:
        pdf.save()
    except Exception as error:
        raise RenderError("Scribus could not write the PDF file %s: %s" % (path, error)) from None
    return finish(scribus, temporary, path, "pdf", items, {})


def export_png(output="scribus.png", width=WIDTH_FIRST, page=1, *, allow_overflow=False):
    """Writes one page of the document to a PNG image `width` pixels wide (100 to 4096, the height follows the
    page), a relative name being taken in the exchange directory, after the same checks as `export_pdf`. Returns
    `path`, `page`, `width`, `height`, `size_bytes`, `pages`, `objects` and `fonts`."""
    import scribus

    if not scribus.haveDoc():
        raise RenderError("no document is open: call scribus.newDocument first")
    path = output_path(output)
    if os.path.splitext(path)[1].lower() != ".png":
        raise ValueError("an image is a .png, not %r" % os.path.basename(path))
    if isinstance(width, bool) or not isinstance(width, int) or not WIDTH_SMALLEST <= width <= WIDTH_LARGEST:
        raise ValueError("width is an integer of pixels from %d to %d, not %r" % (WIDTH_SMALLEST, WIDTH_LARGEST, width))
    if isinstance(page, bool) or not isinstance(page, int) or not 1 <= page <= scribus.pageCount():
        raise ValueError("page is an integer from 1 to %d, not %r" % (scribus.pageCount(), page))
    items = check_document(scribus, allow_overflow)
    scribus.gotoPage(page)
    inches = scribus.getPageNSize(page)[0] * INCHES[scribus.getUnit()]
    temporary = hidden_path(path)
    remove_if_there(temporary)
    image = scribus.ImageExport()
    image.type = "PNG"
    image.name = temporary
    # `dpi` est un entier : à 100 % il ne fixe la largeur qu'à 8 pixels près, à 1 % il la fixe à un dixième de pixel.
    image.scale = 1
    image.quality = PNG_QUALITY
    image.dpi = max(1, round(width / inches * 100))
    try:
        image.save()
    except Exception as error:
        raise RenderError("Scribus could not write the image %s: %s" % (path, error)) from None
    written(temporary, "png", path)
    with open(temporary, "rb") as handle:
        head = handle.read(24)
    size = {"width": int.from_bytes(head[16:20], "big"), "height": int.from_bytes(head[20:24], "big")}
    return finish(scribus, temporary, path, "png", items, dict(size, page=page))


def play(script, out, err):
    """Joue le script du modèle sous le nom `script.py` avec ses noms prêts, écrit sa sortie et ses erreurs
    dans deux fichiers, et sort avec 0 (rien à dire), 1 (le script a échoué) ; jamais par le chemin de Scribus."""
    import sys

    code = 0
    out_file, err_file = open(out, "w", encoding="utf-8", buffering=1), open(err, "w", encoding="utf-8", buffering=1)
    sys.stdout, sys.stderr = out_file, err_file
    try:
        with open(script, encoding="utf-8") as handle:
            source = handle.read()
        sys.argv = ["script.py"]
        import scribus

        guard_new_document(scribus)
        names = {"__name__": "__main__", "__file__": "script.py", "shared": shared, "export_pdf": export_pdf,
                 "export_png": export_png, "RenderError": RenderError}
        exec(compile(source, "script.py", "exec"), names)
    except SystemExit as stop:
        if stop.code not in (None, 0):
            err_file.write("the script called exit(%r)\n" % (stop.code,))
            code = 1
    except BaseException as error:
        # Les lignes de cette enveloppe ne disent rien au modèle : la trace commence à son script.
        frames = traceback.extract_tb(error.__traceback__)
        own = [frame for frame in frames if frame.filename == "script.py"]
        if isinstance(error, SyntaxError):
            own = []
        err_file.write("Traceback (most recent call last):\n")
        err_file.write("".join(traceback.format_list(own)))
        err_file.write("".join(traceback.format_exception_only(type(error), error)))
        code = 1
    out_file.flush()
    err_file.flush()
    os._exit(code)
