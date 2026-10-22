// Numbers from the mockup's own functions (mockups/usage-buildcurve/body.html): hours from the week's start (Mon 08:00, a 168 h week); builds = the builds' line, pause and resume = the pause line with drop 0 and 5. usage/curve.ts (runner/ts/tests/usagecurve.test.mjs) and the board (curve.test.ts) both check them.
// What follows the export line is plain JSON.
export const CASES = {
  "note": "Numbers from the mockup's own functions (mockups/usage-buildcurve/body.html): hours from the week's start (Mon 08:00, a 168 h week); builds = the builds' line, pause and resume = the pause line with drop 0 and 5. usage/curve.ts (runner/ts/tests/usagecurve.test.mjs) and the board (curve.test.ts) both check them.",
  "rule": {
    "start": 5,
    "under": 5,
    "pause_start": 2,
    "corner": 1,
    "free_day": 5,
    "free_hour": 17
  },
  "points": 5,
  "drop": 5,
  "cases": [
    {
      "h": 0,
      "builds": 0.006715348489117967,
      "pause": 0,
      "resume": 0
    },
    {
      "h": 1,
      "builds": 0.21820550537302255,
      "pause": 1.1783312246881432,
      "resume": 0
    },
    {
      "h": 12,
      "builds": 3.0304356074341254,
      "pause": 12.03192492849572,
      "resume": 7.0319249284957195
    },
    {
      "h": 24,
      "builds": 9.299384211805968,
      "pause": 19.28562155034883,
      "resume": 14.285621550348829
    },
    {
      "h": 48,
      "builds": 23.571429847876736,
      "pause": 33.57142857137062,
      "resume": 28.571428571370618
    },
    {
      "h": 104.98333333333333,
      "builds": 57.49007936507937,
      "pause": 67.49007936507937,
      "resume": 62.49007936507937
    },
    {
      "h": 105,
      "builds": 100,
      "pause": 67.5,
      "resume": 62.5
    }
  ]
}
