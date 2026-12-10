// Drawing pieces (spec 56): Line places corners that land level and
// upright with the points placed, Backspace takes the last one back, Tab
// types the next one's length and angle, switching to Curve keeps the
// outline, and the piece comes with the constraints its drawing showed.

import 'dart:convert';
import 'dart:io';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';
import 'package:rustle3d/src/views/rust_view.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('line, backspace, tab, curve and drawn constraints', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final engine = Engine.open(
      path: await store.create(name: 'Yoke', body: store.standardBody()),
    );
    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    List<dynamic> panels() =>
        run({'type': 'project.summary'})['panels'] as List<dynamic>;

    // Opening fits the body (a busy card over the window): wait for it.
    for (var i = 0; i < 400; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames(5);
    final board = tester.getRect(
      find.byWidgetPredicate((w) => w is RustView && w.kind == ViewKind.board),
    );
    Offset at(double fx, double fy) =>
        board.topLeft + Offset(board.width * fx, board.height * fy);
    // A click: the pointer comes over the spot first, as a mouse does.
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    await mouse.addPointer(location: board.center);
    Future<void> click(Offset p) async {
      await mouse.moveTo(p);
      await frames(2);
      await mouse.down(p);
      await mouse.up();
      await frames(2);
    }

    // Line: a stray corner, taken back with Backspace.
    await tester.sendKeyEvent(LogicalKeyboardKey.keyP);
    await frames(2);
    await click(at(0.3, 0.3));
    await click(at(0.45, 0.45));
    await tester.sendKeyEvent(LogicalKeyboardKey.backspace);
    await frames(2);
    // Then a corner across, a few pixels off level: it lands level.
    await click(at(0.6, 0.3) + const Offset(0, 4));
    // Tab: 10 cm straight down from there.
    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await frames(2);
    // The length takes the keys at once.
    final lengthText = find.descendant(
      of: find.byKey(const ValueKey('next_length')),
      matching: find.byType(EditableText),
    );
    expect(tester.widget<EditableText>(lengthText).focusNode.hasFocus, isTrue);
    await tester.enterText(find.byKey(const ValueKey('next_length')), '10');
    await tester.enterText(find.byKey(const ValueKey('next_angle')), '-90');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await frames(2);
    // Curve keeps the outline: one smooth point below the first corner.
    await tester.sendKeyEvent(LogicalKeyboardKey.keyC);
    await frames(2);
    await tester.dragFrom(at(0.3, 0.5), const Offset(-30, 0));
    await frames(2);
    // Back to Line, and close on the first corner.
    await tester.sendKeyEvent(LogicalKeyboardKey.keyP);
    await frames(2);
    await click(at(0.3, 0.3));
    await frames();

    final piece = panels().single;
    final got = run({'type': 'panel.get', 'panel': piece['id']}) as Map;
    expect(got['point_count'], 4);
    final list = run({'type': 'constraint.list', 'panel': piece['id']}) as Map;
    final kinds = [for (final c in list['constraints'] as List) c['kind']];
    // The top level, the smooth point (the typed side, curved by it, has
    // no constraint).
    expect(kinds, containsAll(['horizontal', 'tangent']));
    // The typed corner: 10 cm straight below the second one.
    final ends = [
      for (final e in got['edges'] as List)
        for (final k in const ['start', 'end'])
          (e[k]['pos'] as List).map((v) => (v as num).toDouble()).toList(),
    ];
    expect(
      ends.any(
        (a) => ends.any(
          (b) => (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1] - 100).abs() < 1e-6,
        ),
      ),
      isTrue,
    );
  });
}
