import { convertFileSrc } from "@tauri-apps/api/core";

/**
 * Builds the URL the webview can load a stored cover from.
 *
 * `coverPath` is stored as a bare file name, never an absolute path, so a
 * library stays portable; the directory comes from the backend at runtime.
 * Returns null outside the Tauri runtime (tests, plain browser), where covers
 * simply do not render.
 */
export function coverUrl(
  coversDir: string | null | undefined,
  coverPath: string | null,
): string | null {
  if (!coversDir || !coverPath) return null;

  const separator = coversDir.endsWith("/") || coversDir.endsWith("\\") ? "" : "/";
  const absolute = `${coversDir}${separator}${coverPath}`;

  try {
    return convertFileSrc(absolute);
  } catch {
    return null;
  }
}
