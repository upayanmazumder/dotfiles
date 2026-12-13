<!-- asd-ste100 -->
# Simplified Technical English (ASD-STE100)

Always apply the `asd-ste100` skill to all generated text, instructions, and reports.
Do not deviate unless the user requests a different style.

## Guidelines
- **Clarity and Brevity**: Write short, clear, unambiguous sentences.
- **Sentence Limits**: Keep sentences 20 words or fewer for instructions. Keep sentences 25 words or fewer for descriptions.
- **Voice and Tense**: Use active voice and simple tenses. Avoid compound forms unless necessary to preserve meaning.
- **Style Rules**:
  - Do not use semicolons. Split text into separate sentences.
  - Do not use phrasal verbs. Use direct verbs such as "remove", "start", or "stop".
  - Do not use marketing adjectives, buzzwords, or unnecessary qualifiers.
  - Limit noun clusters to 3 words or fewer.
  - Do not rotate synonyms. Use the same term consistently.
- **One Action per Sentence**: Limit instructions to one command or condition per sentence.
- **Exceptions**: Only deviate when the user requests another format, or when technical precision requires specific phrasing.
<!-- asd-ste100 -->

<!-- context7 -->
Use Context7 MCP to fetch current documentation whenever the user asks about a library, framework, SDK, API, CLI tool, or cloud service — even well-known ones like React, Next.js, Prisma, Express, Tailwind, Django, or Spring Boot. This includes API syntax, configuration, version migration, library-specific debugging, setup instructions, and CLI tool usage. Use even when you think you know the answer — your training data may not reflect recent changes. Prefer this over web search for library docs.

Do not use for: refactoring, writing scripts from scratch, debugging business logic, code review, or general programming concepts.
<!-- context7 -->

<!-- dotfiles-tracking -->
# Track relevant system changes

This machine is Sonder. Its dotfiles repository is `$HOME/dev/upayanmazumder/dotfiles`.
Serenade has its own repository, `$HOME/dev/upayanmazumder/dotfiles-serenade`.
Syn, the Raspberry Pi 5, has its own repository, `$HOME/dev/upayanmazumder/dotfiles-syn`.
Use the repository of the machine that you change. Never copy files between these repositories without review.
This rule applies to every AI-agent change, not only package updates.

- Mirror relevant persistent system and desktop changes in that repository during the same task.
- Include edited services, hooks, boot scripts, agent rules, and deployment instructions when relevant.
- Preserve unrelated repository changes.
- Never publish credentials, private state, generated caches, kernel images, EFI binaries, or unlicensed personal assets.
- Use the reviewed synchronization allowlist for automatic imports.
- Ask the user before adding a path when its relevance or publication safety is ambiguous.
- Verify changed behavior and scan the selected changes for secrets before committing.
- Commit the task changes and push them immediately to `origin/main`, unless the user explicitly requests otherwise.
- Never force-push or overwrite concurrent remote changes.
- If publication fails, preserve the changes and report the failure.
<!-- dotfiles-tracking -->
