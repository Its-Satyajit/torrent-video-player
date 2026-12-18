# VERSION: 1.0
# Author: Search Test
import threading
from novaprinter import prettyPrinter


class threads:
    name = "Thread Fixture"
    url = "https://threads.example/"
    supported_categories = {'all': 'all'}

    def search(self, what, cat='all'):
        start = threading.Event()
        workers = []

        def work():
            start.wait(2)

        for _ in range(80):
            thread = threading.Thread(target=work, daemon=True)
            thread.start()
            workers.append(thread)
        start.set()
        for thread in workers:
            thread.join(2)
        prettyPrinter({
            'link': 'magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567',
            'name': 'Thread Fixture Release',
            'size': '1 MB',
            'seeds': '3',
            'leech': '1',
            'engine_url': self.url,
            'desc_link': 'https://threads.example/p/1',
            'pub_date': 1700000000,
        })
