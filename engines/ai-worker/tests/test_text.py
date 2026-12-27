import json
from pathlib import Path

import pytest

from phutloei_worker.text import TextConfig, TextPipeline

ROOT = Path(__file__).resolve().parents[3]
PACKS = {}
for file in (ROOT / "vocabulary").glob("*.json"):
    for entry in json.loads(file.read_text("utf-8"))["entries"]:
        PACKS |= dict.fromkeys(entry["spoken"], entry["written"])


def run(text, **config):
    return TextPipeline(TextConfig(**config), PACKS)(text)


@pytest.mark.parametrize(
    ("spoken", "written"),
    [
        ("ฟาสต์เอพีไอ", "FastAPI"),
        ("โพสเกรส", "PostgreSQL"),
        ("เพลย์ไรท์", "Playwright"),
        ("โคเด็กซ์", "Codex"),
        ("เทลสเกล", "Tailscale"),
        ("คูเบอร์เนทีส", "Kubernetes"),
        (
            "ช่วยสร้างapiด้วยฟาสต์เอพีไอแล้วเชื่อมต่อกับโพสเกรส",
            "ช่วยสร้าง API ด้วย FastAPI แล้วเชื่อมต่อกับ PostgreSQL",
        ),
        ("เขียนเทสต์ด้วยเพลย์ไรท์ให้หน่อย", "เขียนเทสต์ด้วย Playwright ให้หน่อย"),
    ],
)
def test_vocabulary(spoken, written):
    assert run(spoken) == written


@pytest.mark.parametrize(
    "text",
    [
        "https://example.com/api/sql?x=github",
        "~/code/api/python.txt",
        "my_api_key",
        "v1.2.3",
        "กิตติมาแล้ว",
        "rapid capital",
        "สวัสดีครับ วันนี้อากาศดี",
        "น้ำตาลก้ำกึ่ง",
    ],
)
def test_protected_or_ordinary_text_is_unchanged(text):
    assert run(text) == text


def test_thai_cluster_is_never_split():
    assert run("เทstด้วย") == "เท st ด้วย"
    assert run("fิวเบอร์") == "fิวเบอร์"


def test_stages_are_independent():
    assert run("เอ่อวันนี้", fillers=True) == "วันนี้"
    assert run("สองร้อยห้าสิบบาท", numbers=True) == "250บาท"
    assert run("บ่ายสองโมง", numbers=True) == "บ่ายสองโมง"
    assert run("สองร้อยห้าสิบบาท") == "สองร้อยห้าสิบบาท"
    assert run("Done. Version 1.5.", punctuation=False) == "Done Version 1.5"
    assert run("โพสเกรส", vocabulary=False) == "โพสเกรส"


def test_spelling_only_touches_unknown_thai_words():
    assert run("ใช้ Phutloei กับ xyzzy", spelling=True) == "ใช้ Phutloei กับ xyzzy"
