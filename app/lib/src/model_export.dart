// The garment in 3D for modelling programs: the format, with the body or
// not (docs/specs/59-3d-export-formats.md).

part of 'shell.dart';

/// Pick the format, then where to save the file.
class _ModelExportDialog extends StatefulWidget {
  const _ModelExportDialog({required this.hasBody});

  /// Whether the project has a body (an object has none).
  final bool hasBody;

  @override
  State<_ModelExportDialog> createState() => _ModelExportDialogState();
}

class _ModelExportDialogState extends State<_ModelExportDialog> {
  ExportFormat _format = ExportFormat.glb;
  late bool _avatar = widget.hasBody;

  /// FBX is converted by the user's own Blender.
  final _blender = hasBlender();

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final missing = _format == ExportFormat.fbx && !_blender;
    return AlertDialog(
      title: Text(l.modelTitle),
      content: SizedBox(
        width: 460,
        child: SingleChildScrollView(
          child: Column(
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
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
        FilledButton.icon(
          key: const ValueKey('modelExport'),
          onPressed: missing
              ? null
              : () => Navigator.pop(context, (_format, _avatar)),
          icon: const Icon(Icons.view_in_ar_outlined, size: 18),
          label: Text(l.gameExport),
        ),
      ],
    );
  }
}
