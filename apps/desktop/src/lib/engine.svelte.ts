import { listen } from "@tauri-apps/api/event";
import { api, type EngineStatus } from "./api";

/** Estado global del motor de extensiones (Suwayomi en una JVM). */
export const engine = $state<{ status: EngineStatus }>({ status: { state: "starting" } });

export async function watchEngine() {
  await listen<EngineStatus>("engine-status", (e) => {
    engine.status = e.payload;
  });
  engine.status = await api.engineStatus();
}
