# StellarAid examples

Standalone examples crate. Check it with:

```bash
cargo test --manifest-path examples/Cargo.toml
```

## `send_and_listen`

`send_and_listen` sends a transaction once and then polls for its result with a
bounded loop. It never polls forever.

Configuration is passed in a `PollPolicy`:

| Field | Default | Meaning |
| --- | --- | --- |
| `max_polls` | `DEFAULT_MAX_POLLS` (40) | Maximum number of listen attempts before giving up |
| `base_backoff_ms` | `BASE_BACKOFF_MS` (250) | Delay after the first attempt |
| `max_backoff_ms` | `MAX_BACKOFF_MS` (8000) | Maximum delay between attempts |

The delay doubles after each miss (`250ms`, `500ms`, `1000ms`, ...) and is
capped at `max_backoff_ms`.

Return values:

- `Ok(value)` when a listen attempt returns `Ok(Some(value))`.
- `Err(ListenError::NotFound { polls })` when all `max_polls` attempts miss.
- `Err(ListenError::Transport(error))` when the send or listen step fails.

To wait longer or shorter, pass a custom policy, for example:

```rust
use stellaraid_examples::{send_and_listen, PollPolicy};

let policy = PollPolicy { max_polls: 10, ..PollPolicy::default() };
let result = send_and_listen(policy, send, listen);
```

A `max_polls` of `0` still sends the transaction and then returns
`ListenError::NotFound { polls: 0 }` without polling.
