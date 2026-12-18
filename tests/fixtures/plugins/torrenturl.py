# VERSION: 1.1
# Author: Test Suite
from novaprinter import prettyPrinter


class torrenturl:
    name = "Torrent URL Engine"
    url = "https://turl.example/"
    supported_categories = {'all': 'all'}

    def search(self, what, cat='all'):
        # A direct .torrent download link (no magnet) that must go through
        # nova2dl.py -> helpers.download_file().
        prettyPrinter({
            'link': 'http://127.0.0.1:9/never-used-inside-plugin.torrent',
            'name': 'Direct Torrent Link',
            'size': '2 MB',
            'seeds': 9,
            'leech': 2,
            'engine_url': self.url,
            'desc_link': '',
            'pub_date': -1,
        })
