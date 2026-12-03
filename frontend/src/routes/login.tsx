import { createFileRoute, redirect, useNavigate } from '@tanstack/react-router'
import { LoginPanel } from '../components/brand/LoginPanel'
import { getAuthState, useAuth } from '../hooks/useAuth'

export const Route = createFileRoute('/login')({
  beforeLoad: () => {
    if (getAuthState().isAuthenticated) {
      throw redirect({ to: '/admin/dashboard' })
    }
  },
  component: LoginPage,
  head: () => ({
    meta: [
      { title: 'Sign In | GravSpace' },
      {
        name: 'description',
        content: 'Access administrative credentials for GravSpace Object Storage.',
      },
    ],
  }),
})

function LoginPage() {
  const { login } = useAuth()
  const navigate = useNavigate()

  return (
    <LoginPanel
      onAuthenticate={login}
      onAuthenticated={() => navigate({ to: '/admin/dashboard' })}
    />
  )
}
