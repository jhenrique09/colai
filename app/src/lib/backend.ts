// The one place that decides between the real Tauri backend and the browser mock.
// Screens and components import `api`/`events` from here, never from api.ts directly.

import { api as realApi, events as realEvents } from "./api";
import { mockApi, mockEvents } from "./mock";

export const isTauri = "__TAURI_INTERNALS__" in window;

export const api: typeof realApi = isTauri ? realApi : mockApi;
export const events: typeof realEvents = isTauri ? realEvents : mockEvents;
