"""Reading a session's CSRF token the way a browser does."""

import re

CSRF_RE = re.compile(rb'name="csrf" content="([^"]+)"')


def token_for(client) -> str:
    """The session's CSRF token, read out of a page the way a browser would."""
    page = client.get("/login", follow_redirects=True)
    return CSRF_RE.search(page.data).group(1).decode()
