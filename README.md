# toml-query

`jq` for TOML. Query, edit, and reformat TOML files from the shell.

```sh
$ toml-query Cargo.toml package.name
example

$ toml-query Cargo.toml dependencies.serde.version
1.0

$ toml-query Cargo.toml 'bin[0].name'
myapp

$ toml-query Cargo.toml --keys dependencies
serde
toml

$ toml-query Cargo.toml --length dependencies
2

$ toml-query Cargo.toml package --format json
{"name":"example","version":"0.1.0","edition":"2021"}

$ toml-query Cargo.toml package.version --edit 0.2.0
```

TOML is ubiquitous in the Rust ecosystem (Cargo.toml), Python (pyproject.toml), Hugo configs, and many Go projects — but there's no scriptable query tool for it the way `jq` handles JSON. `toml-query` fills that gap.

## Features

- **Dot-path queries** with array indexing: `package.name`, `bin[0].name`, `matrix[1][2]`
- **Multiple output formats**: `--format raw` (default, bare scalars for shell capture), `--format json` (pipe into `jq`), `--format toml` (re-serialize the sub-value)
- **`--keys`** — sorted list of a table's keys
- **`--length`** — number of elements in an array or number of keys in a table
- **`--exists`** — pure predicate, exit 0 or 1, no output (handy for `if` guards)
- **`--default VALUE`** — shell-script friendly fallback when the path is missing
- **`--edit VALUE`** with optional `--type int|float|bool|json` — in-place modification
- **Stdin mode** via `-` (for piping `curl https://.../config.toml | toml-query - server.port`)
- Four runtime dependencies: `clap`, `toml`, `serde`, `serde_json`. No unsafe code.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Path found / --exists true / --default used successfully |
| 1 | Path not found / --exists false |
| 2 | Bad arguments, TOML parse error, or type mismatch |

Pair with shell control flow:

```sh
# Version gate
VERSION=$(toml-query Cargo.toml package.version)
[ "$VERSION" = "1.0.0" ] || exit 1

# Conditional
if toml-query Cargo.toml --exists package.metadata.docs.rs; then
    echo "docs.rs config present"
fi

# Fallback
PORT=$(toml-query config.toml server.port --default 8080)
```

## Install

```sh
cargo install --path .
```

Or use Docker (≤15 MB Alpine image):

```sh
docker build -t toml-query .
docker run --rm -v "$PWD":/work toml-query /work/Cargo.toml package.name
```

## Build

```sh
cargo build --release
./target/release/toml-query --help
```

## Test

```sh
cargo test
```

25 integration tests via `assert_cmd`, plus 30+ unit tests across `path`, `query`, and `format` modules.

## License

MIT — see `LICENSE`.

<!-- sen-publish:links -->
## Links

- 📝 dev.to: https://dev.to/sendotltd/i-built-jq-for-toml-because-my-shell-scripts-deserved-better-51ai
<!-- /sen-publish:links -->
