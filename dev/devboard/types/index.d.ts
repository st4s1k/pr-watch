declare module 'claude-code' {
  interface PluginState {
    devboard: {
      // What the toasts have said in this session, by key (and 'baseline' once the first read is noted)
      told: string[]
      // The notifications the toasts made, kept until dismissed
      notes: { key: string; text: string; at: number }[]
      // How many items each list card shows, by list ("4", "6", "8", "10", "all"; Released's "" fills its room)
      rows: Record<string, string>
      // The Usage card's chart: "week" or "day"
      chart: string
      // The day open in the Usage card's Day view: its first hour in ms; none: today
      day: number | null
    }
  }
}
