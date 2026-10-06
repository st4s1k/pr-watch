declare module 'claude-code' {
  interface PluginState {
    devboard: {
      // What the toasts have said in this session, by key (and 'baseline' once the first read is noted)
      told: string[]
      // The notifications the toasts made, kept until dismissed
      notes: { key: string; text: string; at: number }[]
    }
  }
}
