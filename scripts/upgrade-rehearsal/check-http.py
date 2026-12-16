"""Verify fresh login, persisted feedback and tenant isolation on a disposable container."""

import html.parser
import http.cookiejar
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class InertiaPage(html.parser.HTMLParser):
    def __init__(self):
        super().__init__()
        self.payload = []
        self.reading = False

    def handle_starttag(self, tag, attrs):
        attributes = dict(attrs)
        if tag == "script" and attributes.get("data-page") == "app":
            self.reading = True

    def handle_data(self, data):
        if self.reading:
            self.payload.append(data)

    def handle_endtag(self, tag):
        if tag == "script":
            self.reading = False


def request(client, url, expected, headers=None, data=None):
    req = urllib.request.Request(url, data=data, headers=headers or {})
    try:
        response = client.open(req, timeout=10)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        if response.code not in expected:
            path = urllib.parse.urlsplit(url).path
            raise SystemExit(f"{req.get_method()} {path}: expected HTTP {expected}, got {response.code}")
        return response.headers, response.read()


def verify_owner(base, own, other):
    cookies = http.cookiejar.CookieJar()
    client = urllib.request.build_opener(
        urllib.request.ProxyHandler({}),
        urllib.request.HTTPCookieProcessor(cookies),
        NoRedirect(),
    )
    login = f"{base}/login"
    request(client, login, (200,))
    csrf = next((cookie.value for cookie in cookies if cookie.name == "XSRF-TOKEN"), None)
    if not csrf:
        raise SystemExit("GET /login did not set a CSRF cookie")
    headers, _ = request(
        client,
        login,
        (302, 303),
        headers={
            "Content-Type": "application/x-www-form-urlencoded",
            "Origin": base,
            "Referer": login,
            "X-XSRF-TOKEN": urllib.parse.unquote(csrf),
        },
        data=urllib.parse.urlencode(
            {"email": f"owner-{own[0]}@example.test", "password": f"rehearsal-password-{own[0]}"}
        ).encode(),
    )
    if headers.get("Location") != "/dashboard":
        raise SystemExit("Synthetic owner was not redirected to the dashboard after login")

    slug, project_id, feedback_id = own
    own_path = f"/w/rehearsal-{slug}/projects/{project_id}/feedback/{feedback_id}"
    _, response = request(client, base + own_path, (200,))
    parser = InertiaPage()
    parser.feed(response.decode())
    if not parser.payload:
        raise SystemExit(f"Report {feedback_id} did not return an Inertia page")
    page = json.loads("".join(parser.payload))
    if (
        page.get("component") != "Feedback/Show"
        or page["props"]["feedback"]["message"] != f"Synthetic retained feedback {slug.upper()}"
    ):
        raise SystemExit(f"Report {feedback_id} no longer contains its seeded message")

    other_slug, other_project, other_feedback = other
    for workspace in (slug, other_slug):
        request(
            client,
            f"{base}/w/rehearsal-{workspace}/projects/{other_project}/feedback/{other_feedback}",
            (404,),
        )


def wait_for_app(base):
    client = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
    for attempt in range(30):
        try:
            with client.open(f"{base}/up", timeout=1) as response:
                if response.status == 200:
                    return
        except (urllib.error.URLError, TimeoutError):
            if attempt < 29:
                time.sleep(1)
    raise SystemExit("The disposable application did not become ready.")


if __name__ == "__main__":
    base = sys.argv[1]
    wait_for_app(base)
    a = ("a", 821, 831)
    b = ("b", 822, 832)
    verify_owner(base, a, b)
    verify_owner(base, b, a)
    print("Both existing owners signed in, read their retained reports, and could not read across workspaces.")
