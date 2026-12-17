// Exports one JSON sample per API response from the mock client, for the Rust backend's
// contract tests (backend/tests/fixtures/contract). Run: npm run contract:fixtures
import { mkdir, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const root = fileURLToPath(new URL("..", import.meta.url));
const out = fileURLToPath(new URL("../../backend/tests/fixtures/contract/", import.meta.url));

// Plain Vite (no SvelteKit plugin) is enough to load the TypeScript mock.
const vite = await createServer({ root, configFile: false, logLevel: "error", server: { middlewareMode: true }, appType: "custom" });
try {
  const { createMockApi } = await vite.ssrLoadModule("/src/lib/api/mock/mock-client.ts");
  const api = createMockApi();
  // Long series are trimmed: a few points show the shape.
  const head = (xs, n = 3) => xs.slice(0, n);

  const pending = await api.performPowerAction({ type: "qemu", vmid: 101, node: "pve-01", action: "reboot" });
  let done = pending;
  for (let i = 0; i < 40 && (done.status === "pending" || done.status === "running"); i++) {
    await new Promise((r) => setTimeout(r, 250));
    done = await api.getTask(pending.id);
  }

  const fixtures = {
    connection: await api.getConnection(),
    summary: await api.getSummary(),
    cluster_metrics: head(await api.getClusterMetrics("24h")),
    nodes: await api.listNodes(),
    node_offline: await api.getNode("pve-04"),
    node_metrics: head(await api.getNodeMetrics("pve-01", "1h")),
    instances: await api.listInstances(),
    instance_detail_qemu: await api.getInstance("qemu", 100),
    instance_detail_lxc: await api.getInstance("lxc", 200),
    instance_metrics: head(await api.getInstanceMetrics("qemu", 100, "6h")),
    storage: await api.listStorage(),
    network_interfaces: await api.listNetworkInterfaces(),
    network_metrics: head(await api.getNetworkMetrics("6h")),
    activity: await api.listActivity({ limit: 20 }),
    task_pending: pending,
    task_finished: done,
    settings: await api.getSettings(),
    connection_test: await api.testConnection(),
    users: await api.listUsers(),
  };

  await mkdir(out, { recursive: true });
  for (const [name, value] of Object.entries(fixtures)) {
    await writeFile(`${out}${name}.json`, JSON.stringify(value, null, 2) + "\n");
  }
  console.log(`wrote ${Object.keys(fixtures).length} fixtures to ${out}`);
} finally {
  await vite.close();
}
