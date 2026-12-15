#!/usr/bin/env python3
"""A model of the composition engine, used to check the golden transcripts.

The model mirrors `crates/drakey-core`: the letter model (`letter.rs`), the
word model and the tone placement (`syllable.rs`), the rules (`spec.rs`) and
the keystroke loop (`engine.rs`). It is not part of the build; it exists so a
transcript row can be checked without a Rust toolchain.

The check that matters: the model reproduces every row of the shipped corpora
that CI accepts. `tools/check_transcripts.py` runs that comparison, so a
divergence between the model and the engine shows up as a failure instead of
a wrong expectation in the corpus.
"""

from __future__ import annotations

import unicodedata

PLAIN = "Plain"
BREVE = "Breve"
CIRCUMFLEX = "Circumflex"
HORN = "Horn"
STROKE = "Stroke"

NONE = "None"
ACUTE = "Acute"
GRAVE = "Grave"
HOOK = "Hook"
TILDE = "Tilde"
DOT = "Dot"

TONE_ORDER = [NONE, ACUTE, GRAVE, HOOK, TILDE, DOT]

# The vowel table of `letter.rs`: (base, shape) -> the six tone characters.
VOWEL_ROWS = {
    ("a", PLAIN): "aáàảãạ",
    ("a", BREVE): "ăắằẳẵặ",
    ("a", CIRCUMFLEX): "âấầẩẫậ",
    ("e", PLAIN): "eéèẻẽẹ",
    ("e", CIRCUMFLEX): "êếềểễệ",
    ("i", PLAIN): "iíìỉĩị",
    ("o", PLAIN): "oóòỏõọ",
    ("o", CIRCUMFLEX): "ôốồổỗộ",
    ("o", HORN): "ơớờởỡợ",
    ("u", PLAIN): "uúùủũụ",
    ("u", HORN): "ưứừửữự",
    ("y", PLAIN): "yýỳỷỹỵ",
}

VOWEL_BASES = set("aeiouy")


def compose(base: str, shape: str, tone: str) -> str | None:
    """The precomposed character of a letter and a tone."""
    if base == "d" and shape == STROKE:
        return "đ" if tone == NONE else None
    row = VOWEL_ROWS.get((base, shape))
    if row is None:
        return None
    return row[TONE_ORDER.index(tone)]


def is_vowel(base: str) -> bool:
    return base in VOWEL_BASES


class Letter:
    __slots__ = ("base", "shape", "upper")

    def __init__(self, base: str, shape: str = PLAIN, upper: bool = False):
        self.base = base
        self.shape = shape
        self.upper = upper

    def copy(self) -> "Letter":
        return Letter(self.base, self.shape, self.upper)


