"""Validate emitted SEO files against actually rendered, indexable HTML pages."""

import re
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import urlparse
from xml.etree import ElementTree as ET

DIST = Path(__file__).resolve().parents[1] / "dist"
ORIGIN = "https://feedback.profiletailors.com"
SITEMAP = {"s": "http://www.sitemaps.org/schemas/sitemap/0.9"}
XHTML = "{http://www.w3.org/1999/xhtml}link"


class PageMetadata(HTMLParser):
    def __init__(self):
        super().__init__()
        self.canonical = None
        self.noindex = False
        self.alternates = {}

    def handle_starttag(self, tag, attrs):
        values = dict(attrs)
        if tag == "link" and values.get("rel") == "canonical":
            self.canonical = values.get("href")
        if tag == "meta" and values.get("name") == "robots":
            self.noindex |= "noindex" in values.get("content", "").lower()
        if tag == "link" and values.get("rel") == "alternate" and "hreflang" in values:
            self.alternates[values["hreflang"]] = values["href"]


def main():
    metadata = {}
    for path in DIST.rglob("*.html"):
        page = PageMetadata()
        page.feed(path.read_text(encoding="utf-8"))
        if page.canonical and not page.noindex:
            assert page.canonical.startswith(f"{ORIGIN}/"), page.canonical
            metadata[page.canonical] = page

    index = DIST / "sitemap-index.xml"
    assert (DIST / "sitemap.xml").read_bytes() == index.read_bytes(), "Legacy sitemap alias drift"
    root = ET.parse(index).getroot()
    assert root.tag.endswith("}sitemapindex"), root.tag
    entries = {}
    for child in root.findall("s:sitemap/s:loc", SITEMAP):
        url = urlparse(child.text)
        assert child.text.startswith(f"{ORIGIN}/sitemap-"), child.text
        sitemap = ET.parse(DIST / url.path.lstrip("/")).getroot()
        assert sitemap.tag.endswith("}urlset"), sitemap.tag
        for entry in sitemap.findall("s:url", SITEMAP):
            loc = entry.findtext("s:loc", namespaces=SITEMAP)
            assert loc not in entries, f"Duplicate URL: {loc}"
            entries[loc] = entry
    assert entries.keys() == metadata.keys(), (
        f"Missing indexable pages: {metadata.keys() - entries.keys()}; "
        f"Unexpected pages: {entries.keys() - metadata.keys()}"
    )
    for loc, entry in entries.items():
        expected = {lang: target for lang, target in metadata[loc].alternates.items()
                    if lang != "x-default" and target in metadata}
        actual = {link.attrib["hreflang"]: link.attrib["href"] for link in entry.findall(XHTML)}
        assert actual == expected, f"hreflang mismatch: {loc} {actual} != {expected}"
    robots = (DIST / "robots.txt").read_text(encoding="utf-8")
    assert f"Sitemap: {ORIGIN}/sitemap-index.xml" in robots
    llms = (DIST / "llms.txt").read_text(encoding="utf-8")
    assert llms.startswith("# ") and "<html" not in llms.lower()
    links = re.findall(r"\]\((https://[^)]+)\)", llms)
    assert links and set(links) <= entries.keys(), f"Invalid llms.txt links: {links}"
    print(f"Verified {len(entries)} sitemap URLs, {len(links)} llms.txt links, robots and legacy alias.")


if __name__ == "__main__":
    main()
