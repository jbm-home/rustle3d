// The images placed on a piece (spec 66): their lines and settings in the
// piece's Fabric tab, and their frame on the board.

part of 'shell.dart';

/// Where an image lies on the board (mm): `detail.list`'s entry, with its
/// height worked out from its proportions.
class _ImageBox {
  _ImageBox(this.map, double aspect)
    : id = map['id'] as String,
      at = Offset(
        (map['at'][0] as num).toDouble(),
        (map['at'][1] as num).toDouble(),
      ),
      angle = (map['angle_deg'] as num).toDouble(),
      size = Size(
        (map['width_mm'] as num).toDouble(),
        (map['height_mm'] as num?)?.toDouble() ??
            (map['width_mm'] as num) * aspect,
      );

  final Map<String, dynamic> map;
  final String id;

  /// Its middle.
  final Offset at;

  /// Counter-clockwise (degrees); the board's y goes up.
  final double angle;
  final Size size;

  Offset _turned(Offset v, double degrees) =>
      Offset.fromDirection(v.direction + degrees * pi / 180, v.distance);

  /// Counter-clockwise from the bottom left one.
  List<Offset> get corners => [
    for (final (x, y) in const [
      (-0.5, -0.5),
      (0.5, -0.5),
      (0.5, 0.5),
      (-0.5, 0.5),
    ])
      at + _turned(Offset(x * size.width, y * size.height), angle),
  ];

  /// The middle of its top side, and the turning handle above it.
  (Offset, Offset) turnHandle(double mmPerPx) => (
    at + _turned(Offset(0, size.height / 2), angle),
    at + _turned(Offset(0, size.height / 2 + 28 * mmPerPx), angle),
  );

  bool contains(Offset mm) {
    final d = _turned(mm - at, -angle);
    return d.dx.abs() <= size.width / 2 && d.dy.abs() <= size.height / 2;
  }

  /// `image.set` making it `width` wide, its proportions kept.
  Map<String, Object?> resized(double width, {Offset? at}) => {
    'type': 'image.set',
    'image': id,
    'width_mm': width,
    if (map['height_mm'] != null) 'height_mm': size.height * width / size.width,
    if (at != null) 'at': [at.dx, at.dy],
  };
}

/// What a press on the picked image's frame does.
enum _ImageGrip { move, turn, corner }

/// An image dragged on the board from where it was (`box`), the pointer
/// pressed at `grab`; `corner`: which one, to resize it from the opposite
/// one.
class _ImageDrag {
  _ImageDrag(
    this.box,
    this.grip,
    this.grab, {
    required this.slack,
    this.corner = 0,
  });

  final _ImageBox box;
  final _ImageGrip grip;
  final Offset grab;
  final int corner;

  /// Moved for good, further than `slack` (mm): a click's jitter moves
  /// nothing.
  final double slack;
  bool moved = false;

  /// The command to follow the pointer at `mm`; `steps`: turns by 15°.
  Map<String, Object?> to(Offset mm, {required bool steps}) {
    switch (grip) {
      case _ImageGrip.move:
        final at = box.at + (mm - grab);
        return {
          'type': 'image.set',
          'image': box.id,
          'at': [at.dx, at.dy],
        };
      case _ImageGrip.turn:
        final swept =
            ((mm - box.at).direction - (grab - box.at).direction) * 180 / pi;
        final step = steps ? 15.0 : 1.0;
        return {
          'type': 'image.set',
          'image': box.id,
          'angle_deg': ((box.angle + swept) / step).round() * step,
        };
      case _ImageGrip.corner:
        final corners = box.corners;
        final still = corners[(corner + 2) % 4];
        final from = corners[corner] - still;
        final now = from + (mm - grab);
        final k = max(
          (now.dx * from.dx + now.dy * from.dy) / from.distanceSquared,
          _imageMin / min(box.size.width, box.size.height),
        );
        return box.resized(
          box.size.width * k,
          at: still + (box.at - still) * k,
        );
    }
  }
}

/// The smallest an image is dragged to (mm).
const _imageMin = 5.0;

/// A piece's images: a line each, the settings of the one picked under its
/// line, and a button to add one.
class _PieceImages extends StatelessWidget {
  const _PieceImages({
    required this.engine,
    required this.panel,
    required this.images,
    required this.picked,
    required this.onPick,
    required this.run,
    required this.query,
  });

  final Engine engine;

  /// As `panel.get` returns it.
  final Map<String, dynamic> panel;

  /// From the bottom one to the top one.
  final List<_ImageBox> images;
  final String? picked;
  final ValueChanged<String?> onPick;
  final ValueChanged<Map<String, Object?>> run;

  /// Runs a step and gives its result (null on error).
  final dynamic Function(Map<String, Object?>) query;

  Rect get _bounds {
    final box = panel['bbox'] as Map<String, dynamic>;
    Offset at(dynamic v) =>
        Offset((v[0] as num).toDouble(), (v[1] as num).toDouble());
    return Rect.fromPoints(at(box['min']), at(box['max']));
  }

