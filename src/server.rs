//! The listener's own music sources: Navidrome or another Subsonic server, a WebDAV folder
//! (Nextcloud and the like), and folders on this PC or a network share. They're listed in
//! the order given, and any can be switched off. A song's id is
//! `local:srv-<source>.<what the source calls it>`, and it plays as the source stores it,
//! so a FLAC stays lossless.
//!
//! `sources.json` holds everything but the passwords, which are in the system's credential
//! store. Subsonic requests carry a token (MD5 of password and a fresh salt), WebDAV ones
//! the sign-in, only ever to the address the source names. Errors are logged without URLs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

use serde::{Deserialize, Serialize};

use crate::model::{Link, Track};
use crate::stream::Shared;

const PREFIX: &str = "local:srv-";
const PAGE: usize = 500;
const MOST: usize = 20_000;
/// How many WebDAV folders one listing opens, and how deep.
const FOLDERS: usize = 2000;
const DEPTH: usize = 8;
/// The largest song taken into memory.
const BIGGEST: usize = 600 << 20;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Subsonic,
    WebDav,
    /// A folder on this PC, or a network share (`\\computer\share`).
    Folder,
}

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct Source {
    pub id: String,
    pub kind: Kind,
    /// The server's address, or the folder's path.
    pub url: String,
    #[serde(default)]
    pub user: String,
    pub on: bool,
}

/// What a source's last test or listing said.
#[derive(Clone, Default)]
pub struct Status {
    pub busy: bool,
    /// Songs found, or why it failed.
    pub said: Option<Result<usize, String>>,
    pub songs: Arc<Vec<Track>>,
}

#[derive(Clone, Default)]
pub struct View {
    pub sources: Vec<(Source, Status)>,
    /// The editor's Test.
    pub test: Status,
}

#[derive(Default)]
struct State {
    dir: PathBuf,
    sources: Vec<Source>,
    status: HashMap<String, Status>,
    test: Status,
    /// Each listed song's label for the player ("Lossless · FLAC").
    labels: HashMap<String, String>,
    /// Bumped by every change, so an answer to an older question is dropped.
    generation: u64,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);

fn lock() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn secret(id: &str) -> String {
    format!("source {id}")
}

