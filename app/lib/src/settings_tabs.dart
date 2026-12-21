// How the right panel's settings are laid out (spec 63): tabs under the
// name of what is picked, and rows with a name on the left and a value on
// the right.

part of 'shell.dart';

/// One tab of the settings; [id] is what is remembered.
typedef _Tab = ({
  String id,
  IconData icon,
  String label,
  List<Widget> Function() rows,
});

/// The settings of what is picked: its name, its tabs, and the rows of
/// the tab in front.
class _Tabs extends StatelessWidget {
  const _Tabs({
    required this.header,
    required this.tabs,
    required this.current,
    required this.onTab,
    this.openRow,
    this.footer,
  });

  final Widget header;

  /// None: no bar, [tabs]' only one shows its rows.
  final List<_Tab> tabs;

  /// The tab last chosen for this kind of thing; the first one stands in
  /// for a tab that is not there.
  final String? current;
  final ValueChanged<String> onTab;

  /// The row whose slider shows at first.
  final Object? openRow;

  /// Kept under the rows, which scroll.
  final Widget? footer;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final shown = tabs.where((t) => t.id == current).firstOrNull ?? tabs.first;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(Space.m, Space.s, Space.m, 0),
          child: Text(
            context.l.panelSettings,
            style: ts(fontSize: 14, fontWeight: FontWeight.w600, color: p.text),
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(Space.m, 0, Space.xs, 0),
          child: header,
        ),
        if (tabs.length > 1)
          Row(
            children: [
              for (final t in tabs)
                Expanded(
                  child: _TabButton(
                    key: ValueKey('tab_${t.id}'),
                    icon: t.icon,
                    label: t.label,
                    on: t.id == shown.id,
                    onTap: () => onTab(t.id),
                  ),
                ),
            ],
          ),
        Divider(color: p.border, height: 1),
        Expanded(
          child: _Rows(
            key: ValueKey((shown.id, openRow)),
            openRow: openRow,
            child: SingleChildScrollView(
              key: const Key('settings'),
              padding: const EdgeInsets.all(Space.m),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: shown.rows(),
              ),
            ),
          ),
        ),
        ?footer,
      ],
    );
  }
}

class _TabButton extends StatelessWidget {
  const _TabButton({
    super.key,
    required this.icon,
    required this.label,
    required this.on,
    required this.onTap,
  });

  final IconData icon;
  final String label;
  final bool on;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final color = on ? p.accent : p.textMuted;
    return Semantics(
      button: true,
      selected: on,
      child: InkWell(
        canRequestFocus: false,
        onTap: onTap,
        child: Container(
          height: 48,
          padding: const EdgeInsets.symmetric(horizontal: 3),
          decoration: BoxDecoration(
            border: Border(
              bottom: BorderSide(
                color: on ? p.accent : Colors.transparent,
                width: 2,
              ),
            ),
          ),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Icon(icon, size: 19, color: color),
              const SizedBox(height: 3),
              // A long name in some languages: smaller rather than cut.
              FittedBox(
                fit: BoxFit.scaleDown,
                child: Text(
                  label,
                  maxLines: 1,
                  style: ts(
                    fontSize: 11,
                    fontWeight: on ? FontWeight.w600 : FontWeight.w500,
                    color: color,
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Which slider shows under it: one at a time, the row being changed's.
class _Rows extends StatefulWidget {
  const _Rows({super.key, required this.openRow, required this.child});

  final Object? openRow;
  final Widget child;

  static ValueNotifier<Object?>? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<_OpenRow>()?.notifier;

  @override
  State<_Rows> createState() => _RowsState();
}

class _RowsState extends State<_Rows> {
  late final _open = ValueNotifier<Object?>(widget.openRow);

  @override
  void dispose() {
    _open.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      _OpenRow(notifier: _open, child: widget.child);
}

class _OpenRow extends InheritedNotifier<ValueNotifier<Object?>> {
  const _OpenRow({required super.notifier, required super.child});
}

/// The name of a group of settings, its explanation in a tooltip.
class _GroupTitle extends StatelessWidget {
  const _GroupTitle(this.text, {this.tip, this.trailing});

  final String text;
  final String? tip;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Row(
      children: [
        Expanded(
          child: Row(
            children: [
              Flexible(
                child: Text(
                  text,
                  style: ts(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                    color: p.text,
                  ),
                ),
              ),
              if (tip case final tip?) ...[
                const SizedBox(width: Space.xs),
                Tooltip(
                  message: tip,
                  child: Icon(
                    Icons.info_outline_rounded,
                    size: 15,
                    color: p.textMuted,
                  ),
                ),
              ],
            ],
          ),
        ),
        ?trailing,
      ],
    );
  }
}

/// A row: a name on the left, its value on the right.
class _ValueRow extends StatelessWidget {
  const _ValueRow({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 5),
      child: Row(
        children: [
          Expanded(
            child: Text(label, style: ts(fontSize: 13, color: p.text)),
          ),
          const SizedBox(width: Space.s),
          Text(value, style: ts(fontSize: 13, color: p.text, tabular: true)),
        ],
      ),
    );
  }
}
