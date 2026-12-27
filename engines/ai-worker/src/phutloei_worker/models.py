"""Model catalog, verified resumable downloads, and local imports."""

from __future__ import annotations

import hashlib
import json
import shutil
import threading
import urllib.error
import urllib.request
from collections.abc import Callable
from dataclasses import dataclass
from functools import partial
from pathlib import Path
from typing import Any

from .translate import tls_context

CHUNK = 256 * 1024
Progress = Callable[[int, int], None]


class ModelError(Exception):
    pass


class Cancelled(Exception):
    pass


@dataclass(frozen=True)
class ModelFile:
    path: str
    size: int
    sha256: str


@dataclass(frozen=True)
class ModelEntry:
    id: str
    kind: str
    provider: str
    options: dict[str, Any]
    repo: str
    revision: str
    files: tuple[ModelFile, ...]
    info: dict[str, Any]

    @property
    def size(self) -> int:
        return sum(f.size for f in self.files)

    @classmethod
    def parse(cls, raw: dict[str, Any]) -> ModelEntry:
        files = tuple(ModelFile(**f) for f in raw["files"])
        for f in files:
            if Path(f.path).is_absolute() or ".." in Path(f.path).parts or len(f.sha256) != 64:
                raise ModelError(f"unsafe catalog entry in {raw['id']}")
        known = ("id", "kind", "provider", "options", "repo", "revision")
        info = {k: v for k, v in raw.items() if k not in (*known, "files")}
        return cls(**{k: raw[k] for k in known}, files=files, info=info)


def sha256_file(path: Path) -> str:
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


