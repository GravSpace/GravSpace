import { useState, useEffect } from 'react'
import {
  LayoutDashboard,
  Database,
  User as UserIcon,
  Shield,
  UploadCloud,
  ScrollText,
  Trash2,
  Link2 as LinkIcon,
  Settings,
  LogOut,
  Search,
  Terminal,
  Network,
  KeyRound,
  HardDrive,
  Send,
} from 'lucide-react'
import { useNavigate, useRouterState } from '@tanstack/react-router'
import { Badge } from './ui/badge'
import { GlobalSearchDialog } from './GlobalSearchDialog'
import { GravSpaceMark } from './brand/GravSpaceMark'
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  useSidebar,
} from './ui/sidebar'
import { Avatar, AvatarFallback } from './ui/avatar'
import { Button } from './ui/button'
import { useAuth } from '../hooks/useAuth'
import { useTransfers } from '../hooks/useTransfers'

const navItems = [
  { path: '/admin/dashboard', label: 'Dashboard', icon: LayoutDashboard },
  { path: '/admin/buckets', label: 'Buckets', icon: Database },
  { path: '/admin/federation', label: 'Federation & Sync', icon: Network },
  { path: '/admin/gdrive', label: 'Google Drive Pool', icon: HardDrive },
  { path: '/admin/telegram', label: 'Telegram Drive', icon: Send },
  { path: '/admin/vault', label: 'Vault & Secrets', icon: KeyRound },
  { path: '/admin/presigns', label: 'Presigned Links', icon: LinkIcon },
  { path: '/admin/explorer', label: 'S3 API Explorer', icon: Terminal },
  { path: '/admin/users', label: 'IAM Engine', icon: UserIcon },
  { path: '/admin/policies', label: 'Security Policies', icon: Shield },
  { path: '/admin/audit', label: 'Audit Logs', icon: ScrollText },
  { path: '/admin/trash', label: 'Recycle Bin', icon: Trash2 },
  { path: '/admin/settings', label: 'Settings', icon: Settings },
]

