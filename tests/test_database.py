"""How transactions begin: a request that may write holds the write lock
from the start, so two writers queue instead of one failing at once."""

from room.database import _writes


def test_a_post_begins_holding_the_write_lock(app):
    with app.test_request_context("/api/m/1/presence", method="POST"):
        assert _writes()
    with app.test_request_context("/meetings", method="GET"):
        assert not _writes()


def test_work_outside_a_request_may_write(app):
    with app.app_context():
        assert _writes()


def test_two_writers_wait_for_each_other(app, admin):
    """The race that failed: read, then write, while another writer commits."""
    import threading

    from room.models import User, db

    errors = []

    def write(name):
        with app.test_request_context("/x", method="POST"):
            try:
                user = User.query.filter_by(username="admin@example.com").one()
                user.name = name
                db.session.commit()
            except Exception as err:  # noqa: BLE001  (the test reports any failure)
                errors.append(err)
            finally:
                db.session.remove()

    threads = [threading.Thread(target=write, args=(f"Ada {n}",)) for n in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert errors == []
