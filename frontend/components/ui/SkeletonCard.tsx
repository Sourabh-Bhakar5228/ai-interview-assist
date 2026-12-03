export function SkeletonCard({ lines = 3 }: { lines?: number }) {
  return (
    <div className="animate-pulse space-y-3 rounded-xl border border-slate-800 bg-slate-900/60 p-5">
      <div className="h-4 w-1/3 rounded bg-slate-800" />
      {Array.from({ length: lines }).map((_, i) => (
        <div key={i} className="h-3 w-full rounded bg-slate-800/80" />
      ))}
    </div>
  );
}
