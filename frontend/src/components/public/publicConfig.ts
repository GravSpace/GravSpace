export interface PublicSiteConfig {
  appName: string
  operatorName: string
  supportEmail: string
  supportHref: string
}

export function getPublicSiteConfig(): PublicSiteConfig {
  const operatorName =
    (typeof import.meta !== 'undefined' && import.meta.env?.VITE_OPERATOR_NAME?.trim()) ||
    'GravSpace'
  const supportEmail =
    (typeof import.meta !== 'undefined' && import.meta.env?.VITE_SUPPORT_EMAIL?.trim()) ||
    'support@gravspace.app'

  return {
    appName: 'GravSpace',
    operatorName,
    supportEmail,
    supportHref: `mailto:${supportEmail}`,
  }
}
