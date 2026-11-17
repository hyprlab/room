<p align="center">
  <img src="mass/static/img/logo.svg" width="72" alt="MASS logo">
</p>

<h1 align="center">MASS</h1>

<p align="center"><strong>Self-hosted video meetings for up to 50 people.</strong></p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="AGPL-3.0 license"></a>
</p>

MASS is a self-hosted web app that runs in one Docker container with its data
in a single SQLite volume.

## Features

- Accounts with a first-run setup wizard; the first account is the admin
- Light and dark themes that follow the system

## Install with Docker Compose

```sh
curl -O https://raw.githubusercontent.com/hyprlab/mass/main/docker-compose.yml
docker compose up -d
```

Then open http://localhost:8104. The first visit opens the setup wizard.
Configuration is covered in [docs/DOCUMENTATION.md](docs/DOCUMENTATION.md).

## Documentation

| | |
| --- | --- |
| [Documentation](docs/DOCUMENTATION.md) | Configuration, deployment, backups |
| [Architecture](docs/ARCHITECTURE.md) | How the pieces fit, and why |
| [Contributing](docs/CONTRIBUTING.md) | Commits, prose style, tests |
| [Releasing](docs/RELEASING.md) | Versions, the beta and stable channels |
| [Changelog](CHANGELOG.md) | What changed in each release |

## AI notice

MASS is built by a human maintainer who uses generative AI as a development
tool. The maintainer decides what gets built, reviews the results, tests every
release and signs off on everything that ships. Commits are made under the
maintainer's name; the tool is declared here once, for the whole repository,
instead of in a trailer on every commit. The app itself contains no AI and
makes no requests to AI services.

## License

MASS is free software, licensed under the **GNU Affero General Public License
v3.0 or later** ([AGPL-3.0-or-later](LICENSE)).

© 2026 Hyprlab