class Word:
    """The composed word: letters in typing order and at most one tone."""

    def __init__(self) -> None:
        self.letters: list[Letter] = []
        self.tone: str = NONE

    # -- state ---------------------------------------------------------
    def is_empty(self) -> bool:
        return not self.letters

    def len(self) -> int:
        return len(self.letters)

    def letter(self, index: int) -> Letter | None:
        if 0 <= index < len(self.letters):
            return self.letters[index]
        return None

    def push_case(self, base: str, upper: bool) -> None:
        self.letters.append(Letter(base, PLAIN, upper))

    def push_shaped(self, base: str, shape: str) -> bool:
        if shape == PLAIN:
            self.letters.append(Letter(base, PLAIN, False))
            return True
        if compose(base, shape, NONE) is None:
            return False
        self.letters.append(Letter(base, shape, False))
        return True

    def has_vowel(self) -> bool:
        return any(is_vowel(letter.base) for letter in self.letters)

    def last_vowel_of(self, bases) -> int | None:
        for index in range(len(self.letters) - 1, -1, -1):
            letter = self.letters[index]
            if is_vowel(letter.base) and letter.base in bases:
                return index
        return None

    def clear_diacritics(self) -> None:
        self.tone = NONE
        for letter in self.letters:
            letter.shape = PLAIN

    def has_diacritics(self) -> bool:
        if self.tone != NONE:
            return True
        return any(letter.shape != PLAIN for letter in self.letters)

    # -- tone placement ------------------------------------------------
    def has_onset_vowel(self) -> bool:
        if len(self.letters) < 2:
            return False
        first = self.letters[0]
        second = self.letters[1]
        return (first.base, second.base, second.shape) in (
            ("q", "u", PLAIN),
            ("g", "i", PLAIN),
        )

    def tone_vowels(self) -> list[int]:
        total = sum(1 for letter in self.letters if is_vowel(letter.base))
        skip_onset = total > 1 and self.has_onset_vowel()
        return [
            index
            for index, letter in enumerate(self.letters)
            if is_vowel(letter.base) and not (skip_onset and index == 1)
        ]

    def tone_target(self, style: str) -> int | None:
        """The index of the letter that receives the tone."""
        slots: list[int] = []
        first = second = last = None
        last_shaped = None
        count = 0
        for index in self.tone_vowels():
            if count < len(slots):
                slots.append(index)
            else:
                slots.append(index)
            if count == 0:
                first = index
            elif count == 1:
                second = index
            last = index
            if self.letters[index].shape != PLAIN:
                last_shaped = index
            count += 1
        if count == 0:
            return None
        if last_shaped is not None:
            return last_shaped
        assert last is not None
        if any(not is_vowel(letter.base) for letter in self.letters[last + 1 :]):
            return last
        if count == 1:
            return first
        if count == 2:
            assert first is not None and second is not None
            pair = (self.letters[first].base, self.letters[second].base)
            second_in_new_style = style == "new" and pair in (("o", "a"), ("o", "e"), ("u", "y"))
            return second if second_in_new_style else first
        middle = count // 2
        if middle < len(slots):
            return slots[middle]
        return self.tone_vowels()[middle]

    def render(self, style: str) -> str:
        target = None
        if self.tone != NONE:
            target = self.tone_target(style)
        out = []
        for index, letter in enumerate(self.letters):
            tone = self.tone if index == target else NONE
            composed = compose(letter.base, letter.shape, tone)
            if composed is None:
                composed = letter.base
            out.append(composed.upper() if letter.upper else composed)
        return "".join(out)


# -- the rules of `spec.rs` ----------------------------------------------
APPLIED = "applied"
CANCELLED = "cancelled"
LITERAL = "literal"


class Rule:
    def __init__(self, kind: str, key: str, **kwargs):
        self.kind = kind
        self.key = key
        self.__dict__.update(kwargs)

    def fire(self, word: Word, typed: str) -> str | None:
        kind = self.kind
        if kind == "tone":
            return applied(set_tone(word, self.tone))
        if kind == "shape":
            return applied(shape_last(word, self.bases, self.shape))
        if kind == "auto":
            return applied(shape_auto(word, self.bases))
        if kind == "horn_pair":
            return horn_pair(word)
        if kind == "stroke":
            return applied(stroke_d(word, typed.isascii() and typed.isupper()))
        if kind == "double":
            return applied(double_vowel(word, self.key))
        if kind == "clear":
            return applied(remove_all(word))
        if kind == "untone":
            return applied(remove_tone(word))
        if kind == "insert":
            if word.is_empty() and word.push_shaped(self.base, self.shape):
                return APPLIED
            return None
        if kind == "append":
            if word.push_shaped(self.base, self.shape):
                return APPLIED
            return None
        raise AssertionError(f"unknown rule kind {kind}")


def applied(outcome: str) -> str | None:
    """The `applied` helper of `spec.rs`: a literal outcome skips the rule."""
    return None if outcome == LITERAL else outcome


def set_tone(word: Word, tone: str) -> str:
    if not word.has_vowel():
        return LITERAL
    if word.tone == tone:
        word.tone = NONE
        return CANCELLED
    word.tone = tone
    return APPLIED


def set_shape_at(word: Word, index: int, shape: str) -> str:
    letter = word.letter(index)
    if letter is None:
        return LITERAL
    current = letter.shape
    nxt = PLAIN if current == shape else shape
    letter.shape = nxt
    return CANCELLED if current == shape else APPLIED


def shape_last(word: Word, bases, shape: str) -> str:
    index = word.last_vowel_of(bases)
    if index is None:
        return LITERAL
    return set_shape_at(word, index, shape)


