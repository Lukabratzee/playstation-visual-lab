#!/usr/bin/env node
// Minimal DLNA/UPnP media server for the psvl test stimuli.
//
// Serves every .mp3 in one folder (default ../psvl-audio) to a PS3 (real or RPCS3) under
// XMB > Music > Search for Media Servers. Read-only, no dependencies, LAN only.
//
//   node tools/dlna_test_server.mjs [--dir <folder>] [--ip <host LAN IPv4>] [--port 8200] [--name "psvl test tones"]
//
// Implements just enough of UPnP AV / DLNA for a PS3: SSDP discovery (M-SEARCH replies and NOTIFY),
// device description, ContentDirectory Browse, ConnectionManager GetProtocolInfo, and HTTP file
// serving with Range support. Every request is logged to stdout.

import dgram from "node:dgram";
import http from "node:http";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const opt = (name, def) => {
  const i = args.indexOf(`--${name}`);
  return i >= 0 && args[i + 1] ? args[i + 1] : def;
};
const here = path.dirname(fileURLToPath(import.meta.url));
const DIR = path.resolve(opt("dir", path.join(here, "..", "..", "psvl-audio")));
const PORT = Number(opt("port", "8200"));
const NAME = opt("name", "psvl test tones");
const IP = opt("ip", guessIp());
const UUID = "uuid:" + uuidFrom(`${os.hostname()}|${DIR}|${PORT}`);
const SSDP_ADDR = "239.255.255.250";
const SSDP_PORT = 1900;
const SERVER = `${os.type()}/${os.release()} UPnP/1.0 psvl-dlna/0.1`;
const DEVICE_TYPE = "urn:schemas-upnp-org:device:MediaServer:1";
const CDS = "urn:schemas-upnp-org:service:ContentDirectory:1";
const CMS = "urn:schemas-upnp-org:service:ConnectionManager:1";
const MP3_PN = "http-get:*:audio/mpeg:DLNA.ORG_PN=MP3;DLNA.ORG_OP=01;DLNA.ORG_FLAGS=01500000000000000000000000000000";

