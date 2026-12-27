import { useEffect, useState, type ReactNode } from 'react'
import { Link } from '@tanstack/react-router'
import { ArrowRight } from 'lucide-react'
import { GravSpaceMark } from '../brand/GravSpaceMark'
import { useAuth } from '../../hooks/useAuth'
import { getPublicSiteConfig } from './publicConfig'

interface PublicSiteChromeProps {
  activePath: '/' | '/privacy' | '/terms'
  children: ReactNode
}

export function PublicSiteChrome({ activePath, children }: PublicSiteChromeProps) {
  const { authState } = useAuth()
  const [mounted, setMounted] = useState(false)
  const { operatorName, supportEmail, supportHref } = getPublicSiteConfig()

  useEffect(() => {
    setMounted(true)
  }, [])

  const isConsoleReady = mounted && authState.isAuthenticated
  const ctaTo = isConsoleReady ? '/admin/dashboard' : '/login'
  const ctaLabel = isConsoleReady ? 'Open Console' : 'Sign In'

  return (
    <div
      className="min-h-screen flex flex-col bg-[#090F12] text-[#F1F5F4]"
      style={{
        backgroundImage:
          'linear-gradient(to right, rgba(141, 229, 219, 0.03) 1px, transparent 1px), linear-gradient(to bottom, rgba(141, 229, 219, 0.03) 1px, transparent 1px)',
        backgroundSize: '48px 48px',
      }}
    >
      <header className="sticky top-0 z-20 border-b border-[#8DE5DB]/12 bg-[#090F12]/95">
        <div className="max-w-5xl mx-auto px-4 sm:px-6 h-16 flex items-center justify-between gap-4">
          <Link to="/" className="flex items-center gap-2.5 min-w-0">
            <GravSpaceMark variant="tile" size={32} className="w-8 h-8 rounded-lg ring-1 ring-[#8DE5DB]/20 shrink-0" />
            <div className="min-w-0">
              <span className="text-sm font-semibold tracking-tight text-[#F1F5F4] block leading-tight">
                GravSpace
              </span>
              <span className="text-[11px] text-[#8DA5A2] hidden sm:block leading-tight">
                Object Storage &amp; Sync Platform
              </span>
            </div>
          </Link>

          <nav aria-label="Public site navigation" className="flex items-center gap-4 sm:gap-6 text-xs">
            <Link
              to="/"
              className={activePath === '/' ? 'text-[#4FB8B2] font-medium' : 'text-[#9BB0AD] hover:text-[#F1F5F4] transition-colors'}
            >
              Overview
            </Link>
            <Link
              to="/privacy"
              className={activePath === '/privacy' ? 'text-[#4FB8B2] font-medium' : 'text-[#9BB0AD] hover:text-[#F1F5F4] transition-colors'}
            >
              Privacy
            </Link>
            <Link
              to="/terms"
              className={activePath === '/terms' ? 'text-[#4FB8B2] font-medium' : 'text-[#9BB0AD] hover:text-[#F1F5F4] transition-colors'}
            >
              Terms
            </Link>
            <Link
              to={ctaTo}
              rel="nofollow"
              className="h-8 px-3.5 rounded-lg bg-[#4FB8B2] hover:bg-[#60D7CF] text-[#081316] text-xs font-semibold inline-flex items-center gap-1.5 transition-colors shrink-0"
            >
              <span>{ctaLabel}</span>
              <ArrowRight className="w-3.5 h-3.5" aria-hidden="true" />
            </Link>
          </nav>
        </div>
      </header>

      <main className="flex-1 w-full max-w-5xl mx-auto px-4 sm:px-6 py-10 sm:py-14">
        {children}
      </main>

      <footer className="border-t border-[#8DE5DB]/12 bg-[#090F12]">
        <div className="max-w-5xl mx-auto px-4 sm:px-6 py-6 flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4 text-xs text-[#8DA5A2]">
          <div className="space-y-1">
            <p className="text-[#CFE0DE] font-medium">
              {operatorName} · GravSpace Object Storage
            </p>
            <p>
              Support:{' '}
              <a href={supportHref} className="text-[#4FB8B2] hover:underline">
                {supportEmail}
              </a>
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-5">
            <Link to="/" className="hover:text-[#F1F5F4] transition-colors">
              Home
            </Link>
            <Link to="/privacy" className="hover:text-[#F1F5F4] transition-colors">
              Privacy Policy
            </Link>
            <Link to="/terms" className="hover:text-[#F1F5F4] transition-colors">
              Terms of Service
            </Link>
            <Link to="/login" rel="nofollow" className="hover:text-[#F1F5F4] transition-colors">
              Admin Sign In
            </Link>
          </div>
        </div>
      </footer>
    </div>
  )
}
