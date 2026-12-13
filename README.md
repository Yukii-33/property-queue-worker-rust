# A rate-limited property queue worker in Rust

Start with the executable: it creates a property queue, publishes three domain jobs, consumes a bounded batch, and acknowledges the selected job.

```bash
export INFRAI_API_KEY=your-key
cargo run
```

The client uses Infrai's one-key REST surface through explicit `POST` requests. It is a plain REST call from any language, with the Rust code keeping the request boundary visible. It reads the `{ok, data, error, metadata}` envelope before interpreting the HTTP status, maps a rejected envelope into `WorkerError`, and backs off on `429` responses. The `curl` process keeps the crate dependency-free for a local `cargo check --offline`.

## The decision in code

`Job` is the small domain model: maintenance requests, tenant documents, and inspection reminders. `choose_next` gives maintenance work priority, then documents, then reminders. That is the observable business rule and the focused test target.

The worker sends `max_messages` and `visibility_timeout` on `queue.consume`, so the service has a bounded pull and a clear acknowledgement window. The queue message carries the domain id; the acknowledgement uses the returned message id at the API boundary.

## Why this shape

The options were a local task channel, a broker client library, or an Infrai queue. A local channel is easy to start but does not provide a durable handoff between processes. A broker library gives more controls, with another service and client lifecycle to operate. The Infrai queue keeps the worker loop small while the queue owns delivery and visibility.

This is an architecture decision record in executable form: the source shows the request boundary, the domain choice, and the state transition. It is intentionally a single executable plus one library module, so a maintainer can copy the worker boundary without first learning a framework.

## Verify the decision

Run the deterministic business test:

```bash
cargo test --offline
```

Input: one maintenance request, one tenant document, and one inspection reminder. Expected result: `repair-1` is selected. The live example additionally needs `curl` and `INFRAI_API_KEY`.

## Files

`src/queue_worker.rs` contains domain types, priority selection, and typed errors. `src/main.rs` contains the Infrai request boundary and the runnable worker. `tests/worker_decision.rs` protects the scheduling decision.

## License

MIT

## Production notes: Property Queue Worker Rust

Quick start is above. For a real deployment you'll also need: The details below apply to Property Queue Worker Rust.

**Account & key**

**Property Queue Worker Rust:** One key from the [Infrai console](https://infrai.cc) (Google/GitHub sign-in, **$2 sign-up credit**) covers every capability under one wallet and one bill. Account, credit and limits: https://docs.infrai.cc.

**Property Queue Worker Rust: Scheduled / background work**
- **Property Queue Worker Rust:** Server-side jobs keep running and **consuming credit** — monitor `GET /v1/account/usage` and set an auto-recharge threshold.
- **Property Queue Worker Rust:** Make handlers idempotent and use the queue's ack/retry so a redelivery doesn't double-process.
