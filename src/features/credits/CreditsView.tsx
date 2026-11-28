import { useEffect, useState } from "react";
import { Logo } from "../../components/Logo";
import { api } from "../../lib/ipc";
import type { ProviderInfo } from "../../lib/types";

interface Props {
  version: string;
}

/**
 * Provider attribution, which is a condition of using some of the data sources:
 * TMDB's terms, for instance, require their notice wherever their data appears.
 */
export function CreditsView({ version }: Props) {
  const [providers, setProviders] = useState<ProviderInfo[]>([]);

  useEffect(() => {
    void api
      .metadataProviders()
      .then((list) => setProviders(list.filter((provider) => !provider.requiresKey || provider.hasKey)))
      .catch(() => setProviders([]));
  }, []);

  return (
    <div className="mx-auto flex h-full max-w-3xl flex-col px-6 py-10">
      <div className="flex items-center gap-4">
        <Logo />
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">EveryTracker</h1>
          <p className="text-sm text-ink-500">
            Version {version} · a local-first tracker for games, books, movies and shows
          </p>
        </div>
      </div>

      <section className="mt-10">
        <h2 className="text-xs uppercase tracking-wide text-ink-500">Data providers</h2>
        {providers.length === 0 ? (
          <p className="mt-2 text-sm text-ink-300">
            No metadata providers are enabled. Every entry in this library was entered by hand.
          </p>
        ) : (
          <ul className="mt-2 flex flex-col gap-3 text-sm text-ink-300">
            {providers.map((provider) => (
              <li key={provider.id}>
                <a
                  href={provider.attribution?.url ?? "#"}
                  target="_blank"
                  rel="noreferrer"
                  className="text-accent-400 hover:underline"
                >
                  {provider.attribution?.label ?? provider.label}
                </a>
                {provider.attribution?.notice && (
                  <p className="mt-0.5 text-xs text-ink-500">{provider.attribution.notice}</p>
                )}
              </li>
            ))}
          </ul>
        )}
      </section>

      <footer className="mt-auto border-t border-surface-800 pt-6 text-xs text-ink-500">
        Copyright © {new Date().getFullYear()} lifelongregret ·{" "}
        <a
          href="https://github.com/lifelongregret/everytracker"
          target="_blank"
          rel="noreferrer"
          className="text-accent-400 hover:underline"
        >
          source code
        </a>
      </footer>
    </div>
  );
}
