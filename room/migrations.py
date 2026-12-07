"""Schema changes for databases created by older versions."""

from flask import Flask

from .models import db


def migrate(app: Flask) -> None:
    """In-place migrations for databases created by older versions.

    Every step inspects the schema first, so it is safe to run on every boot
    and safe to run twice. Add new steps at the end and never edit an old one:
    an install that has already run it will not run it again. A step that makes
    the database unreadable to the previous version is a MAJOR release
    (docs/RELEASING.md).
    """
    from sqlalchemy import inspect

    inspector = inspect(db.engine)

    def columns(table: str) -> set[str]:
        return {c["name"] for c in inspector.get_columns(table)}

    # The steps stay byte for byte as they shipped, so the formatter is told
    # to leave them alone. New steps go at the end, before "fmt: on".
    # fmt: off
    # (The first release's tables are made by create_all; these steps add to them.)
    if "temporary_password" not in columns("users"):
        db.session.execute(db.text("ALTER TABLE users ADD COLUMN temporary_password BOOLEAN NOT NULL DEFAULT 0"))
        db.session.commit()
    # fmt: on
