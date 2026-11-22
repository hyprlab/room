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
    # (No steps yet: the first release's tables are made by create_all.)
    # fmt: on
