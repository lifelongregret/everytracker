import type { ReactNode } from "react";
import { useEffect, useRef } from "react";
import { isPerfect, scoreColour } from "../lib/format";
import type { Grade, MediaType, ShowCategory } from "../lib/types";

/* ------------------------------------------------------------------ button */

type ButtonVariant = "primary" | "ghost" | "danger";

export function Button({
  children,
  onClick,
  type = "button",
  variant = "ghost",
  disabled,
  title,
  className = "",
}: {
  children: ReactNode;
  onClick?: () => void;
  type?: "button" | "submit";
  variant?: ButtonVariant;
  disabled?: boolean;
  title?: string;
  className?: string;
}) {
  // libadwaita: raised buttons sit a shade above the surface, suggested ones
  // are solid accent, destructive ones are solid red.
  const styles: Record<ButtonVariant, string> = {
    primary: "bg-accent-500 text-white shadow-sm hover:bg-accent-400 active:bg-accent-500",
    ghost:
      "border border-surface-600 bg-surface-700/60 text-ink-100 shadow-sm hover:bg-surface-700 active:bg-surface-600",
    danger: "bg-[#e01b24] text-white shadow-sm hover:bg-[#c30000] active:bg-[#a50000]",
  };

  return (
    <button
      type={type}
      onClick={onClick}
      disabled={disabled}
      title={title}
      className={`inline-flex h-[34px] items-center gap-1.5 rounded-[6px] px-3 text-sm font-medium transition disabled:cursor-not-allowed disabled:opacity-50 ${styles[variant]} ${className}`}
    >
      {children}
    </button>
  );
}

/* ---------------------------------------------------------------- dropdown */

export interface Option<T extends string> {
  value: T;
  label: string;
}

/**
 * A native select, styled. Native wins over a custom menu here: it is keyboard
 * and screen-reader correct for free, and it already behaves like a dropdown
 * on every platform.
 */
export function Dropdown<T extends string>({
  value,
  options,
  onChange,
  label,
  width = "auto",
}: {
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
  label: string;
  width?: string;
}) {
  return (
    <label className="flex items-center gap-1.5 text-xs text-ink-500">
      <span className="sr-only">{label}</span>
      <select
        aria-label={label}
        value={value}
        onChange={(event) => onChange(event.target.value as T)}
        style={{ width }}
        className="cursor-pointer rounded-md border border-surface-600 bg-surface-800 px-2 py-1.5 text-sm text-ink-100"
      >
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
    </label>
  );
}

/* ------------------------------------------------------------------ badges */

/**
 * Score badge: `8/10`, a bare star for 10, a muted dash when unrated.
 *
 * The colour lives in the badge background (red at 1 → gold at 10) and the text
 * stays dark, so the number is legible on every step of the ramp.
 */
export function ScoreBadge({ rating }: { rating: number | null }) {
  const unrated = rating === null || rating === undefined;
  const background = scoreColour(rating) ?? undefined;

  return (
    <span
      title={unrated ? "Not rated" : `${rating} out of 10`}
      style={{
        backgroundColor: background,
        boxShadow: isPerfect(rating) ? PERFECT_GLOW : undefined,
      }}
      className={`inline-flex h-6 min-w-9 items-center justify-center rounded-md px-1.5 text-xs font-bold tabular-nums ${
        unrated ? "bg-black/55 text-white/45" : "text-[#141414]"
      }`}
    >
      {unrated ? "—" : `${rating}/10`}
    </span>
  );
}

/**
 * Grades are drawn on top of cover art, so these are fixed fills rather than
 * theme tokens: they must stay legible over any photograph, in either theme.
 * S is the best grade, so it is the hottest colour on the board.
 */
export const GRADE_FILLS: Record<Grade, string> = {
  S: "#FF3B5C",
  A: "#FF8A2B",
  B: "#FFC93C",
  C: "#E6F44A",
  F: "#7BE86B",
};

const PERFECT_GLOW = "0 0 12px rgba(255,59,92,0.75)";

export function GradeBadge({ grade }: { grade: Grade | null }) {
  return (
    <span
      title={grade ? `Grade ${grade}` : "Not graded"}
      style={
        grade
          ? {
              backgroundColor: GRADE_FILLS[grade],
              boxShadow: grade === "S" ? PERFECT_GLOW : undefined,
            }
          : undefined
      }
      className={`inline-flex h-6 w-6 items-center justify-center rounded-md text-xs font-bold ${
        grade ? "text-[#141414]" : "bg-black/55 text-white/45"
      }`}
    >
      {grade ?? "—"}
    </span>
  );
}

/* ------------------------------------------------------------------- icons */

/** Four rounded tiles: a grid at 14px is illegible as a glyph. */
export function GridIcon({ className = "h-4 w-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 16 16" className={className} fill="currentColor" aria-hidden="true">
      <rect x="1.5" y="1.5" width="5.5" height="5.5" rx="1.4" />
      <rect x="9" y="1.5" width="5.5" height="5.5" rx="1.4" />
      <rect x="1.5" y="9" width="5.5" height="5.5" rx="1.4" />
      <rect x="9" y="9" width="5.5" height="5.5" rx="1.4" />
    </svg>
  );
}

