# Documents

The files in `docs/` are the only source. The wiki on GitHub is a copy of them. Do not edit the wiki directly, because the next publication removes your changes.

The [index](README.md) lists all pages. Each new page gets a line there.

## The four kinds of pages

A page has one kind, because each kind helps a different reader. This division comes from [Diátaxis](https://diataxis.fr/) [1].

| Kind | The reader wants to | Example |
|---|---|---|
| Lesson | Get a first result, with each step given | From an empty clone to the menu |
| Guide | Do one task | How to play a game |
| Reference | Find a correct fact | A hardware page |
| Explanation | Know why | The design of the emulator |

- A reference page only describes. It links to a guide for the steps and to an explanation for the reasons.
- A lesson and a guide do not explain the hardware. They link to the reference page.

## Lessons and guides

Use this sequence of headings. Omit a heading that has no contents.

1. **The result.** One or two sentences, and a picture if the result is visible.
2. **Before you start.** The files, programs and pages that the reader needs.
3. **The steps.** Number them. One step has one action.
4. **If it fails.** The exact text of each usual error, its cause and its correction.
5. **What we tried.** The date, the commit of the program that we tried, the operating system and the firmware. Also write which steps we did not try.

- After each step, tell the reader what they see if it was correct.
- Give each command in its own block, with real paths. If the reader must replace a part, write that part in capital letters and explain it.
- Put a warning before the step, not after it.
- A different person or agent follows the page in a new clone before we merge it. They use only the files of "Before you start".

## Hardware pages

Each device or subsystem has one page in `docs/hardware/`. Write the page in the same change as the code. It grows as we learn about the hardware.

Use this sequence of headings. Omit a heading that has no contents.

1. **Summary.** What the device does, in two or three sentences.
2. **Registers.** A table with the address, name, access, function and evidence label.
3. **Behavior.** How the device operates, and its timing.
4. **Differences between models.**
5. **What we do not emulate.**
6. **Open questions.** For each one, give the test that can answer it.
7. **Sources.**

## Sources

A reader must be able to examine each fact without our help. [AGENTS.md](../AGENTS.md#hardware-facts-must-have-evidence) gives the labels and what each one needs. Write the evidence in this form:

- **Our measurement:** link to the page or the program that gives the model, the firmware of the console and the method.
- **An outside source:** put its number at the fact, for example `[2]`, or a direct link.
- **Code of the firmware:** give the module, its version, and the address or the name of the function.

Some old pages do not have this form yet. Correct a page when you change it.

- **Link to one version.** A link to a file on GitHub contains the commit, and not the name of a branch. If the fact is in one location of the file, the link also contains the line. The contents behind a branch can change [2].
- Each entry in "Sources" has the author or the project, the title, the link, and what the page uses from it. For a web page without versions, add the date when you read it.
- Read the source before you cite it. Do not cite a source that you know only from a different page.
- Do not copy text, tables or pictures from a source. Write the fact in your own words.
- A reference page without outside sources tells this in its section "Sources", for example "All facts come from our runs".

## Pictures

- **These pictures are permitted:** our own programs, the menu bar, diagrams, and screenshots of the menu and the setup of the firmware.
- **Do not show a game, a video or the pages of a custom firmware.** A file with the graphics of the firmware, for example an icon from `flash0`, is also not permitted.
- For each screenshot of the firmware, tell the version and that the graphics belong to Sony. Use as few of them as possible.
- Make a screenshot only with an invented console, and not with the dump of a real one.
- Use a picture only if words are not sufficient. Text, code and output of a terminal are text, and not pictures [3].
- Write one full sentence before the picture that tells what to look at.
- Give each picture a short alternative text, for a reader who cannot see it.
- Put the file in `docs/pictures/` as PNG or SVG, with a name that tells the contents. Cut away what is not important.
- Below the picture, give the command that made it. Then each person can make it again after a change.
- A picture must not show personal data, for example a folder name or the data of a console.
- Write diagrams as Mermaid text in the page. A change is then visible in a review.

## Rules for all pages

- Write a page for a reader who does not know this repo. The page must be correct without the code.
- Write each fact in one location, and link to it from other pages.
- The first paragraph tells what the page is for.
- Use relative links and standard Markdown, so that a wiki tool can convert the pages.
- Code points to page headings. If you change a heading, search the repo and correct the links.
- Do not put Sony code, keys or console data in a page.

## Publication

[`tools/wiki.py`](../tools/wiki.py) makes the wiki from the last commit. It writes all pages of `docs/`, and the pages that they link to. It does not use the network. The owner makes the first page of the wiki on GitHub, because the wiki can only be cloned after that [4].

1. Push the commit first, because the wiki links to its files on GitHub.
2. Run `python3 -I tools/wiki.py NEW_FOLDER`. If a link has no target, or if two pages have the same name, the tool shows an error and writes nothing.
3. Run `git clone https://github.com/JustAWhiteBloodCell/psp-hardware-emulator.wiki.git WIKI_FOLDER`. The branch of the wiki is `master`.
4. Run `git -C WIKI_FOLDER rm -rq .` to remove the old pages.
5. Run `cp -R NEW_FOLDER/. WIKI_FOLDER/`, and then `git -C WIKI_FOLDER add -A`.
6. Look at the changes with `git -C WIKI_FOLDER diff --cached`. Open some pages in an editor that shows Markdown.
7. Ask the owner. Then run `git -C WIKI_FOLDER commit -m "Publish COMMIT"` and `git -C WIKI_FOLDER push`.
8. Examine the guesses of this table on the real wiki, and write in the table what you saw and the date.

| Fact | Evidence | Trial |
|---|---|---|
| The file name is the title of the page. Some characters are not permitted | `documented` [4] | |
| Only the default branch of the wiki is visible | `documented` [4] | |
| A link to a page has the full address of that page | `documented` [5] | |
| `_Sidebar.md` and `_Footer.md` are on each page | `documented` [6] | |
| A wiki shows Mermaid diagrams | `documented` [7] | |
| A wiki does not show footnotes, so do not use them | `documented` [8] | |
| A wiki shows PNG, JPEG and GIF pictures. The page does not name SVG | `documented` [5] | Publish an SVG picture |
| `Home.md` is the first page. The address of the wiki without a page name shows it | Seen on our wiki on 2026-12-26 | |
| A `-` in a file name is a space in the title, and a `.` stays. One title is "Hardware that the 1.50 IPL uses" | Seen on our wiki on 2026-12-26 | |
| A picture in the folder `pictures/` has the address `wiki/pictures/NAME` | `guess` | Publish a page with a picture |
| Headings have the same anchors as in the repo [8]. Examples are `address-segments` and `hardware-that-the-150-ipl-uses` | Seen on our wiki on 2026-12-26 | |

The GitHub Docs do not tell how a wiki uses folders. Thus the tool puts all pages in one folder.

## Check

`python3 -I tools/check_docs.py` examines the pages, and `tools/check.sh` runs it. It does not use the network. It finds:

- A relative link to a file or a heading that does not exist.
- A link to GitHub with the name of a branch and not a commit.
- A page in `docs/hardware/` or `docs/formats/` without the section "Sources".
- A page that is not in the [index](README.md).
- A picture without an alternative text, and a file in `docs/pictures/` that no page uses.

It cannot find if a source really tells the fact. Read the source for this.

## Sources of these rules

We read these pages on 2026-12-26.

1. Diátaxis, [home page](https://diataxis.fr/), [Reference](https://diataxis.fr/reference/) and [Tutorials](https://diataxis.fr/tutorials/): the four kinds, and that a reference page only describes
2. GitHub Docs, [Getting permanent links to files](https://docs.github.com/en/repositories/working-with-files/using-files/getting-permanent-links-to-files): links with a commit
3. Google developer documentation style guide, [Diagrams, figures, and other images](https://developers.google.com/style/images): the rules for pictures
4. GitHub Docs, [Adding or editing wiki pages](https://docs.github.com/en/communities/documenting-your-project-with-wikis/adding-or-editing-wiki-pages): the first page, the clone, the branch and the file names
5. GitHub Docs, [Editing wiki content](https://docs.github.com/en/communities/documenting-your-project-with-wikis/editing-wiki-content): the links and the types of pictures
6. GitHub Docs, [Creating a footer or sidebar for your wiki](https://docs.github.com/en/communities/documenting-your-project-with-wikis/creating-a-footer-or-sidebar-for-your-wiki): the names of the two files
7. GitHub Docs, [Creating diagrams](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/creating-diagrams): Mermaid in a wiki
8. GitHub Docs, [Basic writing and formatting syntax](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax): footnotes, and the anchors of headings in a file
