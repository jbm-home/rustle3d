// Refit (spec 54): a garment altered for another body, which becomes the
// project's, with the ease it had.

part of 'shell.dart';

/// Asks for the body: one of a chart, typed, the user's own, or a file's.
/// Answers the body as in `garment.refit`, or an empty map for a file.
class _RefitDialog extends StatefulWidget {
  const _RefitDialog({required this.libraryDir, required this.start});

  final String libraryDir;

  /// The preset of the project's body.
  final String? start;

  @override
  State<_RefitDialog> createState() => _RefitDialogState();
}

class _RefitDialogState extends State<_RefitDialog> {
  Map<String, dynamic>? _body;

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final p = Tokens.of(context);
    final body = _body;
    final done = body == null
        ? null
        : () => closeDialog(context, <String, Object?>{
            'body': body['body'],
            'preset': ?body['name'],
          });
    return AppDialog(
      title: l.refitTitle,
      width: 640,
      onConfirm: done,
      content: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              l.refitHint,
              style: ts(fontSize: 12.5, height: 1.4, color: p.textMuted),
            ),
            const SizedBox(height: Space.l),
            BodyPicker(
              libraryDir: widget.libraryDir,
              start: widget.start,
              onChanged: (b) => setState(() => _body = b),
            ),
            const SizedBox(height: Space.m),
            TextButton.icon(
              key: const Key('refit-file'),
              onPressed: () => closeDialog(context, <String, Object?>{}),
              icon: const Icon(Icons.file_open_outlined, size: 18),
              label: Text(l.refitFile),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => closeDialog(context),
          child: Text(l.cancel),
        ),
        FilledButton(
          key: const Key('refit-apply'),
          onPressed: done,
          child: Text(l.refitApply),
        ),
      ],
    );
  }
}

/// What `garment.refit` did: the ease at each level before and after, and
/// what it could not keep.
class _RefitReport extends StatelessWidget {
  const _RefitReport(this.report);

  final Map<String, dynamic> report;

  @override
  Widget build(BuildContext context) {
    final l = context.l;
    final p = Tokens.of(context);
    final levels = (report['levels'] as List).cast<Map<String, dynamic>>();
    final off = [
      for (final d in report['differences'] as List)
        (d['mm'] as num).abs().toDouble(),
    ];
    final others = (report['others'] as List).length;
    final muted = ts(fontSize: 12.5, height: 1.4, color: p.textMuted);
    Widget cell(String text, {Key? key, bool small = false}) => SizedBox(
      width: 90,
      child: Text(
        text,
        key: key,
        textAlign: TextAlign.right,
        style: small
            ? ts(fontSize: 12, color: p.textMuted)
            : ts(fontSize: 13, color: p.text, tabular: true),
      ),
    );
    String ease(Object? mm) => mm is num ? context.length(mm.toDouble()) : '–';
    Widget note(String text, {Key? key}) => Padding(
      padding: const EdgeInsets.only(top: Space.s),
      child: Text(text, key: key, style: muted),
    );
    return AppDialog(
      title: l.refitDone,
      width: 400,
      onConfirm: () => closeDialog(context),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (levels.isEmpty)
            Text(l.refitNoLevel, style: muted)
          else ...[
            Row(
              children: [
                Expanded(
                  child: Text(
                    l.easeColumn,
                    style: ts(fontSize: 12, color: p.textMuted),
                  ),
                ),
                cell(l.refitBefore, small: true),
                cell(l.refitAfter, small: true),
              ],
            ),
            const SizedBox(height: Space.xs),
            for (final level in levels)
              Padding(
                padding: const EdgeInsets.only(bottom: Space.xs),
                child: Row(
                  children: [
                    Expanded(child: Text(l.easeLevel(level['at'] as String))),
                    cell(ease(level['before_mm'])),
                    cell(
                      ease(level['after_mm']),
                      key: Key('refit-after-${level['at']}'),
                    ),
                  ],
                ),
              ),
          ],
          if (levels.any((x) => x['refused'] == true))
            note(l.refitRefused, key: const Key('refit-refused')),
          if (off.isNotEmpty)
            note(
              l.easeDiffer(
                off.length,
                context.measure(Quantity.mm, off.reduce(max), 1),
              ),
            ),
          if (others > 0) note(l.refitOthers, key: const Key('refit-others')),
          note(l.refitCheck),
        ],
      ),
      actions: [
        FilledButton(
          key: const Key('refit-close'),
          onPressed: () => closeDialog(context),
          child: Text(l.close),
        ),
      ],
    );
  }
}

extension _Refit on _ShellState {
  /// Ask for a body, alter a garment for it, and show what it did.
  Future<void> _openRefit(String garment) async {
    final avatar = _run({'type': 'avatar.get'});
    final body = await showDialog<Map<String, Object?>>(
      context: context,
      builder: (_) => _RefitDialog(
        libraryDir: widget.libraryDir,
        start: avatar is Map ? avatar['preset'] as String? : null,
      ),
    );
    if (body == null || !mounted) return;
    if (body.isEmpty) {
      final file = await _askBodyFile();
      if (file == null || !mounted) return;
      try {
        body['path'] = await widget.engine.adoptBody(path: file.path);
      } on ApiError catch (e) {
        if (mounted) _toast(context.error(e));
        return;
      }
      if (!mounted) return;
    }
    final report = await _runLong({
      'type': 'garment.refit',
      'garment': garment,
      ...body,
    });
    if (!mounted) return;
    _refresh();
    if (report is! Map<String, dynamic>) return;
    await showDialog<void>(
      context: context,
      builder: (_) => _RefitReport(report),
    );
  }
}
