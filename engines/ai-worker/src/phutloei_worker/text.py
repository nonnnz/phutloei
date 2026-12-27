"""Independent, optional text stages for mixed Thai-English dictation."""

from __future__ import annotations

import re
import unicodedata
from collections.abc import Callable
from dataclasses import dataclass, field
from functools import lru_cache
from typing import Any

# Text that must never be rewritten: URLs, e-mail, paths, code spans, versions, identifiers.
_PROTECTED = re.compile(
    r"https?://\S+|www\.\S+|[\w.+-]+@[\w-]+\.[\w.]+|`[^`]*`"
    r"|(?:~|\.{1,2})?/(?:[\w.-]+/)*[\w.-]+|[A-Za-z]:\\\S+"
    r"|\bv?\d+(?:\.\d+)+\b|\b[A-Za-z]+(?:_[A-Za-z0-9]+)+\b|\b[a-z]+(?:[A-Z][a-z0-9]+)+\b",
    re.ASCII,
)
_THAI = re.compile(r"[\u0e00-\u0e7f]")
_FILLERS = {"เอ่อ", "เอ่ออ", "อืม", "อืมม", "อ่า", "อ่าา", "um", "uh", "erm", "uhm"}
_NUMBER_UNITS = {"สิบ", "ร้อย", "พัน", "หมื่น", "แสน", "ล้าน"}
_NUMBER_WORDS = _NUMBER_UNITS | {
    *("ศูนย์", "หนึ่ง", "เอ็ด", "สอง", "ยี่", "สาม", "สี่", "ห้า", "หก", "เจ็ด", "แปด", "เก้า")
}


@dataclass(frozen=True)
class TextConfig:
    normalize: bool = True
    script_spacing: bool = True
    vocabulary: bool = True
    spelling: bool = False
    punctuation: bool = True
    numbers: bool = False
    fillers: bool = False

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> TextConfig:
        return cls(**{k: bool(v) for k, v in data.items() if k in cls.__dataclass_fields__})


@lru_cache(maxsize=1)
def _thai_words() -> frozenset[str]:
    from pythainlp.corpus.common import thai_words

    return frozenset(thai_words())


def _tokenize(text: str, trie: Any = None) -> list[str]:
    from pythainlp.tokenize import word_tokenize

    return list(word_tokenize(text, custom_dict=trie, engine="newmm", keep_whitespace=True))


@dataclass
class Vocabulary:
    """Spoken form -> written form. Thai forms match on word boundaries only."""

    entries: dict[str, str]
    _thai: dict[str, str] = field(init=False, default_factory=dict)
    _latin: dict[str, str] = field(init=False, default_factory=dict)
    _trie: Any = field(init=False, default=None)
    _thai_re: re.Pattern[str] | None = field(init=False, default=None)
    _latin_re: re.Pattern[str] | None = field(init=False, default=None)

    def __post_init__(self) -> None:
        for spoken, written in self.entries.items():
            key = unicodedata.normalize("NFC", spoken).strip()
            if not key or not written:
                continue
            if _THAI.search(key):
                self._thai[key] = written
            else:
                self._latin[key.lower()] = written
        if self._thai:
            from pythainlp.util import Trie

            self._trie = Trie(_thai_words() | self._thai.keys())
            self._thai_re = _alternation(self._thai)
        if self._latin:
            body = _alternation(self._latin).pattern
            self._latin_re = re.compile(
                rf"(?<![A-Za-z0-9_])(?:{body})(?![A-Za-z0-9_])", re.IGNORECASE
            )

    def apply(self, text: str) -> str:
        if self._thai_re and self._thai_re.search(text):
            edges, pos = {0}, 0
            for token in _tokenize(text, self._trie):
                pos += len(token)
                edges.add(pos)
            text = self._thai_re.sub(
                lambda m: self._thai[m[0]] if m.start() in edges and m.end() in edges else m[0],
                text,
            )
        if self._latin_re:
            text = self._latin_re.sub(lambda m: self._latin[m[0].lower()], text)
        return text