  Future<void> _add(BuildContext context) async {
    final l = context.l;
    final messenger = ScaffoldMessenger.of(context);
    final file = await openFile(
      acceptedTypeGroups: [
        XTypeGroup(
          label: l.printImages,
          extensions: const ['png', 'jpg', 'jpeg'],
        ),
      ],
    );
    if (file == null || !context.mounted) return;
    try {
      final path = await engine.adoptTexture(path: file.path);
      if (!context.mounted) return;
      final made = query({
        'type': 'image.add',
        'panel': panel['id'],
        'file': path,
        'width_mm': max(_imageMin, min(100, _bounds.width / 2)),
      });
      if (made != null) onPick(made['created'][0] as String);
    } on ApiError catch (e) {
      if (!context.mounted) return;
      messenger.showSnackBar(
        SnackBar(
          content: Text(context.error(e)),
          behavior: SnackBarBehavior.floating,
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _GroupTitle(l.pieceImages, tip: l.pieceImagesHint),
        const SizedBox(height: Space.s),
        for (final image in images) ...[
          if (image.id == picked)
            _IntoView(
              key: ValueKey(image.id),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [_line(context, image), ..._settings(context, image)],
              ),
            )
          else
            _line(context, image),
        ],
        TextButton.icon(
          key: const Key('image-add'),
          onPressed: () => _add(context),
          icon: const Icon(Icons.add_photo_alternate_outlined, size: 18),
          label: Text(l.imageAdd),
        ),
      ],
    );
  }

  Widget _line(BuildContext context, _ImageBox image) {
    final p = Tokens.of(context);
    final on = image.id == picked;
    final file = image.map['file'] as String;
    return InkWell(
      key: ValueKey('image-${image.id}'),
      onTap: () => onPick(on ? null : image.id),
      borderRadius: BorderRadius.circular(6),
      child: Container(
        padding: const EdgeInsets.only(left: Space.xs),
        decoration: BoxDecoration(
          color: on ? p.accent.withValues(alpha: 0.12) : null,
          borderRadius: BorderRadius.circular(6),
        ),
        child: Row(
          children: [
            _ImageThumbnail(key: ValueKey(file), engine: engine, file: file),
            const SizedBox(width: Space.s),
            Expanded(
              child: Text(
                file.split('/').last,
                style: ts(fontSize: 13, color: p.text),
                overflow: TextOverflow.ellipsis,
              ),
            ),
            IconButton(
              tooltip: context.l.imageRemove,
              visualDensity: VisualDensity.compact,
              icon: const Icon(Icons.close_rounded, size: 16),
              onPressed: () => run({'type': 'image.remove', 'image': image.id}),
            ),
          ],
        ),
      ),
    );
  }

  List<Widget> _settings(BuildContext context, _ImageBox image) {
    final l = context.l;
    final from = image.at - _bounds.center;
    void move({double? across, double? up}) {
      final to = _bounds.center + Offset(across ?? from.dx, up ?? from.dy);
      run({
        'type': 'image.set',
        'image': image.id,
        'at': [to.dx, to.dy],
      });
    }

    Widget length(
      String key,
      String label,
      double mm,
      (double, double) range,
      (double, double) typed,
      ValueChanged<double> onChanged,
    ) => _SliderRow(
      fieldKey: ValueKey(key),
      label: label,
      value: (mm / 10).clamp(range.$1, range.$2),
      min: range.$1,
      max: range.$2,
      digits: 1,
      typedMin: typed.$1,
      typedMax: typed.$2,
      unit: Quantity.cm,
      enabled: true,
      onChanged: (cm) => onChanged(cm * 10),
    );
    return [
      length(
        'image-width',
        l.imageWidth,
        image.size.width,
        (0.5, 50),
        (0.1, 500),
        (mm) => run(image.resized(mm)),
      ),
      length(
        'image-height',
        l.imageHeight,
        image.size.height,
        (0.5, 50),
        (0.1, 500),
        (mm) => run(image.resized(mm * image.size.width / image.size.height)),
      ),
      _SliderRow(
        fieldKey: const ValueKey('image-turn'),
        label: l.piecePrintTurn,
        value: image.angle.clamp(-180, 180),
        min: -180,
        max: 180,
        unit: Quantity.degrees,
        enabled: true,
        onChanged: (v) => run({
          'type': 'image.set',
          'image': image.id,
          'angle_deg': v.roundToDouble(),
        }),
      ),
      length(
        'image-across',
        l.imageAcross,
        from.dx,
        (-50, 50),
        (-500, 500),
        (mm) => move(across: mm),
      ),
      length(
        'image-up',
        l.imageUp,
        from.dy,
        (-50, 50),
        (-500, 500),
        (mm) => move(up: mm),
      ),
      const SizedBox(height: Space.s),
    ];
  }
}

/// Scrolls to its child as it comes: an image picked on the board shows
/// its settings.
class _IntoView extends StatefulWidget {
  const _IntoView({super.key, required this.child});

  final Widget child;

  @override
  State<_IntoView> createState() => _IntoViewState();
}

class _IntoViewState extends State<_IntoView> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      Scrollable.ensureVisible(
        context,
        duration: Motion.fast,
        alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
      );
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

/// A small view of an image file of the project, read once.
class _ImageThumbnail extends StatefulWidget {
  const _ImageThumbnail({super.key, required this.engine, required this.file});

  final Engine engine;
  final String file;

  @override
  State<_ImageThumbnail> createState() => _ImageThumbnailState();
}

class _ImageThumbnailState extends State<_ImageThumbnail> {
  late final Uint8List? _png = _read();

  Uint8List? _read() {
    try {
      final png = widget.engine.imageThumbnail(path: widget.file);
      return png.isEmpty ? null : png;
    } on ApiError {
      return null;
    }
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Tooltip(
      message: _png == null ? context.l.imageMissing : widget.file,
      child: SizedBox.square(
        dimension: 32,
        child: switch (_png) {
          final png? => Image.memory(png, fit: BoxFit.contain),
          null => Icon(
            Icons.broken_image_outlined,
            size: 18,
            color: p.textMuted,
          ),
        },
      ),
    );
  }
}