export function AppSidebar() {
  const { authState, authFetch, logout } = useAuth()
  const { isMobile, setOpenMobile } = useSidebar()
  const { activeTransfersCount, setShowTransferManager, showTransferManager } =
    useTransfers()
  const navigate = useNavigate()
  const routerState = useRouterState()
  const currentPath = routerState.location.pathname

  const API_BASE = import.meta.env.VITE_API_BASE ?? '/api'
  const [appVersion, setAppVersion] = useState<string>(
    typeof __APP_VERSION__ !== 'undefined' && __APP_VERSION__ ? __APP_VERSION__ : '0.6.1',
  )
  const [showSearch, setShowSearch] = useState(false)

  // Sync live version from backend if available
  useEffect(() => {
    if (!authState?.isAuthenticated) return
    authFetch(`${API_BASE}/admin/settings`)
      .then((res) => (res.ok ? res.json() : null))
      .then((data) => {
        if (data?.app_version) {
          setAppVersion(data.app_version)
        }
      })
      .catch(() => {})
  }, [authState?.isAuthenticated, authFetch, API_BASE])

  // Keyboard shortcut (Cmd+K / Ctrl+K) and mobile header search trigger
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'k' && (e.metaKey || e.ctrlKey)) {
        e.preventDefault()
        setShowSearch((prev) => !prev)
      }
    }
    const handleOpenSearch = () => setShowSearch(true)
    window.addEventListener('keydown', handleKeyDown)
    window.addEventListener('gravspace:open-search', handleOpenSearch)
    return () => {
      window.removeEventListener('keydown', handleKeyDown)
      window.removeEventListener('gravspace:open-search', handleOpenSearch)
    }
  }, [])

  const [mounted, setMounted] = useState(false)
  useEffect(() => {
    setMounted(true)
  }, [])

  function handleLogout() {
    logout()
    navigate({ to: '/login' })
  }

  return (
    <>
      <Sidebar>
        <SidebarHeader>
          <div className="flex items-center gap-2.5 px-2 py-1.5">
            <div className="w-8 h-8 flex items-center justify-center rounded-lg shrink-0 ring-1 ring-[#8de5db]/20">
              <GravSpaceMark variant="tile" size={32} className="w-8 h-8 rounded-lg" />
            </div>
            <div className="flex flex-col">
              <div className="flex items-center gap-1.5">
                <span className="text-sm font-semibold tracking-tight leading-none">GravSpace</span>
                <Badge variant="outline" className="text-[9px] h-3.5 px-1 py-0 font-mono font-normal text-muted-foreground border-border/60">
                  v{appVersion}
                </Badge>
              </div>
              <span className="text-[11px] text-muted-foreground mt-0.5">Object storage</span>
            </div>
          </div>
          <div className="px-2 mb-2 mt-1">
            <button
              onClick={() => setShowSearch(true)}
              className="w-full flex items-center justify-between h-9 px-3 rounded-lg border border-slate-200 dark:border-slate-800 bg-background/50 text-slate-400 hover:text-slate-600 dark:hover:text-slate-300 text-xs transition-colors focus:outline-none"
            >
              <div className="flex items-center gap-2">
                <Search className="w-3.5 h-3.5 text-muted-foreground" />
                <span>Search objects...</span>
              </div>
              <kbd className="pointer-events-none select-none flex items-center gap-0.5 rounded bg-muted px-1.5 font-mono text-[9px] font-medium text-muted-foreground border shrink-0">
                <span>⌘</span><span>K</span>
              </kbd>
            </button>
          </div>
        </SidebarHeader>

        <SidebarContent>
          <SidebarGroup>
            <SidebarGroupContent>
              <SidebarMenu>
                {navItems.map((item) => {
                  const isActive =
                    currentPath === item.path ||
                    (item.path !== '/admin/dashboard' && currentPath.startsWith(item.path))
                  return (
                    <SidebarMenuItem key={item.path}>
                      <SidebarMenuButton
                        isActive={isActive}
                        onClick={() => {
                          navigate({ to: item.path })
                          if (isMobile) setOpenMobile(false)
                        }}
                        tooltip={item.label}
                      >
                        <item.icon className="w-4 h-4" />
                        <span>{item.label}</span>
                      </SidebarMenuButton>
                    </SidebarMenuItem>
                  )
                })}
              </SidebarMenu>
            </SidebarGroupContent>
          </SidebarGroup>
        </SidebarContent>

        <SidebarFooter>
          <div className="space-y-2 px-2">
            {/* Transfer manager toggle */}
            <Button
              variant="ghost"
              size="sm"
              className={`w-full justify-start gap-2 text-xs ${
                mounted && activeTransfersCount > 0
                  ? 'bg-primary/10 text-primary hover:bg-primary/20'
                  : 'text-muted-foreground'
              }`}
              onClick={() => {
                setShowTransferManager(!showTransferManager)
                if (isMobile) setOpenMobile(false)
              }}
            >
              <div className="relative">
                <UploadCloud className="w-4 h-4" />
                {mounted && activeTransfersCount > 0 && (
                  <span className="absolute -top-0.5 -right-0.5 w-2 h-2 bg-[#4FB8B2] border border-background rounded-full" />
                )}
              </div>
              <span>Transfers</span>
              {mounted && activeTransfersCount > 0 && (
                <span className="ml-auto text-[11px] font-mono font-medium bg-muted text-foreground px-1.5 py-0.5 rounded tabular-nums">
                  {activeTransfersCount}
                </span>
              )}
            </Button>

            {/* User info */}
            <div className="flex items-center gap-3 px-1 py-1">
              <Avatar className="w-7 h-7 shrink-0">
                <AvatarFallback className="text-[10px]">
                  {mounted ? (authState.username?.substring(0, 2).toUpperCase() || 'AD') : 'AD'}
                </AvatarFallback>
              </Avatar>
              <div className="flex flex-col flex-1 min-w-0">
                <span className="text-xs font-semibold truncate">
                  {mounted ? (authState.username || 'Admin') : 'Admin'}
                </span>
                <span className="text-[10px] text-muted-foreground">Authenticated</span>
              </div>
              <Button
                variant="ghost"
                size="icon"
                className="h-7 w-7 shrink-0 text-muted-foreground hover:text-destructive"
                onClick={handleLogout}
              >
                <LogOut className="w-3.5 h-3.5" />
              </Button>
            </div>
            <div className="flex items-center justify-between px-2 pt-1.5 pb-0.5 text-[10px] text-muted-foreground/60 font-mono border-t border-border/40 mt-1">
              <span>GravSpace Core</span>
              <span>v{appVersion}</span>
            </div>
          </div>
        </SidebarFooter>
      </Sidebar>

      <GlobalSearchDialog
        open={showSearch}
        onOpenChange={setShowSearch}
        authFetch={authFetch}
        apiBase={API_BASE}
      />
    </>
  )
}
