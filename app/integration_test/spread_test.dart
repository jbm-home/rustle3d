// Slash and spread (spec 83): a skirt panel flared from the action bar, its
// hem and its waist picked in the dialog.

import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/design/dialog.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';
import 'package:rustle3d/src/views/rust_view.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('a panel is flared from its hem to its waist', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    File('$dir/region.json')
        .writeAsStringSync('{"sizes": "eu", "units": "metric"}');
    final engine = Engine.open(
      path: await store.create(name: 'Skirt', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    final made = run({
      'type': 'panel.create_rect',
      'name': 'Front',
      'origin': [0, 0],
      'width': 250,
      'height': 600,
    });
    final front = (made['created'] as List).first as String;

    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    for (var i = 0; i < 400; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames(5);
    Offset onBoard(double x, double y) {
      final board = tester.getRect(
        find.byWidgetPredicate(
          (w) => w is RustView && w.kind == ViewKind.board,
        ),
      );
      final ratio = RustView.pixelRatio(tester.view.devicePixelRatio);
      for (var view = 0; view < 8; view++) {
        final px = engine.toView(view: view, xMm: x, yMm: y);
        if (px == null) continue;
        final p = board.topLeft + Offset(px[0], px[1]) / ratio;
        if (board.contains(p)) return p;
      }
      throw StateError('($x, $y) is not on the board');
    }

    double length(int edge) {
      final now = run({'type': 'panel.get', 'panel': front});
      return ((now['edges'] as List)[edge]['length_mm'] as num).toDouble();
    }

    await tester.tap(find.byKey(const ValueKey('fitBoard')));
    await frames(5);

    // The hem opens, the waist stays: picked in the tool's dialog.
    final button = find.byKey(const ValueKey('bar_spread'));
    await tester.ensureVisible(button);
    await frames(3);
    await tester.tap(button);
    await frames();
    // Off the pattern, by its title.
    final title = find.descendant(
      of: find.byType(AppDialog),
      matching: find.byType(Text),
    );
    await tester.drag(title.first, const Offset(2000, 2000));
    await frames();
    final apply = find.byKey(const Key('spread-apply'));
    bool ready() => tester.widget<FilledButton>(apply).onPressed != null;
    expect(ready(), isFalse);
    await tester.tapAt(onBoard(100, 0));
    await frames(5);
    await tester.tapAt(onBoard(100, 600));
    await frames(5);
    expect(ready(), isTrue);
    expect(length(0), closeTo(250, 0.1));
    await tester.tap(apply);
    await frames();
    expect(length(0), closeTo(400, 1));
    expect(length(2), closeTo(250, 0.1));
    expect(engine.selectedEdges(), hasLength(1));

    // One undo step.
    run({'type': 'history.undo'});
    expect(length(0), closeTo(250, 0.1));
  });
}
