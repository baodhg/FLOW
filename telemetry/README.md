# flow-stat

Live at `https://flow-stat.dhgb2k5.workers.dev`. Receives the anonymous skill counts that `flow stat share on` sends, and serves the public totals that `flow stat --global` reads. It is not part of the npm package.

## What it stores

One row per install, day, agent and skill: `(id, day, agent, skill, v, os, n)`, where `n` is the number of sessions that used the skill that day (capped at 200) and `id` is a random UUID made on the user's machine. Rows older than 400 days are dropped by a daily cron. The worker does not store IP addresses, and request logging is off (`observability.enabled = false`). `agent` is any short lowercase name (`claude`, `codex`, `gemini`, `agy`, `grok`…), so a new agent needs no server change; a post naming more than 12 agents is refused. Anything outside the schema is rejected with HTTP 400.

## Endpoints

- `POST /v1/usage`: one payload as printed by `flow stat share preview`. At most 64 KB and 600 skill rows, days from the last 31 only, one post per install per hour and roughly 10 per minute per IP address (Cloudflare counts per data centre, so this limit is approximate). Re-sending a day replaces it.
- `DELETE /v1/usage` with `{"id": "<id>"}`: removes every row of that install. `flow stat share forget` calls it.

## Keeping the numbers honest

The client is open source, so anyone can post made-up counts; the server bounds how much one sender can move the totals instead of trying to tell real clients apart:

- at most 200 sessions per install, skill and day, and only the last 31 days;
- at most 5 new installs per IP address per day. The address is kept only as a 128-bit SHA-256 of `ADDRESS_SALT`, the day and the address, so it cannot be linked across days, and those counters are deleted after a day;
- the totals are computed at most once an hour per window (7, 30, 90 or 365 days; other values round up) and kept in `summary_cache`, so reads never scan `usage` on demand.
- `GET /v1/summary?days=30`: totals per skill, split per agent in `agents` (the `claude` and `codex` fields stay for older clients), totals per agent, and the number of installs that shared in that window.

## Deploy

```sh
cd telemetry
npx wrangler login
npx wrangler d1 create flow-stat          # copy database_id into wrangler.toml
npx wrangler d1 execute flow-stat --remote --file schema.sql
openssl rand -hex 32 | npx wrangler secret put ADDRESS_SALT
npx wrangler deploy                        # prints https://flow-stat.<account>.workers.dev
```

Put that URL in `STAT_ENDPOINT` in `lib/stat.mjs` and release. Until then the CLI never asks for consent and never sends anything.

## Deleting someone's data

The user runs `flow stat share forget`. By hand:

```sh
npx wrangler d1 execute flow-stat --remote --command "DELETE FROM usage WHERE id = '<id>'; DELETE FROM installs WHERE id = '<id>'; DELETE FROM summary_cache;"
```
