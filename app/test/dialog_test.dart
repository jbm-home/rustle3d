// The frame of every dialog (spec 70): dragged by its title, whole inside
// the window, its place forgotten, its keys.

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rustle3d/src/design/dialog.dart';
import 'package:rustle3d/src/i18n.dart';

void main() {
  final frame = find.byType(Material).last;
  final title = find.text('Export');

  Widget app(Widget home) => MaterialApp(
    localizationsDelegates: const [
      L.delegate,
      ...GlobalMaterialLocalizations.delegates,
    ],
    supportedLocales: L.supportedLocales,
    home: home,
  );

  Widget dialog({
    double height = 100,
    VoidCallback? onConfirm,
    TextEditingController? field,
  }) => AppDialog(
    title: 'Export',
    width: 300,
    onConfirm: onConfirm,
    content: SizedBox(
      height: height,
      child: field == null ? null : TextField(controller: field),
    ),
  );

  /// A window with a button behind, and the blocking dialog open over it.
  Future<List<String>> block(WidgetTester tester, Widget dialog) async {
    final log = <String>[];
    await tester.pumpWidget(
      app(
        Builder(
          builder: (context) => Align(
            alignment: Alignment.topLeft,
            child: TextButton(
              onPressed: () async {
                log.add('pressed');
                await showAppDialog<void>(
                  context: context,
                  builder: (_) => dialog,
                );
                log.add('closed');
              },
              child: const Text('open'),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    return log;
  }

  testWidgets('a blocking dialog follows its title, and blocks', (
    tester,
  ) async {
    final log = await block(tester, dialog());
    final before = tester.getRect(frame);
    expect(before.center, const Offset(400, 300));
    await tester.drag(title, const Offset(60, -40));
    await tester.pump();
    expect(
      tester.getRect(frame).topLeft,
      before.topLeft + const Offset(60, -40),
    );
    // Beside it, nothing answers and it stays open.
    await tester.tapAt(tester.getCenter(find.text('open')));
    await tester.pumpAndSettle();
    expect(log, ['pressed']);
    expect(title, findsOneWidget);

    // Closed and opened again: back in the middle.
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(log, ['pressed', 'closed']);
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    expect(tester.getRect(frame), before);
  });

  testWidgets('a dialog stays whole inside the window', (tester) async {
    addTearDown(tester.view.reset);
    await block(tester, dialog());
    for (final to in const [
      Offset(-2000, 0),
      Offset(2000, 0),
      Offset(0, -2000),
      Offset(0, 2000),
    ]) {
      await tester.drag(title, to);
      await tester.pump();
      final window = Offset.zero & tester.view.physicalSize / 3;
      final at = tester.getRect(frame);
      expect(window.expandToInclude(at), window, reason: '$to');
    }
    tester.view.physicalSize = const Size(500, 400) * 3;
    await tester.pumpAndSettle();
    final window = Offset.zero & const Size(500, 400);
    expect(window.expandToInclude(tester.getRect(frame)), window);
  });

  testWidgets('higher than the window, its content scrolls', (tester) async {
    await block(tester, dialog(height: 2000));
    expect(tester.getSize(frame).height, lessThanOrEqualTo(600));
    expect(title.hitTestable(), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('a tool dialog lets clicks through and keeps the keys', (
    tester,
  ) async {
    var clicks = 0;
    var confirmed = 0;
    final answers = <Object?>[];
    final keys = FocusNode();
    final field = TextEditingController();
    addTearDown(keys.dispose);
    addTearDown(field.dispose);
    await tester.pumpWidget(
      app(
        Stack(
          children: [
            Focus(
              focusNode: keys,
              autofocus: true,
              child: Listener(
                behavior: HitTestBehavior.opaque,
                onPointerDown: (_) => clicks++,
                child: const SizedBox.expand(),
              ),
            ),
            ToolDialogLayer(
              corner: const Offset(700, 50),
              onClose: answers.add,
              child: dialog(field: field, onConfirm: () => confirmed++),
            ),
          ],
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(tester.getRect(frame).topRight, const Offset(700, 50));
    expect(keys.hasFocus, isFalse);

    await tester.tapAt(const Offset(50, 500));
    expect(clicks, 1);
    await tester.tapAt(tester.getCenter(title));
    expect(clicks, 1);

    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pump();
    expect(confirmed, 1);
    // From a field, and after a click beside it.
    await tester.tap(find.byType(TextField));
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(confirmed, 2);
    await tester.tap(find.byType(TextField));
    await tester.pump();
    await tester.tapAt(const Offset(50, 500));
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    expect(answers, [null]);
  });
}
