"""Words every part writes the same way: a place in a queue ("1st", "2nd", "11th")."""


def ordinal(number: int) -> str:
    """"1st", "2nd", "3rd", "4th", "11th", "21st"."""
    return f"{number}{'th' if 11 <= number % 100 <= 13 else {1: 'st', 2: 'nd', 3: 'rd'}.get(number % 10, 'th')}"
