// What admins do from the browser: people who are online, all members, channels and invites.
// The server checks every request again; hiding a button is only for clarity.

const DAY_SECS = 24 * 3600;

export const sameId = (a, b) => String(a) === String(b);

/** The channel order after moving `id` by `step` places, or null when it cannot move there. */
export function movedOrder(channels, id, step) {
  const ids = channels.map((c) => c.id);
  const from = ids.indexOf(id);
  const to = from + step;
  if (from < 0 || to < 0 || to >= ids.length) return null;
  [ids[from], ids[to]] = [ids[to], ids[from]];
  return ids;
}

export function inviteTitle(invite, accounts) {
  const { NewAccount, RecoverAccount } = invite.kind;
  if (NewAccount) return `${NewAccount.role} invite`;
  const account = accounts.find((a) => sameId(a.account_id, RecoverAccount.account_id));
  return account ? `Recovery link for @${account.username}` : 'Recovery link';
}

export function adminUi({ state, $, mkBtn, sendControl, showGlobalError }) {
  const isAdmin = () => state.role === 'Admin';
  const canManageChannels = () => isAdmin() || !!state.capabilities.open_channels;
  let openPeer = null;

  function send(message) {
    close();
    sendControl(message).catch((e) => showGlobalError(e.message));
  }
  const account = (request) => send({ Account: request });

  // --- The dialog ---

  function node(tag, props, ...children) {
    const el = Object.assign(document.createElement(tag), props);
    el.append(...children);
    return el;
  }
  const text = (value) => node('div', { textContent: value });

  function close() {
    openPeer = null;
    if ($('sheet').open) $('sheet').close();
  }

  function sheet(title, ...children) {
    openPeer = null;
    $('sheet-title').textContent = title;
    $('sheet-body').replaceChildren(...children);
    if (!$('sheet').open) $('sheet').showModal();
  }

  /** Ask first. `placeholder` adds a line of text, handed to `run`. */
  function ask({ title, body, confirm, danger = true, placeholder }, run) {
    const input = placeholder &&
      node('input', { className: 'input', placeholder, maxLength: 200, ariaLabel: placeholder });
    const go = () => run(input ? input.value.trim() : '');
    if (input) submitOnEnter(input, go);
    sheet(title, text(body), ...(input ? [input] : []),
      mkBtn(confirm, danger ? 'danger' : 'primary', go));
    // Enter must not delete or ban by accident.
    if (danger && !input) $('btn-sheet-close').focus();
  }

  function submitOnEnter(input, go) {
    input.onkeydown = (e) => {
      if (e.key !== 'Enter' || e.isComposing) return;
      e.preventDefault();
      go();
    };
  }

  // --- People who are online ---

  function peerSheet(peer) {
    const id = peer.session_id;
    const buttons = [
      mkBtn(peer.server_muted ? 'Unmute for everyone' : 'Mute for everyone', '', () =>
        send({ ServerMutePeer: { session_id: id, muted: !peer.server_muted } })),
      mkBtn('Move to…', '', () => moveSheet(peer)),
    ];
    if (state.shares.some((s) => s.session_id === id)) {
      buttons.push(mkBtn('Stop their screen share', '', () =>
        send({ StopPeerScreenShare: { session_id: id } })));
    }
    buttons.push(mkBtn('Kick…', 'danger', () =>
      ask({
        title: `Kick ${peer.display_name}`,
        body: 'They are disconnected, but can come back. Ban them to keep them out.',
        confirm: 'Kick',
        placeholder: 'Reason, shown to them (optional)',
      }, (reason) => send({ KickPeer: { session_id: id, reason: reason || null } }))));
    if (!sameId(peer.account_id, state.accountId)) {
      buttons.push(mkBtn('Ban…', 'danger', () => askBan(peer)));
    }
    sheet(`${peer.display_name} (@${peer.username})`, ...buttons);
    openPeer = id;
  }

  function moveSheet(peer) {
    const move = (label, channel_id) => mkBtn(label, '', () =>
      send({ MovePeer: { session_id: peer.session_id, channel_id } }));
    const buttons = state.channels.filter((c) => c.id !== peer.channel_id)
      .map((c) => move(`# ${c.name}`, c.id));
    if (peer.channel_id != null) buttons.push(move('Out of voice', null));
    sheet(`Move ${peer.display_name}`, ...buttons);
    openPeer = peer.session_id;
  }

  /** Nothing to manage about someone who just left. */
  function peerLeft(id) {
    if (openPeer === id) close();
  }

  function peerButton(peer) {
    if (!isAdmin() || peer.session_id === state.sessionId) return null;
    const btn = mkBtn('⋯', 'small', () => peerSheet(peer));
    btn.title = btn.ariaLabel = `Manage ${peer.display_name}`;
    return btn;
  }

  // --- Members ---

  function askBan({ account_id, username }) {
    ask({
      title: `Ban @${username}`,
      body: 'They are disconnected on every device and cannot come back until an admin unbans them. Their messages stay.',
      confirm: 'Ban',
    }, () => account({ SetDisabled: { account_id, disabled: true } }));
  }

  function memberSheet(member) {
    const { account_id, username, role } = member;
    const name = node('input', {
      className: 'input grow', value: member.display_name, maxLength: 32, ariaLabel: 'Display name',
    });
    const rename = () => {
      const display_name = name.value.trim();
      if (display_name && display_name !== member.display_name) account({ RenameAccount: { account_id, display_name } });
    };
    submitOnEnter(name, rename);
    const parts = [
      node('div', { className: 'row' }, name, mkBtn('Rename', 'small primary', rename)),
      mkBtn(member.muted ? 'Unmute for everyone' : 'Mute for everyone', '', () =>
        account({ SetMuted: { account_id, muted: !member.muted } })),
    ];
    if (role === 'Admin') {
      parts.push(mkBtn('Remove Admin…', '', () => ask({
        title: 'Remove Admin', body: `@${username} becomes a regular member.`, confirm: 'Remove Admin',
      }, () => account({ SetRole: { account_id, role: 'Member' } }))));
    } else if (role === 'Member') {
      parts.push(mkBtn('Make Admin…', '', () => ask({
        title: 'Make Admin',
        body: `@${username} will be able to invite, ban, mute and move everyone, and to make other admins.`,
        confirm: 'Make Admin',
        danger: false,
      }, () => account({ SetRole: { account_id, role: 'Admin' } }))));
    }
    parts.push(
      mkBtn('Recover…', '', () => ask({
        title: 'Recover Account',
        body: `This makes a link that signs a new device in as @${username}. It works once, for a day. Send it only to them: whoever opens it gets the account.`,
        confirm: 'Create Link',
        danger: false,
      }, () => account({
        CreateInvite: { kind: { RecoverAccount: { account_id } }, max_uses: 1, expires_in_secs: DAY_SECS },
      }))),
      mkBtn('Sign Out…', 'danger', () => ask({
        title: `Sign Out @${username}`,
        body: 'Every device of theirs is removed and disconnected at once, and invites they made stop working. They need a link from Recover to come back. Their messages stay.',
        confirm: 'Sign Out',
      }, () => account({ SignOutAccount: { account_id } }))),
      member.disabled
        ? mkBtn('Unban', '', () => account({ SetDisabled: { account_id, disabled: false } }))
        : mkBtn('Ban…', 'danger', () => askBan(member)),
    );
    sheet(`@${username}`, ...parts);
  }

  function renderMembers() {
    $('members-panel').classList.toggle('hidden', !isAdmin());
    $('members-title').textContent = `Members (${state.accounts.length})`;
    $('members-list').replaceChildren(...state.accounts.map((m) => {
      const own = sameId(m.account_id, state.accountId);
      const seen = m.online ? 'online'
        : m.last_seen_ms ? `last seen ${new Date(m.last_seen_ms).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })}`
          : 'no devices';
      const tags = [m.role !== 'Member' && m.role, m.disabled && 'Banned', m.muted && 'Muted'].filter(Boolean)
        .map((tag) => node('span', { className: 'badge', textContent: tag }));
      return node('div', { className: 'row member-row' },
        node('div', { className: 'grow' },
          text(`${m.display_name}${own ? ' (you)' : ''}`),
          node('div', { className: 'dim', textContent: `@${m.username} · ${seen}` })),
        ...tags,
        ...(own ? [] : [mkBtn('Manage', 'small', () => memberSheet(m))]));
    }));
  }

  // --- Channels ---

  function channelSheet(channel) {
    const name = node('input', { className: 'input', value: channel?.name || '', maxLength: 48, placeholder: 'Name', ariaLabel: 'Name' });
    const description = node('input', {
      className: 'input', value: channel?.description || '', maxLength: 200,
      placeholder: 'Description (optional)', ariaLabel: 'Description',
    });
    const save = () => {
      const fields = { name: name.value.trim(), description: description.value.trim() };
      if (!fields.name) return name.focus();
      send(channel ? { UpdateChannel: { channel_id: channel.id, ...fields } } : { CreateChannel: fields });
    };
    submitOnEnter(name, save);
    submitOnEnter(description, save);
    const parts = [name, description, mkBtn(channel ? 'Save' : 'Create', 'primary', save)];
    if (channel) {
      // Stays open: a channel often moves more than one place.
      const move = (label, step) => mkBtn(label, 'small grow', () => {
        const channel_ids = movedOrder(state.channels, channel.id, step);
        if (channel_ids) sendControl({ ReorderChannels: { channel_ids } }).catch((e) => showGlobalError(e.message));
      });
      parts.push(node('div', { className: 'row' }, move('Move Up', -1), move('Move Down', 1)));
      if (!channel.is_default) {
        parts.push(mkBtn('Delete…', 'danger', () => ask({
          title: `Delete #${channel.name}`,
          body: 'Its messages are deleted for everyone.',
          confirm: 'Delete',
        }, () => send({ DeleteChannel: { channel_id: channel.id } }))));
      }
    }
    sheet(channel ? `Edit #${channel.name}` : 'New Channel', ...parts);
  }

  function channelButton(channel) {
    if (!canManageChannels()) return null;
    const btn = mkBtn('Edit', 'small', () => channelSheet(channel));
    btn.ariaLabel = `Edit #${channel.name}`;
    return btn;
  }

  // --- Invites ---

  const canInvite = () => isAdmin() || !!state.capabilities.member_invites;

  function renderInvites() {
    $('invites-list').replaceChildren(...state.invites.map((invite) => {
      const uses = invite.max_uses ? `used ${invite.uses} of ${invite.max_uses}` : `used ${invite.uses}×`;
      const expiry = invite.expires_at_ms ? `expires ${new Date(invite.expires_at_ms).toLocaleDateString()}` : 'never expires';
      return node('div', { className: 'row' },
        node('div', { className: 'grow' }, text(inviteTitle(invite, state.accounts)),
          node('div', { className: 'dim', textContent: `${uses} · ${expiry}` })),
        mkBtn('Revoke', 'small danger', () => account({ RevokeInvite: { invite_id: invite.invite_id } })));
    }));
  }

  function inviteCreated({ invite, token }) {
    const url = `${location.origin}/#invite=${token}`;
    const copy = mkBtn('Copy', 'small', async () => {
      try {
        await navigator.clipboard.writeText(url);
        copy.textContent = 'Copied';
      } catch {
        showGlobalError('Could not copy. Select the link instead.');
      }
    });
    $('invite-output').replaceChildren(
      text(`${inviteTitle(invite, state.accounts)} (shown once, send it privately):`),
      node('div', { className: 'invite-link', textContent: url }), copy);
    $('invite-output').classList.remove('hidden');
    $('invite-output').scrollIntoView({ block: 'nearest' });
  }

  function createInvite() {
    const admin = isAdmin();
    account({
      CreateInvite: {
        kind: { NewAccount: { role: admin ? $('sel-invite-role').value : 'Member' } },
        max_uses: admin ? Number($('sel-invite-uses').value) : 1,
        expires_in_secs: 7 * DAY_SECS,
      },
    });
  }

  // --- Permissions ---

  /** Show what this account may do now. Lists are asked for when it may see them. */
  function permissionsChanged() {
    if (!isAdmin()) {
      state.accounts = [];
      close();
    }
    if (!canInvite()) state.invites = [];
    $('invites-panel').classList.toggle('hidden', !canInvite());
    $('sel-invite-role').classList.toggle('hidden', !isAdmin());
    $('sel-invite-uses').classList.toggle('hidden', !isAdmin());
    $('btn-new-channel').classList.toggle('hidden', !canManageChannels());
    renderMembers();
    renderInvites();
    return Promise.all([
      canInvite() && sendControl({ Account: 'ListInvites' }),
      isAdmin() && sendControl({ Account: 'ListAccounts' }),
    ]);
  }

  function wire() {
    $('btn-sheet-close').onclick = close;
    $('btn-new-channel').onclick = () => channelSheet(null);
    $('btn-create-invite').onclick = createInvite;
  }

  return {
    wire, ask, close, peerButton, peerLeft, channelButton, isAdmin,
    renderMembers, renderInvites, inviteCreated, permissionsChanged,
  };
}
