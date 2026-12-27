import pytest

from phutloei_worker.translate import RemoteNotAllowed, chat, restore_terms


@pytest.mark.parametrize(
    ("source", "output", "fixed"),
    [
        (
            "deploy ขึ้น Kubernetes โดยใช้ Docker",
            "I want to deploy up Kubnernets using the locker.",
            "I want to deploy up Kubernetes using the Docker.",
        ),
        (
            "ด้วย FastAPI กับ PostgreSQL",
            "with fast-Api and PostgreSQL.",
            "with FastAPI and PostgreSQL.",
        ),
        ("ใช้ Redis", "Nothing similar here.", "Nothing similar here."),
    ],
)
def test_restore_terms(source, output, fixed):
    assert restore_terms(source, output) == fixed


def test_remote_needs_consent_and_https():
    remote = {"base_url": "https://api.example.com/v1", "model": "m"}
    with pytest.raises(RemoteNotAllowed):
        chat(remote, "", "secret")
    with pytest.raises(RemoteNotAllowed, match="https"):
        chat({**remote, "base_url": "http://api.example.com", "allow_remote": True}, "", "secret")
