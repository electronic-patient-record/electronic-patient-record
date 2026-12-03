# Locale directories and sitemaps

What `locales/` holds, and what checks it. Task LC-18. Translations here are machine-written and not reviewed by a speaker.

## What is in `locales/`

`locales/<locale>/` for the 52 locales of the web UI (codes in lowercase, `-001` for a language with no region). Each holds the
six first posts for the repository's GitHub Discussions categories, one text file per category (`announcements.txt`,
`general.txt`, `ideas.txt`, `polls.txt`, `qa.txt`, `show-and-tell.txt`; the names are GitHub's fixed category slugs and
stay the same in every locale), and a `sitemap.xml`. Nothing else is in the tree: the web UI, the apps, the service and the
skill carry their own words (see the project specs).

## Rules

1. **Two directory segments, translated.** Under each locale the posts are in `<communications>/<github-discussions>/`, where
   the two segments are in the locale's language and script (`scripts/locale-segments.tsv`; `GitHub` stays Latin). A regional
   locale copies its base with light edits. The English locales keep the English words.
2. **A `.locale-peer-id` in every directory** (the locale directory and both segments): 32 lowercase hex digits and a newline,
   byte-identical in every locale, whatever the segment's words. It is how "this page, in another locale" is found.
3. **No `README.md` that is a regular file** under `locales/`; if one is added it is a symlink to `index.md`.
4. **Sitemaps are built, not written.** `scripts/generate-locale-sitemaps.py` writes `locales/sitemap.xml` (a sitemap index
   of the 52 locales) and `locales/<locale>/sitemap.xml` (the files of that locale, each with an `hreflang` alternate for the
   same file in every locale, `xx` for `xx-001`, `xx-YY` for a region, and `x-default` for `en-001`). `--check` fails on a
   stale file and on any breach of rules 1 to 3, and is the gate `docs-locale-sitemaps` (the pre-commit hook when `locales/`
   is staged, `ci-local.sh`, the docs job of CI). Each sitemap must stay under 50,000 URLs and 50 MB (the largest is 6 URLs).

## Not done, not verified

- The URLs are GitHub `blob` pages of the repository, as the earlier sitemaps were; a search engine does not read a sitemap
  at such an address, and none has been submitted. They are a map for people and tools.
- The directory words are machine-written. No speaker has read them, and a few are borrowings (`communications` is also the
  French word; `kommunikation` is shared by German, Swedish and Danish in different spellings).
- This item did not re-read the six posts of any locale for dialect (`en-gb`
  against `en-us` spellings, `pt-pt` against `pt-br`).
- The rest of the locale checklist (the `<locale>` site's title, hero, the "Translations:" line, the picker and its labels,
  a browser check of `https://<project>.github.io/<locale>/`) belongs to the github.io site, not to this repository, and was
  not run here.
- `spec/locale/index.md` is new; the rule file's request to update it found none to update.
