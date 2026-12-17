Redacted Proxmox VE 8 API responses (`{"data": ...}` envelope included) used by the mapper
unit tests and the wiremock integration tests. Addresses are 10.10.0.0/24, names follow the
demo cluster (`calm-lab`, `pve-01..04`). They deliberately include the awkward cases: numbers
sent as strings, an offline node, a paused VM, a template, a shared storage reported once per
node, an unsupported storage plugin, OVS and alias interfaces.
