# Benchmarks

Everything here was measured on one computer on 2026-12-27: Apple M5 Pro, 15 cores, 24 GB, macOS 27.3, CPU
only. **There are no results for Windows, Intel or a typical laptop.** Expect them to be slower.

## Accuracy, real human speech

FLEURS Thai test set. CER is character error rate, lower is better.

| Model | Whole clips, 72 files, CER % | Real-time factor | Through the pause detector, 50 files, CER % |
| --- | --- | --- | --- |
| Paxa 50M | 13.56 | 0.037 | 11.45 |
| VISAI CTC (default) | 14.17 | 0.047 | 11.91 |
| VISAI decoder | 13.01 | 0.057 | 11.22 |

The two CER columns use different files and cannot be compared. The three models ran at the same time, so
the real-time factors are slightly pessimistic. FLEURS is read Thai, not Thai mixed with English.

## Speed, real-time dictation

`benchmarks/run.py`, synthetic macOS voices at real-time pace.

| | Paxa | VISAI CTC | VISAI decoder |
| --- | --- | --- | --- |
| End of speech to committed text | 543 to 584 ms across the three models | | |
| Longest final decoding step | 15 to 29 ms across the three models | | |
| Model load | 498 ms | 795 ms | 1044 ms |
| Worker memory | 239 MB | 484 MB | 797 MB |
| Processor use while speaking, one core | 19% | 66% | 81% |
| Technical terms written correctly | 5 of 11 | 5 of 11 | 5 of 11 |

The 700 ms pause counts from the last speech frame the detector reports, which can be earlier than the end of
the recording. That is why commit can take less than 700 ms. Worker start takes 122 to 133 ms.

Technical terms are the weak point. The synthetic voices are part of the cause, so real speech needs its own test.

## Translation

OPUS-MT: 52 to 103 ms per sentence.

## Size

Packaged worker: 155 MB on disk.
Packaged app: 158 MB installed, 52 MB disk image, Apple Silicon.

## Idle

Debug build, VISAI CTC loaded: the app and worker together used 0.03 s of processor time in 30 s. Memory was
90 MB for the app and 461 MB for the worker, which is freed after 15 minutes without dictation.
