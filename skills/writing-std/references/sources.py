"""The sources fetch.py copies: where each lives, what is kept, and the licence that allows the copy.

A new source is one more entry here; its kind names how it is read (readers.KINDS). `marker` is text the licence page
or every page must still show; when it is gone, the licence may have changed and the fetch stops."""

GOOGLE = "https://developers.google.com/style/"
TECH_WRITING = "https://developers.google.com/tech-writing/"
GOVUK = "https://guidance.publishing.service.gov.uk/writing-to-gov-uk-standards/"
DIATAXIS = "https://diataxis.fr/"
CC_BY = "https://creativecommons.org/licenses/by/4.0/"

SOURCES = [
    {
        "folder": "google",
        "name": "Google developer documentation style guide",
        "home": GOOGLE,
        "kind": "html",
        "root": ("div", "class", "devsite-article-body"),
        "skip": ("devsite-", "nocontent", "material-icons"),
        "marks": {"icon-dontuse": "(Don't use)", "icon-avoid": "(Use with caution)", "icon-android": "(Android)",
                  "icon-cloud": "(Google Cloud)", "icon-workspace": "(Google Workspace)"},
        "pages": [
            ("voice.md", GOOGLE + "voice"),
            ("tone.md", GOOGLE + "tone"),
            ("word-list.md", GOOGLE + "word-list"),
            ("ui-elements.md", GOOGLE + "ui-elements"),
            ("procedures.md", GOOGLE + "procedures"),
            ("lists.md", GOOGLE + "lists"),
            ("headings.md", GOOGLE + "headings"),
            ("links.md", GOOGLE + "cross-references"),
            ("code-in-text.md", GOOGLE + "code-in-text"),
            ("error-messages.md", TECH_WRITING + "error-messages"),
            ("error-messages-summary.md", TECH_WRITING + "error-messages/summary"),
            ("error-messages-tone.md", TECH_WRITING + "error-messages/set-tone"),
        ],
        "marker": "creativecommons.org/licenses/by/4.0",
        "licence": "Creative Commons Attribution 4.0 (CC BY 4.0)",
        "licence_url": CC_BY,
        "licence_note": "Each page says so in its footer. Code samples on the pages are under the [Apache License "
                        "2.0](https://www.apache.org/licenses/LICENSE-2.0). Attribution: Google, the Google developer "
                        "documentation style guide.",
        "kept": "Voice and tone, the word list, UI elements, procedures, lists, headings, links and code in text. "
                "Three pages on error messages come from Google's Technical Writing course, under the same licence. "
                "The rest is not copied.",
        "changes": "Converted from HTML to Markdown; menus, buttons, feedback widgets and page summaries left out. "
                   "The word list's icons are written out in words, such as \"(Don't use)\".",
    },
    {
        "folder": "diataxis",
        "name": "Diátaxis",
        "home": DIATAXIS,
        "kind": "html",
        "root": ("article", "role", "main"),
        "skip": ("headerlink", "related-pages", "language-switcher"),
        "pages": [
            ("start-here.md", DIATAXIS + "start-here/"),
            ("tutorials.md", DIATAXIS + "tutorials/"),
            ("how-to-guides.md", DIATAXIS + "how-to-guides/"),
            ("reference.md", DIATAXIS + "reference/"),
            ("explanation.md", DIATAXIS + "explanation/"),
            ("compass.md", DIATAXIS + "compass/"),
        ],
        "licence_page": "https://raw.githubusercontent.com/evildmp/diataxis-documentation-framework/main/LICENSE.rst",
        "marker": "Creative Commons Attribution-ShareAlike 4.0 International",
        "licence": "Creative Commons Attribution-ShareAlike 4.0 (CC BY-SA 4.0)",
        "licence_url": "https://creativecommons.org/licenses/by-sa/4.0/",
        "licence_note": "Named in LICENSE.rst of the site's own repository, linked from the site. Share-alike: "
                        "this folder stays under the same licence. Attribution and notice, as on the site: Diátaxis, "
                        "diataxis.fr, Copyright © Daniele Procida.",
        "kept": "The four kinds of documentation (tutorials, how-to guides, reference, explanation), the short "
                "introduction, and the compass that tells which kind a text is. The rest of the site is not copied.",
        "changes": "Converted from HTML to Markdown; menus and page links left out.",
    },
    {
        "folder": "us-plain-language",
        "name": "Federal Plain Language Guidelines (United States)",
        "home": "https://digital.gov/guides/plain-language/",
        "kind": "repo-guide",
        "repo": "GSA/plainlanguage.gov",
        "branch": "main",
        "licence_file": "LICENSE.md",
        "navigation": "_data/navigation.yml",
        "menu": "guidelines",
        "pages_dir": "_pages",
        "joined": "guidelines.md",
        "marker": "CC0 1.0 Universal",
        "licence": "Public domain (a work of the US government; CC0 1.0 worldwide)",
        "licence_url": "https://creativecommons.org/publicdomain/zero/1.0/",
        "licence_note": "plainlanguage.gov moved to digital.gov in 2025, which keeps only a selection. The whole "
                        "guide stays in the archived repository named below, and this copy comes from there.",
        "kept": "The whole guide, every section in its menu's order, in one file.",
        "changes": "Joined into one file. The site generator's tags, each page's list of printed sources and the "
                   "images are left out. Links into the old site keep only their words, because the site is gone.",
    },
    {
        "folder": "govuk",
        "name": "GOV.UK style guide and writing guidelines",
        "home": GOVUK,
        "kind": "html",
        "root": ("div", "id", "content"),
        "skip": ("share-links", "govuk-visually-hidden", "govuk-caption"),
        "pages": [
            ("a-to-z.md", GOVUK + "style-guides/a-to-z-style-guide/"),
            ("clear-language.md", GOVUK + "writing-guidelines/clear-language/"),
            ("right-tone.md", GOVUK + "writing-guidelines/right-tone/"),
            ("clear-structure.md", GOVUK + "writing-guidelines/clear-structure/"),
            ("clear-titles.md", GOVUK + "writing-guidelines/clear-titles/"),
        ],
        "marker": "open-government-licence/version/3",
        "licence": "Open Government Licence v3.0",
        "licence_url": "https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/",
        "licence_note": "Each page says so in its footer. Attribution: contains public sector information licensed "
                        "under the Open Government Licence v3.0.",
        "kept": "The A to Z style guide, with its plain English entry and its words to avoid. The writing "
                "guidelines on clear language, tone, structure and titles, which replaced \"Writing for GOV.UK\" in "
                "2026. The rest of the guidance is not copied.",
        "changes": "Converted from HTML to Markdown; menus and share links left out. The entry for PAYE agreements "
                   "is taken out by hand after each fetch: the repo's word check refuses its name.",
    },
    {
        "folder": "microsoft",
        "name": "Microsoft Writing Style Guide",
        "home": "https://learn.microsoft.com/en-us/style-guide/welcome/",
        "kind": "repo-files",
        "repo": "MicrosoftDocs/microsoft-style-guide",
        "branch": "main",
        "licence_file": "LICENSE",
        "repo_dir": "styleguide/",
        "live_root": "https://learn.microsoft.com/en-us/style-guide/",
        "pages": [
            ("voice.md", "styleguide/brand-voice-above-all-simple-human.md"),
            ("top-10-tips.md", "styleguide/top-10-tips-style-voice.md"),
            ("procedures.md", "styleguide/procedures-instructions/writing-step-by-step-instructions.md"),
            ("describing-ui.md", "styleguide/procedures-instructions/describing-interactions-with-ui.md"),
            ("bias-free.md", "styleguide/bias-free-communication.md"),
        ],
        "marker": "Attribution 4.0 International",
        "licence": "Creative Commons Attribution 4.0 (CC BY 4.0)",
        "licence_url": CC_BY,
        "licence_note": "The licence of Microsoft's public repository of the guide, archived in November 2024. The "
                        "live site may be newer, but its terms of use allow no copies, so nothing comes from it. "
                        "Attribution: Microsoft, the Microsoft Writing Style Guide.",
        "kept": "Voice, the top 10 tips, step-by-step instructions, describing the UI, and bias-free words. The rest "
                "of the guide is not copied.",
        "changes": "The site generator's tags left out, and links made whole against the live site; otherwise as "
                   "in the repository.",
    },
]
