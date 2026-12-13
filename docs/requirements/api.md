# REST API

## feat~rest-api~1

A self-describing HTTP API on localhost shall let an AI or local
scripts control the running app: discover targets, open shell and
log-follow tabs, run commands, and read/replace remote files.

**Covers:** creq~rest-api-for-ai~1

**Needs:** req, impl

## req~api-transport~1

The API shall listen on 127.0.0.1 only, on a configurable port
(`AETHERIUM_API_PORT` or 48920..48925 fallback), hand-rolled HTTP/1.1
with JSON responses, and advertise its URL and token location in the
startup log and status bar.

**Covers:** feat~rest-api~1

**Needs:** impl

## req~api-token-auth~1

Every endpoint except the self-describing index and health check shall
require a bearer token persisted in the config directory.

**Covers:** feat~rest-api~1

**Needs:** impl

## req~api-drives-ui-sessions~1

API operations shall run on the UI thread against the visible tabs'
existing SSH sessions — no hidden parallel connections.

**Covers:** feat~rest-api~1

**Needs:** impl

## req~api-posix-paths~1

Remote paths crossing the REST API — the `path` of entries returned by
`GET /files` and the paths accepted by the file endpoints — shall be
POSIX-style (`/` separators) regardless of the client platform, so API
consumers can reuse them verbatim without separator repair.

**Covers:** feat~rest-api~1

**Needs:** impl, utest

## feat~rest-log-collection~1

`POST /logs/collect` shall gather the common Linux logs (kernel ring
buffer, journal, classic /var/log files) from a target into one JSON
response, plus extra files and commands configured in `collect.toml`.

**Covers:** creq~collect-linux-logs~1

**Needs:** req, impl

## req~configurable-log-sources~1

The collection sources shall be a built-in set plus per-source entries
from `collect.toml` in the config directory (`files`, `commands`).
Each source runs independently over the target's session (one exec
channel at a time) and reports its own ok/error/truncated state, with
per-source content capped at 512 KiB.

**Covers:** feat~rest-log-collection~1

**Needs:** impl, utest

## feat~rest-api-opt-in~1

The REST integration shall be available on explicit request without
opening a local HTTP listener during ordinary SSH/SFTP use.

**Covers:** creq~rest-api-only-when-requested~1

**Needs:** req, impl

## req~rest-api-disabled-by-default~1

Startup shall create neither the REST listener nor its bearer token unless
the user passes `--api`, sets `AETHERIUM_API=1` (or `true`), or explicitly
sets `AETHERIUM_API_PORT`. Disabling the API shall not affect terminal,
file-tree, or log-follow functionality.

**Covers:** feat~rest-api-opt-in~1

**Needs:** impl, utest
