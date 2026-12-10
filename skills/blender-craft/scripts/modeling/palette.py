import json
from pathlib import Path

CUT_ROW = 'cut'


class Palette:
    def __init__(self, surface, glow=(), images=(), extra_surface=(), extra_glow=(), look=None):
        self.look = dict(look or {})
        self.surface = list(surface) + list(extra_surface)
        self.glow = list(glow) + list(extra_glow)
        self.images = list(images)
        rows = list(surface) + list(glow)
        extra = list(extra_surface) + list(extra_glow)
        if extra:
            self.uv_rows = [item for index, row in enumerate(rows) for item in (extra[index] if index < len(extra) else None, row, None)]
        else:
            self.uv_rows = rows
        self.rows = rows + extra + self.images
        self.cut_slot = len(self.rows)
        self.material_order = ['surface', 'glow'] + self.images

    @classmethod
    def from_json(cls, path):
        data = json.loads(Path(path).read_text(encoding='utf-8'))
        palette = data.get('palette', data)
        extra = palette.get('extra', {})
        return cls(palette['surface'], palette.get('glow', ()), palette.get('images', ()), extra.get('surface', ()), extra.get('glow', ()), data.get('look'))

    def index(self, row):
        if row not in self.rows:
            raise KeyError('row {!r} is not in the palette {}'.format(row, self.rows))
        return self.rows.index(row)

    def v(self, row):
        return 1 - (self.uv_rows.index(row) + 0.5) / len(self.uv_rows)

    def is_glow(self, row):
        return row in self.glow

    def is_image(self, row):
        return row in self.images


DEFAULT = Palette(['body', 'metal', 'soft', 'trim'], ['glow'])
