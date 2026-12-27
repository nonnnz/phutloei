# PyInstaller recipe for the bundled worker. Build with scripts/build_worker.py.
from importlib.util import find_spec
from pathlib import Path

from PyInstaller.utils.hooks import collect_data_files

silero = Path(next(iter(find_spec("silero_vad").submodule_search_locations)))
datas = [(str(silero / "data" / "silero_vad_16k_op15.onnx"), "silero_vad/data")]
datas += collect_data_files("certifi")
a = Analysis(
    ["entry.py"],
    pathex=["src"],
    datas=datas,
    hiddenimports=["pythainlp.tokenize.newmm", "pythainlp.spell.pn", "pythainlp.corpus.common"],
    excludes=["tkinter", "matplotlib", "torch", "torchaudio", "transformers", "scipy", "pandas", "PIL",
              "silero_vad", "IPython", "pytest", "mypy", "setuptools", "sympy"],
)
# PyThaiNLP ships models for tagging, romanisation and more; the text pipeline needs only words.
UNUSED = ("wikipedia_titles", "wordnet", "pos_", "sentenceseg", "tdtb", "volubilis", "thai2rom",
          "deepcut", "etcc", "thainer", "words_th_thai2fit", "crfchunk", "icubrk")
a.datas = [d for d in a.datas if not Path(d[0]).name.startswith(UNUSED) or "pythainlp" not in d[0]]
pyz = PYZ(a.pure)
exe = EXE(pyz, a.scripts, exclude_binaries=True, name="phutloei-worker", console=True)
COLLECT(exe, a.binaries, a.datas, name="worker")
