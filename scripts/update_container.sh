#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
docker compose build --pull
docker compose up -d --force-recreate --remove-orphans
docker compose ps
docker compose logs --tail=20 godeye
