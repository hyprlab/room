"""End-to-end encryption's server side: a public key shown to the room,
sealed keys passed along unopened, and no way in for an app that can't
encrypt."""

import pytest

PUB = "B" + "A" * 86
SEALED = "k" * 80


def test_an_app_that_cant_encrypt_is_turned_away(host):
    resp = host.client.post(
        f"/api/m/{host.code}/join", json={"name": "Old app"}, headers={"X-CSRF": host.token}
    )
    assert resp.status_code == 426 and "end-to-end encrypted" in resp.get_json()["error"]


def test_my_public_key_is_shown_to_the_room(host, lk):
    assert host.api("e2ee", {"pub": PUB}).get_json() == {"ok": True}
    shown = lk.bodies("UpdateParticipant")[-1]
    assert shown["identity"] == host.identity and shown["attributes"] == {"e2ee": PUB}


@pytest.mark.parametrize("pub", ["", "short", "not base64!" * 8, "A" * 201])
def test_a_public_key_must_look_like_one(host, pub):
    assert host.api("e2ee", {"pub": pub}).status_code == 400


def test_sealed_keys_go_to_each_person_alone(host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    keys = [{"to": bo.identity, "key": SEALED}, {"to": cy.identity, "key": SEALED + "x"}]
    assert host.api("e2ee/keys", {"n": 3, "pub": PUB, "keys": keys}).get_json() == {"ok": True}
    sent = lk.sent("e2ee-key")
    assert [(m["key"], to) for m, to, _ in sent] == [(SEALED, [bo.identity]), (SEALED + "x", [cy.identity])]
    assert all(m["from"] == host.identity and m["n"] == 3 and m["pub"] == PUB for m, _, _ in sent)


@pytest.mark.parametrize(
    "body",
    [
        {"n": 16, "pub": PUB, "keys": [{"to": "x", "key": SEALED}]},
        {"n": 0, "pub": "", "keys": [{"to": "x", "key": SEALED}]},
        {"n": 0, "pub": PUB, "keys": []},
        {"n": 0, "pub": PUB, "keys": ["nope"]},
        {"n": 0, "pub": PUB, "keys": [{"to": "nobody", "key": SEALED}]},
    ],
)
def test_sealed_keys_are_checked(host, guest, body):
    assert host.api("e2ee/keys", body).status_code == 400


def test_no_key_to_myself_or_someone_gone(host, guest):
    bo = guest("Bo")
    assert (
        host.api(
            "e2ee/keys", {"n": 0, "pub": PUB, "keys": [{"to": host.identity, "key": SEALED}]}
        ).status_code
        == 400
    )
    bo.api("do", {"action": "leave"})
    assert (
        host.api("e2ee/keys", {"n": 0, "pub": PUB, "keys": [{"to": bo.identity, "key": SEALED}]}).status_code
        == 400
    )
