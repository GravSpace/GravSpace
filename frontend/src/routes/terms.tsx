import { createFileRoute } from '@tanstack/react-router'
import { LegalDocumentShell, type LegalSection } from '../components/public/LegalDocumentShell'
import { getPublicSiteConfig } from '../components/public/publicConfig'

export const Route = createFileRoute('/terms')({
  component: TermsOfServicePage,
  head: () => ({
    meta: [
      { title: 'Terms of Service | GravSpace' },
      { name: 'robots', content: 'index, follow' },
      {
        name: 'description',
        content:
          'Terms of Service governing access to the GravSpace object storage platform and Google Drive integration.',
      },
    ],
  }),
})

const EFFECTIVE_DATE = '2026-12-04'

function TermsOfServicePage() {
  const { operatorName, supportEmail, supportHref } = getPublicSiteConfig()

  const sections: LegalSection[] = [
    {
      title: '1. Acceptance of Terms',
      body: (
        <p>
          By accessing or administering this <strong>GravSpace</strong> deployment operated by{' '}
          <strong>{operatorName}</strong>, you agree to comply with these Terms of Service and all
          applicable infrastructure, security, and third-party API terms.
        </p>
      ),
    },
    {
      title: '2. Authorized Use & Account Security',
      body: (
        <ul className="list-disc pl-5 space-y-1.5">
          <li>
            Access to administrative endpoints, S3 buckets, Federation peers, and the encrypted Vault is
            restricted to authorized principals provisioned by the deployment owner.
          </li>
          <li>
            You are responsible for safeguarding IAM access keys, console passwords, vault master keys,
            and JWT secrets configured for your environment.
          </li>
          <li>
            You must not use GravSpace to store illegal content, distribute malware, or attempt
            unauthorized access to connected nodes or accounts.
          </li>
        </ul>
      ),
    },
    {
      title: '3. Google Drive Integration Responsibilities',
      body: (
        <p>
          When enabling the Google Drive Multi-Account Pool, administrators are responsible for using
          only Google accounts they are authorized to connect, maintaining valid Google Cloud OAuth
          credentials, and adhering to Google&apos;s API Terms of Service and storage quota limits.
          You may revoke authorization at any time through GravSpace or your Google Account settings.
        </p>
      ),
    },
    {
      title: '4. Data Ownership & Backups',
      body: (
        <p>
          You retain full ownership and responsibility for all objects, secrets, and synchronized files
          stored through GravSpace. Although GravSpace provides replication queues, soft-delete trash,
          object locks, and resumable restore jobs, operators remain responsible for maintaining
          independent disaster-recovery backups appropriate for their workload.
        </p>
      ),
    },
    {
      title: '5. Disclaimer & Limitation of Liability',
      body: (
        <p>
          GravSpace is provided &ldquo;as is&rdquo; and &ldquo;as available&rdquo; without warranties
          of uninterrupted availability or fitness for a particular purpose. To the maximum extent
          permitted by law, {operatorName} is not liable for indirect, incidental, or consequential
          damages arising from network partitions, third-party Google API outages, or misconfigured
          access policies.
        </p>
      ),
    },
    {
      title: '6. Changes & Support Contact',
      body: (
        <p>
          {operatorName} may update these Terms from time to time by publishing a revised version on
          this page with an updated effective date. Questions may be directed to{' '}
          <a href={supportHref} className="text-[#4FB8B2] hover:underline">
            {supportEmail}
          </a>
          .
        </p>
      ),
    },
  ]

  return (
    <LegalDocumentShell
      activePath="/terms"
      eyebrow="Service Agreement"
      title="Terms of Service"
      summary="Conditions governing use of the GravSpace object storage console, APIs, and Google Drive synchronization tools."
      effectiveDate={EFFECTIVE_DATE}
      sections={sections}
    />
  )
}
