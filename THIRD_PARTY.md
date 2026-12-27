# Third-party software and models

The Phutloei source code is Apache-2.0. That licence does not cover the items below.

## Models

Downloaded by the user, never bundled. `models/manifests/catalog.json` has exact revisions and hashes.

| Model | Author | Licence |
| --- | --- | --- |
| VISAI OpenSpeech Streaming | VISAI AI; ONNX build by PyThaiNLP | CC-BY-SA-4.0 |
| Paxa PoopeyASR 50M | Paxa Labs; ONNX build by PyThaiNLP | CC-BY-SA-4.0 |
| Typhoon ASR Edge | Typhoon (SCB 10X); ONNX build by PyThaiNLP | CC-BY-SA-4.0 |
| Lomasub Open 166M | Lomasub; ONNX build by PyThaiNLP | Apache-2.0 |
| OPUS-MT Thai to English | Helsinki-NLP; conversion by ooeoeo | Apache-2.0 |

Chao Phraya is not offered because its CC-BY-NC-SA licence forbids commercial use.

## In the installer

| Component | Licence |
| --- | --- |
| Silero VAD weights | MIT |
| ONNX Runtime, CTranslate2 | MIT |
| PyThaiASR, PyThaiNLP, SentencePiece, requests | Apache-2.0 |
| NumPy, soundfile, protobuf | BSD-3-Clause |
| libsndfile, loaded by soundfile | LGPL-2.1 |
| certifi | MPL-2.0 |
| Python | PSF-2.0 |
| PyInstaller bootloader | GPL-2.0 with an exception for packaged apps |
| Tauri and Rust crates | mostly MIT or Apache-2.0; five MPL-2.0 crates |
| React, Radix UI, Tailwind CSS | MIT |
| Lucide icons | ISC |
| IBM Plex Sans Thai | OFL-1.1 |

Each release includes an SBOM, `sbom.spdx.json`, with the full dependency list.
