// The one frame of every dialog (spec 70): its title drags it, it stays
// whole inside the window, and its place is forgotten once it closes.

import 'package:flutter/gestures.dart' show DragStartBehavior;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../i18n.dart';
import 'tokens.dart';

/// Show a blocking dialog, whose [builder] gives an [AppDialog]: the rest
/// of the window is darkened and does not answer, so a click beside the
/// dialog loses nothing. Escape closes it.
Future<T?> showAppDialog<T>({
  required BuildContext context,
  required WidgetBuilder builder,
}) => showDialog<T>(
  context: context,
  barrierDismissible: false,
  builder: builder,
);

/// Close the dialog [context] is in, blocking or a tool's, with its
/// answer (none: cancelled).
void closeDialog(BuildContext context, [Object? answer]) {
  final tool = context.getInheritedWidgetOfExactType<ToolDialogLayer>();
  if (tool == null) {
    Navigator.pop(context, answer);
  } else {
    tool.onClose(answer);
  }
}

/// Holds a tool's dialog over the window: not a route, so what it does not
/// cover still takes clicks.
class ToolDialogLayer extends InheritedWidget {
  const ToolDialogLayer({
    super.key,
    required this.corner,
    required this.onClose,
    required super.child,
  });

  /// Where the dialog's top right corner opens, in the window.
  final Offset corner;
  final ValueChanged<Object?> onClose;

  @override
  bool updateShouldNotify(ToolDialogLayer old) => old.corner != corner;
}

/// A dialog's frame: the title that drags it, the content, which scrolls
/// when the window is too low for it, and the buttons.
class AppDialog extends StatefulWidget {
  const AppDialog({
    super.key,
    required this.title,
    required this.content,
    this.icon,
    this.trailing = const [],
    this.closable = false,
    this.width = 380,
    this.scrolls = true,
    this.actions = const [],
    this.onConfirm,
  });

  final String title;
  final IconData? icon;

  /// Buttons on the title's line.
  final List<Widget> trailing;

  /// A cross at the end of the title's line.
  final bool closable;

  /// The content's width.
  final double width;
  final Widget content;

  /// Off for a content that fits itself to the height it is given.
  final bool scrolls;
  final List<Widget> actions;

  /// What Enter does, but on a focused button, which it presses.
  final VoidCallback? onConfirm;

  @override
  State<AppDialog> createState() => _AppDialogState();
}

class _AppDialogState extends State<AppDialog> {
  final _scope = FocusScopeNode(debugLabel: 'dialog');
  final _frame = GlobalKey();

  /// Where the dialog was put; null until it is dragged.
  Offset? _at;

  /// While it is dragged: from the pointer to the dialog's corner.
  Offset? _grip;

