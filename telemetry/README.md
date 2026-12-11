# flow-stat

Live at `https://flow-stat.dhgb2k5.workers.dev`. Receives the anonymous skill counts that `flow stat share on` sends, and serves the public totals that `flow stat --global` reads. It is not part of the npm package.

## What it stores

One row per install, day, agent and skill: `(id, day, agent, skill, v, os, n)`, where `n` is the number of sessions that used the skill that day and `id` is a random UUID made on the user's machine. The worker does not store IP addresses, and request logging is off (`observability.enabled = false`). `agent` is any short lowercase name (`claude`, `codex`, `gemini`, `agy`, `grok`…), so a new agent needs no server change; a post naming more than 12 agents is refused. Anything outside the schema is rejected with HTTP 400.

## Endpoints

- `POST /v1/usage`: one payload as printed by `flow stat share preview`. At most 64 KB, one post per install per hour and roughly 10 per minute per IP address (Cloudflare counts per data centre, so this limit is approximate). The IP is used only as the counter key in Cloudflare's rate limiter and is never written to the database. Re-sending a day replaces it.
- `GET /v1/summary?days=30`: totals per skill, split per agent in `agents` (the `claude` and `codex` fields stay for older clients), totals per agent, and the number of installs that shared in that window.

## Deploy

```sh
cd telemetry
npx wrangler login
npx wrangler d1 create flow-stat          # copy database_id into wrangler.toml
npx wrangler d1 execute flow-stat --remote --file schema.sql
npx wrangler deploy                        # prints https://flow-stat.<account>.workers.dev
```

Put that URL in `STAT_ENDPOINT` in `lib/stat.mjs` and release. Until then the CLI never asks for consent and never sends anything.

## Deleting someone's data

```sh
npx wrangler d1 execute flow-stat --remote --command "DELETE FROM usage WHERE id = '<id>'; DELETE FROM installs WHERE id = '<id>';"
```
