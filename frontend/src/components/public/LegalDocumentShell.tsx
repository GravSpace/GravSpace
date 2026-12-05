import { Link } from '@tanstack/react-router'
import { ArrowLeft } from 'lucide-react'
import type { ReactNode } from 'react'
import { PublicSiteChrome } from './PublicSiteChrome'

export interface LegalSection {
  title: string
  body: ReactNode
}

interface LegalDocumentShellProps {
  activePath: '/privacy' | '/terms'
  eyebrow: string
  title: string
  summary: string
  effectiveDate: string
  sections: LegalSection[]
}

export function LegalDocumentShell({
  activePath,
  eyebrow,
  title,
  summary,
  effectiveDate,
  sections,
}: LegalDocumentShellProps) {
  return (
    <PublicSiteChrome activePath={activePath}>
      <article className="max-w-3xl space-y-6">
        <div className="space-y-3 border-b border-[#8DE5DB]/15 pb-6">
          <Link
            to="/"
            className="inline-flex items-center gap-1.5 text-xs text-[#8DA5A2] hover:text-[#4FB8B2] transition-colors"
          >
            <ArrowLeft className="w-3.5 h-3.5" aria-hidden="true" />
            Back to GravSpace overview
          </Link>
          <p className="text-xs font-medium text-[#4FB8B2]">{eyebrow}</p>
          <h1 className="text-2xl sm:text-3xl font-semibold tracking-tight text-[#F1F5F4]">{title}</h1>
          <p className="text-sm text-[#9BB0AD] leading-relaxed">{summary}</p>
          <p className="text-xs font-mono text-[#69827F]">Effective date: {effectiveDate}</p>
        </div>

        <div className="space-y-5">
          {sections.map((section) => (
            <section
              key={section.title}
              className="rounded-xl border border-[#8DE5DB]/15 bg-[#101D22] p-5 sm:p-6 space-y-2.5"
            >
              <h2 className="text-base font-semibold text-[#F1F5F4]">{section.title}</h2>
              <div className="text-xs sm:text-sm text-[#9BB0AD] leading-relaxed space-y-2">
                {section.body}
              </div>
            </section>
          ))}
        </div>
      </article>
    </PublicSiteChrome>
  )
}