  @override
  void initState() {
    super.initState();
    // Asked for, not `autofocus`: a tool's dialog takes the keys from the
    // window it opens over.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && !_scope.hasFocus) _scope.requestFocus();
    });
  }

  @override
  void dispose() {
    _scope.dispose();
    super.dispose();
  }

  void _grab(DragStartDetails d) {
    final frame = _frame.currentContext?.findRenderObject();
    final window = context.findRenderObject();
    if (frame is! RenderBox || window is! RenderBox) return;
    final corner = frame.localToGlobal(Offset.zero, ancestor: window);
    setState(() => _grip = corner - d.globalPosition);
  }

  void _drag(DragUpdateDetails d) {
    if (_grip case final grip?) setState(() => _at = d.globalPosition + grip);
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (event is! KeyDownEvent) return KeyEventResult.ignored;
    if (event.logicalKey == LogicalKeyboardKey.escape) {
      closeDialog(context);
      return KeyEventResult.handled;
    }
    final enter =
        event.logicalKey == LogicalKeyboardKey.enter ||
        event.logicalKey == LogicalKeyboardKey.numpadEnter;
    if (!enter || widget.onConfirm == null) return KeyEventResult.ignored;
    if (_scope.hasPrimaryFocus) {
      widget.onConfirm?.call();
      return KeyEventResult.handled;
    }
    final focus = FocusManager.instance.primaryFocus;
    if (focus?.context?.findAncestorWidgetOfExactType<EditableText>() == null) {
      return KeyEventResult.ignored;
    }
    _confirmTyped(focus);
    return KeyEventResult.handled;
  }

  /// Confirm from a field: leaving it applies what was typed first.
  Future<void> _confirmTyped(FocusNode? field) async {
    field?.unfocus();
    await WidgetsBinding.instance.endOfFrame;
    if (mounted) widget.onConfirm?.call();
  }

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final tool = context.dependOnInheritedWidgetOfExactType<ToolDialogLayer>();
    final content = Padding(
      padding: const EdgeInsets.symmetric(horizontal: Space.xl),
      child: widget.content,
    );
    return CustomSingleChildLayout(
      delegate: _Place(at: _at, corner: tool?.corner),
      child: FocusScope(
        node: _scope,
        onKeyEvent: _key,
        // Nothing under the dialog gets its clicks.
        child: Listener(
          key: _frame,
          behavior: HitTestBehavior.opaque,
          child: Semantics(
            scopesRoute: true,
            namesRoute: true,
            explicitChildNodes: true,
            label: widget.title,
            child: Material(
              color: p.surface,
              elevation: 12,
              shape: RoundedRectangleBorder(
                side: BorderSide(color: p.border),
                borderRadius: BorderRadius.circular(kRadius * 1.4),
              ),
              clipBehavior: Clip.antiAlias,
              child: SizedBox(
                width: widget.width + 2 * Space.xl,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    _titleLine(context, p),
                    Flexible(
                      child: widget.scrolls
                          ? SingleChildScrollView(child: content)
                          : content,
                    ),
                    if (widget.actions.isEmpty)
                      const SizedBox(height: Space.xl)
                    else
                      Padding(
                        padding: const EdgeInsets.fromLTRB(
                          Space.xl,
                          Space.l,
                          Space.xl,
                          Space.xl,
                        ),
                        child: OverflowBar(
                          alignment: MainAxisAlignment.end,
                          overflowAlignment: OverflowBarAlignment.end,
                          spacing: Space.s,
                          overflowSpacing: Space.s,
                          children: widget.actions,
                        ),
                      ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _titleLine(BuildContext context, Palette p) => Row(
    children: [
      Expanded(
        child: MouseRegion(
          cursor: _grip == null
              ? SystemMouseCursors.grab
              : SystemMouseCursors.grabbing,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            dragStartBehavior: DragStartBehavior.down,
            onPanStart: _grab,
            onPanUpdate: _drag,
            onPanEnd: (_) => setState(() => _grip = null),
            onPanCancel: () => setState(() => _grip = null),
            child: Padding(
              padding: const EdgeInsets.fromLTRB(
                Space.xl,
                Space.xl,
                Space.s,
                Space.l,
              ),
              child: Row(
                children: [
                  if (widget.icon case final icon?) ...[
                    Icon(icon, color: p.accent),
                    const SizedBox(width: Space.s),
                  ],
                  Expanded(
                    child: Text(
                      widget.title,
                      style: ts(
                        fontSize: 20,
                        fontWeight: FontWeight.w700,
                        color: p.text,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
      ...widget.trailing,
      if (widget.closable)
        IconButton(
          tooltip: context.l.close,
          onPressed: () => closeDialog(context),
          icon: Icon(Icons.close_rounded, color: p.textMuted),
        ),
      const SizedBox(width: Space.l),
    ],
  );
}

/// A dialog's place: where it was dragged, else its top right corner at
/// [corner], else the middle; always whole inside the window.
class _Place extends SingleChildLayoutDelegate {
  const _Place({required this.at, required this.corner});

  final Offset? at;
  final Offset? corner;

  static const _margin = Space.s;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      constraints.loosen().deflate(const EdgeInsets.all(_margin));

  @override
  Offset getPositionForChild(Size size, Size childSize) {
    final free = size - childSize as Offset;
    final wanted = at ?? corner?.translate(-childSize.width, 0) ?? free / 2;
    double inside(double v, double most) =>
        most < _margin * 2 ? most / 2 : v.clamp(_margin, most - _margin);
    return Offset(inside(wanted.dx, free.dx), inside(wanted.dy, free.dy));
  }

  @override
  bool shouldRelayout(_Place old) => old.at != at || old.corner != corner;
}
