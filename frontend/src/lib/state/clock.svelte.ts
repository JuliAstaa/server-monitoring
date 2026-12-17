import { createSubscriber } from "svelte/reactivity";

/**
 * A shared "now" for relative timestamps ("Updated 12s ago").
 * The interval only runs while something reactive reads `clock.now`.
 */
class Clock {
	#subscribe = createSubscriber((update) => {
		const id = setInterval(update, 5_000);
		return () => clearInterval(id);
	});

	get now(): number {
		this.#subscribe();
		return Date.now();
	}
}

export const clock = new Clock();
