"""DECISIONS, "Sizes, colours and spacing come only from shared tokens": the counts test_architecture's guard reads.
corners() and tints() count the raw corner sizes and colour mixes a file writes; row_states() names the rules that set a
list row's hover, picked, lit or opened look, which only ui/rowstate/ may; spaces() names the padding, margin and gap
values written in raw px; buttons() names the rules that set a
button's look, which only ui/button/ may; cuts() names the rules that cut or mask a box without keying on `[data-fold]`."""
import re

COMMENT = re.compile(r"/\*.*?\*/", re.S)
RADIUS = re.compile(r"(?<![-\w])border(?:-[a-z]+)*-radius\s*:\s*([^;}\"'`]+)|\bborderRadius\s*[:=]\s*[\"'`]([^\"'`]+)")
CORNER_PART = re.compile(r"var\([^)]*\)|\S+")
KEPT_CORNERS = {"0", "0px", "50%", "999px", "inherit", "initial", "unset"}
ROW_CLASSES = "minecard onerow tkrow s2 item card revcard row mrow tgcard tgone top".split()
ROW_CLASS = re.compile(r"\.(?:" + "|".join(ROW_CLASSES) + r")(?![\w-])")
ROW_STATE = re.compile(r"[:.](?:hover|hovered|lit|chosen|onround|open|opened)(?![\w-])")
LOOK = re.compile(r"(?<![-\w])(?:background(?:-color|-image)?|box-shadow|border-radius)\s*:")
BUTTON = re.compile(r"^button(?![\w-])|\.[\w-]*btn(?![\w-])")
BUTTON_LOOK = re.compile(r"(?<![-\w])(?:color|background(?:-[a-z]+)*|border(?:-[a-z]+)*|padding(?:-[a-z]+)*|height|min-height)\s*:")
SPACING = re.compile(r"(?<![-\w])((?:padding|margin)(?:-[a-z]+)*|(?:row-|column-)?gap)\s*:\s*([^;}\"'`]+)")
RAW_PX = re.compile(r"(?<![\w.-])0*[1-9]\d*(?:\.\d+)?px|(?<![\w.-])0*\.\d*[1-9]\d*px")
CUT = re.compile(r"(?<![-\w])(?:max-height|overflow|(?:-webkit-)?mask(?:-[a-z]+)*)\s*:")
WRAPPERS = re.compile(r":(?:is|where|has)\(")


def strip(text):
    return COMMENT.sub("", text)


def corners(text):
    """How many border-radius values `text` writes that are not 0, round or only tokens (var(--…))."""
    count = 0
    for css, js in RADIUS.findall(strip(text)):
        value = re.sub(r"!important", "", css or js).strip()
        if any(part not in KEPT_CORNERS and not part.startswith("var(") for part in CORNER_PART.findall(value)):
            count += 1
    return count


def tints(text):
    """How many colour mixes `text` writes."""
    return strip(text).count("color-mix(")


def without(selector, opener):
    """`selector` with every `opener…)` group (balanced) cut out."""
    while (start := selector.find(opener)) >= 0:
        depth, end = 0, start + len(opener) - 1
        for end in range(start + len(opener) - 1, len(selector)):
            depth += {"(": 1, ")": -1}.get(selector[end], 0)
            if depth == 0:
                break
        selector = selector[:start] + selector[end + 1:]
    return selector


def flat(selector):
    """`selector` with :is( :where( :has( opened up: their insides stay, joined without their commas, so a state
    inside a list stays beside the row class it is on."""
    while match := WRAPPERS.search(selector):
        depth, end = 0, match.end() - 1
        for end in range(match.end() - 1, len(selector)):
            depth += {"(": 1, ")": -1}.get(selector[end], 0)
            if depth == 0:
                break
        selector = selector[:match.start()] + re.sub(r",\s*", "", selector[match.end():end]) + selector[end + 1:]
    return selector


def split(selectors):
    """The selectors of a list, cut at the commas that are not inside brackets."""
    pieces, depth, start = [], 0, 0
    for at, char in enumerate(selectors):
        depth += {"(": 1, ")": -1}.get(char, 0)
        if char == "," and depth == 0:
            pieces.append(selectors[start:at])
            start = at + 1
    return pieces + [selectors[start:]]


def row_states(css):
    """[selector, …]: each rule of `css` that sets a background, shadow or corner for a row class in a state
    (:hover, .lit, .chosen, .onround); the :not(…) parts do not count."""
    found = []
    for selectors, body in re.findall(r"([^{}]+)\{([^{}]*)\}", strip(css)):
        if not LOOK.search(body):
            continue
        for piece in split(without(selectors, ":not(")):
            piece = flat(piece).strip()
            compounds = [part for part in re.split(r"[\s>+~]+", piece) if part]
            if any(ROW_CLASS.search(part) and ROW_STATE.search(part) for part in compounds):
                found.append(piece)
    return found


def buttons(css):
    """[selector, …]: each rule of `css` whose last compound names a button (`button`, `.linkbtn`, a class ending in
    btn) and that sets its colour, background, border, padding or height."""
    found = []
    for selectors, body in re.findall(r"([^{}]+)\{([^{}]*)\}", strip(css)):
        if not BUTTON_LOOK.search(body):
            continue
        for piece in split(without(selectors, ":not(")):
            piece = flat(piece).strip()
            compounds = [part for part in re.split(r"[\s>+~]+", piece) if part]
            if compounds and BUTTON.search(compounds[-1]):
                found.append(piece)
    return found


def cuts(css):
    """[selector, …]: each rule of `css` that sets a max-height, overflow or mask and whose selector lacks `[data-fold]`:
    only a box foldUi.box makes may be cut, never a control that happens to carry the class `fold`."""
    found = []
    for selectors, body in re.findall(r"([^{}]+)\{([^{}]*)\}", strip(css)):
        if CUT.search(body):
            found += [piece.strip() for piece in split(selectors) if "[data-fold]" not in piece]
    return found


def spaces(css):
    """[declaration, …]: each padding, margin or gap (and its -top, -inline, row-gap … forms) of `css` that writes a
    raw px value other than 0."""
    found = []
    for name, value in SPACING.findall(strip(css)):
        if RAW_PX.search(value):
            found.append(f"{name}: {' '.join(value.split())}")
    return found
