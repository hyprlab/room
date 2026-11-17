"""The database schema, as a fresh install gets it.

tests/snapshots/schema.sql is that schema; a change to it is a change to
every install's database, and once a version has shipped it needs a
migration step. When the first version ships, a database written by it goes
in tests/fixtures/ and a test here boots a copy of it, as the Hyprapp
template's own upgrade test does.
"""

import sqlite3
from contextlib import closing
from pathlib import Path

import mass

HERE = Path(__file__).resolve().parent
SCHEMA = HERE / "snapshots" / "schema.sql"


def boot(data_dir: Path):
    class Upgraded(mass.config.Config):
        TESTING = True
        SQLALCHEMY_DATABASE_URI = f"sqlite:///{data_dir / 'mass.db'}"

    return mass.create_app(Upgraded)


def rows(db_file: Path, query: str) -> list[tuple]:
    with closing(sqlite3.connect(db_file)) as conn:
        return conn.execute(query).fetchall()


def schema(db_file: Path) -> str:
    entries = rows(
        db_file, "SELECT type, name, sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY type, name"
    )
    text = "\n\n".join(f"-- {kind} {name}\n{sql};" for kind, name, sql in entries) + "\n"
    return "\n".join(line.rstrip() for line in text.splitlines()) + "\n"


def columns(db_file: Path) -> dict[str, list[tuple]]:
    tables = [t for (t,) in rows(db_file, "SELECT name FROM sqlite_master WHERE type='table'")]
    return {t: [(c[1], c[2], c[3]) for c in rows(db_file, f"PRAGMA table_info({t})")] for t in sorted(tables)}


def test_booting_twice_changes_nothing(tmp_path, caplog):
    data = tmp_path / "data"
    data.mkdir()
    boot(data)
    first = schema(data / "mass.db")
    caplog.set_level("INFO")
    boot(data)
    assert schema(data / "mass.db") == first and "migrated" not in caplog.text


def test_a_fresh_install_gets_the_recorded_schema(tmp_path):
    fresh = tmp_path / "fresh"
    fresh.mkdir()
    boot(fresh)
    assert schema(fresh / "mass.db") == SCHEMA.read_text()
