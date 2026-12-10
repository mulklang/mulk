# Mulk Governance

This document explains who makes decisions about Mulk, how those decisions are made, and how you can take part.

## Model

Mulk is a **founder-led open-source project**. The project lead has final say on direction and on any decision the process below does not settle. Day-to-day work is shared with the maintainers listed in [MAINTAINERS.md](MAINTAINERS.md).

| Role | Who | Responsibilities |
| :--- | :--- | :--- |
| **Project lead** | Tayyab Mughal ([@tayyabmughal676](https://github.com/tayyabmughal676)) | Language direction, final decisions, release approval, maintainer appointments |
| **Maintainers** | See [MAINTAINERS.md](MAINTAINERS.md) | Review and merge pull requests in their areas, triage issues, cut releases |
| **Contributors** | Anyone who opens an issue, a pull request or an RFC | Follow [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md) |

## How decisions are made

| Kind of change | Process | Who decides |
| :--- | :--- | :--- |
| Bug fixes, docs, tests, tooling | Pull request with green CI and one maintainer approval | Any maintainer for that area ([CODEOWNERS](.github/CODEOWNERS)) |
| New standard library API, CLI command or diagnostic | Pull request; maintainers may ask for an RFC first | Maintainers; the project lead breaks ties |
| Language syntax, type system, memory model, security model | **RFC** in [`spec/rfcs/`](spec/rfcs/), open for comment for at least 14 days before acceptance | Project lead, after maintainer review |
| The design laws in [`spec/00-constitutional-laws.md`](spec/00-constitutional-laws.md) | RFC plus an explicit migration plan | Project lead only |
| Security fixes | Private process in [SECURITY.md](SECURITY.md); disclosed with the fix | Maintainers |

An RFC is accepted when its status in `spec/rfcs/` is changed to **Accepted** in a merged pull request. Rejected RFCs are kept with the reason recorded.

## Releases

Releases follow [RELEASING.md](RELEASING.md) and Semantic Versioning. Only maintainers may push release tags. Until `1.0.0`, any release may contain breaking changes; each one is listed in [CHANGELOG.md](CHANGELOG.md).

## Becoming a maintainer

Contributors who have made sustained, high-quality contributions to an area (code, reviews, docs or triage) may be invited by the project lead. Maintainers who are inactive for six months may move to emeritus status and can return at any time.

## Code of Conduct

Everyone in the project's spaces follows the [Code of Conduct](CODE_OF_CONDUCT.md). The project lead and maintainers enforce it.

## Changes to this document

Changes to governance are made by pull request and require approval from the project lead.
