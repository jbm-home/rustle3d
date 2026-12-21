// Pieces under and over others (spec 68): a facing sewn to a neckline is put
// under the dress from the action bar, once its seam is picked, and back;
// then over it from the right panel, the piece picked; a third piece is sewn
// to the same edge, under.

import 'dart:convert';
import 'dart:io';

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

  testWidgets('a facing goes under, back, then over', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final engine = Engine.open(
      path: await store.create(name: 'Facing', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    String rect(String name, num x, num height) =>
        run({
              'type': 'panel.create_rect',
              'name': name,
              'origin': [x, 0],
              'width': 300,
              'height': height,
            })['created'][0]
            as String;
    final body = rect('Body', 0, 400);
    final facing = rect('Facing', 400, 80);
    final lining = rect('Lining', 800, 300);
    Map edgeAt(String panel, num y) =>
        (run({'type': 'panel.get', 'panel': panel})['edges'] as List)
                .firstWhere(
                  (e) => e['start']['pos'][1] == y && e['end']['pos'][1] == y,
                )
            as Map;
    run({
      'type': 'seam.add',
      'a': {'edge': edgeAt(body, 400)['id']},
      'b': {'edge': edgeAt(facing, 80)['id']},
    });

    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    // Opening fits the body (a busy card over the window): wait for it.
    for (var i = 0; i < 400; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames(5);
    final board = tester.getRect(
      find.byWidgetPredicate((w) => w is RustView && w.kind == ViewKind.board),
    );
    final ratio = RustView.pixelRatio(tester.view.devicePixelRatio);
    Offset onBoard(double x, double y) {
      for (var view = 0; view < 8; view++) {
        final px = engine.toView(view: view, xMm: x, yMm: y);
        if (px == null) continue;
        final p = board.topLeft + Offset(px[0], px[1]) / ratio;
        if (board.contains(p)) return p;
      }
      throw StateError('($x, $y) is not on the board');
    }

    String? layer() =>
        run({'type': 'panel.get', 'panel': facing})['from_main'] as String?;
    Future<void> press(Finder what) async {
      expect(what, findsOneWidget);
      await tester.tap(what);
      await frames(6);
    }

    // The seam picked by the dress's edge: its second piece goes under.
    await tester.tapAt(onBoard(150, 400));
    await frames(6);
    await press(find.byKey(const ValueKey('bar_under')));
    expect(layer(), 'under');
    expect(run({'type': 'panel.get', 'panel': body})['from_main'], isNull);
    await press(find.byKey(const ValueKey('bar_under')));
    expect(layer(), isNull);

    // The piece picked: the same choice in the right panel.
    await tester.tapAt(onBoard(550, 40));
    await frames(6);
    final choice = find.byKey(const Key('piece-layer'));
    await tester.ensureVisible(choice);
    await frames(6);
    await press(find.descendant(of: choice, matching: find.text('Over')));
    expect(layer(), 'over');
    run({'type': 'history.undo'});
    expect(layer(), isNull);
    run({
      'type': 'panel.set_layer',
      'panels': [facing],
      'under': body,
    });

    // Sewn to the edge taken: asked where it goes.
    await tester.sendKeyEvent(LogicalKeyboardKey.keyS);
    await frames(2);
    await tester.tapAt(onBoard(950, 300));
    await frames(3);
    await tester.tapAt(onBoard(150, 400));
    await frames(10);
    await press(find.byKey(const ValueKey('sew-under')));
    expect((run({'type': 'seam.list'}) as List).length, 2);
    expect(run({'type': 'panel.get', 'panel': lining})['from_main'], 'under');
    expect(run({'type': 'panel.get', 'panel': body})['from_main'], isNull);
    expect(
      (run({'type': 'seam.list'}) as List).every((s) => s['b_goes'] == 'under'),
      isTrue,
    );
  });
}
