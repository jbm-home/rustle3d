// The garment in 3D for modelling programs: the format, with the body or
// not, still or moving (docs/specs/59-3d-export-formats.md).

part of 'shell.dart';

/// Pick the format, then where to save the file.
class _ModelExportDialog extends StatefulWidget {
  const _ModelExportDialog({required this.hasBody, required this.captured});

  /// Whether the project has a body (an object has none).
  final bool hasBody;

  /// The project's captured motions (their paths in the project).
  final List<String> captured;

  @override
  State<_ModelExportDialog> createState() => _ModelExportDialogState();
}

class _ModelExportDialogState extends State<_ModelExportDialog> {
  ExportFormat _format = ExportFormat.glb;
  late bool _avatar = widget.hasBody;

  /// Without the flat pieces, in glTF alone.
  bool _protected = false;

  /// FBX is converted by the user's own Blender.
  final _blender = hasBlender();

  /// The motion the garment is exported moving with, in USD alone.
  String? _motion;
  int _fps = 24;
  final _seconds = TextEditingController(text: '4');

  /// How long a movement may last (s), as the engine takes it.
  static const _shortest = 0.5;
  static const _longest = 30.0;

  @override
  void initState() {
    super.initState();
    _seconds.addListener(() => setState(() {}));
  }

  @override
  void dispose() {
    _seconds.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final missing = _format == ExportFormat.fbx && !_blender;
    final canMove = widget.hasBody && _format == ExportFormat.usd;
    final motion = canMove ? _motion : null;
    final seconds = _parseNumber(_seconds.text) ?? 0;
    final badLength =
        motion != null && (seconds < _shortest || seconds > _longest);
    return AppDialog(
      title: l.modelTitle,
      width: 460,
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            l.modelIntro,
            style: ts(fontSize: 12.5, height: 1.45, color: p.textMuted),
          ),
          const SizedBox(height: Space.m),
          SegmentedButton<ExportFormat>(
            key: const ValueKey('modelFormat'),
            segments: const [
              ButtonSegment(value: ExportFormat.glb, label: Text('glTF')),
              ButtonSegment(value: ExportFormat.usd, label: Text('USD')),
              ButtonSegment(value: ExportFormat.obj, label: Text('OBJ')),
              ButtonSegment(value: ExportFormat.stl, label: Text('STL')),
              ButtonSegment(value: ExportFormat.fbx, label: Text('FBX')),
            ],
            selected: {_format},
            onSelectionChanged: (s) => setState(() => _format = s.first),
          ),
          const SizedBox(height: Space.s),
          Text(
            switch (_format) {
              ExportFormat.usd => l.modelUsdHint,
              ExportFormat.obj => l.modelObjHint,
              ExportFormat.stl => l.modelStlHint,
              ExportFormat.fbx =>
                missing ? l.errBlenderMissing : l.modelFbxHint,
              _ => l.modelGltfHint,
            },
            style: ts(
              fontSize: 12,
              height: 1.4,
              color: missing ? p.danger : p.textMuted,
            ),
          ),
          if (widget.hasBody) ...[
            const SizedBox(height: Space.s),
            SwitchListTile(
              key: const ValueKey('modelAvatar'),
              contentPadding: EdgeInsets.zero,
              dense: true,
              title: Text(l.gameAvatar),
              value: _avatar,
              onChanged: (v) => setState(() => _avatar = v),
            ),
          ],
          if (_format == ExportFormat.glb)
            SwitchListTile(
              key: const ValueKey('modelProtected'),
              contentPadding: EdgeInsets.zero,
              dense: true,
              title: Text(l.modelProtected),
              subtitle: Text(l.modelProtectedHint),
              value: _protected,
              onChanged: (v) => setState(() => _protected = v),
            ),
          if (canMove) ...[
            const SizedBox(height: Space.s),
            Text(l.modelMovement, style: ts(fontSize: 13, color: p.text)),
            DropdownButton<String?>(
              key: const ValueKey('modelMotion'),
              isExpanded: true,
              value: _motion,
              items: [
                for (final (motion, label) in _SimControls._motions(l))
                  DropdownMenuItem(value: motion, child: Text(label)),
                for (final path in widget.captured)
                  DropdownMenuItem(
                    value: path,
                    child: Text(_SimControls._label(path)),
                  ),
              ],
              onChanged: (m) => setState(() => _motion = m),
            ),
          ],
          if (motion != null) ...[
            const SizedBox(height: Space.s),
            Row(
              children: [
                SizedBox(
                  width: 84,
                  child: _NumberField(
                    key: const ValueKey('modelSeconds'),
                    controller: _seconds,
                    unit: 's',
                  ),
                ),
                const SizedBox(width: Space.m),
                SegmentedButton<int>(
                  key: const ValueKey('modelFps'),
                  showSelectedIcon: false,
                  segments: const [
                    ButtonSegment(value: 24, label: Text('24')),
                    ButtonSegment(value: 25, label: Text('25')),
                    ButtonSegment(value: 30, label: Text('30')),
                  ],
                  selected: {_fps},
                  onSelectionChanged: (s) => setState(() => _fps = s.first),
                ),
                const SizedBox(width: Space.s),
                Expanded(
                  child: Text(
                    l.modelFps,
                    style: ts(fontSize: 13, color: p.text),
                  ),
                ),
              ],
            ),
            const SizedBox(height: Space.xs),
            Text(
              badLength
                  ? l.errRange('$_shortest', '${_longest.round()}')
                  : l.modelMovementHint,
              style: ts(
                fontSize: 12,
                height: 1.4,
                color: badLength ? p.danger : p.textMuted,
              ),
            ),
          ],
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
        FilledButton.icon(
          key: const ValueKey('modelExport'),
          onPressed: missing || badLength
              ? null
              : () => Navigator.pop(context, (
                  _format == ExportFormat.glb && _protected
                      ? ExportFormat.glbProtected
                      : _format,
                  _avatar,
                  motion == null
                      ? null
                      : Movement(motion: motion, seconds: seconds, fps: _fps),
                )),
          icon: const Icon(Icons.view_in_ar_outlined, size: 18),
          label: Text(l.gameExport),
        ),
      ],
    );
  }
}
