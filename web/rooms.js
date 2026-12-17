// PeerJS handles discovery and ICE; only reliable ordered WebRTC channels carry game data.
(() => {
  const protocol = 'front-3d-v1-';
  const chunk = 16384;
  let current;
  function stop(room) {
    if (!room || room.closed) return;
    room.closed = true;
    room.links.clear();
    room.peer.destroy();
  }
  const identities = new Map();
  function identify(code, conn) {
    const key = protocol + code;
    let token = identities.get(key);
    try { token ??= JSON.parse(sessionStorage.getItem(key)); } catch {}
    if (!Array.isArray(token) || token.length !== 16 ||
        !token.every(x => Number.isInteger(x) && x >= 0 && x <= 255)) {
      token = Array.from(crypto.getRandomValues(new Uint8Array(16)));
    }
    identities.set(key, token);
    try { sessionStorage.setItem(key, JSON.stringify(token)); } catch {}
    const packet = new TextEncoder().encode(JSON.stringify(token));
    try { send(conn, packet); } catch { conn.close(); }
  }
  function attach(room, conn, id) {
    if (room.closed || conn.serialization !== 'raw' || !conn.reliable || room.links.size >= 13) {
      conn.close();
      return;
    }
    const link = {conn, queue: [], bytes: 0, accepted: false};
    room.links.set(id, link);
    const drop = () => {
      if (!room.links.delete(id)) return;
      conn.close();
      if (id === 1) stop(room);
    };
    conn.on('open', () => {
      link.lastData = performance.now();
      if (id === 1) identify(room.code, conn);
    });
    conn.on('close', drop);
    conn.on('error', drop);
    setTimeout(() => { if (!conn.open) drop(); }, 25000);
    // Each packet starts with a four-byte length. Never allocate more than
    // one incomplete packet per peer, or accept game snapshots from guests.
    const max = id === 1 ? 16000000 : 4096;
    let packet, offset = 0;
    conn.on('data', data => {
      link.lastData = performance.now();
      if (!(data instanceof ArrayBuffer)) return drop();
      if (!packet) {
        if (data.byteLength !== 4) return drop();
        const size = new DataView(data).getUint32(0);
        if (!size || size > max || link.bytes + size > max * 2 || link.queue.length >= 64) return drop();
        packet = new Uint8Array(size);
        offset = 0;
      } else {
        if (data.byteLength !== Math.min(chunk, packet.length - offset)) return drop();
        packet.set(new Uint8Array(data), offset);
        offset += data.byteLength;
        if (offset === packet.length) {
          link.queue.push(packet);
          link.bytes += offset;
          packet = null;
        }
      }
    });
  }
  function start(code) {
    stop(current);
    // A negative request asks signaling to reclaim the original host ID.
    const host = code <= 0;
    code = Math.abs(code);
    if (!code) {
      const [a,b] = crypto.getRandomValues(new Uint32Array(2));
      code = 100000000000 + (a % 900000) * 1000000 + b % 1000000;
    }
    const target = protocol + code;
    const peer = new Peer(host ? target : 'guest-' + crypto.randomUUID(), {secure:true});
    const room = current = {peer, code, links:new Map(), next:2, closed:false};
    peer.on('open', () => {
      if (!host && !room.closed && !room.links.has(1)) {
        attach(room, peer.connect(target, {serialization:'raw', reliable:true}), 1);
      }
    });
    peer.on('connection', conn => {
      if (!host) return conn.close();
      attach(room, conn, room.next++);
    });
    peer.on('error', () => {
      if (!peer.open && !room.links.size || !host && !room.links.get(1)?.conn.open) stop(room);
    });
    peer.on('disconnected', () => {
      if (!room.closed && host && !peer.destroyed) setTimeout(() => {
        if (!room.closed && peer.disconnected && !peer.destroyed) peer.reconnect();
      }, 2500);
    });
    setTimeout(() => { if (!peer.open && !room.links.size) stop(room); }, 25000);
    return code;
  }
  function send(conn, bytes) {
    const header = new DataView(new ArrayBuffer(4));
    header.setUint32(0, bytes.length);
    conn.send(header.buffer);
    for (let i = 0; i < bytes.length; i += chunk) conn.send(bytes.slice(i,i+chunk).buffer);
  }
  Object.assign(importObject.env, {
    room_time: () => performance.now() / 1000,
    room_invite() {
      // Prefill only: opening an invitation must not initiate a peer connection.
      const match = /^#join=([1-9]\d{11})$/.exec(location.hash);
      if (!match) return 0;
      history.replaceState(null, '', location.pathname + location.search);
      return Number(match[1]);
    },
    room_copy() {
      const url = `${location.origin}${location.pathname}#join=${current.code}`;
      const fallback = () => window.prompt('Copy this private invitation:', url);
      if (!navigator.clipboard) return fallback();
      navigator.clipboard.writeText(url).then(() => {
        const toast = document.createElement('p');
        toast.textContent = 'Invitation copied';
        toast.style.cssText = 'position:fixed;top:12%;left:50%;transform:translateX(-50%);background:#112636;padding:12px 24px;color:#eed398;pointer-events:none';
        document.body.append(toast);
        setTimeout(() => toast.remove(), 1800);
      }, fallback);
    },
    room_start(code) {
      try { return start(code); } catch { stop(current); return 0; }
    },
    room_status() { return !current ? 0 : current.closed ? -1 : Number(current.peer.open); },
    room_accept() {
      for (const [id, link] of current.links) {
        if (!link.accepted && link.conn.open) {
          link.accepted = true;
          return id;
        }
      }
      return 0;
    },
    room_close(id) {
      if (id <= 1) stop(current);
      else current.links.get(id)?.conn.close();
    },
    room_size(id) {
      if (current.closed) return -1;
      const link = current.links.get(id);
      if (!link && id !== 1) return -1;
      // Abrupt tab termination need not close SCTP promptly. Even paused hosts
      // publish snapshots, and guests ping every three seconds. Hosts allow a
      // longer silence: a joining guest rebuilds a generated map's world in a
      // single frame, which can take tens of seconds on slow machines.
      const silence = id === 1 ? 15000 : 60000;
      if (link?.conn.open && !link.queue.length && performance.now() - link.lastData > silence) return -1;
      return link?.queue[0]?.length ?? 0;
    },
    room_read(id, ptr, size) {
      const link = current.links.get(id);
      new Uint8Array(wasm_memory.buffer, ptr, size).set(link.queue.shift());
      link.bytes -= size;
    },
    room_send(id, ptr, size) {
      const conn = current.links.get(id)?.conn;
      if (!conn?.open) return false;
      // Dropping one delta would corrupt ownership. Disconnect slow consumers instead.
      if (conn.dataChannel.bufferedAmount + conn.bufferSize * chunk > 16000000 || size > 16000000) {
        conn.close();
        return false;
      }
      try {
        send(conn, new Uint8Array(wasm_memory.buffer, ptr, size));
        return true;
      } catch { conn.close(); return false; }
    }
  });
})();
