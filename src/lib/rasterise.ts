/**
 * Rasterises an SVG document to a PNG data URL, at 2x for crisp text.
 *
 * Uses the webview's own renderer, so the image looks exactly like the app.
 * Covers must already be embedded as data URLs: an external image would taint
 * the canvas and make `toBlob` throw a SecurityError.
 */
export async function svgToPngBase64(svg: string, width: number, height: number): Promise<string> {
  const scale = 2;
  const blob = new Blob([svg], { type: "image/svg+xml;charset=utf-8" });
  const url = URL.createObjectURL(blob);

  try {
    const image = await loadImage(url);

    const canvas = document.createElement("canvas");
    canvas.width = Math.round(width * scale);
    canvas.height = Math.round(height * scale);

    const context = canvas.getContext("2d");
    if (!context) throw new Error("this build cannot rasterise images");

    context.scale(scale, scale);
    context.drawImage(image, 0, 0);

    const png = await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob((result) => {
        if (result) resolve(result);
        else reject(new Error("the image could not be encoded"));
      }, "image/png");
    });

    return await blobToBase64(png);
  } finally {
    URL.revokeObjectURL(url);
  }
}

function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error("the image could not be rendered"));
    image.src = url;
  });
}

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const result = typeof reader.result === "string" ? reader.result : "";
      resolve(result.slice(result.indexOf(",") + 1));
    };
    reader.onerror = () => reject(new Error("the image could not be read"));
    reader.readAsDataURL(blob);
  });
}

/** `everytracker-grade-2026-11-28.png`, from the local date. */
export function exportFileName(mode: string, now = new Date()): string {
  const year = now.getFullYear();
  const month = String(now.getMonth() + 1).padStart(2, "0");
  const day = String(now.getDate()).padStart(2, "0");
  return `everytracker-${mode}-${year}-${month}-${day}.png`;
}
