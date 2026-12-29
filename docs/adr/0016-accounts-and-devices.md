# ADR 0016: Invite-only accounts with several devices

## Context

Until v8 a group shared one server password, and a person was their device's public key. Using a second
device meant copying the private key or being somebody else. Removing one person meant changing the
password for everyone, and a leaked password let anyone in.

## Decision

- **Accounts without passwords.** The server gives each account a random 32-byte ID, a unique username
  and a role (member, admin, bot). Each device has its own Ed25519 key and signs a challenge bound to
  the server's certificate. Argon2 is gone.
- **Three ways in.** An enrolled device, an invite, or an 8-character pairing code from a device that is
  already signed in. No e-mail, no OAuth, no open registration.
- **Several sessions at once.** Every connected device is its own roster entry with its own voice. What
  is stored belongs to the account.
- **Moderation acts on the account** (added after v9.2). Muting is stored with the account, so
  reconnecting or switching devices does not end it. Signing somebody out removes their devices but
  keeps the account. New requests are announced in `ServerCapabilities`, so newer clients still work
  with older v9 servers.
- **An operator can always get back in.** `mumina-server invite create` works on the database next to
  the running server, and can recover an account.
- **v8 servers keep their people and history.** An old public key becomes the account ID, so associated
  data in the encrypted store stays valid and nothing is re-encrypted. That key is enrolled as the first
  device, since it had proven the password before.
- **Neutral device names.** A device is named after its system, never its host name, because everyone on
  the server sees it. The server numbers duplicates.

## Consequences

- `PROTOCOL_VERSION` is 9. v8 clients and bots cannot connect, and a v8 server cannot open the database
  again. Update everything together and back up first.
- A wrong pairing code counts against every live code, because nobody can tell whose it was meant to be.
  Someone who can reach the server can therefore cancel codes. The limit per address keeps it a nuisance.
- Whoever holds an unused invite link can join, so links must be sent privately.
- Losing every device means asking an admin or the operator for a recovery invite.
- Database columns and some wire fields keep the name `pubkey` though they hold account IDs.
