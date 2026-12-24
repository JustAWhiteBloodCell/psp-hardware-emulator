# Language

We use ASD-STE100 Simplified Technical English for all communication. This includes:

- documents, code comments and names
- commit messages, pull requests, issues and reviews
- log messages, errors and UI text
- messages from agents to the owner

## Primary rules

- Write a maximum of 20 words in an instruction and 25 words in other sentences.
- Write one instruction in each sentence. Start it with the verb.
- Write a maximum of six sentences in a paragraph.
- Use the active voice.
- Use simple tenses. Write "the CPU runs", not a progressive form.
- Use one word for one meaning. Do not use a second word for the same thing.
- Do not use contractions, semicolons, idioms or slang.
- Write "must" for a rule, "can" for a possibility and "do not" for a prohibition.
- Use a maximum of three nouns in sequence.
- Put a condition before its instruction. Example: "If the test fails, stop."

## Technical names

STE lets a project add its own technical names and verbs. Use these words with only these meanings:

| Term | Meaning |
|---|---|
| boot ROM | The 4 KiB mask ROM in the CPU. Sources also call it the pre-IPL |
| IPL | The first firmware code that the boot ROM loads |
| guest | Code that runs on the emulated PSP |
| host | The computer that runs the emulator |
| console | A real PSP |
| firmware | Sony system software |
| dump | A copy of the data from a real chip |
| milestone | A point that a firmware version must get to |
| to emulate | To do what the hardware does |
| to merge, to commit, to push | The git operations |

Add a term here before you use it in a new meaning. Names from hardware and code stay as they are.

## Who examines the language

The author obeys these rules, and the reviewer examines them. No script does this work. ASD supplies the full specification and the dictionary at [asd-ste100.org](https://www.asd-ste100.org/).

Text that we quote from a different source stays as it is. Put it in a code block.