pub fn init(data_dir: &Path) {
    let sources: Vec<Source> = std::fs::read(data_dir.join("sources.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut st = lock();
    st.dir = data_dir.to_owned();
    st.sources = sources;
}

pub fn view() -> View {
    let st = lock();
    View {
        sources: st.sources.iter().map(|s| (s.clone(), st.status.get(&s.id).cloned().unwrap_or_default())).collect(),
        test: st.test.clone(),
    }
}

pub fn password(id: &str) -> String {
    let dir = lock().dir.clone();
    crate::vault::get(&secret(id), &dir).and_then(|p| String::from_utf8(p).ok()).unwrap_or_default()
}

pub fn is_server(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// The address as typed, made into the base the API paths go on.
pub fn base(url: &str) -> anyhow::Result<url::Url> {
    let typed = url.trim().trim_end_matches('/');
    let typed = if typed.contains("://") { typed.to_owned() } else { format!("https://{typed}") };
    let url = url::Url::parse(&format!("{typed}/")).map_err(|_| anyhow::anyhow!("that isn't a web address"))?;
    anyhow::ensure!(matches!(url.scheme(), "http" | "https") && url.host_str().is_some(), "the address must start with http:// or https://");
    anyhow::ensure!(url.username().is_empty() && url.password().is_none(), "put the user name and password in their own boxes");
    Ok(url)
}

fn check(source: &Source) -> anyhow::Result<()> {
    match source.kind {
        Kind::Folder => anyhow::ensure!(Path::new(source.url.trim()).is_absolute(), "give the whole path, such as D:\\Music or \\\\computer\\share"),
        _ => drop(base(&source.url)?),
    }
    Ok(())
}

fn write(st: &State) -> anyhow::Result<()> {
    std::fs::write(st.dir.join("sources.json"), serde_json::to_vec_pretty(&st.sources)?)?;
    Ok(())
}

/// Add the source, or replace the one with its id.
pub fn save(mut source: Source, password: &str) -> anyhow::Result<()> {
    check(&source)?;
    if source.id.is_empty() {
        source.id = uuid::Uuid::new_v4().simple().to_string()[..8].to_owned();
    }
    let mut st = lock();
    if source.kind != Kind::Folder {
        crate::vault::set(&secret(&source.id), &st.dir, password.as_bytes())?;
    }
    st.status.remove(&source.id);
    st.generation += 1;
    match st.sources.iter_mut().find(|s| s.id == source.id) {
        Some(old) => *old = source,
        None => st.sources.push(source),
    }
    // Any listing under way is dropped by the new generation: let it be asked again.
    st.status.values_mut().for_each(|s| s.busy = false);
    write(&st)
}

/// Change the list and keep it.
fn change(edit: impl FnOnce(&mut Vec<Source>)) {
    let mut st = lock();
    edit(&mut st.sources);
    if let Err(e) = write(&st) {
        log::warn!("sources: couldn't save: {e}");
    }
}

pub fn set_on(id: &str, on: bool) {
    change(|list| list.iter_mut().filter(|s| s.id == id).for_each(|s| s.on = on));
}

/// Move a source one place up (`-1`) or down (`1`).
pub fn shift(id: &str, by: isize) {
    change(|list| {
        if let Some(i) = list.iter().position(|s| s.id == id)
            && let Some(j) = i.checked_add_signed(by).filter(|j| *j < list.len())
        {
            list.swap(i, j);
        }
    });
}

/// Forget a source and its password.
pub fn remove(id: &str) {
    let dir = lock().dir.clone();
    crate::vault::delete(&secret(id), &dir);
    lock().status.remove(id);
    change(|list| list.retain(|s| s.id != id));
}

pub fn clear_test() {
    lock().test = Status::default();
}

/// List a source's songs in the background.
pub fn refresh(backend: &crate::backend::Backend, ctx: &egui::Context, id: &str) {
    let (source, generation) = {
        let mut st = lock();
        let Some(source) = st.sources.iter().find(|s| s.id == id).cloned() else { return };
        let status = st.status.entry(source.id.clone()).or_default();
        if status.busy {
            return;
        }
        status.busy = true;
        status.said = None;
        (source, st.generation)
    };
    let password = password(&source.id);
    let ctx = ctx.clone();
    backend.spawn(async move {
        let result = list(&source, &password).await;
        let mut st = lock();
        if st.generation == generation {
            let mut status = Status::default();
            match result {
                Ok(songs) => {
                    status.said = Some(Ok(songs.len()));
                    let mut tracks = Vec::with_capacity(songs.len());
                    for (track, label) in songs {
                        st.labels.insert(track.id.clone(), label);
                        tracks.push(track);
                    }
                    status.songs = Arc::new(tracks);
                }
                Err(e) => {
                    log::warn!("source {}: {e:#}", source.id);
                    status.said = Some(Err(format!("{e:#}")));
                }
            }
            st.status.insert(source.id.clone(), status);
        }
        ctx.request_repaint();
    });
}

/// The editor's Test: list what's typed, saving nothing.
pub fn test(backend: &crate::backend::Backend, ctx: &egui::Context, source: Source, password: String) {
    {
        let mut st = lock();
        if st.test.busy {
            return;
        }
        st.test = Status { busy: true, ..Status::default() };
    }
    let ctx = ctx.clone();
    backend.spawn(async move {
        let result = match check(&source) {
            Ok(()) => list(&source, &password).await.map(|s| s.len()),
            Err(e) => Err(e),
        };
        lock().test = Status { said: Some(result.map_err(|e| format!("{e:#}"))), ..Status::default() };
        ctx.request_repaint();
    });
}

async fn list(source: &Source, password: &str) -> anyhow::Result<Vec<(Track, String)>> {
    match source.kind {
        Kind::Subsonic => subsonic_list(source, password).await,
        Kind::WebDav => dav_list(source, password).await,
        Kind::Folder => {
            let dir = PathBuf::from(source.url.trim());
            let id = source.id.clone();
            tokio::task::spawn_blocking(move || folder_list(&id, &dir)).await?
        }
    }
}

fn folder_list(source: &str, dir: &Path) -> anyhow::Result<Vec<(Track, String)>> {
    std::fs::read_dir(dir).map_err(|e| anyhow::anyhow!("can't open that folder: {e}"))?;
    Ok(crate::addons::scan(dir)
        .into_iter()
        .filter_map(|(mut track, path, _)| {
            let label = crate::quality::of(&track.id).unwrap_or_default();
            let rest = path.strip_prefix(dir).ok()?.to_str()?;
            track.id = format!("{PREFIX}{source}.{rest}");
            Some((track, label))
        })
        .collect())
}

// ---- Subsonic ----

fn endpoint(source: &Source, password: &str, method: &str, extra: &[(&str, &str)]) -> anyhow::Result<url::Url> {
    use md5::{Digest, Md5};
    let salt = uuid::Uuid::new_v4().simple().to_string();
    let token: String = Md5::digest(format!("{password}{salt}").as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let mut url = base(&source.url)?.join(&format!("rest/{method}.view"))?;
    url.query_pairs_mut()
        .append_pair("u", &source.user)
        .append_pair("t", &token)
        .append_pair("s", &salt)
        .append_pair("v", "1.16.1")
        .append_pair("c", "wormhole")
        .append_pair("f", "json")
        .extend_pairs(extra);
    Ok(url)
}

#[derive(Deserialize)]
struct Reply {
    #[serde(rename = "subsonic-response")]
    response: Response,
}

#[derive(Deserialize)]
struct Response {
    status: String,
    error: Option<Fault>,
    #[serde(rename = "searchResult3")]
    found: Option<Found>,
}

#[derive(Deserialize)]
struct Fault {
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
struct Found {
    #[serde(default)]
    song: Vec<Song>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Song {
    id: String,
    #[serde(default)]
    title: String,
    artist: Option<String>,
    album: Option<String>,
    duration: Option<u32>,
    track: Option<u16>,
    suffix: Option<String>,
    bit_rate: Option<u32>,
    sampling_rate: Option<u32>,
    bit_depth: Option<u32>,
}

fn read_reply(body: &[u8]) -> anyhow::Result<Response> {
    let reply: Reply = serde_json::from_slice(body).map_err(|_| anyhow::anyhow!("that address didn't answer like a Subsonic server"))?;
    let r = reply.response;
    if r.status != "ok" {
        anyhow::bail!("the server said: {}", r.error.map_or_else(|| "no".to_owned(), |e| e.message));
    }
    Ok(r)
}

/// The codec an extension means, for those that say; `None` for one the player can't decode.
/// An .m4a may hold AAC or Apple Lossless, so it says nothing (`Some(None)`).
fn codec_of(suffix: &str) -> Option<Option<&'static str>> {
    Some(match suffix.to_ascii_lowercase().as_str() {
        "flac" => Some("flac"),
        "wav" => Some("wav"),
        "mp3" => Some("mp3"),
        "ogg" | "oga" => Some("vorbis"),
        "m4a" | "mp4" => None,
        _ => return None,
    })
}

fn plain_label(suffix: &str) -> String {
    let name = suffix.to_ascii_uppercase();
    if matches!(name.as_str(), "FLAC" | "WAV") { format!("Lossless \u{b7} {name}") } else { name }
}

/// A server's song as the app lists it, with what the player's label says.
fn song(source: &str, s: Song) -> Option<(Track, String)> {
    let suffix = s.suffix.unwrap_or_default();
    let label = match (codec_of(&suffix)?, s.sampling_rate, s.bit_rate) {
        (Some(c), Some(rate), _) => crate::addons::label_of(c, rate, s.bit_depth),
        (Some("flac" | "wav"), None, _) => plain_label(&suffix),
        (_, _, Some(k)) => format!("{} {k} kbps", suffix.to_ascii_uppercase()),
        _ => plain_label(&suffix),
    };
    let track = Track {
        id: format!("{PREFIX}{source}.{}", s.id),
        title: s.title,
        artists: s.artist.map(|name| vec![Link { name, id: None }]).unwrap_or_default(),
        album: s.album.map(|name| Link { name, id: None }),
        duration: s.duration,
        track_nr: s.track,
        ..Track::default()
    };
    Some((track, label))
}

/// Every song the server has, an empty search page by page.
async fn subsonic_list(source: &Source, password: &str) -> anyhow::Result<Vec<(Track, String)>> {
    let mut songs = Vec::new();
    let mut offset = 0;
    while offset < MOST {
        let at = offset.to_string();
        let count = PAGE.to_string();
        let extra = [("query", ""), ("songCount", count.as_str()), ("songOffset", at.as_str()), ("artistCount", "0"), ("albumCount", "0")];
        let url = endpoint(source, password, "search3", &extra)?;
        let sent = crate::proxy::http().get(url).timeout(std::time::Duration::from_secs(30)).send().await.and_then(reqwest::Response::error_for_status);
        let body = sent.map_err(reqwest::Error::without_url)?.bytes().await.map_err(reqwest::Error::without_url)?;
        let page = read_reply(&body)?.found.map(|f| f.song).unwrap_or_default();
        let got = page.len();
        songs.extend(page.into_iter().filter_map(|s| song(&source.id, s)));
        if got < PAGE {
            break;
        }
        offset += got;
    }
    Ok(songs)
}

// ---- WebDAV ----

fn unescape(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%').then(|| path.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        match hex {
            Some(b) => {
                out.push(b);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The entries of a folder listing: each one's address and whether it's a folder. Only
/// those under `root` count, so a listing can't send the sign-in anywhere else.
fn dav_entries(xml: &str, root: &url::Url, here: &url::Url) -> anyhow::Result<Vec<(url::Url, bool)>> {
    let doc = roxmltree::Document::parse(xml).map_err(|_| anyhow::anyhow!("that address didn't answer like a WebDAV folder"))?;
    anyhow::ensure!(doc.root_element().tag_name().name() == "multistatus", "that address didn't answer like a WebDAV folder");
    let mut out = Vec::new();
    for response in doc.root_element().children().filter(|n| n.tag_name().name() == "response") {
        let Some(href) = response.children().find(|n| n.tag_name().name() == "href").and_then(|n| n.text()) else { continue };
        let Ok(url) = here.join(href.trim()) else { continue };
        let folder = response.descendants().any(|n| n.tag_name().name() == "collection");
        let inside = url.origin() == root.origin() && url.path().starts_with(root.path());
        if inside && url.path().trim_end_matches('/') != here.path().trim_end_matches('/') {
            out.push((url, folder));
        }
    }
    Ok(out)
}

fn dav_request(url: url::Url, method: reqwest::Method, source: &Source, password: &str) -> reqwest::RequestBuilder {
    let request = crate::proxy::http().request(method, url);
    if source.user.is_empty() { request } else { request.basic_auth(&source.user, Some(password)) }
}

/// A file's song, from its path under the source: `Artist/Album/01 Title.flac`.
fn dav_song(source: &str, rest: &str) -> Option<(Track, String)> {
    let plain = unescape(rest);
    let mut parts: Vec<&str> = plain.split('/').collect();
    let name = parts.pop()?;
    let (stem, suffix) = name.rsplit_once('.')?;
    codec_of(suffix)?;
    let link = |name: &str| Link { name: name.to_owned(), id: None };
    let album = parts.pop().map(link);
    let artists = parts.pop().map(|a| vec![link(a)]).unwrap_or_default();
    let track = Track { id: format!("{PREFIX}{source}.{rest}"), title: stem.to_owned(), artists, album, ..Track::default() };
    Some((track, plain_label(suffix)))
}

async fn dav_list(source: &Source, password: &str) -> anyhow::Result<Vec<(Track, String)>> {
    let root = base(&source.url)?;
    let propfind = reqwest::Method::from_bytes(b"PROPFIND")?;
    let mut waiting = vec![(root.clone(), 0)];
    let mut opened = 0;
    let mut songs = Vec::new();
    while let Some((here, depth)) = waiting.pop() {
        if opened >= FOLDERS || songs.len() >= MOST {
            break;
        }
        opened += 1;
        let request = dav_request(here.clone(), propfind.clone(), source, password).header("Depth", "1").timeout(std::time::Duration::from_secs(30));
        let sent = request.send().await.and_then(reqwest::Response::error_for_status);
        let xml = sent.map_err(reqwest::Error::without_url)?.text().await.map_err(reqwest::Error::without_url)?;
        for (url, folder) in dav_entries(&xml, &root, &here)? {
            if folder {
                if depth < DEPTH {
                    waiting.push((url, depth + 1));
                }
            } else if let Some(found) = url.path().strip_prefix(root.path()).and_then(|rest| dav_song(&source.id, rest)) {
                songs.push(found);
            }
        }
    }
    songs.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    Ok(songs)
}

// ---- Playing ----

/// A source song's audio, whole, ready to play.
pub async fn open(id: &str) -> anyhow::Result<Arc<Shared>> {
    let (source_id, song) = id.strip_prefix(PREFIX).and_then(|r| r.split_once('.')).ok_or_else(|| anyhow::anyhow!("not a source's song"))?;
    let (source, ms, label) = {
        let st = lock();
        let source = st.sources.iter().find(|s| s.id == source_id && s.on).cloned();
        let ms = st.status.get(source_id).and_then(|s| s.songs.iter().find(|t| t.id == id)).and_then(|t| t.duration).map_or(0, |s| u64::from(s) * 1000);
        (source, ms, st.labels.get(id).cloned())
    };
    let source = source.ok_or_else(|| anyhow::anyhow!("its source was removed or is switched off"))?;
    if let Some(label) = label {
        crate::quality::note(id, label);
    }
    if source.kind == Kind::Folder {
        anyhow::ensure!(!Path::new(song).components().any(|c| !matches!(c, std::path::Component::Normal(_))), "not a file of that folder");
        let path = Path::new(source.url.trim()).join(song);
        let data = tokio::task::spawn_blocking(move || {
            anyhow::ensure!(std::fs::metadata(&path)?.len() <= BIGGEST as u64, "the song is too large");
            anyhow::Ok(std::fs::read(&path)?)
        })
        .await??;
        return Ok(Shared::from_bytes_with(data, ms, None, true));
    }
    let password = password(&source.id);
    let request = if source.kind == Kind::Subsonic {
        crate::proxy::http().get(endpoint(&source, &password, "stream", &[("id", song), ("format", "raw")])?)
    } else {
        let root = base(&source.url)?;
        let url = root.join(&format!("./{song}"))?;
        anyhow::ensure!(url.origin() == root.origin() && url.path().starts_with(root.path()), "not a file of that folder");
        dav_request(url, reqwest::Method::GET, &source, &password)
    };
    let mut reply = request.send().await.and_then(reqwest::Response::error_for_status).map_err(reqwest::Error::without_url)?;
    let mut data = Vec::new();
    while let Some(chunk) = reply.chunk().await.map_err(reqwest::Error::without_url)? {
        anyhow::ensure!(data.len() + chunk.len() <= BIGGEST, "the song is too large");
        data.extend_from_slice(&chunk);
    }
    // A Subsonic refusal comes as a JSON reply, not as audio.
    if data.starts_with(b"{") {
        read_reply(&data)?;
    }
    Ok(Shared::from_bytes_with(data, ms, None, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn serve(body: &'static str) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        });
        format!("http://{addr}")
    }

    fn run<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f)
    }

    #[test]
    fn the_address_is_made_into_a_base() {
        assert_eq!(base("music.example.org/navidrome/").unwrap().as_str(), "https://music.example.org/navidrome/");
        assert_eq!(base("http://192.168.1.5:4533").unwrap().as_str(), "http://192.168.1.5:4533/");
        assert!(base("ftp://x").is_err() && base("https://me:pw@x").is_err() && base("").is_err());
        assert!(check(&Source { kind: Kind::Folder, url: "Music".into(), ..Source::default() }).is_err());
    }

    #[test]
    fn requests_carry_a_token_not_the_password() {
        let source = Source { url: "https://x.test".into(), user: "me".into(), ..Source::default() };
        let url = endpoint(&source, "hunter2", "ping", &[]).unwrap();
        assert_eq!(url.path(), "/rest/ping.view");
        assert!(!url.as_str().contains("hunter2"));
        assert!(url.query_pairs().any(|(k, v)| k == "t" && v.len() == 32));
    }

    #[test]
    fn songs_are_listed_from_a_subsonic_server() {
        let url = serve(r#"{"subsonic-response":{"status":"ok","searchResult3":{"song":[{"id":"1","title":"A","suffix":"flac","samplingRate":44100,"bitDepth":16},{"id":"2","title":"C","suffix":"wma"}]}}}"#);
        let source = Source { id: "ab".into(), url, ..Source::default() };
        let songs = run(subsonic_list(&source, "pw")).unwrap();
        assert_eq!(songs.len(), 1);
        assert_eq!((songs[0].0.id.as_str(), songs[0].0.title.as_str()), ("local:srv-ab.1", "A"));
        assert!(read_reply(br#"{"subsonic-response":{"status":"failed","error":{"code":40,"message":"Wrong username or password"}}}"#).is_err());
    }

    #[test]
    fn a_webdav_folder_is_listed_and_stays_inside_itself() {
        let url = serve(
            r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:"><d:response><d:href>/</d:href></d:response><d:response><d:href>/Some%20Artist/Album/01%20Song.flac</d:href></d:response><d:response><d:href>http://elsewhere.test/x.flac</d:href></d:response><d:response><d:href>/notes.txt</d:href></d:response></d:multistatus>"#,
        );
        let source = Source { id: "cd".into(), kind: Kind::WebDav, url, ..Source::default() };
        let songs = run(dav_list(&source, "")).unwrap();
        assert_eq!(songs.len(), 1);
        let t = &songs[0].0;
        assert_eq!((t.title.as_str(), t.artist_line().as_str()), ("01 Song", "Some Artist"));
        assert_eq!(t.id, "local:srv-cd.Some%20Artist/Album/01%20Song.flac");
    }
}
