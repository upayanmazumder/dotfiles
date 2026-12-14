---
name: web-threat-model
description: "Threat model websites and APIs from repository evidence. Use when asked to identify assets, trust boundaries, security risks, or mitigations before a web security audit."
x-omp-provenance:
  generator: manage_skill
  created: 2026-12-14T14:00:50.139Z
  updated: 2026-12-14T14:00:50.139Z
  sessions:
    - 01a274d9-10c0-7550-99e4-148d2ff92016
  projects:
    - /tmp
---

# Web threat model

Adapted from the [OpenAI threat model workflow](https://github.com/openai/skills/tree/main/skills/.curated/security-threat-model) and [OWASP threat modeling guidance](https://owasp.org/www-community/Threat_Modeling).

1. Define repository scope, deployment assumptions, and whether the service is public or multi-tenant.
2. Map browser, ingress, application, worker, data store, identity provider, and external integration boundaries that exist in the code.
3. Identify sensitive assets and entry points. Record existing controls and their source locations.
4. Describe credible failure scenarios and their effects. Rank them by exposure, prerequisites, and impact.
5. Recommend mitigations and the security control tests that would verify them. Mark coverage gaps and uncertain assumptions.

Report scope, assets, trust boundaries, prioritized risks, mitigations, and open questions. Use local evidence. Do not probe targets, build exploit demonstrations, or automate offensive workflows.