def shape_auto(word: Word, bases) -> str:
    """`Rule::ShapeAuto`: the rightmost vowel in `bases`, shaped by its base."""
    index = word.last_vowel_of(bases)
    if index is None:
        return LITERAL
    letter = word.letter(index)
    if letter is None:
        return LITERAL
    shape = {"a": BREVE, "e": CIRCUMFLEX, "o": HORN, "u": HORN}.get(letter.base)
    if shape is None:
        return LITERAL
    return set_shape_at(word, index, shape)


def horn_pair(word: Word) -> str | None:
    if word.len() < 2:
        return None
    second = word.letter(word.len() - 1)
    first = word.letter(word.len() - 2)
    if second is None or first is None:
        return None
    if second.base != "o" or second.shape == CIRCUMFLEX:
        return None
    if first.base != "u" or first.shape == CIRCUMFLEX:
        return None
    nxt = PLAIN if second.shape == HORN else HORN
    cancelled = nxt == PLAIN
    second.shape = nxt
    first.shape = nxt
    return CANCELLED if cancelled else APPLIED


def stroke_d(word: Word, upper: bool) -> str:
    if word.len() == 0:
        return LITERAL
    index = word.len() - 1
    letter = word.letter(index)
    if letter is None or letter.base != "d":
        return LITERAL
    outcome = set_shape_at(word, index, STROKE)
    if outcome == APPLIED and upper:
        letter = word.letter(index)
        if letter is not None:
            letter.upper = True
    return outcome


def remove_tone(word: Word) -> str:
    if word.tone == NONE:
        return LITERAL
    word.tone = NONE
    return APPLIED


def remove_all(word: Word) -> str:
    if word.has_diacritics():
        word.clear_diacritics()
        return APPLIED
    return LITERAL


def double_vowel(word: Word, base: str) -> str:
    if word.len() == 0:
        return LITERAL
    index = word.len() - 1
    letter = word.letter(index)
    if letter is not None and letter.base == base and letter.shape in (PLAIN, CIRCUMFLEX):
        return set_shape_at(word, index, CIRCUMFLEX)
    return LITERAL


def telex_rules() -> list[Rule]:
    return [
        Rule("tone", "s", tone=ACUTE),
        Rule("tone", "f", tone=GRAVE),
        Rule("tone", "r", tone=HOOK),
        Rule("tone", "x", tone=TILDE),
        Rule("tone", "j", tone=DOT),
        Rule("clear", "z"),
        Rule("horn_pair", "w"),
        Rule("auto", "w", bases=["a", "o", "u"]),
        Rule("insert", "w", base="u", shape=HORN),
        Rule("double", "a"),
        Rule("double", "e"),
        Rule("double", "o"),
        Rule("stroke", "d"),
        Rule("append", "[", base="o", shape=HORN),
        Rule("append", "]", base="u", shape=HORN),
    ]


def simple_telex_rules() -> list[Rule]:
    return [
        Rule("tone", "s", tone=ACUTE),
        Rule("tone", "f", tone=GRAVE),
        Rule("tone", "r", tone=HOOK),
        Rule("tone", "x", tone=TILDE),
        Rule("tone", "j", tone=DOT),
        Rule("clear", "z"),
        Rule("horn_pair", "w"),
        Rule("shape", "w", shape=HORN, bases=["o", "u"]),
        Rule("double", "a"),
        Rule("double", "e"),
        Rule("double", "o"),
        Rule("stroke", "d"),
    ]


def vni_rules() -> list[Rule]:
    return [
        Rule("tone", "1", tone=ACUTE),
        Rule("tone", "2", tone=GRAVE),
        Rule("tone", "3", tone=HOOK),
        Rule("tone", "4", tone=TILDE),
        Rule("tone", "5", tone=DOT),
        Rule("shape", "6", shape=CIRCUMFLEX, bases=["a", "e", "o"]),
        Rule("horn_pair", "7"),
        Rule("shape", "7", shape=HORN, bases=["o", "u"]),
        Rule("shape", "8", shape=BREVE, bases=["a"]),
        Rule("stroke", "9"),
        Rule("untone", "0"),
    ]


