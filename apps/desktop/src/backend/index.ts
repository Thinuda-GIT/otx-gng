/** Backend selection.
 *  * Browser preview (`npm run dev`): MockBackend, everything fake.
 *  * Desktop app (Tauri): TauriBackend, real data everywhere (no "Preview data" chip). */
import { isTauri } from "../lib/tauri";
import { MockBackend } from "./mock";
import { TauriBackend } from "./tauri";
import type { Backend } from "./types";

export const mockBackend: MockBackend = isTauri() ? new TauriBackend() : new MockBackend();
export const backend: Backend = mockBackend;
/** True only in the browser preview, where every value is fake. The desktop app uses real data. */
export const isPreviewData = !isTauri();
export const hasRealSystemInfo = backend.kind === "tauri";

export type * from "./types";
