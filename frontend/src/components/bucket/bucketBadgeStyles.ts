/** Material You tonal pill chip tokens shared across bucket, folder, and object rows. */
export const TONAL_CHIP_BASE =
  'inline-flex h-5 shrink-0 items-center gap-1 rounded-full border-0 px-2 py-0 text-[11px] font-medium leading-none select-none transition-colors'

export const TONAL_CHIP = {
  public: `${TONAL_CHIP_BASE} bg-emerald-500/12 text-emerald-700 hover:bg-emerald-500/18 dark:bg-emerald-400/15 dark:text-emerald-300 dark:hover:bg-emerald-400/22`,
  private: `${TONAL_CHIP_BASE} bg-muted text-muted-foreground hover:bg-muted/80`,
  versioned: `${TONAL_CHIP_BASE} bg-[#4FB8B2]/14 text-[#17595d] hover:bg-[#4FB8B2]/20 dark:bg-[#4FB8B2]/18 dark:text-[#7ee0da] dark:hover:bg-[#4FB8B2]/26`,
  locked: `${TONAL_CHIP_BASE} bg-amber-500/14 text-amber-800 hover:bg-amber-500/20 dark:bg-amber-400/18 dark:text-amber-300 dark:hover:bg-amber-400/25`,
  syncTwoWay: `${TONAL_CHIP_BASE} bg-[#4FB8B2]/14 text-[#17595d] hover:bg-[#4FB8B2]/20 dark:bg-[#4FB8B2]/18 dark:text-[#7ee0da] dark:hover:bg-[#4FB8B2]/26 cursor-default outline-none`,
  syncOneWay: `${TONAL_CHIP_BASE} bg-sky-500/12 text-sky-700 hover:bg-sky-500/18 dark:bg-sky-400/15 dark:text-sky-300 dark:hover:bg-sky-400/22 cursor-default outline-none`,
  gdrive: `${TONAL_CHIP_BASE} bg-emerald-500/12 text-emerald-700 hover:bg-emerald-500/18 dark:bg-emerald-400/15 dark:text-emerald-300 dark:hover:bg-emerald-400/22 cursor-default outline-none`,
  latest: `${TONAL_CHIP_BASE} bg-emerald-500/12 text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-300 font-mono`,
  versionOld: `${TONAL_CHIP_BASE} bg-muted text-muted-foreground font-mono`,
} as const

/** Theme-aware Material You popover tooltip container for light & dark mode. */
export const BADGE_TOOLTIP_PANEL =
  'p-3 bg-popover text-popover-foreground border border-border/80 shadow-lg rounded-2xl min-w-[260px] max-w-sm space-y-2 select-none'
