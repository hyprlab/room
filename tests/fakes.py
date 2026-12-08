"""A stand-in for LiveKit, and helpers for putting people in a meeting.

Every call the app makes to LiveKit goes through ``room.livekit.call``; the
fake records it, answers ListParticipants from what a test arranged, and can
be told to fail a method, as an unreachable server would.
"""

import base64
import json

from room.livekit import LiveKitError

from .conftest_tokens import token_for


class FakeLiveKit:
    def __init__(self):
        self.calls: list[tuple[str, dict]] = []
        self.rooms: dict[str, list[dict]] = {}
        self.failing: set[str] = set()

    def __call__(self, method: str, body: dict, room: str = "") -> dict:
        self.calls.append((method, body))
        if method in self.failing:
            raise LiveKitError("The media server can't be reached.")
        if method == "ListParticipants":
            return {"participants": self.rooms.get(body["room"], [])}
        return {}

    def bodies(self, method: str) -> list[dict]:
        return [body for name, body in self.calls if name == method]

    def sent(self, kind: str | None = None) -> list[tuple[dict, list | None, str]]:
        """Data messages: (payload, destinations or None, room)."""
        found = []
        for body in self.bodies("SendData"):
            payload = json.loads(base64.b64decode(body["data"]))
            if kind is None or payload.get("type") == kind:
                found.append((payload, body.get("destination_identities"), body["room"]))
        return found

    def clear(self) -> None:
        self.calls.clear()


class Person:
    """A browser in a meeting: its own client, CSRF token and identity."""

    def __init__(self, client, code: str):
        self.client = client
        self.code = code
        self.token = token_for(client)
        self.identity = None
        self.last = None

    def post(self, path: str, body: dict | None = None):
        return self.client.post(path, json=body or {}, headers={"X-CSRF": self.token})

    def api(self, tail: str, body: dict | None = None):
        return self.post(f"/api/m/{self.code}/{tail}", body)

    def get(self, tail: str):
        return self.client.get(f"/api/m/{self.code}/{tail}", headers={"X-CSRF": self.token})

    def join(self, name: str = "Guest", pwd: str | None = None, connect: bool = True):
        resp = self.api("join", {"name": name, "pwd": pwd, "e2ee": 1})
        self.last = resp.get_json()
        if resp.status_code == 200 and self.last.get("state") == "in":
            self.identity = self.last["identity"]
            if connect:
                self.api("presence", {"here": True})
        return resp

    def do(self, action: str, **data):
        return self.api("do", {"action": action, **data})
