# VERSION: 1.0
# Author: Test Suite
from novaprinter import prettyPrinter


class boom:
    name = "Broken Engine"
    url = "https://boom.example/"
    supported_categories = {'all': 'all'}

    def search(self, what, cat='all'):
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee&dn=before-boom',
            'name': 'Emitted Before Failure',
            'size': -1,
            'seeds': 1,
            'leech': 0,
            'engine_url': self.url,
        })
        raise RuntimeError("engine exploded on purpose")