def _alternation(keys: dict[str, str]) -> re.Pattern[str]:
    return re.compile("|".join(re.escape(k) for k in sorted(keys, key=len, reverse=True)))


def _outside_protected(text: str, fn: Callable[[str], str]) -> str:
    out, last = [], 0
    for match in _PROTECTED.finditer(text):
        out += [fn(text[last : match.start()]), match[0]]
        last = match.end()
    return "".join([*out, fn(text[last:])])


def normalize(text: str) -> str:
    from pythainlp.util import normalize as thai_normalize

    text = unicodedata.normalize("NFC", text).replace("\u200b", "").replace("\ufeff", "")
    return str(thai_normalize(text)) if _THAI.search(text) else text


def space_scripts(text: str) -> str:
    # Combining marks are excluded so a Thai cluster is never split; single letters are usually
    # recognition noise inside a Thai word, so they are left alone.
    text = re.sub(r"([\u0e01-\u0e4e])([A-Za-z]{2})", r"\1 \2", text)
    return re.sub(r"([A-Za-z][\w+#.-]+)([ก-ะาำเ-ไ])", _latin_then_thai, text, flags=re.ASCII)


def _latin_then_thai(match: re.Match[str]) -> str:
    return f"{match[1]} {match[2]}"


def remove_fillers(text: str) -> str:
    return "".join(t for t in _tokenize(text) if t.lower() not in _FILLERS)


def format_numbers(text: str) -> str:
    """Convert spelled numbers that contain a unit word; 'สองโมง' or 'หนึ่งใน' stay as spoken."""
    from pythainlp.util import words_to_num

    out: list[str] = []
    run: list[str] = []
    for token in [*_tokenize(text), ""]:
        parts = _split_number(token)
        if parts:
            run += parts
            continue
        if run:
            convertible = len(run) > 1 and _NUMBER_UNITS.intersection(run)
            out.append(str(words_to_num(run)) if convertible else "".join(run))
            run = []
        out.append(token)
    return "".join(out)


def _split_number(token: str) -> list[str]:
    parts, rest = [], token
    while rest:
        word = next((w for w in _NUMBER_WORDS if rest.startswith(w)), None)
        if word is None:
            return []
        parts.append(word)
        rest = rest[len(word) :]
    return parts


def correct_spelling(text: str, keep: set[str]) -> str:
    """Fix a Thai token only when it is unknown and has exactly one dictionary neighbour."""
    from pythainlp.spell import spell

    out = []
    for token in _tokenize(text):
        if len(token) >= 4 and _THAI.search(token) and token not in _thai_words() | keep:
            candidates = [c for c in spell(token) if c in _thai_words()]
            if len(candidates) == 1:
                token = candidates[0]
        out.append(token)
    return "".join(out)


def strip_punctuation(text: str) -> str:
    return re.sub(r"(?<!\d)[,.!?;:]+(?=\s|$)", "", text)


class TextPipeline:
    def __init__(self, config: TextConfig, vocabulary: dict[str, str]) -> None:
        self.config = config
        self.vocabulary = Vocabulary(vocabulary)
        self._written = set(vocabulary.values())

    def __call__(self, text: str) -> str:
        cfg = self.config
        if cfg.normalize:
            text = normalize(text)
        if cfg.fillers:
            text = _outside_protected(text, remove_fillers)
        if cfg.spelling:
            text = _outside_protected(text, lambda t: correct_spelling(t, self._written))
        if cfg.vocabulary:
            text = _outside_protected(text, self.vocabulary.apply)
        if cfg.numbers:
            text = _outside_protected(text, format_numbers)
        if cfg.script_spacing:
            text = _outside_protected(text, space_scripts)
        if not cfg.punctuation:
            text = _outside_protected(text, strip_punctuation)
        return re.sub(r"[ \t]{2,}", " ", text).strip()
