import { createFileRoute } from '@tanstack/react-router'
import { LegalDocumentShell, type LegalSection } from '../components/public/LegalDocumentShell'
import { getPublicSiteConfig } from '../components/public/publicConfig'

export const Route = createFileRoute('/privacy')({
  component: PrivacyPolicyPage,
  head: () => ({
    meta: [
      { title: 'Privacy Policy | GravSpace' },
      { name: 'robots', content: 'index, follow' },
      {
        name: 'description',
        content:
          'Privacy Policy detailing how GravSpace accesses, encrypts, uses, and deletes Google Drive OAuth and storage administration data.',
      },
    ],
  }),
})

const EFFECTIVE_DATE = '2026-12-04'

function PrivacyPolicyPage() {
  const { operatorName, supportEmail, supportHref } = getPublicSiteConfig()

  const sections: LegalSection[] = [
    {
      title: '1. Overview & Data Controller',
      body: (
        <p>
          This Privacy Policy explains how <strong>{operatorName}</strong> operates{' '}
          <strong>GravSpace</strong> and handles data processed through the GravSpace web console,
          S3 storage API, and optional Google Drive Multi-Account Pool integration.
        </p>
      ),
    },
    {
      title: '2. Information We Access & Collect',
      body: (
        <>
          <p>Depending on the features enabled by your administrator, GravSpace processes:</p>
          <ul className="list-disc pl-5 space-y-1.5">
            <li>
              <strong>Console &amp; IAM Account Records:</strong> Administrator or service-account
              usernames, hashed passwords, IAM access keys, attached permission policies, and audit logs.
            </li>
            <li>
              <strong>Google OAuth &amp; Drive Pool Data (Optional):</strong> When an administrator
              explicitly connects a Google account via OAuth 2.0 using scope{' '}
              <code className="font-mono text-[#8DE5DB]">https://www.googleapis.com/auth/drive</code>,
              GravSpace receives your Google account email address, display name, profile avatar URL,
              Drive storage quota metrics, OAuth access/refresh tokens, and file/folder metadata inside
              the configured synchronization folder.
            </li>
            <li>
              <strong>Session Cookies &amp; Operational Logs:</strong> An{' '}
              <code className="font-mono text-[#8DE5DB]">HttpOnly</code> session cookie for authenticated
              console requests, plus server audit and transfer logs used for troubleshooting and recovery.
            </li>
          </ul>
        </>
      ),
    },
    {
      title: '3. How Google User Data Is Used',
      body: (
        <>
          <p>
            Google Drive data and OAuth tokens are used strictly to deliver user-requested storage
            capabilities within GravSpace:
          </p>
          <ul className="list-disc pl-5 space-y-1.5">
            <li>Calculating aggregated Drive storage quota and routing uploads across connected accounts.</li>
            <li>Indexing files under the configured pool root folder so they can be browsed in the console.</li>
            <li>Synchronizing bucket prefixes to Google Drive and restoring selected files back to buckets.</li>
          </ul>
        </>
      ),
    },
    {
      title: '4. Google API Services User Data Policy (Limited Use)',
      body: (
        <p>
          GravSpace&apos;s use and transfer to any other app of information received from Google APIs
          adheres to the{' '}
          <a
            href="https://developers.google.com/terms/api-services-user-data-policy"
            target="_blank"
            rel="noreferrer"
            className="text-[#4FB8B2] hover:underline"
          >
            Google API Services User Data Policy
          </a>
          , including the Limited Use requirements. GravSpace does not sell Google user data, does
          not share Google Drive data with third-party advertisers or data brokers, and does not use
          Google Workspace/Drive data to train generalized AI or ML models.
        </p>
      ),
    },
    {
      title: '5. Storage Security & Retention',
      body: (
        <p>
          Google OAuth client secrets, access tokens, and refresh tokens are encrypted at rest before
          being stored in the local embedded database (<code className="font-mono text-[#8DE5DB]">gdrive.db</code>).
          Secrets stored in the GravSpace Vault are encrypted with AES-256-GCM. Tokens and account
          metadata are retained only while the Google account remains connected to the pool.
        </p>
      ),
    },
    {
      title: '6. Disconnecting & Revoking Access',
      body: (
        <p>
          An administrator may disconnect any linked Google account from <strong>gDrive Pool</strong>{' '}
          at any time to delete stored OAuth tokens and indexed metadata locally. Users can also revoke
          GravSpace&apos;s access at any time from their{' '}
          <a
            href="https://myaccount.google.com/permissions"
            target="_blank"
            rel="noreferrer"
            className="text-[#4FB8B2] hover:underline"
          >
            Google Account Permissions
          </a>{' '}
          settings.
        </p>
      ),
    },
    {
      title: '7. Contact Information',
      body: (
        <p>
          For privacy questions, data deletion requests, or security reports regarding this GravSpace
          deployment, contact <strong>{operatorName}</strong> at{' '}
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
      activePath="/privacy"
      eyebrow="Legal & Data Protection"
      title="Privacy Policy"
      summary="How GravSpace collects, encrypts, uses, and deletes administrative records and Google Drive OAuth data."
      effectiveDate={EFFECTIVE_DATE}
      sections={sections}
    />
  )
}