function guessIp() {
  for (const list of Object.values(os.networkInterfaces())) {
    for (const a of list ?? []) if (a.family === "IPv4" && !a.internal && a.address.startsWith("192.168.")) return a.address;
  }
  return "127.0.0.1";
}
function uuidFrom(s) {
  const h = crypto.createHash("sha1").update(s).digest("hex");
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-5${h.slice(13, 16)}-a${h.slice(17, 20)}-${h.slice(20, 32)}`;
}
const log = (...m) => console.log(new Date().toISOString().slice(11, 23), ...m);
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

// ---- library -------------------------------------------------------------------------------
function mp3DurationSeconds(file) {
  // Good enough for CBR files like the psvl stimuli: size / bitrate from the first frame header.
  const buf = fs.readFileSync(file);
  let i = 0;
  if (buf.slice(0, 3).toString() === "ID3") i = 10 + ((buf[6] << 21) | (buf[7] << 14) | (buf[8] << 7) | buf[9]);
  for (; i < buf.length - 4; i++) {
    if (buf[i] === 0xff && (buf[i + 1] & 0xe0) === 0xe0) {
      const kbps = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320][buf[i + 2] >> 4];
      if (kbps) return ((buf.length - i) * 8) / (kbps * 1000);
    }
  }
  return 0;
}
const fmtDur = (s) => {
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), sec = s % 60;
  return `${h}:${String(m).padStart(2, "0")}:${sec.toFixed(3).padStart(6, "0")}`;
};
const tracks = fs.readdirSync(DIR).filter((f) => f.toLowerCase().endsWith(".mp3")).sort().map((f, i) => {
  const full = path.join(DIR, f);
  return { id: `t${i + 1}`, file: f, full, size: fs.statSync(full).size, title: f.replace(/\.mp3$/i, ""), dur: mp3DurationSeconds(full) };
});
if (!tracks.length) { console.error(`no .mp3 files in ${DIR}`); process.exit(1); }

// ---- XML documents ---------------------------------------------------------------------------
const base = `http://${IP}:${PORT}`;
const descXml = `<?xml version="1.0" encoding="utf-8"?>
<root xmlns="urn:schemas-upnp-org:device-1-0" xmlns:dlna="urn:schemas-dlna-org:device-1-0">
<specVersion><major>1</major><minor>0</minor></specVersion>
<device>
<deviceType>${DEVICE_TYPE}</deviceType>
<friendlyName>${esc(NAME)}</friendlyName>
<manufacturer>playstation-visual-lab</manufacturer>
<modelName>psvl-dlna</modelName>
<modelNumber>1</modelNumber>
<serialNumber>1</serialNumber>
<UDN>${UUID}</UDN>
<dlna:X_DLNADOC>DMS-1.50</dlna:X_DLNADOC>
<serviceList>
<service><serviceType>${CDS}</serviceType><serviceId>urn:upnp-org:serviceId:ContentDirectory</serviceId><SCPDURL>/cds.xml</SCPDURL><controlURL>/cds/control</controlURL><eventSubURL>/cds/event</eventSubURL></service>
<service><serviceType>${CMS}</serviceType><serviceId>urn:upnp-org:serviceId:ConnectionManager</serviceId><SCPDURL>/cms.xml</SCPDURL><controlURL>/cms/control</controlURL><eventSubURL>/cms/event</eventSubURL></service>
</serviceList>
</device>
</root>`;

const arg = (name, dir, rel) => `<argument><name>${name}</name><direction>${dir}</direction><relatedStateVariable>${rel}</relatedStateVariable></argument>`;
const sv = (name, type, ev = "no") => `<stateVariable sendEvents="${ev}"><name>${name}</name><dataType>${type}</dataType></stateVariable>`;
const scpd = (actions, vars) => `<?xml version="1.0" encoding="utf-8"?>
<scpd xmlns="urn:schemas-upnp-org:service-1-0"><specVersion><major>1</major><minor>0</minor></specVersion>
<actionList>${actions}</actionList><serviceStateTable>${vars}</serviceStateTable></scpd>`;
const cdsXml = scpd(
  `<action><name>Browse</name><argumentList>${arg("ObjectID", "in", "A_ARG_TYPE_ObjectID")}${arg("BrowseFlag", "in", "A_ARG_TYPE_BrowseFlag")}${arg("Filter", "in", "A_ARG_TYPE_Filter")}${arg("StartingIndex", "in", "A_ARG_TYPE_Index")}${arg("RequestedCount", "in", "A_ARG_TYPE_Count")}${arg("SortCriteria", "in", "A_ARG_TYPE_SortCriteria")}${arg("Result", "out", "A_ARG_TYPE_Result")}${arg("NumberReturned", "out", "A_ARG_TYPE_Count")}${arg("TotalMatches", "out", "A_ARG_TYPE_Count")}${arg("UpdateID", "out", "A_ARG_TYPE_UpdateID")}</argumentList></action>
<action><name>GetSearchCapabilities</name><argumentList>${arg("SearchCaps", "out", "SearchCapabilities")}</argumentList></action>
<action><name>GetSortCapabilities</name><argumentList>${arg("SortCaps", "out", "SortCapabilities")}</argumentList></action>
<action><name>GetSystemUpdateID</name><argumentList>${arg("Id", "out", "SystemUpdateID")}</argumentList></action>`,
  sv("A_ARG_TYPE_ObjectID", "string") + sv("A_ARG_TYPE_Result", "string") + sv("A_ARG_TYPE_BrowseFlag", "string") +
  sv("A_ARG_TYPE_Filter", "string") + sv("A_ARG_TYPE_SortCriteria", "string") + sv("A_ARG_TYPE_Index", "ui4") +
  sv("A_ARG_TYPE_Count", "ui4") + sv("A_ARG_TYPE_UpdateID", "ui4") + sv("SearchCapabilities", "string") +
  sv("SortCapabilities", "string") + sv("SystemUpdateID", "ui4", "yes"));
const cmsXml = scpd(
  `<action><name>GetProtocolInfo</name><argumentList>${arg("Source", "out", "SourceProtocolInfo")}${arg("Sink", "out", "SinkProtocolInfo")}</argumentList></action>
<action><name>GetCurrentConnectionIDs</name><argumentList>${arg("ConnectionIDs", "out", "CurrentConnectionIDs")}</argumentList></action>`,
  sv("SourceProtocolInfo", "string", "yes") + sv("SinkProtocolInfo", "string", "yes") + sv("CurrentConnectionIDs", "string", "yes"));

const didl = (inner) =>
  `<DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/" xmlns:dlna="urn:schemas-dlna-org:metadata-1-0/">${inner}</DIDL-Lite>`;
const rootContainer = () => `<container id="0" parentID="-1" restricted="1" searchable="0" childCount="1"><dc:title>${esc(NAME)}</dc:title><upnp:class>object.container.storageFolder</upnp:class></container>`;
const musicContainer = () => `<container id="music" parentID="0" restricted="1" searchable="0" childCount="${tracks.length}"><dc:title>psvl stimuli</dc:title><upnp:class>object.container.storageFolder</upnp:class></container>`;
const item = (t) => `<item id="${t.id}" parentID="music" restricted="1"><dc:title>${esc(t.title)}</dc:title><upnp:class>object.item.audioItem.musicTrack</upnp:class><upnp:artist>psvl</upnp:artist><dc:creator>psvl</dc:creator><upnp:album>psvl stimuli</upnp:album><upnp:originalTrackNumber>${t.id.slice(1)}</upnp:originalTrackNumber><res protocolInfo="${MP3_PN}" size="${t.size}" duration="${fmtDur(t.dur)}">${base}/media/${t.id}.mp3</res></item>`;

function browse(objectId, flag, start, count) {
  let entries = [];
  if (flag === "BrowseMetadata") {
    if (objectId === "0") entries = [rootContainer()];
    else if (objectId === "music") entries = [musicContainer()];
    else { const t = tracks.find((x) => x.id === objectId); if (t) entries = [item(t)]; }
    return { result: didl(entries.join("")), returned: entries.length, total: entries.length };
  }
  if (objectId === "0") entries = [musicContainer()];
  else if (objectId === "music") entries = tracks.map(item);
  const total = entries.length;
  const slice = entries.slice(start, count > 0 ? start + count : undefined);
  return { result: didl(slice.join("")), returned: slice.length, total };
}

const soap = (action, service, body) => `<?xml version="1.0" encoding="utf-8"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:${action}Response xmlns:u="${service}">${body}</u:${action}Response></s:Body></s:Envelope>`;
const tag = (xml, name) => (xml.match(new RegExp(`<(?:\\w+:)?${name}[^>]*>([^<]*)<`)) || [])[1] ?? "";

// ---- HTTP ------------------------------------------------------------------------------------
const server = http.createServer((req, res) => {
  const chunks = [];
  req.on("data", (c) => chunks.push(c));
  req.on("end", () => {
    const body = Buffer.concat(chunks).toString();
    const soapAction = (req.headers.soapaction || "").replace(/"/g, "");
    log("HTTP", req.socket.remoteAddress, req.method, req.url, soapAction.split("#")[1] || "", req.headers.range || "", (req.headers["user-agent"] || "").slice(0, 60));
    const send = (code, type, data, extra = {}) => {
      res.writeHead(code, { "Content-Type": type, "Content-Length": Buffer.byteLength(data), Server: SERVER, ...extra });
      res.end(req.method === "HEAD" ? undefined : data);
    };
    const xml = 'text/xml; charset="utf-8"';
    if (req.url === "/desc.xml") return send(200, xml, descXml);
    if (req.url === "/cds.xml") return send(200, xml, cdsXml);
    if (req.url === "/cms.xml") return send(200, xml, cmsXml);
    if (req.method === "SUBSCRIBE") return send(200, "text/plain", "", { SID: `uuid:${crypto.randomUUID()}`, TIMEOUT: "Second-1800" });
    if (req.method === "UNSUBSCRIBE") return send(200, "text/plain", "");
    if (req.url === "/cds/control") {
      const action = soapAction.split("#")[1];
      if (action === "Browse") {
        const r = browse(tag(body, "ObjectID"), tag(body, "BrowseFlag"), Number(tag(body, "StartingIndex") || 0), Number(tag(body, "RequestedCount") || 0));
        log("  Browse", tag(body, "ObjectID"), tag(body, "BrowseFlag"), `-> ${r.returned}/${r.total}`);
        return send(200, xml, soap("Browse", CDS, `<Result>${esc(r.result)}</Result><NumberReturned>${r.returned}</NumberReturned><TotalMatches>${r.total}</TotalMatches><UpdateID>1</UpdateID>`));
      }
      if (action === "GetSearchCapabilities") return send(200, xml, soap(action, CDS, "<SearchCaps></SearchCaps>"));
      if (action === "GetSortCapabilities") return send(200, xml, soap(action, CDS, "<SortCaps></SortCaps>"));
      if (action === "GetSystemUpdateID") return send(200, xml, soap(action, CDS, "<Id>1</Id>"));
      log("  unhandled CDS action", action);
      return send(500, xml, `<?xml version="1.0"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><s:Fault><faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail><UPnPError xmlns="urn:schemas-upnp-org:control-1-0"><errorCode>401</errorCode><errorDescription>Invalid Action</errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>`);
    }
    if (req.url === "/cms/control") {
      const action = soapAction.split("#")[1];
      if (action === "GetProtocolInfo") return send(200, xml, soap(action, CMS, `<Source>${MP3_PN}</Source><Sink></Sink>`));
      if (action === "GetCurrentConnectionIDs") return send(200, xml, soap(action, CMS, "<ConnectionIDs>0</ConnectionIDs>"));
      return send(500, xml, "");
    }
    const m = req.url.match(/^\/media\/(t\d+)\.mp3$/);
    const t = m && tracks.find((x) => x.id === m[1]);
    if (t) {
      const headers = { "Content-Type": "audio/mpeg", "Accept-Ranges": "bytes", Server: SERVER,
        "transferMode.dlna.org": "Streaming", "contentFeatures.dlna.org": MP3_PN.split(":").slice(3).join(":") };
      const range = /bytes=(\d*)-(\d*)/.exec(req.headers.range || "");
      let start = 0, end = t.size - 1, code = 200;
      if (range) { start = range[1] ? Number(range[1]) : t.size - Number(range[2]); end = range[1] && range[2] ? Number(range[2]) : t.size - 1; code = 206; headers["Content-Range"] = `bytes ${start}-${end}/${t.size}`; }
      headers["Content-Length"] = end - start + 1;
      res.writeHead(code, headers);
      if (req.method === "HEAD") return res.end();
      return fs.createReadStream(t.full, { start, end }).pipe(res);
    }
    send(404, "text/plain", "not found");
  });
});

// ---- SSDP ------------------------------------------------------------------------------------
const targets = ["upnp:rootdevice", UUID, DEVICE_TYPE, CDS, CMS];
const usn = (st) => (st === UUID ? UUID : `${UUID}::${st}`);
const ssdp = dgram.createSocket({ type: "udp4", reuseAddr: true });
ssdp.on("message", (msg, rinfo) => {
  const text = msg.toString();
  if (!text.startsWith("M-SEARCH")) return;
  const st = (/^ST:\s*(.+)$/im.exec(text) || [])[1]?.trim();
  const matches = st === "ssdp:all" ? targets : targets.filter((x) => x === st);
  log("SSDP M-SEARCH", `${rinfo.address}:${rinfo.port}`, st, matches.length ? "-> reply" : "(ignored)");
  for (const target of matches) {
    const reply = `HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nDATE: ${new Date().toUTCString()}\r\nEXT:\r\nLOCATION: ${base}/desc.xml\r\nSERVER: ${SERVER}\r\nST: ${target}\r\nUSN: ${usn(target)}\r\nContent-Length: 0\r\n\r\n`;
    ssdp.send(reply, rinfo.port, rinfo.address);
  }
});
function notify(nts) {
  for (const target of targets) {
    const m = `NOTIFY * HTTP/1.1\r\nHOST: ${SSDP_ADDR}:${SSDP_PORT}\r\nCACHE-CONTROL: max-age=1800\r\nLOCATION: ${base}/desc.xml\r\nNT: ${target}\r\nNTS: ${nts}\r\nSERVER: ${SERVER}\r\nUSN: ${usn(target)}\r\n\r\n`;
    ssdp.send(m, SSDP_PORT, SSDP_ADDR);
  }
}
ssdp.bind(SSDP_PORT, () => {
  try { ssdp.addMembership(SSDP_ADDR, IP); } catch (e) { log("addMembership failed:", e.message); }
  ssdp.setMulticastInterface(IP);
  ssdp.setMulticastTTL(4);
  notify("ssdp:alive");
  setInterval(() => notify("ssdp:alive"), 30000);
});
server.listen(PORT, "0.0.0.0", () => {
  log(`psvl DLNA server "${NAME}" at ${base}/desc.xml (${UUID})`);
  for (const t of tracks) log(`  ${t.id} ${t.file} ${t.size} bytes ${fmtDur(t.dur)}`);
});
const bye = () => { notify("ssdp:byebye"); setTimeout(() => process.exit(0), 200); };
process.on("SIGINT", bye);
process.on("SIGTERM", bye);
