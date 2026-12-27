import { createFileRoute } from '@tanstack/react-router'
import { PublicSiteChrome } from '../components/public/PublicSiteChrome'
import { PublicHomeSections } from '../components/public/PublicHomeSections'

export const Route = createFileRoute('/')({
  component: HomePage,
  head: () => ({
    meta: [
      { title: 'GravSpace | Enterprise S3 Object Storage & Federation' },
      { name: 'robots', content: 'index, follow' },
      {
        name: 'description',
        content:
          'GravSpace — Self-hosted S3-compatible object storage, cross-server federation, encrypted secrets vault, and Google Drive pool synchronization.',
      },
    ],
  }),
})

function HomePage() {
  return (
    <PublicSiteChrome activePath="/">
      <PublicHomeSections />
    </PublicSiteChrome>
  )
}
