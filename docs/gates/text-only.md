---
id: text-only
title: The repository holds text only
enforces: [D-0049]
command: test -z "$(git diff --cached --numstat "$(git hash-object -t tree /dev/null)" | grep '^-')$(git grep -I -l -E 'data:[a-z]+/[a-z0-9.+-]+;base64')"
proven: 2026-12-21
---

# text-only

## What it checks

Git tracks no file that it reads as binary, and no tracked text file holds a `data:` address with base64 data, which is how an image is embedded in an HTML page or in a drawing.

## Proof

On 2026-12-21, a file starting with the signature of a PNG image was staged as `docs/board.png`. The command exited with 1. Then an HTML page holding an image as a `data:` address was staged, then an Excalidraw drawing holding one in its `files`: the command exited with 1 each time, and with 0 once each was removed. A drawing made of shapes only passed. Seen on a local run: the CI job has not been seen failing yet.
