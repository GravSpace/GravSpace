import { Link } from '@tanstack/react-router'
import { ArrowRight, Database, FolderSync, HardDrive, KeyRound, Lock, ShieldCheck } from 'lucide-react'
import { useEffect, useState } from 'react'
import { useAuth } from '../../hooks/useAuth'

const CAPABILITIES = [
  {
    icon: Database,
    title: 'S3-Compatible Object Storage',
    description:
      'Manage buckets, prefixes, multipart uploads, object versioning, object locks, and presigned URLs through a standard S3 API and web console.',
  },
  {
    icon: FolderSync,
    title: 'Cross-Server Cluster Federation',
    description:
      'Replicate buckets and prefixes across GravSpace nodes with one-way or two-way sync rules, startup recovery, and a persistent retry outbox.',
  },
  {
    icon: HardDrive,
    title: 'Google Drive Multi-Account Pool',
    description:
      'Connect authorized Google Drive accounts via OAuth 2.0 to aggregate quota, mirror bucket prefixes, index Drive files, and run resumable restores back to S3 buckets.',
  },
  {
    icon: KeyRound,
    title: 'Encrypted Vault & IAM Access Control',
    description:
      'Store secrets encrypted with AES-256-GCM, enforce just-in-time PAM approvals, and scope API credentials with fine-grained S3 and admin policies.',
  },
] as const

export function PublicHomeSections() {
  const { authState } = useAuth()
  const [mounted, setMounted] = useState(false)

  useEffect(() => {
    setMounted(true)
  }, [])

  const isConsoleReady = mounted && authState.isAuthenticated

  return (
    <div className="space-y-12">
      <section className="rounded-2xl border border-[#8DE5DB]/15 bg-[#101D22] p-6 sm:p-10">
        <div className="max-w-3xl space-y-5">
          <div className="inline-flex items-center gap-2 rounded-full border border-[#4FB8B2]/30 bg-[#4FB8B2]/10 px-3 py-1 text-xs font-medium text-[#8DE5DB]">
            <ShieldCheck className="w-3.5 h-3.5 text-[#4FB8B2]" aria-hidden="true" />
            <span>Self-hosted S3 storage, replication, and Google Drive pool</span>
          </div>

          <h1 className="text-3xl sm:text-4xl font-semibold tracking-tight text-[#F1F5F4] leading-tight">
            Unified object storage, cluster federation, and encrypted secrets management.
          </h1>

          <p className="text-sm sm:text-base text-[#9BB0AD] leading-relaxed">
            GravSpace provides an S3-compatible storage engine with an administrative web console
            for bucket management, cross-node synchronization, AES-256-GCM secret storage, and
            optional Google Drive pool backup and restore via Google OAuth 2.0.
          </p>

          <div className="flex flex-wrap items-center gap-3 pt-1">
            <Link
              to={isConsoleReady ? '/admin/dashboard' : '/login'}
              rel="nofollow"
              className="h-10 px-5 rounded-lg bg-[#4FB8B2] hover:bg-[#60D7CF] text-[#081316] text-sm font-semibold inline-flex items-center gap-2 transition-colors"
            >
              <span>{isConsoleReady ? 'Open Admin Console' : 'Sign in to Console'}</span>
              <ArrowRight className="w-4 h-4" aria-hidden="true" />
            </Link>
            <Link
              to="/privacy"
              className="h-10 px-4 rounded-lg border border-[#8DE5DB]/20 bg-[#0A1317] hover:border-[#8DE5DB]/40 text-[#CFE0DE] text-sm font-medium inline-flex items-center transition-colors"
            >
              Privacy Policy
            </Link>
            <Link
              to="/terms"
              className="h-10 px-4 rounded-lg border border-[#8DE5DB]/20 bg-[#0A1317] hover:border-[#8DE5DB]/40 text-[#CFE0DE] text-sm font-medium inline-flex items-center transition-colors"
            >
              Terms of Service
            </Link>
          </div>
        </div>
      </section>

      <section aria-labelledby="capabilities-heading" className="space-y-5">
        <div className="space-y-1">
          <h2 id="capabilities-heading" className="text-lg font-semibold text-[#F1F5F4]">
            Core Platform Capabilities
          </h2>
          <p className="text-xs sm:text-sm text-[#8DA5A2]">
            Designed for infrastructure teams managing private S3 buckets, replicas, and cloud backups.
          </p>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          {CAPABILITIES.map((item) => {
            const Icon = item.icon
            return (
              <div
                key={item.title}
                className="rounded-xl border border-[#8DE5DB]/15 bg-[#101D22] p-5 space-y-2.5"
              >
                <div className="w-9 h-9 rounded-lg border border-[#4FB8B2]/25 bg-[#4FB8B2]/10 flex items-center justify-center text-[#4FB8B2]">
                  <Icon className="w-4 h-4" aria-hidden="true" />
                </div>
                <h3 className="text-sm font-semibold text-[#F1F5F4]">{item.title}</h3>
                <p className="text-xs sm:text-sm text-[#9BB0AD] leading-relaxed">{item.description}</p>
              </div>
            )
          })}
        </div>
      </section>

      <section
        aria-labelledby="oauth-disclosure-heading"
        className="rounded-xl border border-[#8DE5DB]/15 bg-[#101D22] p-6 flex flex-col sm:flex-row sm:items-center justify-between gap-5"
      >
        <div className="space-y-1.5 max-w-2xl">
          <div className="flex items-center gap-2 text-sm font-semibold text-[#F1F5F4]">
            <Lock className="w-4 h-4 text-[#4FB8B2]" aria-hidden="true" />
            <h2 id="oauth-disclosure-heading">Google Drive OAuth Integration &amp; Data Protection</h2>
          </div>
          <p className="text-xs sm:text-sm text-[#9BB0AD] leading-relaxed">
            When an administrator explicitly connects a Google Drive account, GravSpace requests
            access solely to manage the configured synchronization folder, query storage quota,
            and transfer files between authorized buckets and Google Drive. OAuth tokens are
            encrypted at rest and never shared with third parties.
          </p>
        </div>
        <div className="flex items-center gap-3 shrink-0">
          <Link
            to="/privacy"
            className="text-xs font-semibold text-[#4FB8B2] hover:underline whitespace-nowrap"
          >
            Read Privacy Policy
          </Link>
          <span className="text-[#526B69]" aria-hidden="true">·</span>
          <Link
            to="/terms"
            className="text-xs font-semibold text-[#4FB8B2] hover:underline whitespace-nowrap"
          >
            Read Terms
          </Link>
        </div>
      </section>
    </div>
  )
}
