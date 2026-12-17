import tailwindcss from "@tailwindcss/vite";
import adapter from "@sveltejs/adapter-static";
import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig, loadEnv } from "vite";

export default defineConfig(({ mode }) => ({
	plugins: [
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				// Runes only for app code (CLAUDE.md section 11). Libraries keep their own mode.
				runes: ({ filename }) => (filename.split(/[/\\]/).includes("node_modules") ? undefined : true),
			},
			// SPA: every unknown path falls back to index.html; the client router takes over.
			adapter: adapter({ fallback: "index.html" }),
		}),
	],
	server: {
		// With VITE_API_MODE=http and VITE_API_BASE_URL=/api/v1, the Rust backend is reached
		// through this proxy so the session cookie stays same-origin (no CORS in dev).
		// API_PROXY_TARGET overrides the backend address (default: the backend's BIND_ADDR port).
		proxy: { "/api": loadEnv(mode, ".", "API_").API_PROXY_TARGET || "http://localhost:8080" },
	},
}));
