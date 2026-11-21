# Step 1: Inspect the Project

Scan the project before planning a single frame. Do not ask the user to explain their app if the answer is in the repository, uploaded files, or provided link.

## What to Read First

Inspect files in this priority order:

1. **Product identity & copy**: `README.md`, `package.json` / `Cargo.toml` / `pyproject.toml`, `index.html`, landing page hero copy, and marketing constants.
2. **Real app flows (highest value)**: `app/`, `pages/`, `src/routes/`, `src/components/`, or CLI commands/subcommands. Look for what happens when a user actually uses the tool (upload -> process -> result, prompt -> output, swipe -> match, command -> terminal output).
3. **Visual design tokens**: `tailwind.config.*`, `globals.css`, `tokens.css`, `theme.*`, CSS custom properties (`--bg`, `--accent`, `--font-*`), and logo/icon SVGs in `public/` or `assets/`.
4. **Data & claims**: Real numbers, benchmarks, feature lists, testimonials, or quirky copy written by the author.

## The 9-Question Brag Planning Rubric

You must be able to answer all 9 questions from real project material before advancing to Step 2:

1. **What is this project?** One plain sentence explaining what it actually does.
2. **What makes it funny, impressive, or worth sharing?** The sharpest hook or tension that stops a scroll.
3. **What is the product's name and strongest verbatim line?** Exact title, tagline, headline, or URL from the repo.
4. **Who is it for (or pretending to be for)?** Real audience or comedic target.
5. **What are the 2-3 sharpest highlights or proof points?** Concrete features, metrics, or outputs grounded in the repo.
6. **What is the visual identity?** Exact background color, surface color, text color, accent color, display font, body font, and strongest visual element or logo.
7. **What copy must appear verbatim?** Exact strings, commands, badges, or quotes that give the project its voice.
8. **Privacy check: Does the app display data about real people?** If the app handles messages, contacts, followers, customer records, health, or finance data, flag it here so Step 2-3 use obviously fictional placeholder records instead of real database rows or exports.
9. **What is the real user flow worth showing?** Identify 2-3 beats of *using* the product (`entry -> key action -> result`) from routed app components or CLI execution. If the project is a landing-page-only static site, explicitly mark "none - landing-page only".

## Privacy & Safety Guardrail

The finished video is meant to be posted publicly. Never pull real emails, phone numbers, API keys, `.env` values, customer names, or private database records into the storyboard or J2V JSON. Always sanitize to obvious, thematic placeholder data when demonstrating UI that shows personal records.

## Gate

Do not start `brag-plan.md` until all 9 rubric questions are answered with concrete, verified details from the project.
