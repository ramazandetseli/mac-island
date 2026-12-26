# Kavra's shared Telegram bot

One bot for everybody. This small server sits between Telegram and the computers, so the bot's key stays here and nobody has to make a bot. A message from a person goes only to that person's own computers, and a computer can write only to its own person.

[![Deploy to Cloudflare](https://deploy.workers.cloudflare.com/button)](https://deploy.workers.cloudflare.com/?url=https://github.com/ramazandetseli/mac-island/tree/main/relay)

1. Write `/newbot` to [@BotFather](https://t.me/BotFather) in Telegram. It gives you a key.
2. Press the button above, sign in, and paste the key into `BOT_KEY`. Cloudflare's free plan is enough.
3. Open the address it gives you once. It says `Kavra's bot is ready`.

It keeps which Telegram chat belongs to which computer, the computer's name and the person's first and last name. It does not store or log messages, pictures or files. It counts how many computers use Kavra each day, week and month, without knowing which, and passes ideas and bug reports on to whoever runs it; they wait here only while there is nobody to give them to. Whoever runs it could change that, and could send messages to the connected computers as if they came from their people. If you do not want to trust anyone with that, use a bot of your own: Kavra on the Mac can connect to one directly, without this server.

To see the numbers and get the reports, write `/owner` to the bot. It answers with a code. Put that into `OWNER` in `wrangler.jsonc`, and `/stats` shows the numbers only to you.

`npm install && npm test` plays Telegram and a few computers around it.
