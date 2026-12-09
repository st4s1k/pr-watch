### After the push

Wait for PR Watch's next word: it tells you the replies are posted. Then resolve the threads that are fixed, and keep
open, with a reply saying why, the ones you disagree with or that wait on something. `prw threads $REPO $PR` lists
them with their ids; `prw resolve $REPO <thread id>` resolves one. With Private review your session is closed before the push; PR Watch reopens it with this word, which names the threads to resolve.

`prw settled` says an item needs no change of yours. Read an item word for word with `prw open $REPO $PR` before a
settled word, a reply or an ack on it. Never go by a summary.
