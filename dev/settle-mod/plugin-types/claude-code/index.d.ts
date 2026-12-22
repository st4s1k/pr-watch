// Written by Claude Code 2.1.296.
// Cut to what our mods use; a mod that needs more copies it from .claude-plugin/types of a loaded mod.
declare module 'claude-code' {
  export type AgentCallRecord = {
      agentId: string;
      resolvedModel?: string;
  };
  export type AgentLoop = {
      agentId?: string;
  };
  export type AgentTeammateRecord = {
      status: 'teammate_spawned';
      agentId?: string;
      agent_id: string;
      teammate_id: string;
      name: string;
      team_name?: string;
      agent_type?: string;
      resolvedModel?: string;
      model?: string;
      prompt: string;
  };
  export type AnyEventHook = ($: EngineInterface, e: unknown, next: StarNext) => unknown;
  type AnyKeyOf<I> = I extends unknown ? keyof I : never;
  type ApiContentBlock = {
      type: string;
      [field: string]: unknown;
  };
  type ApiMessage = {
      role: 'user' | 'assistant';
      content: ApiContentBlock[];
  };
  export type Args<N extends EventName = EventName> = EventOf[N];
  type BaseHookInput = {
      session_id: string;
      transcript_path: string;
      cwd: string;
      prompt_id?: string;
      permission_mode?: string;
      agent_id?: string;
      agent_type?: string;
      effort?: {
          level: string;
      };
  };
  export type BoxHoverProps = {
      scope?: string;
      borderStyle?: string;
      borderColor?: Color;
      borderDimColor?: boolean;
      backgroundColor?: Color;
      display?: 'flex';
      top?: number;
      left?: number;
      right?: number;
      bottom?: number;
  };
  export type BoxProps = {
      key?: string;
      hover?: BoxHoverProps;
      position?: 'relative' | 'absolute';
      top?: number;
      left?: number;
      right?: number;
      bottom?: number;
      flexDirection?: 'row' | 'column' | 'row-reverse' | 'column-reverse';
      flexGrow?: number;
      flexShrink?: number;
      flexWrap?: 'nowrap' | 'wrap' | 'wrap-reverse';
      alignItems?: 'flex-start' | 'center' | 'flex-end' | 'stretch';
      alignSelf?: 'flex-start' | 'center' | 'flex-end' | 'auto';
      justifyContent?: 'flex-start' | 'center' | 'flex-end' | 'space-between' | 'space-around' | 'space-evenly';
      gap?: number;
      columnGap?: number;
      rowGap?: number;
      width?: number | string;
      height?: number | string;
      minWidth?: number | string;
      minHeight?: number | string;
      margin?: number;
      marginX?: number;
      marginY?: number;
      marginTop?: number;
      marginBottom?: number;
      marginLeft?: number;
      marginRight?: number;
      padding?: number;
      paddingX?: number;
      paddingY?: number;
      paddingTop?: number;
      paddingBottom?: number;
      paddingLeft?: number;
      paddingRight?: number;
      borderStyle?: string;
      borderColor?: Color;
      borderDimColor?: boolean;
      backgroundColor?: Color;
      overflow?: 'visible' | 'hidden';
      display?: 'flex' | 'none';
  };
  export type BuiltinToolCallInput = [BuiltinToolName] extends [never] ? BuiltinToolCallInputFallback : {
      [N in BuiltinToolName]: ToolInputOf<N, BuiltinToolInputs[N]>;
  }[BuiltinToolName];
  type BuiltinToolCallInputFallback = {
      tool: string;
      tool_use_id: string;
      [argument: string]: unknown;
  };
  // One tool is enough: with none, TypeScript accepts any tool name
  export interface BuiltinToolInputs {
      EnterPlanMode: {}
  }
  export type BuiltinToolName = keyof BuiltinToolInputs & string;
  export interface BuiltinToolResults {
  }
  export type ButtonProps = {
      key?: string;
      label?: string;
      hotkey?: string;
      action?: string;
      plain?: true;
      dimColor?: boolean;
      variant?: 'primary' | 'secondary';
      role?: 'dismiss';
      autoFocus?: true;
      hover?: TextHoverProps;
      onPress: (e: UiPressArgument) => void;
  };
  export type CatchHandler<F> = F extends ($: infer D, e: infer E, next: infer N) => infer R ? [R] extends [AsyncGenerator<unknown, unknown, unknown>] ? ($: D, e: E, next: N & Caught) => R : ($: D, e: E, next: N & Caught) => R | undefined | Promise<Awaited<R> | undefined> : never;
  export type Caught = {
      readonly error: HookFailure;
      readonly called: boolean;
  };
  export type Chunk<N extends StreamingEventName = StreamingEventName> = ChunkOf[N];
  export type ChunkOf = {
      'turn.step': TurnStepChunk;
  };
  type ChunkRef = {
      ref?: number;
  };
  export type ClassicEventName = `classic.${ClassicHookEvent}`;
  export type ClassicEventOf = {
      [E in ClassicHookEvent as `classic.${E}`]: E extends 'PreToolUse' ? ToolCallEnvelope : ClassicHookInputs[E];
  };
  export type ClassicHookEvent = HookInput['hook_event_name'];
  export type ClassicHookInputs = {
      [I in HookInput as I['hook_event_name']]: I;
  };
  export type ClassicResult = {
      block?: string;
      preventContinuation?: true;
      stopReason?: string;
      additionalContext?: string[];
      sessionTitle?: string;
      suppressOriginalPrompt?: true;
      initialUserMessage?: string;
      watchPaths?: string[];
      reloadSkills?: true;
  };
  export type ClassicResultFields = {
      UserPromptSubmit: 'additionalContext' | 'sessionTitle' | 'suppressOriginalPrompt';
      SessionStart: 'additionalContext' | 'initialUserMessage' | 'sessionTitle' | 'watchPaths' | 'reloadSkills';
      PostToolBatch: 'additionalContext';
  };
  export type ClassicResultOf = {
      [E in ClassicHookEvent as `classic.${E}`]: E extends 'PreToolUse' ? PreToolUseResult : Pick<ClassicResult, 'block' | 'preventContinuation' | 'stopReason' | (E extends keyof ClassicResultFields ? ClassicResultFields[E] : never)>;
  };
  export type ClientElements = Omit<Elements['terminal'], 'Client' | 'Raster' | 'Image'>;
  export type ClientKeyEvent = {
      key: string;
      ctrl?: true;
      shift?: true;
      meta?: true;
  };
  export type ClientPointerEvent = {
      type: ClientPointerType;
      x: number;
      y: number;
      fine?: {
          x: number;
          y: number;
      };
      button?: 'left' | 'middle' | 'right';
      shift?: true;
      alt?: true;
      ctrl?: true;
  };
  export type ClientPointerType = 'down' | 'move' | 'up' | 'enter' | 'leave';
  export type ClientProps = {
      key: string;
      module: string;
      props?: unknown;
      width?: number | string;
      height?: number | string;
      flexGrow?: number;
  };
  export type ClientSurface<S = unknown> = {
      readonly elements: ClientElements;
      readonly state: S | undefined;
      setState: (next: S) => void;
      readonly columns: number;
      readonly rows: number;
      every: (ms: number, fn: () => void) => () => void;
      onPointer: (fn: (event: ClientPointerEvent) => void) => () => void;
      onKey: (fn: (event: ClientKeyEvent) => void) => () => void;
      post: (data: JsonValue) => void;
  };
  type ClockWait = {
      ms: number;
  };
  export type CodeProps = {
      source: string;
      language?: string;
      path?: string;
      startLine?: number;
      format?: 'source' | 'diff';
      wrap?: 'wrap' | 'truncate-end';
  };
  export type Color = ThemeKey | (string & {});
  export type CommandPresentation = {
      isFullscreen: boolean;
      columns: number;
  };
  export type CommandRunArgs = Omit<CommandRunInput, 'origin' | 'args' | 'presentation'> & {
      args?: string;
  };
  export type CommandRunInput = {
      command: string;
      args: string;
      origin: PromptOrigin;
      presentation: CommandPresentation;
  };
  export type CommandRunResult = {
      text?: string;
      context?: readonly string[];
      exitCode?: number;
      ref?: number;
  };
  export type CommandSpec = {
      name: string;
      description: string;
      argumentHint?: string;
      immediate?: true;
  };
  export type ConfigKind = 'boolean' | 'choice' | 'text' | 'number';
  export type ConfigRow = {
      key: string;
      label: string;
      description?: string;
      kind: ConfigKind;
      value: ConfigValue;
      options?: readonly string[];
      provider: Origin;
      isLocked: boolean;
  };
  export type ConfigValue = boolean | string | number | readonly string[];
  export interface CoreEngineInterface {
      ui: {
          invalidate: (event: InvalidatableEventName) => void;
          blit: (args: UiBlitArgs) => Promise<UiBlitResult>;
          resolve: <E extends ResolveInput>(e: E) => Elements[E['surface']];
          log: (text: string, options?: UiLogOptions) => void;
          toast: (text: string, options?: ToastOptions) => void;
          status: (text: string | undefined) => void;
          open: (pane: PaneOpenArgs) => Promise<UiOpenResult>;
          close: (pane: PaneCloseArgs) => Promise<void>;
          scroll: (args: UiScrollArgs) => Promise<UiScrollResult>;
          focus: (args: UiFocusArgs) => Promise<UiFocusResult>;
      };
      session: {
          messages: SessionMessagesCall;
          root: () => Promise<string>;
          id: () => Promise<string>;
          send: EventCalls['session']['send'];
      };
      prompt: {
          submit: EventCalls['prompt']['submit'];
      };
      tool: {
          call: EventCalls['tool']['call'];
          register: (tool: ToolSpec) => Promise<OpValueOf['tool.register']>;
      };
      command: {
          run: EventCalls['command']['run'];
          register: (command: CommandSpec) => Promise<OpValueOf['command.register']>;
      };
      config: {
          list: () => Promise<ConfigRow[]>;
      };
      fs: {
          exists: (path: string) => Promise<boolean>;
          stat: (path: string, options?: FsStatOptions) => Promise<FsStat>;
      };
      store: {
          get: (key: string) => Promise<unknown>;
          set: (key: string, value: unknown) => Promise<void>;
      };
      clock: {
          now: () => Promise<number>;
          after: TimerCall;
          every: TimerCall;
      };
      process: {
          run: (argv: readonly string[], init?: ProcessRunInit) => Promise<ProcessRunResult>;
      };
      env: {
          get: (name: string) => Promise<string | undefined>;
      };
  }
  type CoreEventName = keyof CoreEventOf;
  type CoreEventOf = EngineEventOf & ClassicEventOf & OpEventOf;
  export type ElementChildren = {
      children?: RenderChildren;
  };
  export type ElementConstructor<P> = (props: P & ElementChildren) => RenderElement;
  export type Elements = {
      terminal: {
          Box: ElementConstructor<BoxProps>;
          Text: ElementConstructor<TextProps>;
          Button: ElementConstructor<ButtonProps>;
          Input: ElementConstructor<InputProps>;
          Select: ElementConstructor<SelectProps>;
          Link: ElementConstructor<LinkProps>;
          Code: ElementConstructor<CodeProps>;
          Markdown: ElementConstructor<MarkdownProps>;
          Client: ElementConstructor<ClientProps>;
          Raster: ElementConstructor<RasterProps>;
          Image: ElementConstructor<ImageProps>;
      };
      desktop: {
          Box: ElementConstructor<BoxProps>;
          Text: ElementConstructor<TextProps>;
          Button: ElementConstructor<ButtonProps>;
          Input: ElementConstructor<InputProps>;
          Select: ElementConstructor<SelectProps>;
          Svg: ElementConstructor<SvgProps>;
          Link: ElementConstructor<LinkProps>;
          Code: ElementConstructor<CodeProps>;
          Markdown: ElementConstructor<MarkdownProps>;
          Client: ElementConstructor<ClientProps>;
      };
      mobile: {
          Box: ElementConstructor<BoxProps>;
          Text: ElementConstructor<TextProps>;
          Button: ElementConstructor<ButtonProps>;
          Svg: ElementConstructor<SvgProps>;
          Link: ElementConstructor<LinkProps>;
          Code: ElementConstructor<CodeProps>;
          Markdown: ElementConstructor<MarkdownProps>;
      };
      vscode: {
          Box: ElementConstructor<BoxProps>;
          Text: ElementConstructor<TextProps>;
          Button: ElementConstructor<ButtonProps>;
          Input: ElementConstructor<InputProps>;
          Select: ElementConstructor<SelectProps>;
          Svg: ElementConstructor<SvgProps>;
          Link: ElementConstructor<LinkProps>;
          Code: ElementConstructor<CodeProps>;
          Markdown: ElementConstructor<MarkdownProps>;
      };
  };
  export type ElementTable<P extends RenderSurface = RenderSurface> = Elements[P];
  export type EngineEventOf = {
      'tool.call': ToolCallInput;
      'ui.render': RenderInput;
      'ui.resolve': ResolveInput;
      'ui.press': UiPressArgument;
      'ui.input': UiInputArgument;
      'ui.message': UiMessageArgument;
      'ui.scroll': UiScrollInput;
      'ui.focus': UiFocusInput;
      'prompt.submit': PromptSubmitInput;
      'command.run': CommandRunInput;
      'skill.prompt': SkillPromptInput;
      'session.start': SessionStartInput;
      'session.receive': SessionReceiveInput;
      'session.send': SessionSendInput;
      'turn.start': TurnStartInput;
      'turn.step': TurnStepInput;
      'turn.complete': TurnCompleteInput;
  };
  export interface EngineInterface extends CoreEngineInterface {
  }
  export type EngineInterfaceBuilt = EngineInterface & {
      readonly [noun: string]: unknown;
  };
  export type EngineResultOf = {
      'tool.call': ToolCallResult;
      'ui.render': RenderElement;
      'ui.resolve': ElementTable;
      'ui.press': UiPressResult;
      'ui.input': UiInputResult;
      'ui.message': UiMessageResult;
      'ui.scroll': UiScrollResult;
      'ui.focus': UiFocusResult;
      'prompt.submit': PromptSubmitResult;
      'command.run': CommandRunResult;
      'skill.prompt': SkillPromptResult;
      'session.start': SessionStartResult;
      'session.receive': SessionReceiveResult;
      'session.send': SessionSendResult;
      'turn.start': TurnStartResult;
      'turn.step': TurnStepResult;
      'turn.complete': TurnCompleteResult;
  };
  export type EventCalls = {
      tool: {
          call: ToolCallOverloads;
      };
      command: {
          run: (input: CommandRunArgs) => Promise<CommandRunResult>;
      };
      prompt: {
          submit: (input: PromptSubmitArgs) => Promise<PromptSubmitResult>;
      };
      skill: {
          prompt: (input: SkillPromptInput) => Promise<SkillPromptResult>;
      };
      session: {
          start: (input: SessionStartInput) => Promise<SessionStartResult>;
          receive: (input: SessionReceiveInput) => Promise<SessionReceiveResult>;
          send: (input: SessionSendArgs) => Promise<SessionSendResult>;
      };
      turn: {
          start: (input: TurnStartInput) => Promise<TurnStartResult>;
          step: (input: TurnStepInput) => HookStream<TurnStepChunk, TurnStepResult>;
          complete: (input: TurnCompleteInput) => Promise<TurnCompleteResult>;
      };
      ui: {
          render: <C extends RenderComponent>(input: RenderInput<C>) => Promise<RenderElement>;
          resolve: <E extends ResolveInput>(e: E) => Elements[E['surface']];
          scroll: (input: UiScrollArgs) => Promise<UiScrollResult>;
          focus: (input: UiFocusArgs) => Promise<UiFocusResult>;
      };
  };
  export type EventName = keyof EventOf;
  export type EventOf = CoreEventOf & NounEventOf;
  export type EventResult<N extends EventName = EventName> = ResultOf[N];
  export type Events = {
      [E in keyof EventOf]: E extends StreamingEventName ? StreamHook<E> : ($: E extends 'engine.create' ? NoEngineInterface : EngineInterface, e: Frozen<Args<E>>, next: Next<E>) => EventResult<E> | Promise<EventResult<E>>;
  };
  export type Frozen<T> = T extends string | ((...args: never[]) => unknown) ? T : T extends readonly unknown[] ? {
      [K in keyof T]: Frozen<T[K]>;
  } : T extends object ? {
      readonly [K in keyof T]: Frozen<T[K]>;
  } : T;
  export type FsStat = {
      kind: 'file' | 'dir' | 'other';
      size: number;
      mtimeMs: number;
      isLink: boolean;
      realPath?: string;
  };
  export type FsStatOptions = {
      resolve: boolean;
  };
  export type Glob = '*' | `${Namespace}.*`;
  export type GlobHook<P extends Pattern, N extends EventName = Selected<P>> = ($: EngineInterface, e: Frozen<Args<N>>, next: GlobNext<P>) => EventResult<N> | Promise<EventResult<N>>;
  export type GlobNext<P extends Pattern, N extends EventName = Selected<P>> = OrderedOverloads<N> & {
      (e: Args<N>): Promise<GlobNextResult<N>>;
      readonly to: (e: Args<N>, tier: TargetTier) => Promise<GlobNextResult<N>>;
      readonly signal: AbortSignal;
      readonly is: <M extends PatternOver<N>>(pattern: M, e: unknown) => e is Frozen<Args<Extract<N, Selected<M>>>>;
      readonly event: N;
      readonly origin: Origin;
      readonly trace: readonly TraceEntry<N, Args<N>, GlobNextResult<N>>[];
      readonly budget: NextBudget;
  };
  type GlobNextResult<N extends EventName> = {
      [K in N]: NextResult<K>;
  }[N];
  export type HookFailure = {
      readonly kind: 'throw' | 'timeout' | 're-entry';
      readonly cause?: 'lent';
      readonly message?: string;
      readonly budget: number;
  };
  export type HookFor<P extends Pattern> = P extends '*' ? AnyEventHook : P extends EventName ? Events[P] : GlobHook<P>;
  type HookInput = PostToolBatchHookInput | UserPromptSubmitHookInput | SessionStartHookInput;
  export type HookStream<C, R> = AsyncGenerator<C, R> & {
      readonly result: Promise<R>;
  };
  export type ImageBlitArgs = {
      requestId: string;
      key: string;
      source: ImageSource;
      columns?: number;
      rows?: number;
  };
  export type ImageProps = {
      key?: string;
      source: ImageSource;
      columns: number;
      rows: number;
      alt: string;
  };
  export type ImageSource = {
      png: string;
  } | {
      rgba: string;
      width: number;
      height: number;
  } | {
      file: string;
      format: 'png';
      generation?: number;
  } | {
      file: string;
      format: 'rgba' | 'rgb';
      width: number;
      height: number;
      generation?: number;
  } | {
      shm: string;
      format: 'rgba' | 'rgb';
      width: number;
      height: number;
      generation?: number;
  };
  type ImpossibleKeys<E, P, D extends readonly unknown[]> = {
      [K in keyof P]-?: K extends keyof E ? [NarrowedValue<Exclude<E[K], undefined>, P[K], D>] extends [never] ? K : never : K;
  }[keyof P];
  type IndexFree<T> = {
      [K in keyof T as string extends K ? never : number extends K ? never : K]: 0;
  };
  export type InputProps = {
      key: string;
      label?: string;
      placeholder?: string;
      value?: string;
      submitLabel?: string;
      autoFocus?: true;
      onInput?: (value: string, e: UiInputArgument) => void;
      onSubmit: (value: string, e: UiInputArgument) => void;
  };
  export type InvalidatableEventName = RenderEventName | 'prompt.section' | 'prompt.context' | 'prompt.attachment' | 'tool.describe' | 'command.describe' | 'config.describe';
  type IsDiscriminant<I, K> = I extends unknown ? K extends KnownKeys<I> ? IsSingleLiteral<I[K & keyof I]> : true : never;
  type IsLiteralValued<V> = string extends V ? false : number extends V ? false : boolean extends V ? false : [V] extends [string | number | boolean] ? true : false;
  type IsSingleLiteral<V> = [V] extends [string | number | boolean] ? IsUnion<V> extends true ? false : true : false;
  type IsUnion<T, U = T> = T extends unknown ? [U] extends [T] ? false : true : never;
  export type JsonValue = string | number | boolean | null | readonly JsonValue[] | {
      readonly [key: string]: JsonValue;
  };
  type KeptEvent<P extends Pattern, M> = MatchedNames<P, M> extends infer N extends EventName ? N extends unknown ? KeptMembers<Args<N>, M> : never : never;
  type KeptMembers<E, P> = E extends unknown ? [ImpossibleKeys<E, P, []>] extends [never] ? E : never : never;
  type KnownKeys<T> = keyof (string extends keyof T ? IndexFree<T> : number extends keyof T ? IndexFree<T> : T);
  type LateOverload = 'classic.PreToolUse' | 'turn.abort' | NoArgsEvent;
  export type LinkProps = {
      href: string;
      label?: string;
  };
  type Literal<X> = X extends RegExp ? unknown : X;
  export type MarkdownLeafProps = {
      key?: string;
      text: string;
      dimColor?: boolean;
      pressableLinks?: readonly string[];
  };
  export type MarkdownProps = {
      key?: string;
      text: string;
      dimColor?: boolean;
      onLinkPress?: (link: PressedLink, e: UiPressArgument) => void;
      pressableLinks?: readonly string[];
  };
  export type MatchedEvent<P extends Pattern, M> = MatchedNames<P, M> extends infer N extends EventName ? N extends unknown ? Narrowed<Args<N>, M> : never : never;
  export type MatchedHook<P extends Pattern, M> = P extends StreamingEventName ? MatchedStreamHook<P, M> : ($: EngineInterface, e: Frozen<MatchedEvent<P, M>>, next: Next<MatchedNames<P, M>, KeptEvent<P, M>, MatchedResult<P, M>, {
      [K in MatchedNames<P, M>]: Narrowed<Args<K>, M>;
  }>) => MatchedResult<P, M> | Promise<MatchedResult<P, M>>;
  type MatchedNames<P, M = never> = (P extends EventName ? P : {
      [N in Selected<P & string>]: [M] extends [never] ? N : keyof M extends AnyKeyOf<Args<N>> ? N : never;
  }[Selected<P & string>]) extends infer Names extends EventName ? Names : never;
  export type MatchedResult<P extends Pattern, M> = MatchedNames<P, M> extends infer N extends EventName ? N extends unknown ? Select<EventResult<N>, Selection<Args<N>, M>> : never : never;
  export type MatchedStreamHook<P extends StreamingEventName, M> = ($: EngineInterface, e: Frozen<MatchedEvent<P, M>>, next: MatchedStreamNext<P, M>) => StreamHookBody<Chunk<P>, MatchedResult<P, M>>;
  type MatchedStreamNarrowings<P extends StreamingEventName, M> = {
      [K in P]: Narrowed<Args<K>, M>;
  };
  type MatchedStreamNext<P extends StreamingEventName, M> = StreamNext<P, KeptEvent<P, M>, MatchedResult<P, M>, MatchedStreamNarrowings<P, M>>;
  export type Matcher<I, All = I> = I extends unknown ? {
      readonly [K in KnownKeys<I>]?: MatcherValue<I[K & keyof I], MatcherValueOf<All, K>>;
  } & (string extends keyof I ? OpenMatcher<I, All> : unknown) : never;
  type MatcherData = string | number | boolean | null | RegExp | readonly MatcherData[] | {
      readonly [key: string]: MatcherData;
  };
  type MatcherFor<P extends Pattern> = Matcher<Args<MatchedNames<P>>> extends infer Settled ? Settled : never;
  type MatcherKeys<I> = I extends unknown ? KnownKeys<I> : never;
  type MatcherOne<V> = unknown extends V ? MatcherData : V extends readonly (infer Item)[] ? MatcherOne<Item> : V extends string | number | boolean | null ? V | RegExp : V extends object ? Matcher<V> : V extends undefined ? never : unknown;
  type MatcherValue<V, Across = V> = MatcherOne<V> | readonly MatcherOne<Across>[];
  type MatcherValueAcross<I, K> = I extends unknown ? K extends KnownKeys<I> ? I[K & keyof I] : never : never;
  type MatcherValueOf<I, K> = [I] extends [unknown] ? symbol extends K ? MatcherValueAcross<I, K> : MatcherValues<I>[K & PropertyKey] : never;
  type MatcherValues<I> = {
      [Entry in I extends unknown ? {
          [K in KnownKeys<I>]-?: [key: K, value: I[K & keyof I]];
      }[KnownKeys<I>] : never as Entry[0]]: Entry[1];
  } & Record<PropertyKey, never>;
  export type McpToolCallInput = [keyof McpToolInputs] extends [never] ? McpToolCallInputFallback : {
      [N in keyof McpToolInputs & string]: ToolInputOf<N, McpToolInputs[N] & Record<string, unknown>>;
  }[keyof McpToolInputs & string];
  type McpToolCallInputFallback = {
      tool: McpToolName;
      tool_use_id: string;
      [argument: string]: unknown;
  };
  // One tool is enough: with none, TypeScript accepts any mcp__ name
  export interface McpToolInputs {
      mcp__ide__getDiagnostics: { uri?: string }
  }
  export type McpToolName = `mcp__${string}__${string}`;
  export type ModelUsage = {
      input_tokens: number;
      output_tokens: number;
      cache_read_input_tokens: number;
      cache_creation_input_tokens: number;
  };
  export type Namespace<N extends string = EventName> = N extends `${infer Head}.${infer Rest}` ? Head | `${Head}.${Namespace<Rest>}` : never;
  type NarrowDepth = 8;
  export type Narrowed<E, P> = E extends unknown ? NarrowedMember<E, P, []> : never;
  type NarrowedByAny<V, Alternatives extends readonly unknown[], D extends readonly unknown[], Found = never> = Alternatives extends readonly [infer First, ...infer Rest] ? NarrowedByAny<V, Rest, D, Found | NarrowedByOne<V, First, D>> : Alternatives extends readonly [] ? Found : Found | NarrowedByOne<V, Alternatives[number], D>;
  type NarrowedByOne<V, Q, D extends readonly unknown[]> = V extends readonly (infer Item)[] ? [NarrowedValue<Item, Q, [...D, unknown]>] extends [never] ? never : NonEmpty<V, Item> : Q extends RegExp ? V : Q extends object ? V extends object ? NarrowedMember<V, Q, [...D, unknown]> : never : V extends Q ? V : Q extends V ? Q : never;
  type NarrowedMember<E, P, D extends readonly unknown[]> = [
  ImpossibleKeys<E, P, D>
  ] extends [never] ? {
      [K in keyof E]: K extends keyof P ? NarrowedValue<E[K], P[K], D> : E[K];
  } : never;
  type NarrowedValue<V, Q, D extends readonly unknown[]> = D['length'] extends NarrowDepth ? V : unknown extends V ? V : Q extends readonly unknown[] ? NarrowedByAny<V, Q, D> : NarrowedByOne<V, Q, D>;
  type Negation = `!${Exclude<EventName | Glob, '*'>}`;
  export type Next<N extends EventName = EventName, E = Args<N>, O = NextResult<N>, S extends {
      [K in N]?: unknown;
  } = {
      [K in N]: Args<K>;
  }> = {
      <T extends string>(e: E & ToolNamed<T>): Promise<NextResultFor<N, O, T>>;
      (e: E): Promise<O>;
      readonly to: {
          <T extends string>(e: E & ToolNamed<T>, tier: TargetTier): Promise<NextResultFor<N, O, T>>;
          (e: E, tier: TargetTier): Promise<O>;
      };
      readonly signal: AbortSignal;
      readonly is: <M extends PatternOver<N>>(pattern: M, e: unknown) => e is Frozen<S[Extract<N, Selected<M>>]>;
      readonly event: N;
      readonly origin: Origin;
      readonly trace: readonly TraceEntry<N, E, O>[];
      readonly budget: NextBudget;
  };
  export type NextBudget = {
      readonly ms: number;
      readonly remainingMs: number;
  };
  export type NextResult<N extends EventName> = N extends 'engine.create' ? EngineInterfaceBuilt : EventResult<N>;
  export type NextResultFor<N extends EventName, O, T extends string> = [
  N
  ] extends ['tool.call'] ? ToolCallResult<T> : O;
  type NoArgs = Record<never, never>;
  type NoArgsEvent = {
      [N in EventName]: Args<N> extends NoArgs ? NoArgs extends Args<N> ? N : never : never;
  }[EventName];
  export type NoEngineInterface = {
      readonly [noun: string]: never;
  };
  type NonEmpty<V, Item> = V extends readonly [unknown, ...unknown[]] ? V : V extends Item[] ? [Item, ...Item[]] : readonly [Item, ...Item[]];
  type NounEvent = {
      [K in PluginNoun]: {
          [M in keyof EngineInterface[K] & string]: EngineInterface[K][M] extends (...args: infer Parameters) => infer Result ? NounEventRow<`${K}.${M}`, Parameters extends readonly [] ? NoArgs : Parameters[0], Awaited<Result>> : never;
      }[keyof EngineInterface[K] & string];
  }[PluginNoun];
  type NounEventName = keyof NounEventOf & string;
  export type NounEventOf = {
      [E in NounEvent as E['name']]: E['args'];
  };
  type NounEventResult<N extends NounEventName> = ValueOrDeny<NounValueOf[N]>;
  type NounEventRow<Name extends string, Args, Value> = {
      name: Name;
      args: Args;
      value: Value;
  };
  type NounValueOf = {
      [E in NounEvent as E['name']]: E['value'];
  };
  export type On = {
      <P extends Pattern>(pattern: P, hook: NoInfer<HookFor<P>>): Registration<HookFor<P>>;
      <P extends Pattern, const M extends MatcherFor<P>>(pattern: P, matcher: M, hook: NoInfer<MatchedHook<P, M>>): Registration<MatchedHook<P, M>>;
  };
  type OpenMatcher<I, All> = {
      readonly [K in Exclude<MatcherKeys<All>, keyof IndexFree<I>>]?: MatcherValue<MatcherValueOf<All, K>>;
  } & Readonly<Record<string, unknown>>;
  export type OpEventName = keyof OpEventOf;
  export type OpEventOf = {
      'session.root': NoArgs;
      'session.id': NoArgs;
      'session.messages': SessionMessagesArgs;
      'tool.register': RegisteredToolSpec;
      'command.register': CommandSpec;
      'config.list': NoArgs;
      'ui.toast': {
          text: string;
          timeoutMs?: number;
      };
      'ui.status': {
          text: string | undefined;
      };
      'ui.log': {
          text: string;
          to: UiLogSink;
      };
      'ui.invalidate': {
          event: InvalidatableEventName;
      };
      'ui.open': PaneOpenArgs;
      'ui.close': PaneCloseInput;
      'ui.blit': UiBlitArgs;
      'fs.exists': {
          path: string;
      };
      'fs.stat': {
          path: string;
          resolve: boolean;
      };
      'store.get': {
          key: string;
      };
      'store.set': {
          key: string;
          value: unknown;
      };
      'clock.now': NoArgs;
      'clock.after': ClockWait;
      'clock.every': ClockWait;
      'process.run': {
          argv: readonly string[];
          init?: ProcessRunInit;
      };
      'env.get': {
          name: string;
      };
  };
  export type OpEventResult<N extends OpEventName = OpEventName> = ValueOrDeny<OpValueOf[N]>;
  export type OpValueOf = {
      'session.root': string;
      'session.id': string;
      'session.messages': SessionMessagesValue;
      'tool.register': {
          tool: string;
      };
      'command.register': {
          command: string;
      };
      'config.list': ConfigRow[];
      'ui.toast': void;
      'ui.status': void;
      'ui.log': void;
      'ui.invalidate': void;
      'ui.open': UiOpenResult;
      'ui.close': void;
      'ui.blit': UiBlitResult;
      'fs.exists': boolean;
      'fs.stat': FsStat;
      'store.get': unknown;
      'store.set': void;
      'clock.now': number;
      'clock.after': void;
      'clock.every': void;
      'process.run': ProcessRunResult;
      'env.get': string | undefined;
  };
  type OrderedOverloads<Names extends EventName> = Overloads<Exclude<Names, LateOverload>> & Overloads<Extract<Names, 'classic.PreToolUse'>> & Overloads<Extract<Names, 'turn.abort'>> & Overloads<Extract<Names, NoArgsEvent>>;
  export type Origin = {
      readonly plugin: string;
      readonly tier: Tier;
  };
  type Overloads<Names extends EventName> = UnionToIntersection<{
      [N in Names]: (e: Args<N>) => Promise<NextResult<N>>;
  }[Names]>;
  export type PaneCloseArgs = Omit<PaneCloseInput, 'origin'>;
  export type PaneCloseInput = {
      id: string;
      origin: PaneCloseOrigin;
  };
  export type PaneCloseOrigin = {
      kind: 'plugin' | 'person' | 'unload';
  };
  export type PaneOpenArgs = {
      id: string;
      title?: string;
      focus?: true;
      closeOnEscape?: true;
      holdToasts?: true;
      rows?: number;
      columns?: number;
  };
  export type Pattern = EventName | Glob | Negation;
  type PatternOver<N extends EventName> = N | '*' | `${Namespace<N>}.*` | Negation;
  type PluginNoun = Exclude<keyof EngineInterface & string, keyof CoreEngineInterface | Namespace<CoreEventName>>;
  export type PluginOptions = Readonly<Record<string, string | number | boolean | readonly string[]>>;
  type PluginStamp = {
      plugin: string;
  };
  type PostToolBatchHookInput = BaseHookInput & {
      hook_event_name: 'PostToolBatch';
      tool_calls: PostToolBatchToolCall[];
  };
  type PostToolBatchToolCall = {
      tool_name: string;
      tool_input: unknown;
      tool_use_id: string;
      tool_response?: unknown;
  };
  export type PressedLink = {
      href: string;
  };
  export type PreToolUseDecision = {
      allow: true;
      ask?: undefined;
      deny?: undefined;
  } | {
      ask: string;
      allow?: undefined;
      deny?: undefined;
  } | {
      deny: string;
      allow?: undefined;
      ask?: undefined;
  } | {
      allow?: undefined;
      ask?: undefined;
      deny?: undefined;
  };
  export type PreToolUseResult = PreToolUseDecision & {
      updatedInput?: Record<string, unknown>;
      additionalContext?: string[];
  };
  export type ProcessRunInit = {
      cwd?: string;
      env?: Record<string, string>;
      stdin?: string;
      timeoutMs?: number;
  };
  export type ProcessRunResult = {
      exitCode: number;
      stdout: string;
      stderr: string;
      isStdoutTruncated: boolean;
      isStderrTruncated: boolean;
  };
  export type PromptAttachmentOrigin = {
      kind: 'engine';
  } | {
      kind: 'hook';
      event: string;
  } | {
      kind: 'plugin';
      event: string;
  };
  export type PromptOrigin = {
      kind: 'composer';
  } | {
      kind: 'bridge';
  } | {
      kind: 'sdk';
  } | {
      kind: 'task-notification';
  } | {
      kind: 'scheduled-trigger';
  } | {
      kind: 'peer';
  } | {
      kind: 'peer-send-message';
  } | {
      kind: 'projects-relay';
  } | {
      kind: 'channel';
      server: string;
  } | {
      kind: 'coordinator';
  } | {
      kind: 'observer';
  } | {
      kind: 'observer-activity';
  } | {
      kind: 'auto-continuation';
  } | {
      kind: 'unclassified';
  } | {
      kind: 'slack-ping';
  } | {
      kind: 'plugin';
      name: string;
      asUser?: true;
  };
  export type PromptSubmitArgs = Omit<PromptSubmitInput, 'origin' | 'turnId' | 'wait' | 'context'> & {
      asUser?: true;
  };
  export type PromptSubmitAttachment = {
      type: 'image' | 'audio' | 'document';
      mediaType?: string;
      filename?: string;
  };
  export type PromptSubmitInput = {
      text: string;
      attachments?: readonly PromptSubmitAttachment[];
      context?: readonly string[];
      turnId?: string;
      wait: boolean;
      origin: PromptOrigin;
  };
  export type PromptSubmitResult = {
      text: string;
      context?: readonly string[];
      origin?: PromptOrigin;
      drop?: undefined;
  } | {
      drop: string;
      text?: undefined;
      context?: undefined;
      origin?: undefined;
  };
  export type RasterBlitArgs = {
      requestId: string;
      key: string;
      cells: string;
      columns?: number;
      rows?: number;
  };
  export type RasterProps = {
      key: string;
      columns: number;
      rows: number;
      cells: string;
  };
  export type Register = (on: On, options: PluginOptions) => unknown;
  export type RegisteredToolSpec = {
      name: string;
      description: string;
      inputSchema: Record<string, unknown>;
      isDeferred?: ToolDeferral;
  };
  export type Registration<F> = {
      readonly catch: (handler: CatchHandler<F>) => void;
  };
  export type RenderChildren = RenderNode | number | boolean | null | undefined | readonly RenderChildren[];
  export type RenderComponent = 'SessionMode' | 'Pane';
  export type RenderElement = StyledElement<'Box', BoxHoverProps> | StyledElement<'Text', TextHoverProps> | {
      type: 'Button';
      props: {
          key: string;
          label: string;
          hotkey?: string;
          action?: string;
          plain?: true;
          dimColor?: TextProps['dimColor'];
          variant?: ButtonProps['variant'];
          role?: ButtonProps['role'];
          autoFocus?: true;
      };
      press: {
          plugin: string;
          handle: number;
      };
      hover?: TextHoverProps;
      children?: RenderNode[];
  } | {
      type: 'Input';
      props: {
          key: string;
          label?: string;
          placeholder?: string;
          value?: string;
          submitLabel?: string;
          autoFocus?: true;
      };
      press: {
          plugin: string;
          handle: number;
      };
      children?: undefined;
  } | {
      type: 'Select';
      props: {
          key: string;
          label?: string;
          options: readonly SelectOption[];
          value?: string;
          autoFocus?: true;
      };
      press: {
          plugin: string;
          handle: number;
      };
      children?: undefined;
  } | {
      type: 'Link';
      props: LinkProps;
      children?: RenderNode[];
  } | {
      type: 'Code';
      props: CodeProps;
      children?: undefined;
  } | {
      type: 'Markdown';
      props: MarkdownLeafProps;
      children?: undefined;
  } | {
      type: 'Markdown';
      props: MarkdownLeafProps;
      press: {
          plugin: string;
          handle: number;
      };
      children?: undefined;
  } | {
      type: 'Client';
      props: ClientProps;
      client: {
          plugin: string;
      };
      children?: undefined;
  } | {
      type: 'Svg';
      props: SvgProps;
      children?: undefined;
  } | {
      type: 'Raster';
      props: RasterProps;
      raster: {
          plugin: string;
      };
      children?: undefined;
  } | {
      type: 'Image';
      props: ImageProps;
      image: {
          plugin: string;
      };
      children?: undefined;
  } | {
      type: 'engine';
      ref: number;
  };
  export type RenderEventName = 'ui.render';
  export type RenderInput<C extends RenderComponent = RenderComponent, P extends RenderSurface = RenderSurface> = C extends RenderComponent ? P extends RenderSurface ? RenderInputOf<C, P> : never : never;
  export type RenderInputOf<C extends RenderComponent, P extends RenderSurface> = {
      surface: P;
      component: C;
      requestId: string;
      viewport?: RenderViewport;
      props: RenderPropsOf[C];
  };
  export type RenderNode = RenderElement | string;
  export type RenderPropsOf = {
      SessionMode: {
          modes: readonly string[];
      };
      Pane: {
          title: string;
          isFocused: boolean;
          bodyColumns: number;
          placement: 'dock' | 'inline';
          scroll: SiteScroll;
          view: SiteView;
      };
  };
  export type RenderSurface = 'terminal' | 'desktop' | 'mobile' | 'vscode';
  export type RenderViewport = {
      columns: number;
      rows: number;
      isFullscreen?: boolean;
  };
  export type ResolveInput<C extends RenderComponent = RenderComponent, P extends RenderSurface = RenderSurface> = P extends RenderSurface ? ResolveInputOf<C, P> : never;
  export type ResolveInputOf<C extends RenderComponent, P extends RenderSurface> = {
      surface: P;
      component: C;
  };
  export type ResultOf = EngineResultOf & ClassicResultOf & {
      [N in OpEventName]: OpEventResult<N>;
  } & {
      [N in NounEventName]: NounEventResult<N>;
  };
  type Select<T, S> = [Extract<T, S>] extends [never] ? T : Extract<T, S>;
  export type Selected<P extends string> = P extends '*' ? EventName : P extends `!${infer Negated}` ? Exclude<EventName, Selected<Negated>> : P extends `${infer Prefix}.*` ? Extract<EventName, `${Prefix}.${string}`> : Extract<EventName, P>;
  type Selection<I, M> = {
      [K in keyof M & TagKeys<I, keyof M>]: Literal<M[K] extends readonly (infer One)[] ? One : M[K]>;
  };
  export type SelectOption = {
      value: string;
      label?: string;
  };
  export type SelectProps = {
      key: string;
      label?: string;
      options: readonly SelectOption[];
      value?: string;
      autoFocus?: true;
      onSelect: (value: string, e: UiSelectArgument) => void;
  };
  type SessionAppendDoor = 'prompt' | 'command' | 'response' | 'tool-result' | 'tool-message' | 'delivery' | 'attachment' | 'hook-context' | 'note' | 'compaction' | 'notice';
  type SessionAppendInput = {
      message: SessionAppendMessage;
      door: SessionAppendDoor;
      origin: SessionAppendOrigin;
      uuid: string;
      agentId?: string;
  };
  type SessionAppendMessage = {
      type: 'user' | 'assistant' | 'attachment' | 'system';
      name?: string;
      role?: 'user' | 'assistant';
      isMeta?: true;
      content: ApiContentBlock[];
  };
  type SessionAppendOrigin = PromptOrigin | PromptAttachmentOrigin | {
      kind: 'model';
      model: string;
  } | {
      kind: 'tool';
      tool: string;
  };
  export type SessionMessage = {
      role: 'user' | 'assistant';
      text: string;
      toolUses: ToolUseSummary[];
      toolResults?: ToolResultSummary[];
      handle?: string;
  };
  type SessionMessagesAgentArgs = {
      agentId?: string;
      as?: undefined;
  };
  type SessionMessagesApiArgs = {
      as: 'api';
      agentId?: string;
  };
  type SessionMessagesApiResult = ApiMessage[] | SessionMessagesDeny;
  type SessionMessagesArgs = {
      agentId?: string;
      as?: 'api';
  };
  type SessionMessagesCall = {
      (): Promise<SessionMessage[]>;
      (args: SessionMessagesMainApiArgs): Promise<ApiMessage[]>;
      (args: SessionMessagesApiArgs): Promise<SessionMessagesApiResult>;
      (args: SessionMessagesAgentArgs): Promise<SessionMessagesResult>;
      (args: SessionMessagesArgs): Promise<SessionMessagesValue>;
  };
  type SessionMessagesDeny = {
      deny: string;
  };
  type SessionMessagesMainApiArgs = {
      as: 'api';
      agentId?: undefined;
  };
  type SessionMessagesResult = SessionMessage[] | SessionMessagesDeny;
  type SessionMessagesValue = SessionMessagesResult | SessionMessagesApiResult;
  export type SessionReceiveEvent = {
      source: string;
      kind: string;
      from?: string;
      data: Record<string, unknown>;
      untrustedKeys: readonly string[];
  };
  export type SessionReceiveInput = {
      origin: SessionReceiveOrigin;
      text: string;
      event?: SessionReceiveEvent;
      agentId?: string;
  };
  export type SessionReceiveOrigin = {
      kind: 'bridge' | 'task-notification' | 'scheduled-trigger' | 'peer-send-message' | 'projects-relay' | 'slack-ping' | 'unclassified';
  } | {
      kind: 'peer' | 'coordinator';
      plugin?: string;
  } | {
      kind: 'peer' | 'coordinator';
      plugin?: string;
      teammate: string;
      isVerified: boolean;
  };
  export type SessionReceiveResult = {
      text: string;
      consumed?: undefined;
  } | {
      consumed: string;
      text?: undefined;
  };
  export type SessionSendAddress = string | {
      sessionId: string;
  } | {
      agentId: string;
  };
  export type SessionSendArgs = {
      to: SessionSendAddress;
      text: string;
  };
  export type SessionSendInput = {
      to: string;
      text: string;
      origin: SessionSendOrigin;
      agentId?: string;
  };
  export type SessionSendOrigin = {
      kind: 'model';
  } | {
      kind: 'plugin';
      name: string;
  };
  export type SessionSendResult = {
      isDelivered: true;
      reason?: undefined;
  } | {
      isDelivered: false;
      reason: string;
  };
  type SessionStartHookInput = BaseHookInput & {
      hook_event_name: 'SessionStart';
      source: 'startup' | 'resume' | 'clear' | 'compact' | 'fork';
      agent_type?: string;
      model?: string;
      session_title?: string;
      seconds_since_last_response?: number;
      context_tokens?: number;
      prompt_cache_likely_expired?: boolean;
      estimated_cache_write_usd?: number;
  };
  export type SessionStartInput = {
      cwd: string;
      surface: RenderSurface | null;
      isInteractive: boolean;
  };
  export type SessionStartResult = {
      cwd: string;
  };
  export type SiteScroll = {
      offset: number;
      bodyRows: number;
  };
  export type SiteView = {
      agentId?: string;
  };
  export type SkillPromptInput = {
      skill: string;
      text: string;
  };
  export type SkillPromptResult = {
      text: string;
  };
  export type StarNext = OrderedOverloads<EventName> & {
      (e: unknown): Promise<unknown>;
      readonly to: (e: unknown, tier: TargetTier) => Promise<unknown>;
      readonly signal: AbortSignal;
      readonly is: <M extends Pattern>(pattern: M, e: unknown) => e is Frozen<Args<Selected<M>>>;
      readonly event: EventName;
      readonly origin: Origin;
      readonly trace: readonly TraceEntry<EventName, unknown, unknown>[];
      readonly budget: NextBudget;
  };
  export type StreamHook<N extends StreamingEventName> = ($: EngineInterface, e: Frozen<Args<N>>, next: StreamNext<N>) => StreamHookBody<Chunk<N>, EventResult<N>>;
  export type StreamHookBody<C, R> = AsyncGenerator<C, R | void> & {
      readonly result?: never;
  };
  export type StreamingEventName = 'turn.step';
  export type StreamNext<N extends StreamingEventName = StreamingEventName, E = Args<N>, O = EventResult<N>, S extends {
      [K in N]?: unknown;
  } = {
      [K in N]: Args<K>;
  }> = Pick<Next<N, E, O, S>, 'signal' | 'is' | 'event' | 'origin' | 'budget'> & {
      (e: E): HookStream<Chunk<N>, O>;
      readonly to: (e: E, tier: TargetTier) => HookStream<Chunk<N>, O>;
      readonly trace: readonly TraceEntry<N, E, O>[];
  };
  type StyledElement<Tag extends 'Box' | 'Text', Hover> = {
      type: Tag;
      props?: Record<string, string | number | boolean>;
      hover?: Hover;
      group?: PluginStamp;
      children?: RenderNode[];
  };
  export type SvgProps = {
      source: string;
      alt: string;
      width?: number;
      height?: number;
      isInteractive?: boolean;
  };
  type TagKeys<I, Among> = Among extends MatcherKeys<I> ? IsLiteralValued<MatcherValueOf<I, Among>> extends true ? IsDiscriminant<I, Among> extends true ? Among : never : never : never;
  export type TargetTier = Exclude<Tier, 'prepend' | 'user'>;
  export type TextHoverProps = {
      scope?: string;
      color?: Color;
      backgroundColor?: Color;
      dimColor?: boolean;
      bold?: boolean;
      italic?: boolean;
      underline?: boolean;
      strikethrough?: boolean;
      inverse?: boolean;
  };
  export type TextProps = {
      hover?: TextHoverProps;
      color?: Color;
      backgroundColor?: Color;
      dimColor?: boolean;
      bold?: boolean;
      italic?: boolean;
      underline?: boolean;
      strikethrough?: boolean;
      inverse?: boolean;
      wrap?: 'wrap' | 'end' | 'middle' | 'truncate' | 'truncate-start' | 'truncate-middle' | 'truncate-end';
  };
  export type ThemeKey = 'text' | 'inverseText' | 'inactive' | 'subtle' | 'suggestion' | 'remember' | 'success' | 'error' | 'warning' | 'merged' | 'claude' | 'permission' | 'planMode' | 'autoAccept' | 'promptBorder' | 'bashBorder' | 'ide' | 'diffAdded' | 'diffRemoved' | 'diffAddedDimmed' | 'diffRemovedDimmed' | 'diffAddedWord' | 'diffRemovedWord';
  export type Tier = (typeof TIERS)[number];
  const TIERS: readonly ["prepend", "user", "append", "builtin", "core"];
  export type Timer = {
      cancel: () => void;
  };
  export type TimerCall = (ms: number, fn: () => void) => Timer;
  export type ToastOptions = {
      timeoutMs?: number;
  };
  export type ToolCallArgs = ToolCallEnvelope extends infer I ? I extends ToolCallEnvelope ? Omit<I, 'tool_use_id'> & ToolCallReserved<I['tool']> : never : never;
  export type ToolCallEnvelope = BuiltinToolCallInput | McpToolCallInput;
  export type ToolCallInput = ToolCallEnvelope & AgentLoop & ToolRequestMeta;
  type ToolCallOverloads = {
      <T extends string>(input: ToolCallArgs & ToolNamed<T>): Promise<ToolCallResult<T>>;
      (input: ToolCallArgs): Promise<ToolCallResult>;
  };
  export type ToolCallReserved<T> = {
      tool: T;
      tool_use_id?: string;
      consent?: string;
  };
  export type ToolCallResult<Name extends string = string> = {
      deny: string;
      result?: undefined;
      context?: undefined;
      ref?: undefined;
      text?: undefined;
      isError?: undefined;
      isReadOnly?: undefined;
  } | {
      result: ToolResultOf<Name>;
      context?: readonly string[];
      ref?: number;
      text?: string;
      isReadOnly?: true;
      isError?: undefined;
      deny?: undefined;
  } | {
      isError: true;
      result: unknown;
      text?: string;
      ref?: number;
      context?: readonly string[];
      isReadOnly?: true;
      deny?: undefined;
  };
  export type ToolDeferral = boolean;
  type ToolEnvelope<Name, Arguments> = {
      tool: Name;
      tool_use_id: string;
  } & Arguments;
  export type ToolInputOf<Name extends string, Arguments> = {
      [K in keyof ToolEnvelope<Name, Arguments>]: ToolEnvelope<Name, Arguments>[K];
  };
  type ToolNamed<T extends string> = {
      readonly tool: T;
  };
  export type ToolRequestMeta = {
      requestMeta?: Record<string, string>;
  };
  export type ToolResultOf<Name extends string> = string extends Name ? unknown : Name extends keyof BuiltinToolResults & string ? BuiltinToolResults[Name] | (Name extends 'Agent' ? AgentCallRecord | AgentTeammateRecord : never) : unknown;
  export type ToolResultSummary = {
      tool_use_id: string;
      text: string;
      isError: boolean;
      result?: unknown;
      meta?: Record<string, unknown>;
  };
  export type ToolSpec = {
      name: string;
      description: string;
      inputSchema?: Record<string, unknown>;
      isDeferred?: ToolDeferral;
  };
  export type ToolUseSummary = {
      tool_use_id: string;
      tool: string;
      input: Record<string, unknown>;
      result?: unknown;
      text?: string;
      isError?: true;
      agentId?: string;
      durationMs?: number;
      meta?: Record<string, unknown>;
  };
  export type TraceEntry<N extends EventName = EventName, E = Args<N>, O = NextResult<N>> = {
      readonly index: number;
      readonly plugin: string;
      readonly tier: Tier;
      readonly event: N;
      readonly outcome: TraceOutcome;
      readonly reason?: string;
      readonly ms: number;
      readonly chunks?: number;
      readonly received: E;
      readonly returned: O | undefined;
  };
  export type TraceOutcome = 'caught' | 'expired' | 'kept' | 'passed' | 'rejected' | 'returned' | 'skipped';
  type TurnCompleteFields = {
      answer: string;
      durationMs: number;
      isAborted: boolean;
      turnId: string;
      agentId?: string;
      usage?: TurnUsage;
  };
  export type TurnCompleteInput = TurnCompleteFields & (TurnCompleteRefused | TurnCompleteUnrefused);
  export type TurnCompleteReason = 'answer' | 'aborted' | 'refusal' | 'error';
  type TurnCompleteRefused = {
      reason: 'refusal';
      refusal: TurnRefusal;
  };
  export type TurnCompleteResult = {
      text: string;
      usage?: TurnUsage;
  };
  type TurnCompleteUnrefused = {
      reason: Exclude<TurnCompleteReason, 'refusal'>;
  };
  export type TurnRefusal = {
      category: string | null;
      explanation: string | null;
  };
  export type TurnStartInput = {
      text: string;
      turnId: string;
  };
  export type TurnStartResult = {
      turnId: string;
  };
  export type TurnStepChunk = TurnStepTextChunk | TurnStepThinkingChunk | TurnStepToolChunk | TurnStepInputChunk | TurnStepStopChunk | TurnStepEngineChunk;
  export type TurnStepEngineChunk = {
      kind: 'engine';
      ref: number;
  };
  export type TurnStepInput = {
      turnId: string;
      index: number;
      model: string;
      effort?: 'low' | 'medium' | 'high' | 'xhigh' | 'max' | number;
      messageCount: number;
      agentId?: string;
  };
  export type TurnStepInputChunk = ChunkRef & {
      kind: 'input';
      index: number;
      json: string;
  };
  export type TurnStepResult = {
      turnId: string;
      index: number;
      answer: string;
      toolUses: readonly TurnStepToolUse[];
      serverToolUses?: readonly TurnStepServerToolUse[];
      stopReason: TurnStopReason;
      usage: TurnUsage | null;
  };
  export type TurnStepServerToolUse = {
      id: string;
      name: string;
      input: unknown;
      startedAt: number;
      endedAt?: number;
  };
  export type TurnStepStopChunk = ChunkRef & {
      kind: 'stop';
      stopReason: TurnStopReason;
      usage: TurnUsage | null;
  };
  export type TurnStepTextChunk = ChunkRef & {
      kind: 'text';
      index: number;
      text: string;
  };
  export type TurnStepThinkingChunk = ChunkRef & {
      kind: 'thinking';
      index: number;
      text: string;
  };
  export type TurnStepToolChunk = ChunkRef & {
      kind: 'tool';
      index: number;
      id: string;
      name: string;
  };
  export type TurnStepToolUse = {
      name: string;
      input: unknown;
  };
  type TurnStopReason = 'end_turn' | 'max_tokens' | 'stop_sequence' | 'tool_use' | 'pause_turn' | 'compaction' | 'refusal' | 'model_context_window_exceeded' | null;
  export type TurnUsage = ModelUsage & {
      model: string;
  };
  export type UiBlitArgs = RasterBlitArgs | ImageBlitArgs;
  export type UiBlitResult = {
      deny?: string;
  };
  export type UiFocusArgs = {
      requestId: string;
      key: string;
  };
  export type UiFocusComponent = 'Pane' | 'AbovePrompt';
  export type UiFocusInput = {
      component: UiFocusComponent;
      requestId: string;
      plugin?: string;
      element?: string;
      origin: UiFocusOrigin;
  };
  export type UiFocusOrigin = {
      kind: 'person';
  } | {
      kind: 'plugin';
      name: string;
  };
  export type UiFocusResult = {
      deny?: string;
  };
  export type UiInputArgument = {
      plugin: string;
      element: string;
      component: RenderComponent;
      requestId: string;
      surface: RenderSurface;
      kind: 'change' | 'submit';
      value: string;
  };
  export type UiInputResult = {
      element: string;
      value: string;
  };
  export type UiLogOptions = {
      to?: UiLogSink;
  };
  export type UiLogSink = 'transcript' | 'debug';
  export type UiMessageArgument = {
      surface: RenderSurface;
      component: RenderComponent;
      requestId: string;
      element: string;
      module: string;
      data: unknown;
  };
  export type UiMessageResult = {
      props?: unknown;
  };
  export type UiOpenResult = {
      isPlaced: true;
  } | {
      isPlaced: false;
      reason: string;
  };
  export type UiPressArgument = {
      plugin: string;
      element: string;
      component: RenderComponent;
      requestId: string;
      surface: RenderSurface;
      link?: PressedLink;
  };
  export type UiPressResult = {
      element: string;
  };
  export type UiScrollArgs = {
      to: UiScrollTarget;
      in?: string;
      block?: UiScrollBlock;
  };
  export type UiScrollBlock = 'start' | 'center' | 'end' | 'nearest';
  export type UiScrollComponent = 'Pane' | 'AbovePrompt';
  export type UiScrollInput = {
      component: UiScrollComponent;
      requestId: string;
      offset: number;
      by: number;
      bodyRows: number;
      contentRows: number;
      origin: UiScrollOrigin;
      pointer?: UiScrollPointer;
  };
  export type UiScrollOrigin = {
      kind: 'person';
  } | {
      kind: 'plugin';
      name: string;
  };
  export type UiScrollPointer = {
      column: number;
      row: number;
  };
  export type UiScrollResult = {
      deny?: string;
  };
  export type UiScrollTarget = {
      requestId: string;
  } | {
      key: string;
  } | 'start' | 'end';
  export type UiSelectArgument = {
      plugin: string;
      element: string;
      component: RenderComponent;
      requestId: string;
      surface: RenderSurface;
      value: string;
  };
  export type UiSelectResult = {
      element: string;
      value: string;
  };
  type UnionToIntersection<U> = (U extends unknown ? (member: U) => void : never) extends (member: infer I) => void ? I : never;
  type UserPromptSubmitHookInput = BaseHookInput & {
      hook_event_name: 'UserPromptSubmit';
      prompt: string;
      source?: 'user' | 'sdk' | 'system' | 'loop_wakeup' | 'schedule_wakeup' | 'poll_event';
      session_title?: string;
  };
  type ValueOrDeny<Value> = {
      value: Value;
      deny?: undefined;
  } | {
      deny: string;
      value?: undefined;
  };
  global {
    const h: (
      tag: string | ((props: never) => RenderNode | null | undefined),
      props: Record<string, unknown> | null | undefined,
      ...children: unknown[]
    ) => RenderNode | null | undefined
    const Fragment: (props: { children?: RenderNode[] }) => RenderElement
    namespace JSX {
      type Element = RenderElement
      type Children = RenderChildren
      type ElementType = (props: never) => RenderNode | null | undefined
      interface IntrinsicElements {}
      interface ElementChildrenAttribute {
        children: unknown
      }
      interface IntrinsicAttributes {
        key?: string
      }
    }
    interface AbortSignal {
      readonly aborted: boolean
      readonly reason: unknown
      throwIfAborted(): void
      addEventListener(
        type: 'abort',
        listener: () => void,
        options?: { once?: boolean },
      ): void
      removeEventListener(type: 'abort', listener: () => void): void
    }
    var AbortSignal: {
      prototype: AbortSignal
      abort(reason?: unknown): AbortSignal
      timeout(milliseconds: number): AbortSignal
      any(signals: AbortSignal[]): AbortSignal
    }
    function atob(data: string): string
    function btoa(data: string): string
  }
}
declare module 'claude-code/testing' {
  import type { Args } from 'claude-code';
  import type { Chunk } from 'claude-code';
  import type { ClassicEventName } from 'claude-code';
  import type { ClassicEventOf } from 'claude-code';
  import type { ClassicResultOf } from 'claude-code';
  import type { ClientKeyEvent } from 'claude-code';
  import type { ClientPointerEvent } from 'claude-code';
  import type { Elements } from 'claude-code';
  import type { EventCalls } from 'claude-code';
  import type { EventName } from 'claude-code';
  import type { HookStream } from 'claude-code';
  import type { JsonValue } from 'claude-code';
  import type { On } from 'claude-code';
  import type { PluginOptions } from 'claude-code';
  import type { PressedLink } from 'claude-code';
  import type { Register } from 'claude-code';
  import type { RenderComponent } from 'claude-code';
  import type { RenderElement } from 'claude-code';
  import type { RenderPropsOf } from 'claude-code';
  import type { RenderSurface } from 'claude-code';
  import type { RenderViewport } from 'claude-code';
  import type { ResultOf } from 'claude-code';
  import type { SessionAppendInput } from 'claude-code';
  import type { StreamingEventName } from 'claude-code';
  import type { Tier } from 'claude-code';
  import type { UiInputArgument } from 'claude-code';
  import type { UiInputResult } from 'claude-code';
  import type { UiPressResult } from 'claude-code';
  import type { UiSelectResult } from 'claude-code';
  export type AsymmetricMatcher = {
      readonly text: string;
  };
  export type AsyncMatchers = {
      [K in keyof Matchers]: (...args: Parameters<Matchers[K]>) => Promise<void>;
  };
  export type ClassicEvent = Exclude<ClassicEventName, 'classic.PreToolUse'> extends `classic.${infer E}` ? E : never;
  export type ClassicFields<E extends ClassicEvent> = Omit<ClassicEventOf[`classic.${E}`], 'hook_event_name' | 'session_id' | 'transcript_path' | 'cwd'> & Partial<Pick<ClassicEventOf[`classic.${E}`], 'session_id' | 'transcript_path' | 'cwd'>>;
  export type ClientScope = {
      in?: string;
  };
  export type Constructor = abstract new (...args: never[]) => unknown;
  export type ElementOfAct = {
      input: 'Input';
      select: 'Select';
      key: 'Client';
      pointer: 'Client';
      post: 'Client';
      advance: 'Client';
      resize: 'Client';
  };
  export type ElementQuery = {
      type?: string;
      key?: string;
      text?: string | RegExp;
      in?: string;
  };
  export type Engine = {
      [N in keyof EventCalls]: N extends 'ui' ? EngineNoun<N> & EnginePress & EngineInput & EngineSelect & EngineMount : EngineNoun<N>;
  } & {
      classic: EngineClassic;
  };
  export type EngineCall<E extends EventName> = E extends StreamingEventName ? (e: Args<E>) => HookStream<Chunk<E>, ResultOf[E]> : (e: Args<E>) => Promise<ResultOf[E]>;
  export type EngineClassic = {
      [E in ClassicEvent]: (e: ClassicFields<E>) => Promise<ClassicResultOf[`classic.${E}`]>;
  };
  export type EngineInput = {
      input: (target: InputTarget) => Promise<UiInputResult | undefined>;
  };
  export type EngineMount = {
      mount: <P extends RenderSurface, C extends RenderComponent>(target: MountTarget<P, C>) => Promise<Mounted<P, C>>;
  };
  export type EngineNoun<N extends keyof EventCalls> = {
      [V in EngineNounEvent<N>]: `${N}.${V}` extends 'tool.call' | 'ui.render' ? EventCalls[N][V] : EngineCall<`${N}.${V}` & EventName>;
  };
  export type EngineNounEvent<N extends keyof EventCalls> = Exclude<keyof EventCalls[N] & string, `${N}.resolve` extends 'ui.resolve' ? 'resolve' : never>;
  export type EnginePress = {
      press: (target: PressTarget) => Promise<UiPressResult | undefined>;
  };
  export type EngineSelect = {
      select: (target: SelectTarget) => Promise<UiSelectResult | undefined>;
  };
  export type Expect = Expecting & Matching;
  export const expect: Expect;
  export type Expectation = Negatable<Matchers> & {
      resolves: Negatable<AsyncMatchers>;
      rejects: Negatable<AsyncMatchers>;
  };
  export type Expecting = (received: unknown, message?: string) => Expectation;
  export type FoundElement = {
      type: string;
      key: string | undefined;
      props: Record<string, unknown>;
      text: string;
      children: unknown[];
  };
  export type InputTarget = {
      plugin: string;
      key: string;
      text: string;
      kind?: UiInputArgument['kind'];
      requestId?: string;
      surface?: RenderSurface;
  };
  export type Matchers = {
      toBe: (expected: unknown) => void;
      toEqual: (expected: unknown) => void;
      toStrictEqual: (expected: unknown) => void;
      toMatchObject: (expected: object) => void;
      toContain: (item: unknown) => void;
      toContainEqual: (item: unknown) => void;
      toHaveLength: (length: number) => void;
      toHaveProperty: (path: string | readonly string[], value?: unknown) => void;
      toBeUndefined: () => void;
      toBeDefined: () => void;
      toBeNull: () => void;
      toBeTruthy: () => void;
      toBeFalsy: () => void;
      toBeNaN: () => void;
      toBeGreaterThan: (bound: number | bigint) => void;
      toBeGreaterThanOrEqual: (bound: number | bigint) => void;
      toBeLessThan: (bound: number | bigint) => void;
      toBeLessThanOrEqual: (bound: number | bigint) => void;
      toMatch: (pattern: string | RegExp) => void;
      toStartWith: (prefix: string) => void;
      toEndWith: (suffix: string) => void;
      toBeInstanceOf: (expected: Constructor) => void;
      toThrow: (expected?: ThrowExpectation) => void;
  };
  export type Matching = {
      any: (expected: Constructor) => AsymmetricMatcher;
      anything: () => AsymmetricMatcher;
      stringContaining: (text: string) => AsymmetricMatcher;
      stringMatching: (pattern: string | RegExp) => AsymmetricMatcher;
      objectContaining: (shape: object) => AsymmetricMatcher;
      arrayContaining: (items: readonly unknown[]) => AsymmetricMatcher;
  };
  export type Mock = {
      clock: (on: On, options?: MockClockOptions) => MockClock;
      store: (on: On, entries?: Readonly<Record<string, unknown>>) => void;
      env: (on: On, variables: Readonly<Record<string, string>>) => void;
      session: (on: On) => MockSession;
  };
  export const mock: Mock;
  export type MockClock = {
      now: () => number;
      advance: (ms: number) => Promise<void>;
      set: (ms: number) => Promise<void>;
      settle: () => Promise<void>;
      sleep: (ms: number) => Promise<void>;
  };
  export type MockClockOptions = {
      now?: number;
  };
  export type MockSession = {
      appended: () => readonly SessionAppendInput[];
  };
  export type Mounted<P extends RenderSurface = RenderSurface, C extends RenderComponent = RenderComponent> = {
      [K in keyof MountedMembers<P, C> as K extends keyof ElementOfAct ? ElementOfAct[K] extends keyof Elements[P] ? K : never : K]: MountedMembers<P, C>[K];
  };
  export type MountedMembers<P extends RenderSurface, C extends RenderComponent = RenderComponent> = {
      readonly surface: P;
      drawn: (scope?: ClientScope) => Promise<RenderElement>;
      find: (query: ElementQuery) => Promise<FoundElement | undefined>;
      findAll: (query: ElementQuery) => Promise<FoundElement[]>;
      press: (target: MountPressTarget) => Promise<UiPressResult | undefined>;
      input: (target: MountInputTarget) => Promise<UiInputResult | undefined>;
      select: (target: MountSelectTarget) => Promise<UiSelectResult | undefined>;
      key: (event: MountKeyEvent) => Promise<void>;
      pointer: (event: MountPointerEvent) => Promise<void>;
      post: (data: JsonValue, scope?: ClientScope) => Promise<void>;
      advance: (ms: number) => Promise<void>;
      resize: (size: MountResizeTarget) => Promise<void>;
      redraw: (props?: RenderPropsOf[C]) => Promise<void>;
      unmount: () => Promise<void>;
  };
  export type MountInputTarget = {
      key: string;
      text: string;
      kind?: UiInputArgument['kind'];
      plugin?: string;
  };
  export type MountKeyEvent = ClientKeyEvent & ClientScope;
  export type MountPointerEvent = ClientPointerEvent & ClientScope;
  export type MountPressTarget = {
      key: string;
      plugin?: string;
      link?: PressedLink;
  };
  export type MountResizeTarget = {
      columns: number;
      rows: number;
      in?: string;
  };
  export type MountSelectTarget = {
      key: string;
      value: string;
      plugin?: string;
  };
  export type MountTarget<P extends RenderSurface = RenderSurface, C extends RenderComponent = RenderComponent> = {
      plugin: string;
      surface: P;
      component: C;
      props: RenderPropsOf[C];
      requestId?: string;
      viewport?: RenderViewport;
  };
  export type Negatable<M> = M & {
      not: M;
  };
  export type Plugin = {
      name: string;
      tier?: PluginTier;
      register: Register;
  };
  export type PluginTier = Exclude<Tier, 'core'>;
  export type PressTarget = {
      plugin: string;
      key: string;
      requestId?: string;
      surface?: RenderSurface;
      link?: PressedLink;
  };
  export type SelectTarget = {
      plugin: string;
      key: string;
      value: string;
      requestId?: string;
      surface?: RenderSurface;
  };
  export const test: (name: string, ...rest: TestRest) => void;
  export type TestBody = ($: Engine, on: On) => unknown;
  export type TestOptions = {
      plugins?: readonly Plugin[];
      timeoutMs?: number;
      options?: PluginOptions;
  };
  export type TestRest = readonly [body: TestBody] | readonly [options: TestOptions, body: TestBody];
  export type ThrowExpectation = string | RegExp | Constructor | WithMessage;
  export const tier: (tier: PluginTier) => void;
  export type WithMessage = {
      message: string;
  };
}
