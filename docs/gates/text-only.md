---
id: text-only
title: The repository holds text only
enforces: [D-0049]
command: test -z "$(git diff --cached --numstat "$(git hash-object -t tree /dev/null)" | grep '^-')$(git grep -I -l -i -E 'data:[a-z0-9.+/;=-]*;base64')"
proven: 2026-12-23
---

# text-only

## What it checks

Git tracks no file that it reads as binary, and no tracked text file holds a `data:` address with base64 data, which is how an image or a font is embedded in an HTML page, a style sheet or a drawing. The address is found whatever its media type, its parameters and its letter case. An address that carries text, such as an SVG image written as `utf8`, passes: it is text.

## Proof

On 2026-12-23, a file starting with the signature of a PNG image was staged as `docs/board.png`. The command exited with 1. Then six text files were staged one after the other, each holding one base64 address: a PNG image, an SVG image with a `charset` parameter, an address in capital letters, an address with no media type, a font in a style sheet, and the `dataURL` of an Excalidraw drawing. The command exited with 1 each time, and with 0 once each was removed. A line that names base64 and a `data:` address apart, and an SVG image written as `utf8`, passed. Seen on a local run: the CI job has not been seen failing yet.

The first version of the command, proven on 2026-12-21, asked for a media type right before `;base64` and in small letters. A review on 2026-12-23 showed that it let four of those six forms through.