def viqr_rules() -> list[Rule]:
    return [
        Rule("tone", "'", tone=ACUTE),
        Rule("tone", "`", tone=GRAVE),
        Rule("tone", "?", tone=HOOK),
        Rule("tone", "~", tone=TILDE),
        Rule("tone", ".", tone=DOT),
        Rule("shape", "^", shape=CIRCUMFLEX, bases=["a", "e", "o"]),
        Rule("horn_pair", "+"),
        Rule("shape", "+", shape=HORN, bases=["o", "u"]),
        Rule("shape", "(", shape=BREVE, bases=["a"]),
        Rule("untone", "0"),
        Rule("stroke", "d"),
    ]


METHODS = {
    "telex": (telex_rules(), None),
    "simple-telex": (simple_telex_rules(), None),
    "vni": (vni_rules(), None),
    "viqr": (viqr_rules(), "\\"),
}


def interpret(word: Word, ch: str, rules: list[Rule]) -> str:
    lowered = ch.lower()
    for rule in rules:
        if rule.key != lowered:
            continue
        outcome = rule.fire(word, ch)
        if outcome is not None:
            return outcome
    return LITERAL


class Engine:
    """The keystroke loop of `engine.rs`."""

    def __init__(self, method: str, tone_style: str = "old", max_token_chars: int = 32):
        self.rules, self.escape_char = METHODS[method]
        self.tone_style = tone_style
        self.max_token_chars = max_token_chars
        self.word = Word()
        self.raw = 0
        self.pending_escape = False
        self.shown = ""
        # Set when the key closed a full token (see `key`), so the host appends.
        self.rolled_over = False

    def emit(self) -> None:
        self.shown = self.word.render(self.tone_style)

    def close(self) -> None:
        self.raw = 0
        self.shown = ""
        self.word = Word()
        self.pending_escape = False

    def key(self, ch: str) -> bool:
        """Type one key. Returns True when the key is passed through unchanged.

        A pass-through key (a space, a digit that is not an operator) closes
        the word and is typed as it is, so the host must append it itself.
        """
        if self.escape_char is not None and self.escape_char == ch and self.pending_escape:
            # A doubled escape types one literal backslash: the word ends and
            # the host types the key itself, as the Rust engine's PassThrough.
            self.pending_escape = False
            self.close()
            return True
        if self.escape_char is not None and self.escape_char == ch:
            self.pending_escape = True
            self.emit()
            return
        if self.pending_escape:
            self.pending_escape = False
            # The literal is bounded like any key (the Rust engine closes a full token first).
            if self.raw >= self.max_token_chars:
                self.close()
                self.rolled_over = True
            self.word.push_case(ch.lower(), ch.isascii() and ch.isupper())
            self.raw += 1
            self.emit()
            return
        if self.raw >= self.max_token_chars:
            self.close()
            self.rolled_over = True
        if ch.isascii() and ch.isalpha():
            outcome = interpret(self.word, ch, self.rules)
            if outcome != APPLIED:
                self.word.push_case(ch.lower(), ch.isascii() and ch.isupper())
            self.raw += 1
            self.emit()
            return
        outcome = interpret(self.word, ch, self.rules)
        if outcome == APPLIED:
            self.raw += 1
            self.emit()
        elif outcome == CANCELLED:
            self.word.push_case(ch, ch.isascii() and ch.isupper())
            self.raw += 1
            self.emit()
        else:
            self.close()
            return True
        return False


def render(keys: str, method: str, tone_style: str = "old") -> str:
    """The text a host buffer holds after typing `keys`."""
    engine = Engine(method, tone_style)
    buffer = ""
    for ch in keys:
        before = engine.shown
        engine.rolled_over = False
        passed = engine.key(ch)
        if passed:
            # The word is kept as it is: closing it clears the engine's text
            # but not the host's, and the key is typed after the word.
            buffer += ch
            continue
        if engine.rolled_over:
            # The full token was closed inside the key, so nothing of it is in
            # the host's last characters any more: the new token is appended.
            before = ""
        # The host applies the action: the common prefix of the old and the
        # new text stays, the rest is replaced.
        common = 0
        limit = min(len(before), len(engine.shown))
        while common < limit and before[common] == engine.shown[common]:
            common += 1
        buffer = buffer[: len(buffer) - (len(before) - common)] + engine.shown[common:]
    return buffer


def nfd(text: str) -> str:
    return unicodedata.normalize("NFD", text)
