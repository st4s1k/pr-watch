# Flesch–Kincaid grade level

- **Official source:** https://apps.dtic.mil/sti/citations/ADA006655, the report that set the formula: "Derivation
  of New Readability Formulas (Automated Readability Index, Fog Count and Flesch Reading Ease Formula) for Navy
  Enlisted Personnel", Research Branch Report 8-75, Naval Technical Training Command, 1975. A free copy is at
  https://stars.library.ucf.edu/istlibrary/56/.
- **Checked:** 2026-10-09. Nothing is copied: the formula is a fact, written below in our own words.
- **Version:** The 1975 report.
- **Licence:** Public domain: a work of the US Navy. A formula is not protected by copyright either.
- **Kept:** the formula and the grade we aim for.

## The formula

```
grade = 0.39 × (words ÷ sentences) + 11.8 × (syllables ÷ words) − 15.59
```

The result is about the number of school years a reader needs to follow the text. Long sentences and long words
raise it.

## What we aim for

Grade 8 or under. The skill's check counts the words, sentences and syllables and prints the grade. The grade is a
guide, because plain words matter more than the number.
