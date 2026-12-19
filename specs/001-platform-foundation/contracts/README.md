# API contract

The single authoritative contract is generated from the Rust API and committed at
[`packages/api-client/openapi.json`](../../../packages/api-client/openapi.json)
(research R3). Regenerate it with `make contract`; CI fails on drift (`make contract-check`).

The design-time `openapi.yaml` that lived here was planning input only and has been retired to
avoid a second, competing contract.
