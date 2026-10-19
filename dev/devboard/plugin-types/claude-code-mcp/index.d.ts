// The inputs of the MCP tools the session had connected when this mod
// was last saved, from each server's tools/list inputSchema.
// Merges into the engine's ToolCallInput (types/ McpToolInputs) so
// `e.tool === "mcp__<server>__<tool>"` narrows to the tool's arguments.
// Written again at a save of the mod with a server connected.
export {}
declare module 'claude-code' {
  interface McpToolInputs {
    /** Create a doc, or apply several operations to one doc atomically. */
    mcp__claude_ai_Claude_Docs__batch: {
      batch?: unknown[]
      container?: {
        kind: string
        id?: string
        create?: {}
      }
      verbose?: boolean
      opId?: string
    }
    /** Create one object in a doc: a tab, its contents, a comment, an upload record. */
    mcp__claude_ai_Claude_Docs__create: {
      object: "file" | "node" | "utterance" | "enum" | "blob"
      engine?: string
      payload: {} | string
      container?: {
        kind: string
        id: string
        version?: string
      }
      verbose?: boolean
      opId?: string
      artifact?: string
    }
    /** Delete one object from a doc: a tab, its contents, a comment, an upload record. A doc keeps at least one tab (deleting its last refuses `last_tab`): to start over, rewrite that tab's contents with `update`, never delete and recreate the tab. */
    mcp__claude_ai_Claude_Docs__delete: {
      ref: {
        object: "project" | "file" | "node" | "utterance"
        id: string
      }
      engine?: string
      container?: {
        kind: string
        id: string
        version?: string
      }
      payload?: {} | string
      verbose?: boolean
      opId?: string
    }
    /** Export one tab inline as base64: pdf, docx, html, text, markdown or notion (Notion-flavored markdown, what notion-create-pages takes). To just keep the file in the doc's files, create a blob {from: {object: "file", id}, format} instead (no large result). */
    mcp__claude_ai_Claude_Docs__export: {
      container: {
        kind: string
        id: string
        version?: string
      }
      file: string
      format: "markdown" | "text" | "html" | "docx" | "pdf" | "notion"
      paper?: "letter" | "a4"
      maxBytes?: number
    }
    /** Docs guides: topic.instructions repeats the server instructions. Read it only if your client dropped them. Also topic.<name>, refusal.<code>. After a doc's birth → ["topic.index"]. */
    mcp__claude_ai_Claude_Docs__guide: {
      /** topic.<name> (instructions, index, editing, tabs, comments, charts, chart-definition, diagram, uploads, sharing, skill) or refusal.<code>; several per call is fine. */
      items?: unknown[]
    }
    /** List a tab's or a doc's comment history (threads, replies, resolves). */
    mcp__claude_ai_Claude_Docs__query: {
      container?: {
        kind: string
        id: string
        version?: string
      }
      object?: "utterance"
      payload?: {} | string
    }
    /** Read a doc (lists its tabs), a tab's contents, or a comment. A claude.ai/[code/]artifact/[<title>-]<id> link → `ref {"object":"project","id":"<id>"}` first; reads inside it take `container {"kind":"project","id":"<id>"}`. */
    mcp__claude_ai_Claude_Docs__read: {
      ref: {
        object: "project" | "file" | "node" | "utterance" | "enum" | "blob"
        id: string
      }
      engine?: string
      container?: {
        kind: string
        id: string
        version?: string
      }
      payload?: {} | string
    }
    /** Edit a tab's contents, rename a doc or tab, or change a stored value. */
    mcp__claude_ai_Claude_Docs__update: {
      ref: {
        object: "project" | "file" | "node" | "utterance" | "enum"
        id: string
      }
      engine?: string
      payload: {} | string
      container?: {
        kind: string
        id: string
        version?: string
      }
      verbose?: boolean
      opId?: string
      answering?: string
    }
    /** Gets diagnostic info. */
    mcp__ide__getDiagnostics: {
      uri?: string
    }
    /** Builds the IDE Call Hierarchy tree for a method, function, constructor, or supported type target. Use it to see who calls a symbol (`INCOMING_CALLS`) or what the symbol calls (`OUTGOING_CALLS`). Strongly prefer this tool over usage search, text search, or regex search when evaluating dependencies by actual calls. It uses IDE call hierarchy data, so it provides more precise call relationships with less noise and fewer follow-up calls than primitive searches. Pass `symbolFqn` as a fully qualified name, for example `com.example.Service.run`. If the name is ambiguous, the tool returns exact signatures; pass one of them back as `symbolFqn`. If you only know a short name or fragment, use `search_symbol` first to find the target. The result is an expandable text tree. Each node includes `filePath` and `treePath`; `filePath` is project-relative when possible. Pass `treePath` back to render the subtree. Use `childOffset` to continue after a truncated `... and n more` line. `depth`, `maxChildren`, and `maxNodes` bound the rendered tree. Symbols can come from project sources, source jars, or decompiled binary jar dependencies when the IDE can resolve them. */
    mcp__idea__analyze_calls: {
      /** Plain fully qualified symbol name, or an exact signature returned by an ambiguity error or copied from a rendered child node. If you only know a short name or fragment, use `search_symbol` first and pass the best fully qualified callable name here. Examples: `com.example.Service.run`, `com.example.Service.run(String)`, or `org.assertj.core.api.Assertions.assertThat(String)`. Do not pass file path, line, column, or a separate target signature. */
      symbolFqn: string
      /** Call analysis direction. Use `INCOMING_CALLS` to show callers of `symbolFqn`, or `OUTGOING_CALLS` to show symbols called from `symbolFqn`. */
      analysisKind: "INCOMING_CALLS" | "OUTGOING_CALLS"
      /** Maximum number of call levels to render below the requested subtree root. Default: 5. Use 0 to render only the subtree root. */
      depth?: number
      /** Maximum number of direct children rendered for each node. Default: 50. */
      maxChildren?: number
      /** Maximum total number of rendered call nodes. Default: 1000. */
      maxNodes?: number
      /** Optional path to a subtree root, copied exactly from a previous `analyze_calls` result. Null or omitted means the root path `[]`. Each component is an exact signature, not a display name. */
      treePath?: string[]
      /** Offset for paging direct children of the node addressed by `treePath`. Default: 0. */
      childOffset?: number
      /** Timeout in milliseconds */
      timeout?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Apply a patch using the Codex apply_patch format or unified git diff format. Supports Add, Delete, and Update operations with optional Move to path for updates. Paths must stay inside the project directory. */
    mcp__idea__apply_patch: {
      /** Patch text in the apply_patch format or unified git diff format. */
      input?: string
      /** Alias of `input` for compatibility with clients that send `{patch: ...}`. */
      patch?: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Triggers building of the project or specified files, waits for completion, and returns build errors. Use this tool to build the project or compile files and get detailed information about compilation errors and warnings. You have to use this tool after performing edits to validate if the edits are valid. */
    mcp__idea__build_project: {
      /** Whether to perform full rebuild the project. Defaults to false. Effective only when `filesToRebuild` is not specified. */
      rebuild?: boolean
      /** If specified, only compile files with the specified paths. Paths are relative to the project root. */
      filesToRebuild?: string[]
      /** Timeout in milliseconds */
      timeout?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Cancels a running query using its unique ID. */
    mcp__idea__cancel_sql_query: {
      /** The unique ID of a query session. */
      sessionId: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Create a new database connection (data source) by name, DBMS (dbms), JDBC URL (url) and flag to check connection (needToCheckDs). All parameters are required. Returns connection diagnostic info. */
    mcp__idea__create_database_connection: {
      /** Unique name of the database connection. */
      name: string
      /** Name of the database management system (DBMS) */
      dbms: string
      /** Fully-formed JDBC URL of the database connection (e.g. `jdbc:postgresql://<host>:<port>/<database>`) */
      url: string
      /** Whether to test the connection right after the data source is created/edited. Set to `false` when configuring multiple connections in a batch — the per-connection probe is expensive, and `test_database_connection` can be called explicitly for the connections that matter. */
      needToCheckDs: boolean
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Creates a new file at the specified path within the project directory and optionally populates it with text if provided. Use this tool to generate new files in your project structure. Note: Creates any necessary parent directories automatically */
    mcp__idea__create_new_file: {
      /** Path where the file should be created relative to the project root */
      pathInProject: string
      /** Content to write into the new file */
      text?: string
      /** Whether to overwrite an existing file if exists. If false, an exception is thrown in case of a conflict. */
      overwrite?: boolean
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Edit an existing database connection (data source) identified by `connectionId`. Updates the connection's DBMS driver and JDBC URL; the connection `name` is preserved. Required parameters: connectionId, dbms, url, needToCheckDs Returns connection diagnostic info. Do not use this tool for DDL data sources as they have no underlying DBMS connection. */
    mcp__idea__edit_database_connection: {
      /** The unique ID of a database connection. */
      connectionId: string
      /** Name of the database management system (DBMS) */
      dbms: string
      /** Fully-formed JDBC URL of the database connection (e.g. `jdbc:postgresql://<host>:<port>/<database>`) */
      url: string
      /** Whether to test the connection right after the data source is created/edited. Set to `false` when configuring multiple connections in a batch — the per-connection probe is expensive, and `test_database_connection` can be called explicitly for the connections that matter. */
      needToCheckDs: boolean
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Run either an existing run configuration by name or a temporary run configuration created from a code location (`filePath` + `line`) in the current project, then wait up to specified timeout for it to finish. Use this tool with either a configuration name returned by `get_run_configurations`, or with a run point (`filePath` + `line`) returned by `get_run_configurations(filePath = ...)`. Optional launch overrides (`programArguments`, `workingDirectory`, `envs`) are applied only for this run and are not persisted. Do not pass these override parameters unless you explicitly need to change the configured launch values for this run. Missing/null override parameters keep existing run configuration values unchanged. For string overrides (`programArguments`, `workingDirectory`), missing/null or empty string (`""`) keeps the existing value unchanged. Pass a whitespace-only string such as `" "` to clear an existing value for this launch. Pass either `configurationName`, or `filePath` together with `line`. These modes are mutually exclusive. Behavior: - When `waitForExit=true`, waits up to `timeout` milliseconds for process termination. If the timeout expires, the process keeps running in the background and `exitCode` is omitted from the result. - When `waitForExit=false`, waits only for the process to start, then returns immediately without applying `timeout`. - `fullOutputPath` points to a temp file with the full raw output and may continue growing while the process is alive. Returns the execution result including current output snapshot, optional exit code, and optional `fullOutputPath`. */
    mcp__idea__execute_run_configuration: {
      /** Name of the existing run configuration to execute */
      configurationName?: string
      /** File path relative to the project root. Provide together with `line` to create and execute a temporary run configuration from code context. */
      filePath?: string
      /** 1-based line number for `filePath`. Provide together with `filePath` and do not combine with `configurationName`. */
      line?: number
      /** Timeout in milliseconds */
      timeout?: number
      /** Whether to wait for process termination. If false, the tool returns immediately after the process starts and ignores `timeout`. */
      waitForExit?: boolean
      /** Optional program arguments override for this launch only. Missing/null or empty string keeps the existing value; whitespace-only string clears it. */
      programArguments?: string
      /** Optional working directory override for this launch only. Missing/null or empty string keeps the existing value; whitespace-only string clears it. */
      workingDirectory?: string
      /** Optional environment variable overrides for this launch only. Missing/null keeps existing env unchanged; when provided, values are merged over existing env. */
      envs?: {}
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Executes a SQL query against the given database connection. Do not use this tool for DDL data sources as they have no underlying DBMS connection. Reports execution status (success/error) with error details when applicable. Returns query results in CSV format, if any. */
    mcp__idea__execute_sql_query: {
      /** The unique ID of a database connection. */
      connectionId: string
      /** Name of the database the schema belongs to. Might be empty if DBMS has no databases, but only schemas. Together with `schemaName` property forms qualified schema name that uniquely identifies the schema within the connection. */
      databaseName: string
      /** Name of the schema. */
      schemaName: string
      /** SQL query to be executed. */
      queryText: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Executes a specified shell command in the IDE's integrated terminal. Use this tool to run terminal commands within the IDE environment. Requires a command parameter containing the shell command to execute. Important features and limitations: - Checks if process is running before collecting output - Limits output to 2000 lines (truncates excess) - Times out after specified timeout with notification - Requires user confirmation unless "Brave Mode" is enabled in settings Returns possible responses: - Terminal output (truncated if > 2000 lines) - Output with interruption notice if timed out - Error messages for various failure cases */
    mcp__idea__execute_terminal_command: {
      /** Shell command to execute */
      command: string
      /** Whether to execute the command in a default user's shell (bash, zsh, etc.). Useful if the command is not a commandline but a shell script, or if it's important to preserve real environment of the user's terminal. In the case of 'false' value the command will be started as a process */
      executeInShell?: boolean
      /** Whether to reuse an existing terminal window. Allows to avoid creating multiple terminals */
      reuseExistingTerminalWindow?: boolean
      /** Timeout in milliseconds */
      timeout?: number
      /** Maximum number of lines to return */
      maxLinesCount?: number
      /** How to truncate the text: from the start, in the middle, at the end, or don't truncate at all */
      truncateMode?: "START" | "MIDDLE" | "END" | "NONE"
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Universal tool executor that can invoke specific IDE MCP tool dynamically. */
    mcp__idea__execute_tool: {
      /** Command-line string with tool name and arguments */
      command: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Fetches rows from an already executed query by its id, starting at the given row offset. Returns the same shape as `execute_sql_query`: the `resultSetId` and the rendered result in CSV format. Use this tool to paginate over a previously returned `resultSetId` from `execute_sql_query` or `preview_table_data`. */
    mcp__idea__fetch_query_result: {
      /** The opaque result set ID returned by a previous `execute_sql_query` or `preview_table_data` call. */
      resultSetId: string
      /** Row offset to start fetching from (0-based). */
      offset: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Returns the Inspection KTS API documentation for the target language. Provides available classes and functions that can be used when writing inspection.kts files. */
    mcp__idea__generate_inspection_kts_api: {
      /** Target language: 'Java' or 'Kotlin' */
      language: string
      /** If true, wraps the API content in <API> and <api.kt> tags */
      wrapInTags?: boolean
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Returns example inspection.kts templates for the target language to guide code generation. Provides XML-wrapped examples showing how to write inspections using the InspectionKts API. */
    mcp__idea__generate_inspection_kts_examples: {
      /** Target language for examples: 'Java', 'Kotlin', or 'Any' (default) */
      language?: string
      /** If true, includes additional curated examples besides templates */
      includeAdditionalExamples?: boolean
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Creates a PSI tree for provided Java or Kotlin code and returns it as indented text. Use this tool to understand the PSI structure of code snippets when writing inspections. The output shows element types and their hierarchy, with hints about when node.children() is needed. */
    mcp__idea__generate_psi_tree: {
      /** Source code snippet to parse */
      code: string
      /** Programming language: 'Java' or 'Kotlin' */
      language: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Returns active editor's and other open editors' file paths relative to the project root. Use this tool to explore current open editors. */
    mcp__idea__get_all_open_file_paths: {
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Retrieves the structure of a database object (columns, types, keys, indexes) within a particular schema as a hierarchical text representation. In case of ambiguity returns definition of all applicable objects. */
    mcp__idea__get_database_object_description: {
      /** The unique ID of a database connection. */
      connectionId: string
      /** Name of the database the schema belongs to. Might be empty if DBMS has no databases, but only schemas. Together with `schemaName` property forms qualified schema name that uniquely identifies the schema within the connection. */
      databaseName: string
      /** Name of the schema. */
      schemaName: string
      /** Non-empty object kind (e.g., table, view, routine). */
      kind: string
      /** Non-empty object name of the specified kind (e.g., table or view name). */
      objectName: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Analyzes the specified file for errors and warnings using IntelliJ's inspections. Use this tool to identify coding issues, syntax errors, and other problems in a specific file. Returns a list of problems found in the file, including severity, description, and location information. Note: Only analyzes files within the project directory. Note: Lines and Columns are 1-based. */
    mcp__idea__get_file_problems: {
      /** Path relative to the project root */
      filePath: string
      /** Whether to include only errors or include both errors and warnings */
      errorsOnly?: boolean
      /** Timeout in milliseconds */
      timeout?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Get a list of all dependencies defined in the project. Includes JPS module libraries and ecosystem-specific dependencies contributed by language plugins. (e.g. package.json, deno.json dependencies) Each entry has a name and, when known, a version, a dependencyType (e.g. devDependencies), and a source (e.g. jps-library, package.json). Returns structured information about project library names. */
    mcp__idea__get_project_dependencies: {
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Get a list of all modules in the project with their types. Returns structured information about each module including name and type. */
    mcp__idea__get_project_modules: {
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Retrieves the list of VCS roots in the project. This is useful to detect all repositories in a multi-repository project. */
    mcp__idea__get_repositories: {
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Returns either project run configurations or executable code locations, depending on the input. Without `filePath`, this tool lists the project's existing run configurations. The result includes configuration names and, when available, launch details such as program arguments, working directory, environment variables, and `supportsDynamicLaunchOverrides`. `supportsDynamicLaunchOverrides` is the source-of-truth capability flag for one-time launch overrides (`programArguments`, `workingDirectory`, `envs`) in `execute_run_configuration` and `xdebug_start_debugger_session`. Only pass those override parameters when this flag is `true` for the selected configuration. With `filePath`, this tool discovers executable entry points (run points) in that file, such as test methods, main methods, or other executable entry points where the IDE shows a Run gutter icon. The result contains `filePath` and `runPoints`; use the returned line numbers with `execute_run_configuration` to run from code. */
    mcp__idea__get_run_configurations: {
      /** Optional file path relative to the project root. When provided, returns run points (executable entry points) in the file instead of project-wide run configurations. */
      filePath?: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Retrieves information about the symbol at the specified position in the specified file. Provides the same information as Quick Documentation feature of IntelliJ IDEA does. This tool is useful for getting information about the symbol at the specified position in the specified file. The information may include the symbol's name, signature, type, documentation, etc. It depends on a particular language. If the position has a reference to a symbol the tool will return a piece of code with the declaration of the symbol if possible. Use this tool to understand symbols declaration, semantics, where it's declared, etc. */
    mcp__idea__get_symbol_info: {
      /** Path relative to the project root */
      filePath: string
      /** 1-based line number */
      line: number
      /** 1-based column number */
      column: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Retrieves Git status for one or more repositories in the current project. Returns porcelain-style index/worktree status codes and summary counters. By default all Git repositories are returned. */
    mcp__idea__git_status: {
      /** Optional path relative to project root used to select a single containing repository */
      repositoryPathRelativeToProject?: string
      /** Whether to include untracked files */
      includeUntracked?: boolean
      /** Whether to include ignored files */
      includeIgnored?: boolean
      /** Maximum number of entries returned per repository */
      limit?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Introspects a database schema, loading its metadata (tables, columns, indexes, etc.) into the local model. Use this when a schema's `isIntrospected` flag is false and you need to investigate the schema's structure, or to refresh stale metadata. Returns the schema identifier with updated introspection status. */
    mcp__idea__introspect_schema: {
      /** The unique ID of a database connection. */
      connectionId: string
      /** Name of the database the schema belongs to. Might be empty if DBMS has no databases, but only schemas. Together with `schemaName` property forms qualified schema name that uniquely identifies the schema within the connection. */
      databaseName: string
      /** Name of the schema. */
      schemaName: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Analyzes the specified files for errors and warnings using IntelliJ's inspections. Use this tool to lint several files after editing them. Returns per-file problems with severity, description, and location information. Batch responses may include file entries with `timedOut: true` and empty `problems` when individual files exceed the available budget. File entries with a `notAnalyzedReason` indicate files that could not be analyzed (e.g., outside project content roots, excluded, or unsupported file type). Top-level `more: true` means the batch is incomplete. `min_severity` must be `warning` or `error`; defaults to `warning`. Note: Only analyzes files within the project directory. Note: Lines and Columns are 1-based. */
    mcp__idea__lint_files: {
      /** List of project-relative files to analyze. Duplicate paths are ignored after normalization. */
      files: string[]
      /** Minimum severity to include: `warning` or `error`. Defaults to `warning`. */
      min_severity?: string
      /** Timeout in milliseconds */
      timeout?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Retrieves a list of configured database connections or data sources in the project. */
    mcp__idea__list_database_connections: {
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Retrieves a list of database schemas in the specified database connection. */
    mcp__idea__list_database_schemas: {
      /** The unique ID of a database connection. */
      connectionId: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Provides a tree representation of the specified directory in the pseudo graphic format like `tree` utility does. Use this tool to explore the contents of a directory or the whole project. You MUST prefer this tool over listing directories via command line utilities like `ls` or `dir`. */
    mcp__idea__list_directory_tree: {
      /** Path relative to the project root */
      directoryPath: string
      /** Maximum recursion depth */
      maxDepth?: number
      /** Timeout in milliseconds */
      timeout?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Retrieves a list of recent (including currently running) queries for the given database connection. Do not use this tool for DDL data sources as they have no underlying DBMS connection. */
    mcp__idea__list_recent_sql_queries: {
      /** The unique ID of a database connection. */
      connectionId: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Retrieves supported schema object kinds (e.g., table, view, routine) for the given database connection. */
    mcp__idea__list_schema_object_kinds: {
      /** The unique ID of a database connection. */
      connectionId: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Retrieves a list of database objects within the given schema. */
    mcp__idea__list_schema_objects: {
      /** The unique ID of a database connection. */
      connectionId: string
      /** Name of the database the schema belongs to. Might be empty if DBMS has no databases, but only schemas. Together with `schemaName` property forms qualified schema name that uniquely identifies the schema within the connection. */
      databaseName: string
      /** Name of the schema. */
      schemaName: string
      /** Object kind to filter by (e.g., table, view). If null, returns all objects in the schema. */
      kind?: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Opens the specified file in the JetBrains IDE editor. Requires a filePath parameter containing the path to the file to open. The file path can be absolute or relative to the project root. */
    mcp__idea__open_file_in_editor: {
      /** Path relative to the project root */
      filePath: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Previews data of the table, view, materialized view or other table-like object using given database connection. Do not use this tool for DDL data sources as they have no underlying DBMS connection. Returns table content in CSV format */
    mcp__idea__preview_table_data: {
      /** The unique ID of a database connection. */
      connectionId: string
      /** Name of the database the schema belongs to. Might be empty if DBMS has no databases, but only schemas. Together with `schemaName` property forms qualified schema name that uniquely identifies the schema within the connection. */
      databaseName: string
      /** Name of the schema. */
      schemaName: string
      /** Name of the table. */
      tableName: string
      /** Maximum number of rows to return. Default is 10. You must NOT pass zero or negative value for this argument. */
      maxRowCount?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Reads a file in the project directory or from any project dependency or other project source root. Can read sources inside Jar/Jrt files and decompile Java class files inside Jar/Jrt files or on disk. Returns numbered lines (1-indexed) as text. By default, reads up to 2000 lines starting from the beginning of the file. The maximum accepted limit is 5000 lines. */
    mcp__idea__read_file: {
      /** Path to the file. Supports project-relative paths, paths with '..', absolute paths, archive entries like '/path/lib.jar!/pkg/Foo.class', and URLs such as 'file://', 'jar://', and 'jrt://'. Any path returned from the other tools can be passed as is (e.g. paths from 'search_*' tools). */
      file_path: string
      /** 1-based line number to start reading from */
      offset?: number
      /** Maximum number of lines to return (default: 2000, max: 5000) */
      limit?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Reformats the specified files in the JetBrains IDE. Use this tool to apply code formatting rules to files identified by their project-relative paths. */
    mcp__idea__reformat_file: {
      /** List of project-relative files to reformat. Duplicate paths are ignored after normalization. */
      files: string[]
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Renames a symbol (variable, function, class, etc.) in the specified file. Use this tool to perform rename refactoring operations. The `rename_refactoring` tool is a powerful, context-aware utility. Unlike a simple text search-and-replace, it understands the code's structure and will intelligently update ALL references to the specified symbol throughout the project, ensuring code integrity and preventing broken references. It is ALWAYS the preferred method for renaming programmatic symbols. Requires three parameters: - pathInProject: The relative path to the file from the project's root directory (e.g., `src/api/controllers/userController.js`) - symbolName: The exact, case-sensitive name of the existing symbol to be renamed (e.g., `getUserData`) - newName: The new, case-sensitive name for the symbol (e.g., `fetchUserData`). Returns a success message if the rename operation was successful. Returns an error message if the file or symbol cannot be found or the rename operation failed. */
    mcp__idea__rename_refactoring: {
      /** Path relative to the project root */
      pathInProject: string
      /** Name of the symbol to rename */
      symbolName: string
      /** New name for the symbol */
      newName: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Compiles an inspection.kts script and runs it against a target file. Returns compilation errors if any, or the list of problems found by the inspection. Use this tool to test inspection.kts scripts during development. */
    mcp__idea__run_inspection_kts: {
      /** The inspection.kts script content to compile and run */
      inspectionKtsCode: string
      /** Relative path of the target file inside project to analyze (e.g., 'src/my/package/Example.kt' */
      contextPath: string
      /** The content of the target file to analyze. If not provided, the file must exist in the project. */
      targetFileContent?: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Searches for files by glob pattern within the project. Use this tool when you need to match file paths using glob syntax. Glob patterns are relative to the project root. Examples: "** /*.kt", "src/** /Foo*.java", "build.gradle.kts". Patterns without '/' are treated as "** /pattern". Paths are optional additional glob filters relative to the project root. */
    mcp__idea__search_file: {
      /** Glob pattern to search for */
      q: string
      /** Optional list of project-relative glob patterns to filter results. Supports '!' excludes. Trailing '/' expands to '**'. Patterns without '/' are treated as '** /pattern'. Empty strings are ignored. */
      paths?: string[]
      /** Whether to include excluded/ignored files in results */
      includeExcluded?: boolean
      /** Maximum number of results to return */
      limit?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Searches for regex matches within project files. Use this tool when you need regex search with match coordinates. Results include match coordinates when available (1-based line/column, end exclusive). Paths are glob patterns relative to the project root. Examples: ["src/**", "!** /test/**"], ["** /*.kt"], ["foo/"]. */
    mcp__idea__search_regex: {
      /** Regex pattern to search for */
      q: string
      /** Optional list of project-relative glob patterns to filter results. Supports '!' excludes. Trailing '/' expands to '**'. Patterns without '/' are treated as '** /pattern'. Empty strings are ignored. */
      paths?: string[]
      /** Maximum number of results to return */
      limit?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Searches for symbols (classes, methods, fields). Use this tool for semantic lookup by identifier fragments. Results include match coordinates when available (1-based line/column, end exclusive). For call graph questions, use this only to locate the target symbol, then pass the fully qualified callable name to `analyze_calls` instead of using text search or Find Usages manually. Paths are glob patterns relative to the project root. By default this searches project symbols only. If you don't find a suitable result, try again with include_external=true to search SDK and library symbols too. */
    mcp__idea__search_symbol: {
      /** Symbol query text */
      q: string
      /** Optional list of project-relative glob patterns to filter results. Supports '!' excludes. Trailing '/' expands to '**'. Patterns without '/' are treated as '** /pattern'. Empty strings are ignored. */
      paths?: string[]
      /** Whether to include SDK and library symbols. Disabled by default; if nothing suitable is found, try again with include_external=true. */
      include_external?: boolean
      /** Maximum number of results to return */
      limit?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Searches for a text substring within project files. Use this tool for fast text search with match coordinates. Results include match coordinates when available (1-based line/column, end exclusive). Paths are glob patterns relative to the project root. Examples: ["src/**", "!** /test/**"], ["** /*.kt"], ["foo/"]. */
    mcp__idea__search_text: {
      /** Text to search for */
      q: string
      /** Optional list of project-relative glob patterns to filter results. Supports '!' excludes. Trailing '/' expands to '**'. Patterns without '/' are treated as '** /pattern'. Empty strings are ignored. */
      paths?: string[]
      /** Maximum number of results to return */
      limit?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Checks whether a specific database connection is valid and reachable. Do not use this tool for DDL data sources as they have no underlying DBMS connection. Returns connection diagnostic info. */
    mcp__idea__test_database_connection: {
      /** The unique ID of a database connection. */
      id: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Controls the execution of a debug session. Use this tool to step through code, resume execution, pause, or stop the debug session. Preconditions: - A debug session must exist. - `STEP_*` and `RESUME` require a suspended session. Actions: - STEP_INTO: Step into the next method call - STEP_OVER: Step over the current line - STEP_OUT: Step out of the current method - RESUME: Resume program execution until the next breakpoint - PAUSE: Pause program execution - STOP: Stop the debug session - WAIT_FOR_PAUSE: Wait until the session pauses (breakpoint hit or paused manually) - DRAIN_EVENTS: Drain tracepoint outputs for the session (breakpoint errors are drained for all actions) Important notes: - If the program is running, use WAIT_FOR_PAUSE or PAUSE before STEP_* / RESUME. - Use a current `sessionId` from `xdebug_get_debugger_status` or `xdebug_start_debugger_session`. If a session stops, times out, or disappears, refresh the session list before the next session-scoped call. - RESUME does NOT set breakpoints. If there are no enabled breakpoints (or none will be hit next), the program may run to completion and the session may stop without pausing. - After RESUME, call WAIT_FOR_PAUSE to confirm the next suspension. If WAIT_FOR_PAUSE times out, consider PAUSE and re-check breakpoints. - `DRAIN_EVENTS` also requires an existing session; do not reuse a stale `sessionId` after the session has terminated. Next call: - After `RESUME`, call `xdebug_control_session(action=WAIT_FOR_PAUSE)`. - After a paused result, call `xdebug_get_stack` / `xdebug_get_frame_values` / `xdebug_evaluate_expression`. Status values in the result: - running: Program is executing - paused: Execution is suspended (breakpoint, step, or manual pause); paused results also include `frameValues`, a current-frame snapshot in `xdebug_get_frame_values(depth=0)` format when available - stopped: Debug session has terminated - `breakpointErrorsTail` is returned for any action - `tracepointOutputsTail` is returned only for `DRAIN_EVENTS` Event support scope: - Breakpoint error and tracepoint output events are currently reported only by JVM-based debuggers (Java, Kotlin, etc.). - On other debugger backends these event tails can be empty even when breakpoints/logging are configured. */
    mcp__idea__xdebug_control_session: {
      /** Debug session ID. Use the current ID returned by `xdebug_get_debugger_status` or `xdebug_start_debugger_session`. If a session has stopped, timed out, or disappeared, refresh the session list before reusing an old ID. Format: uses session name as ID by default; if multiple sessions share the same name, ID is `<sessionName>#<executionId>`. If null and exactly one active session exists, it is selected automatically. If multiple sessions are active and sessionId is omitted, the call fails. Default: null. */
      sessionId?: string
      /** Action to perform: STEP_INTO, STEP_OVER, STEP_OUT, RESUME, PAUSE, STOP, WAIT_FOR_PAUSE, DRAIN_EVENTS. Event draining is currently populated only by JVM-based debuggers (Java, Kotlin, etc.). */
      action: "STEP_INTO" | "STEP_OVER" | "STEP_OUT" | "RESUME" | "PAUSE" | "STOP" | "WAIT_FOR_PAUSE" | "DRAIN_EVENTS"
      /** Timeout in milliseconds to wait for action completion. Guidance: STEP_* / PAUSE usually 5000-15000; WAIT_FOR_PAUSE usually 30000-120000 depending on workload and breakpoints. Default: 30000. */
      timeout?: number
      /** Maximum number of latest events to drain per event list. For DRAIN_EVENTS this limit is applied independently to breakpointErrorsTail and tracepointOutputsTail. Default: 100. */
      eventsLimit?: number
      /** Compatibility flag. Returned events are always removed from internal buffers, regardless of this value. */
      clearEventsAfterRead?: boolean
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Evaluates an expression in the context of the current stack frame. Use this tool to compute values, call methods, or inspect expressions during debugging. Preconditions: - Session must be suspended. - Evaluation must be supported for the selected frame/language. - `expression` must be a valid expression in the language of the current frame. The result is returned as: - depth == 0: just the presentation of the evaluated expression - depth > 0: the presentation plus a pseudo-graphics tree of its children up to the requested depth Input rules: - Pass raw expression text exactly as the debugger evaluator should parse it. - Do not pass JSON-escaped payloads or literal escape sequences such as `\\"text\\"`. Next call: - If expression confirms hypothesis, continue with `xdebug_control_session(STEP_*|RESUME)`. - If more detail is needed, inspect related values via `xdebug_get_frame_values` / `xdebug_get_value_by_path`. */
    mcp__idea__xdebug_evaluate_expression: {
      /** Debug session ID. Use the current ID returned by `xdebug_get_debugger_status` or `xdebug_start_debugger_session`. If a session has stopped, timed out, or disappeared, refresh the session list before reusing an old ID. Format: uses session name as ID by default; if multiple sessions share the same name, ID is `<sessionName>#<executionId>`. If null and exactly one active session exists, it is selected automatically. If multiple sessions are active and sessionId is omitted, the call fails. Default: null. */
      sessionId?: string
      /** Stack frame index counted from the top of the stack, the same `index` `xdebug_get_stack` reports: 0 is the frame execution is in, 1 its caller, and so on. Obtain this from the current paused `xdebug_get_stack` result; do not reuse a cached frame index after `RESUME`, `STEP_*`, `xdebug_run_to_line`, or any change in paused location. If null, uses the frame currently selected in the debugger, the one `xdebug_get_stack` marks `isCurrent`. Default: null. */
      frameIndex?: number
      /** Expression to evaluate in the current context. Pass raw expression text in the language of the current frame; do not pass JSON-escaped payloads or literal backslash-escaped quoted text. */
      expression: string
      /** Maximum depth for expanding children of the evaluated result (0 = value only, 1 = immediate children, 2 = children + grandchildren, etc.). Default: 0. */
      depth?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Returns the current status of the debugger including all active debug sessions. Use this tool to get an overview of all running debug sessions and their states. Preconditions: - None. Returns explicit `sessions[]` and `activeSessionId`. Next call: - If no sessions are running, call `xdebug_start_debugger_session`. - If multiple sessions are active, use returned `id` as `sessionId` in subsequent calls. */
    mcp__idea__xdebug_get_debugger_status: {
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Returns the values visible in the specified stack frame as a tree structure. Use this tool to inspect local variables, parameters, and fields or other values available at a specific point in the call stack. Preconditions: - Session must be suspended. - Frame index should come from the current paused `xdebug_get_stack` result. Format: - Nodes that have children are marked with `+`. Next call: - Use `xdebug_get_value_by_path` to drill into nested fields. - Use `xdebug_evaluate_expression` for computed checks in the same frame. - Do not reuse a cached `frameIndex` after `RESUME`, `STEP_*`, `xdebug_run_to_line`, or any change in paused location. */
    mcp__idea__xdebug_get_frame_values: {
      /** Debug session ID. Use the current ID returned by `xdebug_get_debugger_status` or `xdebug_start_debugger_session`. If a session has stopped, timed out, or disappeared, refresh the session list before reusing an old ID. Format: uses session name as ID by default; if multiple sessions share the same name, ID is `<sessionName>#<executionId>`. If null and exactly one active session exists, it is selected automatically. If multiple sessions are active and sessionId is omitted, the call fails. Default: null. */
      sessionId?: string
      /** Stack frame index counted from the top of the stack, the same `index` `xdebug_get_stack` reports: 0 is the frame execution is in, 1 its caller, and so on. Obtain this from the current paused `xdebug_get_stack` result; do not reuse a cached frame index after `RESUME`, `STEP_*`, `xdebug_run_to_line`, or any change in paused location. If null, uses the frame currently selected in the debugger, the one `xdebug_get_stack` marks `isCurrent`. Default: null. */
      frameIndex?: number
      /** Maximum depth for expanding nested objects (0 = no children (only frame variables), 1 = variables with first level children, 2 = two levels of children, etc.). Default: 0. */
      depth?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Returns the call stack for a thread in the debug session. Use this tool to see the sequence of method calls that led to the current execution point. Preconditions: - Session must be suspended. Behavior: - `threadId` should come from `xdebug_get_threads` and matches the debugger thread display name (defaults to active thread). - Includes frames even when source position is missing (file/line may be null). Pagination: - `offset`/`limit` are applied after collecting the full stack. Frame fields include: index, file, line, isCurrent, presentation. `file` is reported as provided by the debugger (no path normalization). Next call: - Use frame index from the current paused result in `xdebug_get_frame_values`, `xdebug_get_value_by_path`, or `xdebug_evaluate_expression`. - Do not reuse a cached `frameIndex` after `RESUME`, `STEP_*`, `xdebug_run_to_line`, or any change in paused location. */
    mcp__idea__xdebug_get_stack: {
      /** Debug session ID. Use the current ID returned by `xdebug_get_debugger_status` or `xdebug_start_debugger_session`. If a session has stopped, timed out, or disappeared, refresh the session list before reusing an old ID. Format: uses session name as ID by default; if multiple sessions share the same name, ID is `<sessionName>#<executionId>`. If null and exactly one active session exists, it is selected automatically. If multiple sessions are active and sessionId is omitted, the call fails. Default: null. */
      sessionId?: string
      /** Thread ID to get stack for. This value should come from `xdebug_get_threads` and matches the debugger thread display name, not an opaque numeric ID. If not specified, uses the current/active thread. Default: null. */
      threadId?: string
      /** Max frames to return. Default: 200. */
      limit?: number
      /** Page offset. Default: 0. */
      offset?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Returns the list of threads in the debug session. Use this tool to see all threads and their current status. Preconditions: - Session must be suspended. Next call: - Use `xdebug_get_stack` for the selected thread. Pagination: - `offset`/`limit` are applied after collecting all stacks. Ordering: - Active thread first. - Remaining threads are sorted by descending stack depth. Schema fields: id, name, state, isCurrent, additionalInfo, additionalInfoTooltip, frameCount. `additionalInfo`/`additionalInfoTooltip` use additional display info when available. */
    mcp__idea__xdebug_get_threads: {
      /** Debug session ID. Use the current ID returned by `xdebug_get_debugger_status` or `xdebug_start_debugger_session`. If a session has stopped, timed out, or disappeared, refresh the session list before reusing an old ID. Format: uses session name as ID by default; if multiple sessions share the same name, ID is `<sessionName>#<executionId>`. If null and exactly one active session exists, it is selected automatically. If multiple sessions are active and sessionId is omitted, the call fails. Default: null. */
      sessionId?: string
      /** Page size. Default: 50, max: 200. */
      limit?: number
      /** Page offset. Default: 0. */
      offset?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Gets the value of a nested object by following a path of property names. Use this tool to drill down into complex objects and inspect their nested properties. Preconditions: - Session must be suspended. - Path must be non-empty and refer to names visible in the selected frame/object. The result is returned as: - depth == 0: just the presentation of the value at the specified path - depth > 0: the presentation of the value plus a pseudo-graphics tree of its children up to the requested depth Example: To get the value of obj.field.subField, use path = ["obj", "field", "subField"]. For array/list indexers, pass the index token as a regular path element (child name), e.g. items[0].name -> path = ["items", "[0]", "name"]. Use exact child names from the current paused `xdebug_get_frame_values` / previous `xdebug_get_value_by_path` output because index node names may differ by language/debugger (for example, "[0]" vs "0"). Refresh `path` tokens after `RESUME`, `STEP_*`, `xdebug_run_to_line`, or any other change in paused location. Next call: - Use another `xdebug_get_value_by_path` call to continue drilling deeper. - Use `xdebug_evaluate_expression` when direct name-path navigation is insufficient. */
    mcp__idea__xdebug_get_value_by_path: {
      /** Debug session ID. Use the current ID returned by `xdebug_get_debugger_status` or `xdebug_start_debugger_session`. If a session has stopped, timed out, or disappeared, refresh the session list before reusing an old ID. Format: uses session name as ID by default; if multiple sessions share the same name, ID is `<sessionName>#<executionId>`. If null and exactly one active session exists, it is selected automatically. If multiple sessions are active and sessionId is omitted, the call fails. Default: null. */
      sessionId?: string
      /** Stack frame index counted from the top of the stack, the same `index` `xdebug_get_stack` reports: 0 is the frame execution is in, 1 its caller, and so on. Obtain this from the current paused `xdebug_get_stack` result; do not reuse a cached frame index after `RESUME`, `STEP_*`, `xdebug_run_to_line`, or any change in paused location. If null, uses the frame currently selected in the debugger, the one `xdebug_get_stack` marks `isCurrent`. Default: null. */
      frameIndex?: number
      /** List of child names to navigate through, e.g. ['myObject', 'field', 'subField'] or ['items', '[0]', 'name']. Use exact node names from the current paused `xdebug_get_frame_values` / `xdebug_get_value_by_path` output and refresh stale path tokens after the paused location changes. */
      path: string[]
      /** Maximum depth for expanding children of the resolved value (0 = value only, 1 = immediate children, 2 = children + grandchildren, etc.). Default: 0. */
      depth?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Lists all breakpoints in the project or in a specific file. Use this tool to see all currently set breakpoints and their properties. Tip: Call this before RESUME to confirm there is at least one enabled breakpoint that is expected to be hit next. Behavior: - If `filePath` is provided, returns only breakpoints in that file. - Returns rich attributes for each breakpoint (id, type, file, line, enabled, owner, condition, isLogMessage, isLogStack, temporary, suspendPolicy, hitCount). - `breakpointsMuted` reports the session-wide debugger mute flag when a session is resolved; it does not change per-breakpoint `enabled` values. Next call: - If no suitable breakpoint exists, call `xdebug_set_breakpoint`. - Then continue execution with `xdebug_control_session(action=RESUME)` and `xdebug_control_session(action=WAIT_FOR_PAUSE)`. */
    mcp__idea__xdebug_list_breakpoints: {
      /** Optional file path to filter breakpoints. Path to the file. Supports project-relative paths, paths with '..', absolute paths, archive entries like '/path/lib.jar!/pkg/Foo.class', and URLs such as 'file://', 'jar://', and 'jrt://'. Any path returned from the other tools can be passed as is (e.g. paths from 'search_*' tools). If not specified, returns all breakpoints. Default: null. */
      filePath?: string
      /** Debug session ID. Use the current ID returned by `xdebug_get_debugger_status` or `xdebug_start_debugger_session`. If a session has stopped, timed out, or disappeared, refresh the session list before reusing an old ID. Format: uses session name as ID by default; if multiple sessions share the same name, ID is `<sessionName>#<executionId>`. If null and exactly one active session exists, it is selected automatically. If multiple sessions are active and sessionId is omitted, the call fails. Default: null. Optional; when omitted, `breakpointsMuted` is returned only if exactly one active session exists. */
      sessionId?: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Removes breakpoints filtered by owner and optional selectors. Use this tool to remove previously set breakpoints. Behavior: - `owner` defaults to `agent`. - If only `owner` is provided, removes all breakpoints of that owner. - If `breakpointId` is provided, removes matching breakpoint(s) for the selected owner. - If `filePath`+`line` are provided, removes matching line breakpoint(s) for the selected owner. - If multiple selectors are provided, all of them are combined (logical AND). - Idempotent: removing a non-existing breakpoint returns removed=false. - To remove all breakpoints regardless of owner, call twice: once with `owner=user`, once with `owner=agent`. Next call: - Use `xdebug_list_breakpoints` to verify the remaining set. */
    mcp__idea__xdebug_remove_breakpoint: {
      /** Canonical breakpoint ID returned by `xdebug_set_breakpoint` or `xdebug_list_breakpoints`. */
      breakpointId?: string
      /** Optional input: Path to the file. Supports project-relative paths, paths with '..', absolute paths, archive entries like '/path/lib.jar!/pkg/Foo.class', and URLs such as 'file://', 'jar://', and 'jrt://'. Any path returned from the other tools can be passed as is (e.g. paths from 'search_*' tools). */
      filePath?: string
      /** Optional input: line number (1-based) of the breakpoint to remove. */
      line?: number
      /** Breakpoint owner filter. Default: agent. */
      owner?: "user" | "agent"
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Resumes execution to a target line. Use this tool to run until a specific source position without manually stepping. Preconditions: - Session must be suspended. - Target file/line must be valid. Outcome: - paused: session paused at or after target. - stopped: session terminated before pause. - timeout: no pause/stop within timeout window. Next call: - If paused, call `xdebug_get_stack` / `xdebug_get_frame_values` / `xdebug_evaluate_expression`. - If the session stopped or disappeared, refresh `sessionId` via `xdebug_get_debugger_status` before issuing another session-scoped call. */
    mcp__idea__xdebug_run_to_line: {
      /** Debug session ID. Use the current ID returned by `xdebug_get_debugger_status` or `xdebug_start_debugger_session`. If a session has stopped, timed out, or disappeared, refresh the session list before reusing an old ID. Format: uses session name as ID by default; if multiple sessions share the same name, ID is `<sessionName>#<executionId>`. If null and exactly one active session exists, it is selected automatically. If multiple sessions are active and sessionId is omitted, the call fails. Default: null. */
      sessionId?: string
      /** Target source file path. Path to the file. Supports project-relative paths, paths with '..', absolute paths, archive entries like '/path/lib.jar!/pkg/Foo.class', and URLs such as 'file://', 'jar://', and 'jrt://'. Any path returned from the other tools can be passed as is (e.g. paths from 'search_*' tools). */
      filePath: string
      /** Target line number (1-based). */
      line: number
      /** Timeout in milliseconds waiting for paused/stopped result. Default: 30000. */
      timeout?: number
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Creates or updates a breakpoint or a logpoint (a non-suspending "Evaluate and log" breakpoint). Use this tool to set line breakpoints, set logpoints via `logExpression`, update existing breakpoints by ID, and control tracepoint/logging behavior. Logpoints are the preferred, low-disturbance probe, and providing a `logExpression` is the most important input: set `logExpression` together with `suspendPolicy=NONE` to evaluate an expression and log its result every time the line is reached WITHOUT stopping execution — the primary way to capture runtime values, branch/reachability evidence, counts, and identifiers. Read the logged output via `xdebug_control_session(action=DRAIN_EVENTS).tracepointOutputsTail`. Targeting modes: - By location: provide `filePath` + `line`, and omit `breakpointId` (or pass null). Do not use placeholder strings such as `""`, `"/"`, or `"__omit__"`. - By ID: provide an existing opaque canonical `breakpointId` returned by `xdebug_set_breakpoint` or `xdebug_list_breakpoints` (optional `filePath`/`line` can relocate line breakpoints). - Breakpoint mute-only: provide only `sessionId` and `breakpointsMuted`. Do not combine `breakpointsMuted` with breakpoint target or settings parameters. Validation: - In location mode, both `filePath` and `line` are required. - In ID mode, breakpoint must exist and be uniquely identified by `breakpointId`. - In location mode, `filePath` is relative to the project root, `line` is 1-based, and the target location must be executable. - In breakpoint mute-only mode, a debugger session must be resolved from `sessionId` or the single active session. Event reporting: - Invalid `condition` expressions are reported asynchronously via `xdebug_control_session(...).breakpointErrorsTail`. - Tracepoint output from breakpoints with `isLogMessage` and/or `isLogStack` is drained via `xdebug_control_session(action=DRAIN_EVENTS).tracepointOutputsTail`. - Breakpoint-error and tracepoint-output reporting is currently supported only by JVM-based debuggers (Java, Kotlin, etc.). - A successful `xdebug_set_breakpoint` response does not guarantee that `condition` or tracepoint expressions are valid; check later `breakpointErrorsTail` before relying on them. - Successful line-breakpoint responses also include `lineText`, a truncated excerpt of the actual source line where the breakpoint now resides. Inspect it to confirm placement before resuming. Apply semantics: - Provided fields are applied as the resulting state for the target breakpoint. - `condition=null` clears existing condition. - `logExpression` sets the Evaluate-and-log expression that is evaluated and logged when the breakpoint is hit; `logExpression=null` clears it. Combine with `suspendPolicy=NONE` for a non-suspending logpoint (the preferred way to capture values). Keep it side-effect-free; evaluation errors surface in `breakpointErrorsTail`. - `isLogMessage=true` logs breakpoint hit position. - `isLogStack=true` logs current stack trace. - If both flags are true, both position and stack are logged. - With `isLogMessage`/`isLogStack` + `suspendPolicy=NONE`, the breakpoint behaves as a tracepoint. - In ID mode, if `filePath`/`line` are provided for a line breakpoint, it is relocated (recreated) at the new location. - In ID mode, for non-line breakpoints, `filePath`/`line` are ignored and reported in `message`. - `breakpointsMuted` is a session-wide debugger flag; use it in a dedicated call with only `sessionId` and `breakpointsMuted`. It does not change the per-breakpoint `enabled` value. - Any successful operation marks breakpoint as `agent` ownership (`mcpBreakpointMarker`). Next call: - Use returned `lineText` and/or `xdebug_list_breakpoints` to verify placement. - Start/continue execution via `xdebug_start_debugger_session` or `xdebug_control_session(action=RESUME)`. */
    mcp__idea__xdebug_set_breakpoint: {
      /** Canonical breakpoint ID returned by `xdebug_set_breakpoint` or `xdebug_list_breakpoints`. If provided, the tool runs in ID mode. Omit this or pass null in location mode; do not use placeholder strings such as empty string or fake path-like values. Default: null. */
      breakpointId?: string
      /** Debug session ID. Use the current ID returned by `xdebug_get_debugger_status` or `xdebug_start_debugger_session`. If a session has stopped, timed out, or disappeared, refresh the session list before reusing an old ID. Format: uses session name as ID by default; if multiple sessions share the same name, ID is `<sessionName>#<executionId>`. If null and exactly one active session exists, it is selected automatically. If multiple sessions are active and sessionId is omitted, the call fails. Default: null. Use with `breakpointsMuted` in a dedicated mute-only call; do not combine that call with breakpoint target or settings parameters. */
      sessionId?: string
      /** Path to the file. Supports project-relative paths, paths with '..', absolute paths, archive entries like '/path/lib.jar!/pkg/Foo.class', and URLs such as 'file://', 'jar://', and 'jrt://'. Any path returned from the other tools can be passed as is (e.g. paths from 'search_*' tools). Required only in location mode. Optional in ID mode to relocate line breakpoints. */
      filePath?: string
      /** 1-based line number. Required only in location mode. Optional in ID mode to relocate line breakpoints. */
      line?: number
      /** Optional condition expression - breakpoint will only trigger when this evaluates to true. Validation errors are reported asynchronously via xdebug_control_session(...).breakpointErrorsTail (JVM-based debuggers only). Default: null. */
      condition?: string
      /** The Evaluate-and-log expression. When set, its result is logged each time the breakpoint is hit, read via xdebug_control_session(action=DRAIN_EVENTS).tracepointOutputsTail. Combine with suspendPolicy=NONE to make a non-suspending logpoint - the preferred, most important way to capture runtime values without freezing threads. Keep it side-effect-free (no mutation, I/O, or iterator/stream advancement). logExpression=null clears it. Default: null. */
      logExpression?: string
      /** Whether to log breakpoint hit position (source location) when breakpoint is reached. In JVM-based debuggers output is available via xdebug_control_session(action=DRAIN_EVENTS).tracepointOutputsTail. Default: false. */
      isLogMessage?: boolean
      /** Whether to log stack trace when breakpoint is reached. In JVM-based debuggers output is available via xdebug_control_session(action=DRAIN_EVENTS).tracepointOutputsTail. Default: false. */
      isLogStack?: boolean
      /** Temporary breakpoint (removed after first hit). Default: false. */
      temporary?: boolean
      /** Suspend policy: ALL, THREAD, NONE. Default: ALL. */
      suspendPolicy?: "ALL" | "THREAD" | "NONE"
      /** Whether breakpoint is enabled. Default: true. */
      enabled?: boolean
      /** Session-wide breakpoint mute flag. When provided, call this tool with only `sessionId` plus `breakpointsMuted`; do not pass breakpointId, filePath, line, condition, logging, suspend, temporary, or enabled parameters. Default: null. */
      breakpointsMuted?: boolean
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Mutates a variable value by path in the selected stack frame. Use this tool to change state during debugging. Preconditions: - Session must be suspended. - Value must be modifiable. - `path` should come from the current paused `xdebug_get_frame_values` / `xdebug_get_value_by_path` output. Path format is the same as in `xdebug_get_value_by_path`. `newValue` must be a raw expression in the language of the current frame, and it must be assignable to the target value by the debugger/evaluator. Do not pass JSON-escaped payloads or literal escape sequences such as `\\"text\\"`. Result: - Returns oldValue/newValue/applied. - Unsupported mutation returns an error with a textual message. Next call: - Re-read value via `xdebug_get_value_by_path` or `xdebug_get_frame_values` to confirm. */
    mcp__idea__xdebug_set_variable: {
      /** Debug session ID. Use the current ID returned by `xdebug_get_debugger_status` or `xdebug_start_debugger_session`. If a session has stopped, timed out, or disappeared, refresh the session list before reusing an old ID. Format: uses session name as ID by default; if multiple sessions share the same name, ID is `<sessionName>#<executionId>`. If null and exactly one active session exists, it is selected automatically. If multiple sessions are active and sessionId is omitted, the call fails. Default: null. */
      sessionId?: string
      /** Stack frame index counted from the top of the stack, the same `index` `xdebug_get_stack` reports: 0 is the frame execution is in, 1 its caller, and so on. Obtain this from the current paused `xdebug_get_stack` result; do not reuse a cached frame index after `RESUME`, `STEP_*`, `xdebug_run_to_line`, or any change in paused location. If null, uses the frame currently selected in the debugger, the one `xdebug_get_stack` marks `isCurrent`. Default: null. */
      frameIndex?: number
      /** Path to target value, same format as `xdebug_get_value_by_path`. Use exact node names from the current paused `xdebug_get_frame_values` / `xdebug_get_value_by_path` output and refresh stale path tokens after the paused location changes. */
      path: string[]
      /** New value expression to assign. Pass raw expression text in the language of the current frame; it must be assignable to the target value by the debugger/evaluator. Do not pass JSON-escaped payloads or literal backslash-escaped quoted text. */
      newValue: string
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
    /** Start a debugger session for either an existing run configuration by name or a code location (`filePath` + `line`) in the current project. Use this tool to start a debugger session. Use this tool with either an existing run configuration name, or with `filePath` + `line`. When using `filePath` + `line`, a line with a runnable method such as `main`, a test, or another executable entry point will almost always work. If you are unsure which line to use, `get_run_configurations` can help discover runnable locations in the file. The session will be started and you can then use other debugger tools to control execution. Preconditions: - When using `configurationName`, pass the exact existing run configuration name; do not pass a test method name or other derived target identifier. - When using `filePath` + `line`, point at a runnable code location such as `main`, a test, or another executable entry point. - Set at least one breakpoint first; otherwise the program may run to completion without pausing. - Pass either `configurationName`, or `filePath` together with `line`. These modes are mutually exclusive. Behavior: - Waits for session creation up to `timeout`. - Applies a grace wait (`graceWaitMs`) after the session starts and returns refreshed state. - Optional launch overrides (`programArguments`, `workingDirectory`, `envs`) are applied only for this debug launch and are not persisted. - `get_run_configurations` is the source of truth for override support: only pass launch overrides when the selected run configuration reports `supportsDynamicLaunchOverrides=true`. - Do not pass these override parameters unless you explicitly need to change the configured launch values for this debug launch. - Missing/null override parameters keep existing run configuration values unchanged. - For string overrides (`programArguments`, `workingDirectory`), missing/null or empty string (`""`) keeps the existing value unchanged. - Pass a whitespace-only string such as `" "` to clear an existing value for this debug launch. Next call: - `xdebug_control_session(action=WAIT_FOR_PAUSE)` to wait for first suspension. - After pause, call `xdebug_get_stack` and `xdebug_get_frame_values` (or `xdebug_evaluate_expression`) for runtime evidence. Returns a flat result with debugger session metadata plus the execution snapshot fields from the launch: - `sessionId`, `name`, `status`, and optional `runConfigurationName` - `output` preview and optional `fullOutputPath` - optional `exitCode` when process termination is already known */
    mcp__idea__xdebug_start_debugger_session: {
      /** Name of the existing run configuration to debug. */
      configurationName?: string
      /** File path relative to the project root. Provide together with `line` to start debugging from a code location. */
      filePath?: string
      /** 1-based line number for `filePath`. Provide together with `filePath` and do not combine with `configurationName`. */
      line?: number
      /** Timeout in milliseconds to wait for the debug session to start. Default: 60000. */
      timeout?: number
      /** Grace wait in milliseconds after session starts to refresh state. Default: 2000. */
      graceWaitMs?: number
      /** Optional program arguments override for this launch only. Pass this only when the selected run configuration reports `supportsDynamicLaunchOverrides=true` in `get_run_configurations`. Missing/null or empty string keeps the existing value; whitespace-only string clears it. */
      programArguments?: string
      /** Optional working directory override for this launch only. Pass this only when the selected run configuration reports `supportsDynamicLaunchOverrides=true` in `get_run_configurations`. Missing/null or empty string keeps the existing value; whitespace-only string clears it. */
      workingDirectory?: string
      /** Optional environment variable overrides for this launch only. Pass this only when the selected run configuration reports `supportsDynamicLaunchOverrides=true` in `get_run_configurations`. Missing/null keeps existing env unchanged; when provided, values are merged over existing env. */
      envs?: {}
      /** The project path. Pass this value ALWAYS if you are aware of it. It reduces numbers of ambiguous calls. In the case you know only the current working directory you can use it as the project path. If you're not aware about the project path you can ask user about it. */
      projectPath?: string
    }
  }
}
