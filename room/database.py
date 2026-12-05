"""How every SQLite connection is set up.

Registered on import (models.py imports this), for every engine in the
process: WAL lets the web threads read while the worker writes; busy_timeout
makes a writer wait for the lock instead of failing at once; SQLite leaves
foreign keys off unless asked.
"""

from flask import has_request_context, request
from sqlalchemy import event
from sqlalchemy.engine import Engine


@event.listens_for(Engine, "connect")
def _sqlite_pragmas(dbapi_conn, _record):
    if type(dbapi_conn).__module__.startswith("sqlite3"):
        cur = dbapi_conn.cursor()
        cur.execute("PRAGMA journal_mode=WAL")
        cur.execute("PRAGMA synchronous=NORMAL")
        cur.execute("PRAGMA busy_timeout=5000")
        cur.execute("PRAGMA foreign_keys=ON")
        cur.close()
        # The sqlite3 driver starts transactions its own way, which breaks
        # SAVEPOINT: releasing one would commit it. With the driver's handling
        # off, SQLAlchemy begins each transaction itself (below), and
        # db.session.begin_nested() rolls back as it should.
        dbapi_conn.isolation_level = None


def _writes() -> bool:
    """Whether this transaction may write: anything but a page or a GET call.
    A transaction that reads and then writes must hold the write lock from
    its start. Begun deferred, it fails at once ("database is locked", with
    no wait) when another writer commits in between, as LiveKit's webhook
    and the app's presence call do when someone connects."""
    return not (has_request_context() and request.method in ("GET", "HEAD"))


@event.listens_for(Engine, "begin")
def _sqlite_begin(conn):
    if conn.dialect.name == "sqlite":
        conn.exec_driver_sql("BEGIN IMMEDIATE" if _writes() else "BEGIN")
