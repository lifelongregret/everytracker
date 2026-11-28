/**
 * The app mark: three shelf rows, which is what a tier board is.
 *
 * Same geometry as `src-tauri/icons/source.svg`; keep the two in step.
 */
export function Logo({ className = "h-14 w-14" }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 1024 1024"
      className={className}
      role="img"
      aria-label="EveryTracker"
      xmlns="http://www.w3.org/2000/svg"
    >
      <defs>
        <linearGradient id="et-bg" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#161a22" />
          <stop offset="100%" stopColor="#0b0d11" />
        </linearGradient>
        <linearGradient id="et-gold" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0%" stopColor="#f7d27a" />
          <stop offset="100%" stopColor="#e8a92f" />
        </linearGradient>
      </defs>

      <rect width="1024" height="1024" rx="224" fill="url(#et-bg)" />
      <rect
        x="8"
        y="8"
        width="1008"
        height="1008"
        rx="218"
        fill="none"
        stroke="#2e3644"
        strokeWidth="8"
      />
      <rect x="224" y="300" width="576" height="120" rx="44" fill="url(#et-gold)" />
      <rect x="224" y="452" width="432" height="120" rx="44" fill="#eef1f6" fillOpacity="0.92" />
      <rect x="224" y="604" width="320" height="120" rx="44" fill="#5b8cff" />
      <rect x="700" y="604" width="100" height="120" rx="44" fill="#2e3644" />
    </svg>
  );
}
