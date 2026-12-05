// @vitest-environment jsdom
import { cleanup, render, screen } from '@testing-library/react'
import type { ReactNode } from 'react'
import { afterEach, describe, expect, test, vi } from 'vitest'

const mockAuthState = {
  isAuthenticated: false,
  isMaster: false,
  username: null as string | null,
  accessKeyId: null as string | null,
  policies: [] as string[],
}

vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, className }: { to: string; children: ReactNode; className?: string }) => (
    <a href={to} className={className}>
      {children}
    </a>
  ),
  createFileRoute: () => (options: { component: () => ReactNode }) => ({ options }),
}))

vi.mock('../hooks/useAuth', () => ({
  useAuth: () => ({ authState: mockAuthState }),
}))

import { Route as HomeRoute } from '../routes/index'
import { Route as PrivacyRoute } from '../routes/privacy'
import { Route as TermsRoute } from '../routes/terms'
import { AppDomainUrlsBox } from '../components/gdrive/AppDomainUrlsBox'

afterEach(() => {
  cleanup()
  mockAuthState.isAuthenticated = false
  vi.restoreAllMocks()
})

describe('Public Google OAuth App Domain pages', () => {
  test('Home page / renders GravSpace overview, capabilities, legal links, and Sign In when logged out', () => {
    const HomePage = (HomeRoute as unknown as { options: { component: () => ReactNode } }).options.component
    render(<HomePage />)

    expect(screen.getAllByText(/GravSpace/i).length).toBeGreaterThan(0)
    expect(screen.getByText('S3-Compatible Object Storage')).toBeTruthy()
    expect(screen.getByText('Google Drive Multi-Account Pool')).toBeTruthy()

    const privacyLinks = screen.getAllByRole('link', { name: /Privacy/i })
    expect(privacyLinks.some((el) => el.getAttribute('href') === '/privacy')).toBe(true)

    const termsLinks = screen.getAllByRole('link', { name: /Terms/i })
    expect(termsLinks.some((el) => el.getAttribute('href') === '/terms')).toBe(true)

    const signInLinks = screen.getAllByRole('link', { name: /Sign In/i })
    expect(signInLinks.some((el) => el.getAttribute('href') === '/login')).toBe(true)
  })

  test('Home page / switches CTA to Open Console when authenticated', () => {
    mockAuthState.isAuthenticated = true
    const HomePage = (HomeRoute as unknown as { options: { component: () => ReactNode } }).options.component
    render(<HomePage />)

    const consoleLinks = screen.getAllByRole('link', { name: /Open .*Console/i })
    expect(consoleLinks.some((el) => el.getAttribute('href') === '/admin/dashboard')).toBe(true)
  })

  test('Privacy Policy /privacy renders Google Drive scope, AES-256-GCM storage, Limited Use policy, and revocation instructions', () => {
    const PrivacyPage = (PrivacyRoute as unknown as { options: { component: () => ReactNode } }).options.component
    render(<PrivacyPage />)

    expect(screen.getByRole('heading', { name: 'Privacy Policy' })).toBeTruthy()
    expect(screen.getByText('https://www.googleapis.com/auth/drive')).toBeTruthy()
    expect(screen.getByText(/AES-256-GCM/i)).toBeTruthy()
    expect(screen.getByRole('link', { name: /Google API Services User Data Policy/i }).getAttribute('href')).toBe(
      'https://developers.google.com/terms/api-services-user-data-policy',
    )
    expect(screen.getByRole('link', { name: /Google Account Permissions/i }).getAttribute('href')).toBe(
      'https://myaccount.google.com/permissions',
    )
  })

  test('Terms of Service /terms renders core administrative and Google Drive integration terms', () => {
    const TermsPage = (TermsRoute as unknown as { options: { component: () => ReactNode } }).options.component
    render(<TermsPage />)

    expect(screen.getByRole('heading', { name: 'Terms of Service' })).toBeTruthy()
    expect(screen.getByText('3. Google Drive Integration Responsibilities')).toBeTruthy()
    expect(screen.getByText('4. Data Ownership & Backups')).toBeTruthy()
  })

  test('AppDomainUrlsBox displays copyable App Domain URLs for Google Cloud Console', () => {
    render(<AppDomainUrlsBox origin="https://space.popsmedia.id" />)

    expect(screen.getByText('https://space.popsmedia.id/')).toBeTruthy()
    expect(screen.getByText('https://space.popsmedia.id/privacy')).toBeTruthy()
    expect(screen.getByText('https://space.popsmedia.id/terms')).toBeTruthy()
  })
})
