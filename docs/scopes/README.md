# Scopes

A scope says where knowledge applies and who has authority over it. See [D-0011](../decisions/D-0011-scopes-carry-authority.md).

One file per scope, named `<id>.md`.

| Key | Required | Value |
| --- | --- | --- |
| `id` | yes | The file name without `.md` |
| `title` | yes | A short name |
| `owners` | yes | List of forge logins who validate knowledge in this scope. At least one |
| `paths` | yes | List of glob patterns, relative to the repository root, where the scope applies. At least one |
| `inherits` | no | The id of the scope it inherits from |

The owners listed here and the entries of `.github/CODEOWNERS` say the same thing in two places. Nothing checks that they agree yet, so change them together.
