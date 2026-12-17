import { Bell, FlaskConical, Gauge, Palette, PlugZap, Settings2, Users } from "@lucide/svelte";

export const SECTIONS = [
	{ id: "general", label: "General", icon: Settings2 },
	{ id: "connection", label: "Proxmox connection", icon: PlugZap },
	{ id: "monitoring", label: "Monitoring", icon: Gauge },
	{ id: "users", label: "User management", icon: Users },
	{ id: "notifications", label: "Notifications", icon: Bell },
	{ id: "appearance", label: "Appearance", icon: Palette },
	{ id: "prototype", label: "Prototype", icon: FlaskConical },
] as const;

export type SectionId = (typeof SECTIONS)[number]["id"];
/** Sections edited through the shared draft and save bar. */
export type FormSection = Extract<SectionId, "general" | "connection" | "monitoring" | "notifications">;
export const FORM_SECTIONS: readonly SectionId[] = ["general", "connection", "monitoring", "notifications"];
