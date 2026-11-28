import type { AppError } from "./types";

/**
 * Turns whatever crossed the IPC boundary into one readable line.
 *
 * Backend errors arrive as `{ code, message, detail }`; the code is appended so
 * a bug report can say "it said conflict" rather than paraphrasing it.
 */
export function describeError(cause: unknown): string {
  if (typeof cause === "object" && cause !== null) {
    const error = cause as Partial<AppError>;
    if (typeof error.message === "string") {
      return error.code ? `${error.message} (${error.code})` : error.message;
    }
  }
  if (cause instanceof Error) return cause.message;
  return typeof cause === "string" ? cause : String(cause);
}
