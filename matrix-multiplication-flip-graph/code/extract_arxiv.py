#!/usr/bin/env python3
"""Reduce an arXiv API Atom response to compact JSON (id, version, date, title, authors, abstract).
Usage: extract_arxiv.py <arxiv-api.xml> <output.json>
"""
import json
import sys
import xml.etree.ElementTree as ET

NS = {'a': 'http://www.w3.org/2005/Atom'}
root = ET.parse(sys.argv[1]).getroot()
records = []
for e in root.findall('a:entry', NS):
    ident = e.find('a:id', NS).text.rsplit('/', 1)[-1]
    base, _, ver = ident.partition('v')
    records.append({
        'id': base, 'version': 'v' + ver,
        'published': e.find('a:published', NS).text[:10],
        'updated': e.find('a:updated', NS).text[:10],
        'title': ' '.join(e.find('a:title', NS).text.split()),
        'authors': [a.find('a:name', NS).text for a in e.findall('a:author', NS)],
        'abstract': ' '.join(e.find('a:summary', NS).text.split()),
    })
records.sort(key=lambda r: r['id'])
json.dump(records, open(sys.argv[2], 'w'), indent=1, ensure_ascii=False)
print(len(records), 'records')
