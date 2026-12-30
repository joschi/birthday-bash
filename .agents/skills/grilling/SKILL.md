---
name: grilling
description: Grill the user relentlessly about a plan, decision, or idea. Use when the user wants to stress-test their thinking, or uses any 'grill' trigger phrases.
---

Build a shared understanding of the design. First, read the code, tests, and decisions that define current behavior. State verified behavior as the baseline. Ask the user about choices that can change behavior, scope, or a constraint on the design.

Map unresolved choices as a **design tree**. Each decision can open more choices.

Work the tree in **rounds**. The **frontier** is every decision whose prerequisites are already settled: the questions you can ask _now_ without guessing at answers you haven't heard yet. Ask the whole frontier in one round: number each question and give your recommended answer. Then wait for the user's answers before the next round.

Format a round like so:

```
❓ **Q1** - **<question title>**: <question body, might be multiple paragraphs, including multiple choices>

➡️ <your recommended answer>

---

❓ **Q2** - **<question title>**: <question body, might be multiple paragraphs, including multiple choices>

➡️ <your recommended answer>
```

Word each question so "yes" accepts your recommended answer.

Each round the user answers reshapes the tree: settled decisions push the frontier outward and unblock questions that depended on them. Recompute the frontier and ask the next round. A question whose answer depends on another question still open in this round belongs to a _later_ round, not this one.

Look up facts in the current context. Use a sub-agent with a fresh context window when a fact needs a separate investigation.

When the frontier is empty, summarize the agreed design, its scope, and how to verify it. Use one explicit handoff to implementation. If the user already authorized implementation of the agreed design, proceed after the summary. Otherwise, ask once whether to proceed.