class ModelStore:
    def __init__(self, root: Path, catalog: Path, base_url: str = "https://huggingface.co") -> None:
        self.root = root
        self.base_url = base_url
        raw = json.loads(catalog.read_text("utf-8"))
        self.entries = {m["id"]: ModelEntry.parse(m) for m in raw["models"]}
        self._cancel: dict[str, threading.Event] = {}
        self._lock = threading.Lock()

    def get(self, model_id: str) -> ModelEntry:
        if model_id not in self.entries:
            raise ModelError(f"unknown model: {model_id}")
        return self.entries[model_id]

    def path(self, entry: ModelEntry) -> Path:
        # Variants of one repository revision share a folder, so common files download once.
        return self.root / entry.repo.replace("/", "--") / entry.revision

    def installed(self, entry: ModelEntry) -> bool:
        base = self.path(entry)
        return all(_has_size(base / f.path, f.size) for f in entry.files)

    def require(self, model_id: str) -> tuple[ModelEntry, Path]:
        entry = self.get(model_id)
        if not self.installed(entry):
            raise ModelError(f"model not installed: {model_id}")
        return entry, self.path(entry)

    def describe(self) -> list[dict[str, Any]]:
        out = []
        for entry in self.entries.values():
            base = self.path(entry)
            on_disk = sum(f.size for f in entry.files if _has_size(base / f.path, f.size))
            out.append(
                {
                    **entry.info,
                    "id": entry.id,
                    "kind": entry.kind,
                    "provider": entry.provider,
                    "repo": entry.repo,
                    "revision": entry.revision,
                    "size": entry.size,
                    "on_disk": on_disk,
                    "installed": on_disk == entry.size,
                    "downloading": entry.id in self._cancel,
                    "update_available": on_disk != entry.size and self._has_old_revision(entry),
                }
            )
        return out

    def _has_old_revision(self, entry: ModelEntry) -> bool:
        parent = self.path(entry).parent
        return parent.is_dir() and any(p.name != entry.revision for p in parent.iterdir())

    def download(self, model_id: str, progress: Progress) -> None:
        entry = self.get(model_id)
        with self._lock:
            if model_id in self._cancel:
                raise ModelError("already downloading")
            cancel = self._cancel[model_id] = threading.Event()
        try:
            base = self.path(entry)
            base.mkdir(parents=True, exist_ok=True)
            missing = [f for f in entry.files if not _has_size(base / f.path, f.size)]
            if shutil.disk_usage(base).free < sum(f.size for f in missing) * 1.05:
                raise ModelError("not enough free disk space")
            done = entry.size - sum(f.size for f in missing)
            for f in missing:
                url = f"{self.base_url}/{entry.repo}/resolve/{entry.revision}/{f.path}"
                self._fetch(
                    url, base / f.path, f, cancel, partial(_offset, progress, done, entry.size)
                )
                done += f.size
            progress(entry.size, entry.size)
        finally:
            with self._lock:
                self._cancel.pop(model_id, None)

    def cancel(self, model_id: str) -> None:
        with self._lock:
            if event := self._cancel.get(model_id):
                event.set()

    def _fetch(
        self,
        url: str,
        target: Path,
        spec: ModelFile,
        cancel: threading.Event,
        progress: Callable[[int], None],
    ) -> None:
        target.parent.mkdir(parents=True, exist_ok=True)
        part = target.with_name(target.name + ".part")
        have = part.stat().st_size if part.exists() else 0
        if have > spec.size:
            part.unlink()
            have = 0
        if have < spec.size:
            request = urllib.request.Request(url, headers={"User-Agent": "phutloei"})  # noqa: S310
            if have:
                request.add_header("Range", f"bytes={have}-")
            context = tls_context() if url.startswith("https:") else None
            try:
                with urllib.request.urlopen(request, timeout=30, context=context) as response:  # noqa: S310
                    if have and response.status != 206:
                        have = 0  # The server ignored the range; start again.
                    with part.open("ab" if have else "wb") as out:
                        while chunk := response.read(CHUNK):
                            if cancel.is_set():
                                raise Cancelled
                            out.write(chunk)
                            have += len(chunk)
                            if have > spec.size:
                                break
                            progress(have)
            except (urllib.error.URLError, TimeoutError, ConnectionError) as exc:
                raise ModelError(f"download interrupted: {exc}") from exc
        if have < spec.size:
            raise ModelError("download interrupted: connection closed early")
        if have != spec.size or sha256_file(part) != spec.sha256:
            part.unlink(missing_ok=True)
            raise ModelError(f"checksum mismatch for {spec.path}; the file was discarded")
        part.replace(target)

    def verify(self, model_id: str) -> bool:
        entry, base = self.require(model_id)
        return all(sha256_file(base / f.path) == f.sha256 for f in entry.files)

    def remove(self, model_id: str) -> None:
        entry = self.get(model_id)
        base = self.path(entry)
        shared = {
            f.path
            for other in self.entries.values()
            if other.id != entry.id and self.path(other) == base and self.installed(other)
            for f in other.files
        }
        for f in entry.files:
            (base / f.path).with_name(Path(f.path).name + ".part").unlink(missing_ok=True)
            if f.path not in shared:
                (base / f.path).unlink(missing_ok=True)
        for folder in (base, base.parent):
            if folder.is_dir() and not any(folder.iterdir()):
                folder.rmdir()

    def import_folder(self, source: Path) -> str:
        """Install a catalog model from a local folder. Files must match the pinned checksums."""
        if not source.is_dir():
            raise ModelError("choose a folder that contains the model files")
        for entry in self.entries.values():
            if not all(_has_size(source / f.path, f.size) for f in entry.files):
                continue
            if all(sha256_file(source / f.path) == f.sha256 for f in entry.files):
                base = self.path(entry)
                for f in entry.files:
                    (base / f.path).parent.mkdir(parents=True, exist_ok=True)
                    if not _has_size(base / f.path, f.size):
                        shutil.copyfile(source / f.path, base / f.path)
                return entry.id
        raise ModelError("the folder does not match any supported model revision")


def _has_size(path: Path, size: int) -> bool:
    return path.is_file() and path.stat().st_size == size


def _offset(progress: Progress, before: int, total: int, current: int) -> None:
    progress(before + current, total)
