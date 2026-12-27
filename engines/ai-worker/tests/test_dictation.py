import numpy as np

from phutloei_worker.dictation import DictationSession
from phutloei_worker.endpoint import FRAME, EndpointConfig
from phutloei_worker.providers import ASRProvider, ASRStream


class FakeStream(ASRStream):
    def __init__(self):
        self.n = 0

    def feed(self, audio):
        self.n += len(audio) // FRAME
        return f"p{self.n}"

    def finish(self):
        return f"final{self.n}"


class FakeProvider(ASRProvider):
    streaming = True

    def create_stream(self):
        return FakeStream()


def make(events, cancelled=lambda: False):
    return DictationSession(
        "s",
        FakeProvider(),
        lambda f: 0.9 if abs(f).max() > 0.1 else 0.0,
        EndpointConfig(),
        lambda t: t.upper(),
        lambda kind, **f: events.append((kind, f)),
        cancelled,
    )


def pcm(speech_frames, silent_frames=0):
    a = np.concatenate([np.full(speech_frames * FRAME, 9000), np.zeros(silent_frames * FRAME)])
    return a.astype("<i2").tobytes()


def test_consecutive_phrases_are_ordered_and_unique():
    events = []
    s = make(events)
    data = pcm(20, 30) * 5
    for i in range(0, len(data), 640):  # 20 ms packets that never align with VAD frames
        s.feed(data[i : i + 640])
    s.stop()
    segments = [f for k, f in events if k == "segment"]
    assert [x["seq"] for x in segments] == [1, 2, 3, 4, 5]
    assert all(x["text"] == x["raw"].upper() for x in segments)
    assert events[-1] == ("session_end", {"session": "s", "segments": 5})


def test_stop_flushes_last_phrase_before_session_end():
    events = []
    s = make(events)
    s.feed(pcm(20))
    s.stop()
    assert [k for k, _ in events][-2:] == ["segment", "session_end"]


def test_manual_commit_continues():
    events = []
    s = make(events)
    s.feed(pcm(20))
    s.commit()
    s.feed(pcm(20))
    s.stop()
    assert [f["reason"] for k, f in events if k == "segment"] == ["manual", "stop"]


def test_cancel_emits_nothing_further():
    events, flag = [], [False]
    s = make(events, lambda: flag[0])
    s.feed(pcm(20))
    flag[0], before = True, len(events)
    s.feed(pcm(5, 40))
    s.stop()
    assert len(events) == before
