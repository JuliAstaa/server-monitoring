# API contract

Verbatim copies of the frontend files that define the API. The frontend is the source of truth.

- `types.ts`: every request/response type.
- `http-client.ts`: the endpoint list (header comment).
- `errors.ts`: `ApiErrorCode`.

`cargo test` fails when these copies drift from `frontend/src/lib/api/`, and when the Rust DTOs
in `src/domain/` stop matching the response samples in `tests/fixtures/contract/`.

After a contract change (approved by the user):

```bash
cp ../frontend/src/lib/api/{types.ts,http-client.ts,errors.ts} docs/contract/
(cd ../frontend && npm run contract:fixtures)   # regenerate the response samples
cargo test
```
