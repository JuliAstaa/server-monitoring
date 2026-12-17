import type { QueryClient } from "@tanstack/svelte-query";
import { api } from "#lib/api/client.js";
import { mockControls, SCENARIOS, type MockScenario } from "#lib/api/mock/mock-client.js";

export { SCENARIOS, type MockScenario };

/**
 * Prototype-only scenario controls (mock mode only). Mirrors the module-level
 * `mockControls` store from the ported mock client into Svelte runes state.
 */
class MockControlsState {
	readonly enabled = api.mode === "mock";
	scenario = $state<MockScenario>(mockControls.get().scenario);
	failOperations = $state(mockControls.get().failOperations);

	constructor() {
		mockControls.subscribe(() => {
			const s = mockControls.get();
			this.scenario = s.scenario;
			this.failOperations = s.failOperations;
		});
	}

	get isDefault() {
		return this.scenario === "healthy" && !this.failOperations;
	}

	/** Switching scenario resets every query so loading/empty/error states show immediately. */
	setScenario(s: MockScenario, qc: QueryClient) {
		mockControls.set({ scenario: s });
		qc.resetQueries();
	}

	setFailOperations(v: boolean) {
		mockControls.set({ failOperations: v });
	}

	reset(qc: QueryClient) {
		mockControls.set({ failOperations: false });
		this.setScenario("healthy", qc);
	}
}

export const mock = new MockControlsState();
