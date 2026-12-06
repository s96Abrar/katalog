#!/usr/bin/env python3
"""Generate frozen fixtures and expected outputs (IP-00, ADR-12).

Run from repo root: python3 tests/fixtures/generate.py
Each fixture is rendered in a browser's real export layout from one spec, and
the expected Katalog JSON is written next to it in tests/fixtures/expected/.
Implementers must not edit the outputs; change this script (plan owner only).
"""
import html
import json
import os

ROOT = os.path.dirname(os.path.abspath(__file__))
EXP = os.path.join(ROOT, "expected")
WEBKIT_EPOCH_OFFSET = 11_644_473_600


def bm(url, title, folder, sources, added=None, tags=None, keyword=None):
    d = {"url": url, "title": title}
    if added is not None:
        d["added"] = added
    if tags:
        d["tags"] = tags
    if keyword:
        d["keyword"] = keyword
    d["folder"] = folder
    d["sources"] = sources
    return d


def write(name, text):
    with open(os.path.join(ROOT, name), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def expected(name, items):
    with open(os.path.join(EXP, name), "w", encoding="utf-8", newline="\n") as f:
        json.dump(items, f, indent=2, ensure_ascii=False)
        f.write("\n")


def esc_text(s):  # Chrome/Firefox escape text with & < > " '
    return html.escape(s, quote=True).replace("&#x27;", "&#39;")


def esc_href_chrome(s):  # Chrome escapes only " in HREF
    return s.replace('"', "&quot;")


# ---------------------------------------------------------------- Chrome
# (title, url, added_unix or None, children) ; folder when url is None
CHROME_BAR = [
    ("GitHub", "https://github.com/", 1701205301, None),
    ("Dev", None, 1701205301, [
        ("The Rust Programming Language", "https://doc.rust-lang.org/book/", 1701205302, None),
        ("Rust & Cargo <Guide>", "https://doc.rust-lang.org/cargo/", 1701205303, None),
        ("Nested", None, 1701205301, [
            ("Docs.rs", "https://docs.rs/", 1701205304, None),
        ]),
    ]),
    ("Say hi", 'javascript:(()=>{alert("hi")})()', 1701205305, None),
]
CHROME_OTHER = [
    ("Example", "https://example.com/", 1701205306, None),
    ("Recipes", None, 1701205301, [
        ("Pancakes", "https://recipes.example/pancakes?x=1&y=2", 1701205307, None),
    ]),
    ("No date", "https://nodate.example/", None, None),
]


def chrome_node(item, ids):
    title, url, added, children = item
    ids[0] += 1
    date = "0" if added is None else str((added + WEBKIT_EPOCH_OFFSET) * 1_000_000)
    if url is None:
        return {"children": [chrome_node(c, ids) for c in children], "date_added": date,
                "date_last_used": "0", "date_modified": date, "guid": f"00000000-0000-4000-a000-{ids[0]:012d}",
                "id": str(ids[0]), "name": title, "type": "folder"}
    return {"date_added": date, "date_last_used": "0", "guid": f"00000000-0000-4000-a000-{ids[0]:012d}",
            "id": str(ids[0]), "name": title, "type": "url", "url": url}


def chrome_expected(items, path, src, out):
    for title, url, added, children in items:
        if url is None:
            chrome_expected(children, path + [title], src, out)
        else:
            out.append(bm(url, title, path, [src], added=added))


def chrome_html(items, depth, lines):
    pad = "    " * depth
    for title, url, added, children in items:
        a = 0 if added is None else added
        if url is None:
            lines.append(f'{pad}<DT><H3 ADD_DATE="{a}" LAST_MODIFIED="{a}">{esc_text(title)}</H3>')
            lines.append(f"{pad}<DL><p>")
            chrome_html(children, depth + 1, lines)
            lines.append(f"{pad}</DL><p>")
        else:
            lines.append(f'{pad}<DT><A HREF="{esc_href_chrome(url)}" ADD_DATE="{a}">{esc_text(title)}</A>')


def gen_chrome():
    ids = [3]
    data = {"checksum": "0123456789abcdef0123456789abcdef", "roots": {
        "bookmark_bar": {"children": [chrome_node(i, ids) for i in CHROME_BAR], "date_added": "13345678901000000",
                         "date_modified": "0", "guid": "0bc5d13f-2cba-5d74-951f-3f233fe6c908", "id": "1",
                         "name": "Bookmarks bar", "type": "folder"},
        "other": {"children": [chrome_node(i, ids) for i in CHROME_OTHER], "date_added": "13345678901000000",
                  "date_modified": "0", "guid": "82b081ec-3dd3-529c-8475-ab6c344590dd", "id": "2",
                  "name": "Other bookmarks", "type": "folder"},
        "synced": {"children": [], "date_added": "13345678901000000", "date_modified": "0",
                   "guid": "4cf2e351-0e85-532b-bb37-df045d8f8d0f", "id": "3", "name": "Mobile bookmarks",
                   "type": "folder"},
    }, "sync_metadata": "", "version": 1}
    write("chrome_Bookmarks.json", json.dumps(data, indent=3, ensure_ascii=False) + "\n")
    exp = []
    chrome_expected(CHROME_BAR, ["Toolbar"], "chrome", exp)
    chrome_expected(CHROME_OTHER, ["Other"], "chrome", exp)
    expected("chrome_Bookmarks.json", exp)

    lines = ["<!DOCTYPE NETSCAPE-Bookmark-file-1>", "<!-- This is an automatically generated file.",
             "     It will be read and overwritten.", "     DO NOT EDIT! -->",
             '<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">', "<TITLE>Bookmarks</TITLE>",
             "<H1>Bookmarks</H1>", "<DL><p>",
             '    <DT><H3 ADD_DATE="1701205301" LAST_MODIFIED="1701205301" PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3>',
             "    <DL><p>"]
    chrome_html(CHROME_BAR, 2, lines)
    lines.append("    </DL><p>")
    chrome_html(CHROME_OTHER, 1, lines)  # Chrome writes "Other bookmarks" loose at top level
    lines.append("</DL><p>")
    write("chrome_export.html", "\n".join(lines) + "\n")
    exp_html = []
    chrome_expected(CHROME_BAR, ["Toolbar"], "html", exp_html)
    chrome_expected(CHROME_OTHER, ["Other"], "html", exp_html)
    expected("chrome_export.json", exp_html)


# ---------------------------------------------------------------- Firefox
# kinds: ("b", title, uri, added, tags, keyword) ("f", title, children) ("sep",)
FF_MENU = [
    ("b", "Get Help", "https://support.mozilla.org/products/firefox", 1701205311, None, None),
    ("f", "Mozilla Firefox", [
        ("b", "About Us", "https://www.mozilla.org/about/", 1701205312, None, None),
    ]),
    ("sep",),
    ("b", "Recently Bookmarked", "place:parent=toolbar_____&sort=12&maxResults=10", 1701205313, None, None),
]
FF_TOOLBAR = [
    ("b", "Rust", "https://www.rust-lang.org/", 1701205314, "lang,rust", "rs"),
    ("f", "Reading", [
        ("b", "Blog post", "https://blog.example/post#section-2", 1701205315, None, None),
    ]),
]
FF_UNFILED = [("b", "Unfiled thing", "https://unfiled.example/", 1701205316, None, None)]
FF_MOBILE = [("b", "Phone saved", "https://mobile.example/", 1701205317, None, None)]


def ff_node(item, ids, index):
    ids[0] += 1
    if item[0] == "sep":
        return {"guid": f"sep{ids[0]:09d}", "title": "", "index": index, "dateAdded": 1701205300000000,
                "lastModified": 1701205300000000, "id": ids[0], "typeCode": 3, "type": "text/x-moz-place-separator"}
    if item[0] == "f":
        return {"guid": f"fold{ids[0]:08d}", "title": item[1], "index": index, "dateAdded": 1701205300000000,
                "lastModified": 1701205300000000, "id": ids[0], "typeCode": 2, "type": "text/x-moz-place-container",
                "children": [ff_node(c, ids, i) for i, c in enumerate(item[2])]}
    _, title, uri, added, tags, kw = item
    n = {"guid": f"book{ids[0]:08d}", "title": title, "index": index, "dateAdded": added * 1_000_000,
         "lastModified": added * 1_000_000, "id": ids[0], "typeCode": 1}
    if tags:
        n["tags"] = tags
    if kw:
        n["keyword"] = kw
    n.update({"type": "text/x-moz-place", "uri": uri})
    return n


def ff_expected(items, path, src, out):
    for it in items:
        if it[0] == "f":
            ff_expected(it[2], path + [it[1]], src, out)
        elif it[0] == "b":
            _, title, uri, added, tags, kw = it
            out.append(bm(uri, title, path, [src], added=added,
                          tags=sorted(tags.split(",")) if tags else None, keyword=kw))


def ff_html(items, depth, lines):
    pad = "    " * depth
    for it in items:
        if it[0] == "sep":
            lines.append(f"{pad}<HR>")
        elif it[0] == "f":
            lines.append(f'{pad}<DT><H3 ADD_DATE="1701205300" LAST_MODIFIED="1701205300">{esc_text(it[1])}</H3>')
            lines.append(f"{pad}<DL><p>")
            ff_html(it[2], depth + 1, lines)
            lines.append(f"{pad}</DL><p>")
        else:
            _, title, uri, added, tags, kw = it
            extra = (f' SHORTCUTURL="{kw}"' if kw else "") + (f' TAGS="{tags}"' if tags else "")
            lines.append(f'{pad}<DT><A HREF="{esc_text(uri)}" ADD_DATE="{added}" LAST_MODIFIED="{added}"{extra}>'
                         f'{esc_text(title)}</A>')


def gen_firefox():
    ids = [5]
    roots = [("menu________", "menu", "bookmarksMenuFolder", FF_MENU),
             ("toolbar_____", "toolbar", "toolbarFolder", FF_TOOLBAR),
             ("unfiled_____", "unfiled", "unfiledBookmarksFolder", FF_UNFILED),
             ("mobile______", "mobile", "mobileFolder", FF_MOBILE)]
    children = []
    for i, (guid, title, root, items) in enumerate(roots):
        children.append({"guid": guid, "title": title, "index": i, "dateAdded": 1701205300000000,
                         "lastModified": 1701205300000000, "id": i + 2, "typeCode": 2,
                         "type": "text/x-moz-place-container", "root": root,
                         "children": [ff_node(c, ids, j) for j, c in enumerate(items)]})
    data = {"guid": "root________", "title": "", "index": 0, "dateAdded": 1701205300000000,
            "lastModified": 1701205300000000, "id": 1, "typeCode": 2, "type": "text/x-moz-place-container",
            "root": "placesRoot", "children": children}
    write("firefox_backup.json", json.dumps(data, separators=(",", ":"), ensure_ascii=False))
    exp = []
    for (_, _, root, items), name in zip(roots, ["Menu", "Toolbar", "Other", "Mobile"]):
        ff_expected(items, [name], "firefox", exp)
    expected("firefox_backup.json", exp)

    lines = ["<!DOCTYPE NETSCAPE-Bookmark-file-1>", "<!-- This is an automatically generated file.",
             "     It will be read and overwritten.", "     DO NOT EDIT! -->",
             '<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">',
             '<meta http-equiv="Content-Security-Policy"',
             "      content=\"default-src 'self'; script-src 'none'; img-src data: *; object-src 'none'\"></meta>",
             "<TITLE>Bookmarks</TITLE>", "<H1>Bookmarks Menu</H1>", "", "<DL><p>"]
    ff_html(FF_MENU, 1, lines)  # Firefox writes menu contents loose at top level
    lines.append('    <DT><H3 ADD_DATE="1701205300" LAST_MODIFIED="1701205300" PERSONAL_TOOLBAR_FOLDER="true">'
                 "Bookmarks Toolbar</H3>")
    lines.append("    <DL><p>")
    ff_html(FF_TOOLBAR, 2, lines)
    lines.append("    </DL><p>")
    lines.append('    <DT><H3 ADD_DATE="1701205300" LAST_MODIFIED="1701205300" UNFILED_BOOKMARKS_FOLDER="true">'
                 "Other Bookmarks</H3>")
    lines.append("    <DL><p>")
    ff_html(FF_UNFILED, 2, lines)
    lines.append("    </DL><p>")
    lines.append("</DL>")  # mobile bookmarks are not exported by Firefox
    write("firefox_export.html", "\n".join(lines) + "\n")
    exp = []
    for (_, _, root, items), name in zip(roots[:3], ["Menu", "Toolbar", "Other"]):
        ff_expected(items, [name], "html", exp)
    expected("firefox_export.json", exp)


# ---------------------------------------------------------------- Safari
SAFARI = {
    "BookmarksBar": [("Apple", "https://www.apple.com/")],
    "BookmarksMenu": [("Swift.org", "https://www.swift.org/")],
    "_root_leaves": [("Hacker News", "https://news.ycombinator.com/")],
    "Swift": [("SwiftUI docs", "https://developer.apple.com/documentation/swiftui")],
    "com.apple.ReadingList": [("Long read", "https://longread.example/article")],
}


def plist_leaf(title, url, uuid, reading=False):
    rl = ""
    if reading:
        rl = ("\t\t\t\t<key>ReadingList</key>\n\t\t\t\t<dict>\n"
              "\t\t\t\t\t<key>DateAdded</key>\n\t\t\t\t\t<date>2023-11-28T21:01:41Z</date>\n"
              "\t\t\t\t\t<key>PreviewText</key>\n\t\t\t\t\t<string>A long article preview.</string>\n"
              "\t\t\t\t</dict>\n")
    return ("\t\t\t<dict>\n" + rl +
            "\t\t\t\t<key>URIDictionary</key>\n\t\t\t\t<dict>\n"
            f"\t\t\t\t\t<key>title</key>\n\t\t\t\t\t<string>{html.escape(title, quote=False)}</string>\n"
            "\t\t\t\t</dict>\n"
            f"\t\t\t\t<key>URLString</key>\n\t\t\t\t<string>{html.escape(url, quote=False)}</string>\n"
            "\t\t\t\t<key>WebBookmarkType</key>\n\t\t\t\t<string>WebBookmarkTypeLeaf</string>\n"
            f"\t\t\t\t<key>WebBookmarkUUID</key>\n\t\t\t\t<string>{uuid}</string>\n"
            "\t\t\t</dict>\n")


def plist_list(title, leaves_xml, uuid):
    return ("\t\t<dict>\n\t\t\t<key>Children</key>\n\t\t\t<array>\n" + leaves_xml + "\t\t\t</array>\n"
            f"\t\t\t<key>Title</key>\n\t\t\t<string>{title}</string>\n"
            "\t\t\t<key>WebBookmarkType</key>\n\t\t\t<string>WebBookmarkTypeList</string>\n"
            f"\t\t\t<key>WebBookmarkUUID</key>\n\t\t\t<string>{uuid}</string>\n\t\t</dict>\n")


def gen_safari():
    n = [0]

    def uid():
        n[0] += 1
        return f"5AFA1000-0000-4000-8000-{n[0]:012d}"

    kids = ("\t\t<dict>\n\t\t\t<key>Title</key>\n\t\t\t<string>History</string>\n"
            "\t\t\t<key>WebBookmarkIdentifier</key>\n\t\t\t<string>History</string>\n"
            "\t\t\t<key>WebBookmarkType</key>\n\t\t\t<string>WebBookmarkTypeProxy</string>\n"
            f"\t\t\t<key>WebBookmarkUUID</key>\n\t\t\t<string>{uid()}</string>\n\t\t</dict>\n")
    kids += plist_list("BookmarksBar", "".join(plist_leaf(t, u, uid()) for t, u in SAFARI["BookmarksBar"]), uid())
    kids += plist_list("BookmarksMenu", "".join(plist_leaf(t, u, uid()) for t, u in SAFARI["BookmarksMenu"]), uid())
    kids += "".join(plist_leaf(t, u, uid()) for t, u in SAFARI["_root_leaves"])
    kids += plist_list("Swift", "".join(plist_leaf(t, u, uid()) for t, u in SAFARI["Swift"]), uid())
    kids += plist_list("com.apple.ReadingList",
                       "".join(plist_leaf(t, u, uid(), reading=True) for t, u in SAFARI["com.apple.ReadingList"]),
                       uid())
    xml = ('<?xml version="1.0" encoding="UTF-8"?>\n'
           '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n'
           '<plist version="1.0">\n<dict>\n\t<key>Children</key>\n\t<array>\n' + kids + "\t</array>\n"
           "\t<key>Title</key>\n\t<string></string>\n"
           "\t<key>WebBookmarkFileVersion</key>\n\t<integer>1</integer>\n"
           "\t<key>WebBookmarkType</key>\n\t<string>WebBookmarkTypeList</string>\n"
           f"\t<key>WebBookmarkUUID</key>\n\t<string>{uid()}</string>\n</dict>\n</plist>\n")
    write("safari_Bookmarks.plist", xml)

    def exp_for(src, with_reading_date):
        out = [bm(u, t, ["Toolbar"], [src]) for t, u in SAFARI["BookmarksBar"]]
        out += [bm(u, t, ["Menu"], [src]) for t, u in SAFARI["BookmarksMenu"]]
        out += [bm(u, t, ["Other"], [src]) for t, u in SAFARI["_root_leaves"]]
        out += [bm(u, t, ["Other", "Swift"], [src]) for t, u in SAFARI["Swift"]]
        out += [bm(u, t, ["Reading List"], [src], added=1701205301 if with_reading_date else None)
                for t, u in SAFARI["com.apple.ReadingList"]]
        return out

    expected("safari_Bookmarks.json", exp_for("safari", True))

    # Safari HTML export: <HTML>, no outer <DL>, tab indent, unmarked root names.
    def a(t, u):
        return f'<DT><A HREF="{u}">{esc_text(t)}</A>'
    lines = ["<!DOCTYPE NETSCAPE-Bookmark-file-1>", "<HTML>",
             '<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">', "<TITLE>Bookmarks</TITLE>",
             "<H1>Bookmarks</H1>", "<DT><H3>Favorites</H3>", "<DL><p>"]
    lines += ["\t" + a(t, u) for t, u in SAFARI["BookmarksBar"]]
    lines += ["</DL><p>", "<DT><H3>Bookmarks Menu</H3>", "<DL><p>"]
    lines += ["\t" + a(t, u) for t, u in SAFARI["BookmarksMenu"]]
    lines += ["</DL><p>"]
    lines += [a(t, u) for t, u in SAFARI["_root_leaves"]]
    lines += ["<DT><H3 FOLDED>Swift</H3>", "<DL><p>"]
    lines += ["\t" + a(t, u) for t, u in SAFARI["Swift"]]
    lines += ["</DL><p>", '<DT><H3 id="com.apple.ReadingList">Reading List</H3>', "<DL><p>"]
    lines += ["\t" + a(t, u) for t, u in SAFARI["com.apple.ReadingList"]]
    lines += ["</DL><p>", "<DT><H3>empty</H3>", "<DL><p>", "</DL><p>", "</HTML>"]
    write("safari_export.html", "\n".join(lines) + "\n")
    expected("safari_export.json", exp_for("html", False))


# ---------------------------------------------------------------- Dedupe
# Input rows (url, title, add_date or None, tags or None). All loose -> folder ["Other"].
DEDUPE_IN = [
    ("http://example.com/page", "Ex", 1700000100, None),
    ("https://example.com/page", "Example Page", 1700000050, "a"),
    ("https://www.rust-lang.org/learn", "Learn Rust", None, None),
    ("https://rust-lang.org/learn/", "Learn", None, "rust"),
    ("https://news.site/a?utm_source=x&utm_medium=y", "News A", None, None),
    ("https://news.site/a", "News A", None, None),
    ("https://shop.test/p?id=5&color=red", "P", None, None),
    ("https://shop.test/p?color=red&id=5", "P red", None, None),
    ("https://blog.test/post?fbclid=abc", "Post", None, None),
    ("https://blog.test/post?gclid=1", "Post", None, None),
    ("https://blog.test/post", "Post!", None, None),
    ("https://docs.test/guide#", "Guide", None, None),
    ("https://docs.test/guide", "Guide", None, None),
    ("https://docs.test/x#:~:text=hello", "X", None, None),
    ("https://docs.test/x", "X", None, None),
    ("HTTPS://Example.ORG/Path", "Org", None, None),
    ("https://example.org/Path", "Org", None, None),
    ("https://www.youtube.com/watch?v=abc&si=XYZ", "Video", None, None),
    ("https://youtube.com/watch?v=abc", "Video", None, None),
    ("https://example.net:443/a", "Net", None, None),
    ("https://example.net/a", "Net", None, None),
    ("javascript:alert(1)", "BM", None, None),
    ("javascript:alert(1)", "BM", None, None),
    ("https://ex.com/a?srsltid=1&q=2", "Q", None, None),
    ("https://ex.com/a?q=2", "Q", None, None),
    # near-miss pairs: must stay separate
    ("https://github.com/o/r/blob/main/f.rs#L10", "L10", None, None),
    ("https://github.com/o/r/blob/main/f.rs#L20", "L20", None, None),
    ("https://app.test/#/inbox", "Inbox", None, None),
    ("https://app.test/#/sent", "Sent", None, None),
    ("https://shop.test/q?id=5", "Q5", None, None),
    ("https://shop.test/q?id=6", "Q6", None, None),
    ("https://example.com/Page", "Cap", None, None),
    ("https://spotify.test/x?si=1", "S1", None, None),
    ("https://spotify.test/x", "S0", None, None),
    ("https://a.example.com/", "A", None, None),
    ("https://b.example.com/", "B", None, None),
    ("https://example.com/a/b", "AB", None, None),
    ("https://example.com/a", "A2", None, None),
    ("https://example.com/?ref=hn", "Ref", None, None),
    ("https://example.com/", "Root", None, None),
    # non-portable: skipped and counted
    ("place:sort=8&maxResults=10", "Recent", None, None),
    ("chrome://settings/", "Settings", None, None),
    ("about:blank", "Blank", None, None),
]

DEDUPE_OUT = [
    bm("https://example.com/page", "Example Page", ["Other"], ["html"], added=1700000050, tags=["a"]),
    bm("https://www.rust-lang.org/learn", "Learn Rust", ["Other"], ["html"], tags=["rust"]),
    bm("https://news.site/a?utm_source=x&utm_medium=y", "News A", ["Other"], ["html"]),
    bm("https://shop.test/p?id=5&color=red", "P red", ["Other"], ["html"]),
    bm("https://blog.test/post?fbclid=abc", "Post!", ["Other"], ["html"]),
    bm("https://docs.test/guide#", "Guide", ["Other"], ["html"]),
    bm("https://docs.test/x#:~:text=hello", "X", ["Other"], ["html"]),
    bm("HTTPS://Example.ORG/Path", "Org", ["Other"], ["html"]),
    bm("https://www.youtube.com/watch?v=abc&si=XYZ", "Video", ["Other"], ["html"]),
    bm("https://example.net:443/a", "Net", ["Other"], ["html"]),
    bm("javascript:alert(1)", "BM", ["Other"], ["html"]),
    bm("https://ex.com/a?srsltid=1&q=2", "Q", ["Other"], ["html"]),
] + [bm(u, t, ["Other"], ["html"]) for u, t, _, _ in DEDUPE_IN[25:40]]


def gen_dedupe():
    lines = ["<!DOCTYPE NETSCAPE-Bookmark-file-1>",
             '<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">',
             "<TITLE>Bookmarks</TITLE>", "<H1>Bookmarks</H1>", "<DL><p>"]
    for url, title, added, tags in DEDUPE_IN:
        attrs = f' HREF="{esc_text(url)}"' + (f' ADD_DATE="{added}"' if added else "") + (
            f' TAGS="{tags}"' if tags else "")
        lines.append(f"    <DT><A{attrs}>{esc_text(title)}</A>")
    lines.append("</DL><p>")
    write("dedupe.html", "\n".join(lines) + "\n")
    expected("dedupe.json", {"bookmarks": DEDUPE_OUT, "merged": 13, "skipped": 3, "bookmarklets": 1})


if __name__ == "__main__":
    os.makedirs(EXP, exist_ok=True)
    gen_chrome()
    gen_firefox()
    gen_safari()
    gen_dedupe()
    print("ok")
