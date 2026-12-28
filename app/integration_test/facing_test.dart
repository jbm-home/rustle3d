// Facings (spec 78): made along a front's edge from the action bar, as wide
// as typed; it follows the front.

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

  testWidgets('an edge gets a facing that follows it', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    File('$dir/region.json')
        .writeAsStringSync('{"sizes": "eu", "units": "metric"}');
    final engine = Engine.open(
      path: await store.create(name: 'Jacket', body: store.standardBody()),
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
    final read = run({'type': 'panel.get', 'panel': front});
    final side = (read['edges'] as List)[1] as Map;
    List<Map<String, dynamic>> panels() =>
        (run({'type': 'panel.list'}) as List).cast<Map<String, dynamic>>();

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

    await tester.tapAt(onBoard(250, 300));
    await frames(5);
    expect(engine.selectedEdges(), [side['id']]);
    await tester.tap(find.byKey(const ValueKey('bar_facing')));
    await frames(5);
    expect(find.text('1 selected'), findsOneWidget);

    // Its width typed; nothing is made before Add.
    final add = find.byKey(const Key('facing-add'));
    bool canAdd() => tester.widget<FilledButton>(add).onPressed != null;
    final width = find.byWidgetPredicate(
      (w) =>
          w is TextField &&
          find
              .descendant(
                of: find.byType(AppDialog),
                matching: find.byWidget(w),
              )
              .evaluate()
              .isNotEmpty,
    );
    expect(canAdd(), isTrue);
    await tester.enterText(width, '80');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await frames(5);
    expect(canAdd(), isTrue);
    expect(panels(), hasLength(1));
    await tester.tap(add);
    await frames();
    expect(panels(), hasLength(2));
    final facing = panels().last;
    expect(facing['facing_of'], front);
    double wide() {
      final box = panels().last['bbox'] as Map;
      return ((box['max'] as List)[0] as num).toDouble() -
          ((box['min'] as List)[0] as num);
    }

    expect(wide(), closeTo(80, 0.1));
    expect(find.text('Facing of Front'), findsOneWidget);

    // The front gets longer, and the facing with it.
    run({'type': 'edge.set_length', 'edge': side['id'], 'length_mm': 700});
    final box = panels().last['bbox'] as Map;
    expect(
      ((box['max'] as List)[1] as num) - ((box['min'] as List)[1] as num),
      closeTo(700, 0.1),
    );
  });
}
