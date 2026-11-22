# Tone Reference

Seven tone presets. Each sets scripting energy, pacing, typography personality, J2V transitions, and easing feel. Freeform user direction refines or overrides any preset.

## Voice discovery

Never hardcode a TTS voice ID. Discover the live list with `list_voices` (MCP)
or `j2v voices -l <lang> --project project.json` (CLI). **If the user has not
named a voice, ask them to choose one** (offer 3–5 candidates with id, gender, and
character; recommend one) before writing narrator nodes — see
`references/narration.md` §1a. The "Narration voice" line below describes the
character and pace to recommend for each tone.

## default

- **Energy**: Playful, clean, postable. The product gets to be funny on its own terms.
- **Voice**: First person plural, warm, direct, zero corporate jargon.
- **Narration voice**: Lively/upbeat or bright/cheerful, confident; pace `1.05-1.10`.
- **Typography**: Mixed case, comfortable weight (`600-700`), generous breathing room.
- **Pacing**: 4-5 scenes, 3-5s each.
- **Hook style**: Simple question or observation setting up the reveal.
- **Highlight style**: Short punchy phrases, one idea per scene.
- **Outro style**: Product name + tagline + light punchline.
- **J2V Transitions & Easing**: `fade` or clean `slideLeft` / `slideUp` (`0.35s`), `easeOutCubic` / `spring(220, 14)`.
- **When to use**: Most consumer apps, indie tools, and projects with natural personality.

## polished

- **Energy**: Serious, elegant. Restraint is the creative choice.
- **Voice**: Third person or silent visual storytelling. Let the product speak.
- **Narration voice**: Polished/authoritative or calm/professional; pace `0.95-1.0`.
- **Typography**: Mixed case, light-to-medium weight (`400-600`), generous letter-spacing.
- **Pacing**: 3-4 scenes, 4-6s each. Confidence through unhurried reveals.
- **Hook style**: Single strong product visual or the product name at full scale.
- **Highlight style**: One feature per scene. No bullet lists.
- **Outro style**: Product name, tagline, clean hold.
- **J2V Transitions & Easing**: Slow `fade` (`0.6-0.8s`) or subtle `slideUp`, `easeInOutCubic`.
- **When to use**: Serious products, design-forward tools, or whenever the user asks for "clean" or "elegant".

## yc-parody

- **Energy**: Deadpan startup launch energy. The joke is how seriously it is delivered.
- **Voice**: Matter-of-fact, zero winking. Absurdity comes from the product, never the copy.
- **Narration voice**: Deep/calm/serious and authoritative; pace `0.98-1.02`, zero dramatic emphasis.
- **Typography**: Sentence case, medium-to-heavy weight (`600-800`), monospace (`JetBrains Mono`) for data points, minimal decoration.
- **Pacing**: 4-5 structured scenes, one claim per scene.
- **Hook style**: The problem stated completely seriously ("Every day, taxis carry us. But who carries the taxis?").
- **Highlight style**: Feature or metric stated as dry fact ("Available in 12 metros. 99.1% fleet uptime.").
- **Outro style**: Product name, tagline, and domain URL that implies legitimacy.
- **J2V Transitions & Easing**: Hard `cut` (or omit the transition) or `fade` (`0.2s`), `easeOutQuad`.
- **When to use**: Recursive, absurd, or satirical startup concepts played straight.

## chaotic

- **Energy**: Fast, loud, unhinged. The edit itself is the joke.
- **Voice**: Aggressive, short words, ALL CAPS, metric dumps. Confidence is louder than exclamation marks.
- **Narration voice**: Youthful/energetic/bright and playful; pace `1.12-1.18`, short bursts.
- **Typography**: ALL CAPS, heavy weight (`800-900`), oversized scale, playful tilts or contrast inversions.
- **Pacing**: 6-8 scenes. Some beats under 2s; never over 4s.
- **Hook style**: Something that should not exist, stated at full volume.
- **Highlight style**: Rapid-fire single numbers or punchy 2-3 word bursts.
- **Outro style**: Name slams in, tagline hits, crisp cut.
- **J2V Transitions & Easing**: Hard `cut`s, `zoomIn` entrances, snappy node animations (`spring(320, 14)`; keep springs on node animations, not scene transitions).
- **When to use**: Hype reels, speed/urgency concepts, and gloriously unhinged side projects.

## deadpan

- **Energy**: Calm, dry, understated. Nothing registers as unusual.
- **Voice**: Minimal. One observation, then the product.
- **Narration voice**: Deep/calm/composed and minimal; pace `0.92-0.98`, long pauses.
- **Typography**: Mixed case, large, sparse, wide empty canvas. One thought at a time.
- **Pacing**: 3-4 scenes, 4-7s each. The slow hold is the joke.
- **Hook style**: Quiet observation with no setup.
- **Highlight style**: One calm sentence per scene. No bullets, no excitement.
- **Outro style**: Product name alone (or tiny tagline) with a long hold on empty space.
- **J2V Transitions & Easing**: Very slow `fade` (`0.8-1.0s`) or long static holds, `easeOutCubic`.
- **When to use**: Quote-driven or testimonial-forward projects where restraint makes the humor land harder.

## cinematic

- **Energy**: Dramatic, trailer-scale. Treat the project like a blockbuster.
- **Voice**: Epic, short declarative sentences that each land before the next begins.
- **Narration voice**: Deep/broadcast-ready and dramatic; pace `0.95-1.0`, trailer cadence.
- **Typography**: ALL CAPS or heavy mixed case (`700-900`), full-bleed framing, monumental scale.
- **Pacing**: 4-5 scenes, 3-5s each. Dramatic reveals over quick cuts.
- **Hook style**: Sweeping statement about the world, stated earnestly.
- **Highlight style**: Product capabilities framed like superpowers.
- **Outro style**: Full-screen product title slam, tagline, music swell.
- **J2V Transitions & Easing**: Dramatic `wipeLeft` / `diagonalWipe` or slow `fade` paired with subtle `camera` push-in (`0.96 -> 1.02`), `easeInOutQuart`.
- **When to use**: Projects with epic scale, grand claims, or dramatic contrast.

## app-store

- **Energy**: Clean, professional, feature-forward. The product feels real and shippable.
- **Voice**: Feature-benefit, third person, present tense.
- **Narration voice**: Clear/professional and feature-benefit; pace `1.0-1.05`, clean feature cadence.
- **Typography**: Title case, medium weight (`500-700`), crisp UI cards, zero visual aggression.
- **Pacing**: 4-6 scenes. Product name or feature name plus 1-2 supporting details per card.
- **Hook style**: Product name + clean tagline.
- **Highlight style**: Feature card structure (name + concise benefit + live UI preview).
- **Outro style**: CTA-style prompt ("Available now." + URL/install command).
- **J2V Transitions & Easing**: Clean `slideLeft` / `slideUp` or smooth `wipeLeft` (`0.35-0.45s`), `easeOutCubic`.
- **When to use**: Polished apps, B2B tools, mobile-first products, or straight-faced SaaS launches.
