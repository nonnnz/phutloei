import numpy as np
import pytest

from phutloei_worker.endpoint import FRAME, FRAME_MS, EndpointConfig, Endpointer


def run(probs, config=None, finish=None):
    """Push frames whose samples hold their own index, so audio can be traced through."""
    ep = Endpointer(config or EndpointConfig())
    phrases, current, reasons = [], [], []
    events = []
    for i, p in enumerate(probs):
        events += ep.push(np.full(FRAME, i, dtype=np.float32), p)
    if finish:
        events += ep.finish(finish)
    for e in events:
        if e.kind == "start":
            current = []
        elif e.kind == "audio":
            current += [int(v) for v in e.audio[::FRAME]]
        else:
            phrases.append(current)
            reasons.append(e.reason)
    return phrases, reasons


def frames(ms):
    return round(ms / FRAME_MS)


def test_pause_ends_phrase_and_listening_continues():
    speech, gap = [0.9] * 30, [0.0] * frames(1000)
    phrases, reasons = run([*gap, *speech, *gap, *speech, *gap])
    assert reasons == ["pause", "pause"]
    assert all(len(p) >= 30 for p in phrases)


def test_short_breath_does_not_split():
    phrases, reasons = run([0.9] * 20 + [0.0] * frames(400) + [0.9] * 20 + [0.0] * frames(800))
    assert reasons == ["pause"]
    assert phrases[0] == list(range(phrases[0][-1] + 1)), "audio must be contiguous"


def test_no_frame_is_used_twice_and_no_speech_is_lost():
    rng = np.random.default_rng(7)
    probs = []
    for _ in range(40):
        probs += [0.95] * int(rng.integers(6, 60)) + [0.01] * int(rng.integers(1, 45))
    phrases, _ = run(probs, EndpointConfig(max_segment_ms=1500), finish="stop")
    used = [f for p in phrases for f in p]
    assert len(used) == len(set(used)) and used == sorted(used)
    assert {i for i, p in enumerate(probs) if p > 0.5} <= set(used)


def test_max_length_forces_cut():
    _, reasons = run([0.9] * frames(9000), EndpointConfig(max_segment_ms=2000))
    assert reasons and set(reasons) == {"max_length"}


def test_click_is_dropped():
    assert run([0.9, 0.9] + [0.0] * 40)[1] == ["too_short"]


def test_stop_flushes_open_phrase():
    phrases, reasons = run([0.9] * 12, finish="stop")
    assert reasons == ["stop"] and phrases == [list(range(12))]


def test_stop_when_idle_is_silent():
    assert run([0.0] * 5, finish="stop") == ([], [])


def test_invalid_config():
    with pytest.raises(ValueError):
        EndpointConfig(threshold=1.5)
