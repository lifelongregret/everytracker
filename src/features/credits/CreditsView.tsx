import { useEffect, useState } from "react";
import { api } from "../../lib/ipc";
import type { ProviderInfo } from "../../lib/types";

interface Props {
  version: string;
}

/**
 * The Credits tab is a licensing requirement, not decoration: GPL-3.0 needs the
 * copyright and warranty notice, and every metadata provider will require its
 * own attribution here. Only providers that are actually enabled are listed, so
 * the app never claims data it is not fetching.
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
    <div className="mx-auto max-w-3xl px-6 py-10">
      <div className="flex items-center gap-4">
        <div className="flex h-14 w-14 items-center justify-center rounded-xl border border-surface-700 bg-surface-800 text-2xl">
          ▦
        </div>
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">EveryTracker</h1>
          <p className="text-sm text-ink-500">
            Version {version} · a local-first tracker for games, books, movies and shows
          </p>
        </div>
      </div>

      <section className="mt-10">
        <h2 className="text-xs uppercase tracking-wide text-ink-500">Licence</h2>
        <p className="mt-2 text-sm leading-6 text-ink-300">
          EveryTracker is free software: you can redistribute it and/or modify it under the terms of
          the GNU General Public License as published by the Free Software Foundation, either version
          3 of the License, or (at your option) any later version.
        </p>
        <p className="mt-2 text-sm leading-6 text-ink-300">
          It is distributed in the hope that it will be useful, but <strong>without any warranty</strong>;
          without even the implied warranty of merchantability or fitness for a particular purpose.
          See the GNU General Public License for more details.
        </p>
        <p className="mt-2 text-sm text-ink-500">
          Copyright © 2026 lifelongregret ·{" "}
          <a
            href="https://github.com/lifelongregret/everytracker"
            target="_blank"
            rel="noreferrer"
            className="text-accent-400 hover:underline"
          >
            source code
          </a>
        </p>
      </section>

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
        <p className="mt-3 text-xs text-ink-500">
          Only providers you have actually enabled are listed, so this app never claims data it is
          not fetching.
        </p>
      </section>

      <section className="mt-10">
        <h2 className="text-xs uppercase tracking-wide text-ink-500">Your data</h2>
        <p className="mt-2 text-sm leading-6 text-ink-300">
          EveryTracker has no account, no sync and no telemetry. Your library is a single SQLite
          file on this machine, and nothing leaves it unless you export it.
        </p>
      </section>
    </div>
  );
}