export function ListIcon({ className = "h-4 w-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 16 16" className={className} fill="currentColor" aria-hidden="true">
      <rect x="1.5" y="2" width="13" height="2" rx="1" />
      <rect x="1.5" y="7" width="13" height="2" rx="1" />
      <rect x="1.5" y="12" width="13" height="2" rx="1" />
    </svg>
  );
}

/**
 * One glyph per media type. Anime and TV share the `show` type but must stay
 * distinguishable on a mixed grid, so they get different marks.
 */
export function MediaIcon({
  mediaType,
  category,
  className = "h-4 w-4",
}: {
  mediaType: MediaType;
  category?: ShowCategory | null;
  className?: string;
}) {
  const common = {
    className,
    viewBox: "0 0 24 24",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.8,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true,
  };

  switch (mediaType) {
    case "game":
      return (
        <svg {...common}>
          <path d="M7 8h10a4 4 0 0 1 3.9 4.9l-.6 3A2.5 2.5 0 0 1 17.9 18l-1.4-.7a2 2 0 0 0-1.8 0l-1 .5a2 2 0 0 1-1.8 0l-1-.5a2 2 0 0 0-1.8 0L7.7 18a2.5 2.5 0 0 1-2.4-2.1l-.6-3A4 4 0 0 1 7 8Z" />
          <path d="M8 11v3M6.5 12.5h3M15.5 11.5h.01M17 13.5h.01" />
        </svg>
      );
    case "book":
      return (
        <svg {...common}>
          <path d="M5 5.5A2.5 2.5 0 0 1 7.5 3H19v15H7.5A2.5 2.5 0 0 0 5 20.5Z" />
          <path d="M5 20.5V5.5" />
        </svg>
      );
    case "movie":
      return (
        <svg {...common}>
          <rect x="3" y="6" width="18" height="12" rx="2" />
          <path d="M7 6v12M17 6v12M3 10h4M3 14h4M17 10h4M17 14h4" />
        </svg>
      );
    case "show":
      return category === "anime" ? (
        <svg {...common}>
          <path d="M12 4.5 13.6 9l4.4 1.6-4.4 1.6L12 16.7l-1.6-4.5L6 10.6 10.4 9Z" />
          <path d="M17.5 16.5l.6 1.6 1.6.6-1.6.6-.6 1.6-.6-1.6-1.6-.6 1.6-.6Z" />
        </svg>
      ) : (
        <svg {...common}>
          <rect x="3" y="6" width="18" height="11" rx="2" />
          <path d="M9 17v3M15 17v3M7 20h10" />
        </svg>
      );
  }
}

/* ------------------------------------------------------------------ dialog */

export function Dialog({
  title,
  subtitle,
  children,
  footer,
  onClose,
  wide,
}: {
  title: string;
  subtitle?: string;
  children: ReactNode;
  footer?: ReactNode;
  onClose: () => void;
  wide?: boolean;
}) {
  const panel = useRef<HTMLDivElement>(null);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKey);
    panel.current?.querySelector<HTMLElement>("input, select, textarea, button")?.focus();
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto bg-black/60 p-6">
      <div
        role="dialog"
        aria-modal="true"
        aria-label={title}
        ref={panel}
        className={`mt-8 w-full ${wide ? "max-w-4xl" : "max-w-2xl"} overflow-hidden rounded-[12px] border border-surface-600 bg-surface-900 shadow-[0_18px_50px_rgba(0,0,0,0.55)]`}
      >
        <header className="flex items-start justify-between gap-4 border-b border-surface-700 bg-surface-800 px-4 py-3">
          <div>
            <h2 className="text-base font-semibold text-ink-100">{title}</h2>
            {subtitle && <p className="mt-0.5 text-xs text-ink-500">{subtitle}</p>}
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close"
            className="rounded-full p-1.5 text-ink-500 transition hover:bg-surface-700 hover:text-ink-100"
          >
            ✕
          </button>
        </header>
        <div className="max-h-[70vh] overflow-y-auto px-4 py-4">{children}</div>
        {footer && (
          <footer className="flex items-center justify-end gap-2 border-t border-surface-700 bg-surface-800 px-4 py-3">
            {footer}
          </footer>
        )}
      </div>
    </div>
  );
}

/* -------------------------------------------------------------- form bits */

export function Field({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <label className="flex min-w-0 flex-col gap-1">
      <span className="text-xs text-ink-500">{label}</span>
      {children}
      {hint && <span className="text-[11px] text-ink-500">{hint}</span>}
    </label>
  );
}

export const inputClass =
  "w-full rounded-[6px] border border-surface-600 bg-surface-800 px-2.5 py-2 text-sm text-ink-100 shadow-sm placeholder:text-ink-500 transition focus:border-accent-500 focus:ring-2 focus:ring-accent-500/25 focus:outline-none";

export function ProgressBar({ ratio }: { ratio: number | null }) {
  if (ratio === null) return null;
  const percent = Math.round(Math.min(1, Math.max(0, ratio)) * 100);
  return (
    <div className="h-2 w-full overflow-hidden rounded-full bg-surface-700" title={`${percent}%`}>
      <div className="h-full rounded-full bg-accent-500" style={{ width: `${percent}%` }} />
    </div>
  );
}
