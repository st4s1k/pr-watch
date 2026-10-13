# writing-std carries the standards it is built on, from their official sources

The maintainer, 2026-10-09: "we discussed language standards, technical and so on, you gave me a list of standards,
I see that writing-std is pretty small and doesn't have those standards downloaded from official sources as
references". The list (specs/writing-standard.md, mockups/textstd/textstd.png): Simplified Technical English
(ASD-STE100), plain language (ISO 24495-1), Microsoft and Google style, Diátaxis, a reading grade.

## What changes
`skills/writing-std/references/`, one folder per source, read only when a rule needs its detail (SKILL.md stays the
short rules; each rule names the source and the file that backs it).

Each folder: the text as Markdown, `SOURCE.md` (official URL, date fetched, version or edition, licence, and what was
kept), and the licence text when it asks for one. Only what writing for people here needs: no whole site.

| Source | Ships in the app? | What goes in |
|---|---|---|
| Google developer documentation style guide | yes, CC BY 4.0 (check the page's footer when fetched) | voice and tone, word list, UI elements and interaction, procedures, lists, headings, links, error messages |
| Diátaxis (diataxis.fr) | yes, CC BY-SA 4.0 (check when fetched): share-alike, so its folder keeps that licence | the four kinds of docs, and how to tell which one a text is |
| US Federal Plain Language Guidelines (plainlanguage.gov) | yes: a US government work, public domain | the whole guide: the free source closest to ISO 24495's plain language |
| GOV.UK style guide, A to Z, and "Writing for GOV.UK" | yes, Open Government Licence v3.0 (attribution) | plain English rules and the words-to-avoid list (added: a free, official plain English source) |
| Microsoft Writing Style Guide | only if its licence allows copies; else a link and our own summary | voice, UI text, procedures, bias-free words |
| ASD-STE100 Simplified Technical English | no: given out on request only, not to be passed on | `SOURCE.md` only: where to request it, and our own summary of its writing rules (already in SKILL.md) |
| ISO 24495-1:2023 Plain language | no: sold by ISO | `SOURCE.md` only: where to buy it, its four principles in our own words; the US guidelines above stand in |
| Reading grade (Flesch-Kincaid) | yes: a public formula | the formula and what grade we aim for (check.py already counts it) |

A licence that does not allow a copy wins: link and own words only, said in its `SOURCE.md`.

## Kept fresh
`skills/writing-std/references/fetch.py`: fetches every shippable source from its official URL again, converts it
to Markdown, writes `SOURCE.md` with the date, and prints what changed. Run by the builder now; a source that moved
or changed its licence stops the build with why. Not run by the app.

## SKILL.md
- A short "Sources" part: one line per source, what it is the authority on, its folder.
- Each rule cites its source by folder ("Steps: one action each (STE; references/google/procedures.md)").
- The rules stay in our own words; the references back them, never replace them.
- Written with update-skill (runner prompt step 3).

## Size
The references add to the app's size: keep only the chapters named above; say the total in the CHANGELOG.

## Tests
- every folder has a SOURCE.md with URL, date and licence; no file from ASD-STE100 or ISO 24495 text.
- SKILL.md names each folder it cites, and each exists.
