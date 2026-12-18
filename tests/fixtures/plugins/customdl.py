# VERSION: 1.0
# Author: Test Suite
import os
import tempfile
from novaprinter import prettyPrinter


class customdl:
    name = "Custom Download Engine"
    url = "https://customdl.example/"
    supported_categories = {'all': 'all'}

    def search(self, what, cat='all'):
        prettyPrinter({
            'link': 'https://customdl.example/torrent/42',
            'name': 'Custom Handler Result',
            'size': -1,
            'seeds': -1,
            'leech': -1,
            'engine_url': self.url,
        })

    def download_torrent(self, url):
        # Custom handler: no network, writes a bencoded torrent with a marker
        # name and prints "<path> <url>" like helpers.download_file().
        payload = b'd4:infod4:name13:custommarker!6:lengthi1eee'
        handle, path = tempfile.mkstemp()
        with os.fdopen(handle, 'wb') as file:
            file.write(payload)
        print(f'{path} {url}')
