export function BrandMark({
  size = 28,
  className = "",
}: {
  size?: number;
  className?: string;
}) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={className}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="wcx-mark" x1="8" y1="6" x2="56" y2="58">
          <stop stopColor="#5EEAD4" />
          <stop offset="0.55" stopColor="#2DD4BF" />
          <stop offset="1" stopColor="#0D9488" />
        </linearGradient>
        <linearGradient id="wcx-shell" x1="8" y1="4" x2="55" y2="61">
          <stop stopColor="#1A2429" />
          <stop offset="1" stopColor="#080B0E" />
        </linearGradient>
      </defs>
      <rect width="64" height="64" rx="15" fill="url(#wcx-shell)" />
      <rect
        x="0.75"
        y="0.75"
        width="62.5"
        height="62.5"
        rx="14.25"
        stroke="#2DD4BF"
        strokeOpacity="0.3"
        strokeWidth="1.5"
      />
      <path
        d="M13 20.5L23.2 43.5L32 28.5L40.8 43.5L51 20.5"
        stroke="url(#wcx-mark)"
        strokeWidth="4.7"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="M22.5 20.5H41.5"
        stroke="#2DD4BF"
        strokeWidth="1.8"
        strokeLinecap="round"
        strokeOpacity="0.62"
      />
      <circle cx="32" cy="32" r="2.4" fill="#5EEAD4" />
      <path
        d="M32 49V54M32 10V15M10 32H15M49 32H54"
        stroke="#2DD4BF"
        strokeWidth="1.4"
        strokeLinecap="round"
        strokeOpacity="0.4"
      />
    </svg>
  );
}

export function BrandWordmark({ compact = false }: { compact?: boolean }) {
  return (
    <div className="flex items-center gap-2.5 min-w-0">
      <BrandMark size={compact ? 26 : 30} />
      <div className="min-w-0 leading-none">
        <div className="flex items-baseline gap-1.5">
          <span className="font-display text-[15px] font-bold tracking-[0.02em] text-[var(--text)]">
            WinCore
          </span>
          <span className="text-[15px] font-bold text-[var(--accent)]">X</span>
        </div>
        {!compact && (
          <div className="mt-1 text-[8.5px] font-semibold tracking-[0.19em] text-[var(--faint)]">
            SYSTEM CONTROL
          </div>
        )}
      </div>
    </div>
  );
}
