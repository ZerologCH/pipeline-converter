import { Cpu, Lock, ShieldCheck } from 'lucide-react';
import type { Lang } from '../types';
import { TRANSLATIONS } from '../i18n/translations';

export function TrustPillars({ lang }: { lang: Lang }) {
  const tr = TRANSLATIONS[lang];

  const pillars = [
    {
      icon: <Cpu className="h-4 w-4 text-foreground" aria-hidden="true" />,
      title: tr.pillar1Title,
      desc: tr.pillar1Desc,
    },
    {
      icon: <Lock className="h-4 w-4 text-foreground" aria-hidden="true" />,
      title: tr.pillar2Title,
      desc: tr.pillar2Desc,
    },
    {
      icon: <ShieldCheck className="h-4 w-4 text-foreground" aria-hidden="true" />,
      title: tr.pillar3Title,
      desc: tr.pillar3Desc,
    },
  ];

  return (
    <section
      aria-label="Core guarantees"
      className="mx-auto mt-10 grid max-w-[960px] grid-cols-1 gap-5 sm:grid-cols-3"
    >
      {pillars.map((pillar) => (
        <div key={pillar.title} className="flex flex-col items-center text-center px-2">
          <div className="mb-3 flex h-10 w-10 items-center justify-center rounded-xl border border-border bg-card">
            {pillar.icon}
          </div>
          <h2 className="text-sm font-semibold text-foreground">{pillar.title}</h2>
          <p className="mt-1 text-xs leading-relaxed text-muted-foreground">{pillar.desc}</p>
        </div>
      ))}
    </section>
  );
}
