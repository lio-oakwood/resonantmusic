const NodeID3 = require('node-id3');
const fetch = require('node-fetch');
const fs = require('fs');
const path = require('path');

const MUSIC_DIR = __dirname;
const MB_API = 'https://musicbrainz.org/ws/2';
const USER_AGENT = 'MusicTagger/1.0 (leonarman01@gmail.com)';
const DELAY_MS = 1200;

const MODIFIER_PATTERN = /^(remaster(ed)?(\s+\d{4})?|\d{4}\s+remaster(ed)?|deluxe\s+edition|single\s+version|radio\s+edit|extended\s+version|live\s+at\b|live\s+from\b|live\s+\d{4}|from\s+.+soundtrack|salsa\s+version|slowed?|super\s+slowed?|choice\s+mix|original\s+mix|instrumental|demo|acoustic)$/i;

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

function stripModifiers(s) {
  s = s.replace(/\s*\(remaster(ed)?(\s+\d{4})?\)/gi, '');
  s = s.replace(/\s*\(\d{4}\s+remaster(ed)?\)/gi, '');
  s = s.replace(/\s*\(feat\..+?\)/gi, '');
  s = s.replace(/\s*\[feat\..+?\]/gi, '');
  return s.trim();
}

function parseTitleFromFilename(filename) {
  let name = path.basename(filename, '.mp3');
  name = name.replace(/_spotdown\.org(\s*\(\d+\))?/g, '');
  name = name.replace(/\s*-\s*[^-]+ \(youtube\)/gi, '');
  name = name.replace(/\s*\(youtube\)/gi, '');
  name = name.trim();

  const dashMatch = name.match(/^(.+?)\s+-\s+(.+)$/);
  if (dashMatch) {
    const left = dashMatch[1].trim();
    const right = dashMatch[2].trim();
    if (MODIFIER_PATTERN.test(right)) {
      return { artist: null, title: stripModifiers(left) };
    }
    return { artist: left, title: stripModifiers(right) };
  }

  return { artist: null, title: stripModifiers(name) };
}

async function searchMusicBrainz(title, artist) {
  const query = artist
    ? `recording:"${title}" AND artist:"${artist}"`
    : `recording:"${title}"`;

  const url = `${MB_API}/recording/?query=${encodeURIComponent(query)}&limit=1&fmt=json`;
  const res = await fetch(url, { headers: { 'User-Agent': USER_AGENT } });
  if (!res.ok) throw new Error(`MB API error: ${res.status}`);

  const data = await res.json();
  const recordings = data.recordings || [];
  if (!recordings.length) return null;

  const rec = recordings[0];
  const result = { title: rec.title || title, artist: null, album: null, year: null };

  if (rec['artist-credit'] && rec['artist-credit'].length > 0) {
    result.artist = rec['artist-credit']
      .map(ac => ac.name || (ac.artist && ac.artist.name))
      .filter(Boolean).join(', ');
  }
  if (rec.releases && rec.releases.length > 0) {
    const rel = rec.releases[0];
    result.album = rel.title || null;
    if (rel.date) result.year = rel.date.substring(0, 4);
  }
  return result;
}

async function updateTags(filePath, meta) {
  const existing = NodeID3.read(filePath) || {};
  const tags = {
    title: meta.title || existing.title || undefined,
    artist: meta.artist || existing.artist || undefined,
    album: meta.album || existing.album || undefined,
    year: meta.year || existing.year || undefined,
  };
  Object.keys(tags).forEach(k => tags[k] === undefined && delete tags[k]);
  NodeID3.update(tags, filePath);
}

async function main() {
  const files = fs.readdirSync(MUSIC_DIR).filter(f => f.endsWith('.mp3'));
  console.log(`Found ${files.length} MP3 files.\n`);

  let ok = 0, skipped = 0, failed = 0;

  for (let i = 0; i < files.length; i++) {
    const file = files[i];
    const filePath = path.join(MUSIC_DIR, file);
    const { artist: parsedArtist, title: parsedTitle } = parseTitleFromFilename(file);

    process.stdout.write(`[${i + 1}/${files.length}] ${parsedTitle} `);

    try {
      const meta = await searchMusicBrainz(parsedTitle, parsedArtist);

      if (!meta) {
        // Retry without artist if we had a guess
        const retry = parsedArtist ? await searchMusicBrainz(parsedTitle, null) : null;
        if (!retry) {
          console.log(`-> not found`);
          skipped++;
        } else {
          await updateTags(filePath, retry);
          console.log(`-> OK | Artist: ${retry.artist || '?'} | Album: ${retry.album || '?'} | Year: ${retry.year || '?'}`);
          ok++;
          await sleep(DELAY_MS);
        }
      } else {
        await updateTags(filePath, meta);
        console.log(`-> OK | Artist: ${meta.artist || '?'} | Album: ${meta.album || '?'} | Year: ${meta.year || '?'}`);
        ok++;
      }
    } catch (err) {
      console.log(`-> ERROR: ${err.message}`);
      failed++;
    }

    await sleep(DELAY_MS);
  }

  console.log(`\nDone. Updated: ${ok} | Not found: ${skipped} | Errors: ${failed}`);
}

main();
