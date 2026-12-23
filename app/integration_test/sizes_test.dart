// Sizes end to end: a size range from a chart in the inspector, the size
// shown in 3D, a grade typed on one point, and the graded nest exported.

import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';
import 'package:rustle3d/src/views/rust_view.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('a size range, the size shown, a graded point', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    // As the start screen makes it: the body, then the template with every
    // measurement of its form.
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    final engine = Engine.open(
      path: await store.create(
        name: 'Skirt',
        body: store.standardBody(),
        template: 'straight_skirt',
        sizes: const {
          'waist_cm': 73,
          'hips_cm': 98,
          'length_cm': 60,
          'ease_cm': 2,
        },
      ),
    );
    dynamic run(Map<String, Object?> step) =>
        jsonDecode(engine.run(stepJson: jsonEncode(step)));
    // The views draw every frame: pump a while instead of settling.
    Future<void> settle() async {
      for (var i = 0; i < 12; i++) {
        await tester.pump(const Duration(milliseconds: 50));
      }
    }

    File('$dir/tour-seen').createSync();
    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    await settle();

    // Nothing selected: the inspector offers a size range.
    final add = find.text('Add a size range');
    await tester.ensureVisible(add);
    await settle();
    await tester.tap(add);
    await settle();
    expect(find.text('Women'), findsOneWidget);
    await tester.tap(find.text('Apply'));
    // Drafted size by size, off the UI thread.
    final onBoard = find.byKey(const Key('sizes-on-board'));
    for (var i = 0; i < 300 && onBoard.evaluate().isEmpty; i++) {
      await settle();
    }
    await settle();
    final grading = run({'type': 'grading.get'}) as Map<String, dynamic>;
    final sizes = [for (final s in grading['sizes'] as List) s['name']];
    expect(sizes.length, greaterThan(2));
    expect(sizes, contains(grading['base']));
    // The skirt, drafted before the sizes, is graded to every size.
    expect(grading['graded_points'] as int, greaterThan(0));

    // Another size on its own body.
    final shown = sizes.last as String;
    final sizeShown = find.text(grading['shown'] as String).last;
    await tester.ensureVisible(sizeShown);
    await settle();
    await tester.tap(sizeShown);
    await settle();
    await tester.tap(find.text(shown).last);
    await settle();
    expect((run({'type': 'grading.get'}) as Map)['shown'], shown);

    // The other sizes' outlines can be hidden on the board.
    expect(engine.showSizes(), isTrue);
    await tester.ensureVisible(onBoard);
    await settle();
    await tester.tap(onBoard);
    await settle();
    expect(engine.showSizes(), isFalse);

    // A grade typed on one corner of the front: click the corner on the
    // board (its view id is found by trying the few there are).
    final summary = run({'type': 'project.summary'}) as Map<String, dynamic>;
    final front = (summary['panels'] as List).firstWhere(
      (p) => p['name'] == 'Front',
    );
    final panel = run({'type': 'panel.get', 'panel': front['id']}) as Map;
    final corner = panel['edges'][0]['start'] as Map;
    final board = tester.getRect(
      find.byWidgetPredicate((w) => w is RustView && w.kind == ViewKind.board),
    );
    final ratio = RustView.pixelRatio(tester.view.devicePixelRatio);
    for (var view = 0; view < 8; view++) {
      final px = engine.toView(
        view: view,
        xMm: (corner['pos'][0] as num).toDouble(),
        yMm: (corner['pos'][1] as num).toDouble(),
      );
      if (px == null) continue;
      final at = board.topLeft + Offset(px[0], px[1]) / ratio;
      if (!board.contains(at)) continue;
      await tester.tapAt(at);
      await settle();
      if (engine.selectedPoints().any((p) => p.id == corner['id'])) break;
    }
    expect(engine.selectedPoints().map((p) => p.id), contains(corner['id']));
    final x = find.byKey(const Key('grade-x'));
    await tester.ensureVisible(x);
    await settle();
    await tester.enterText(
      find.descendant(of: x, matching: find.byType(TextField)),
      '-7',
    );
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await settle();
    final graded = run({'type': 'panel.get', 'panel': front['id']}) as Map;
    final grade = graded['edges'][0]['start']['grade'] as List;
    final base = sizes.indexOf(grading['base']);
    expect(grade[base + 1][0] - grade[base][0], closeTo(-7, 1e-9));

    // The pattern exports as its graded nest.
    await engine.exportFile(
      format: ExportFormat.dxf,
      path: '$dir/nest.dxf',
      avatar: false,
    );
    final dxf = File('$dir/nest.dxf').readAsStringSync();
    for (final s in sizes) {
      expect(dxf, contains('Size: $s'));
    }
  });

  testWidgets('a garment drawn by hand graded for every size', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    final engine = Engine.open(
      path: await store.create(name: 'Drawn', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> step) =>
        jsonDecode(engine.run(stepJson: jsonEncode(step)));
    Future<void> settle() async {
      for (var i = 0; i < 12; i++) {
        await tester.pump(const Duration(milliseconds: 50));
      }
    }

    run({
      'type': 'grading.use_chart',
      'chart': 'women',
      'from': '36',
      'to': '44',
      'base': '40',
    });
    for (final (name, x, angle) in [('Front', 0, 0), ('Back', 700, 180)]) {
      run({
        'type': 'panel.create_rect',
        'name': name,
        'origin': [x, 0],
        'width': 480,
        'height': 500,
      });
      final piece = (run({'type': 'panel.list'}) as List).last as Map;
      run({
        'type': 'panel.place',
        'panel': piece['id'],
        'around': 'body',
        'angle_deg': angle,
        'top_cm': 125,
      });
    }
    File('$dir/tour-seen').createSync();
    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    await settle();

    // The garment is named as not graded, with the button that grades it.
    final grade = find.byKey(const Key('sizes-grade'));
    await tester.ensureVisible(grade);
    await settle();
    expect(find.byKey(const Key('sizes-ungraded')), findsOneWidget);
    await tester.tap(grade);
    await settle();
    expect(grade, findsNothing);
    expect(find.byKey(const Key('sizes-ungraded')), findsNothing);
    expect(find.text('2 pieces graded.'), findsOneWidget);
    expect((run({'type': 'grading.check'}) as Map)['ungraded'], isEmpty);

    // One piece told to keep its width.
    final front = (run({'type': 'panel.list'}) as List).first as Map;
    Map piece() => run({'type': 'panel.get', 'panel': front['id']}) as Map;
    expect(piece()['keeps_width'], isFalse);
    // Click its middle on the board.
    final board = tester.getRect(
      find.byWidgetPredicate((w) => w is RustView && w.kind == ViewKind.board),
    );
    final ratio = RustView.pixelRatio(tester.view.devicePixelRatio);
    for (var view = 0; view < 8; view++) {
      final px = engine.toView(view: view, xMm: 240, yMm: 250);
      if (px == null) continue;
      final at = board.topLeft + Offset(px[0], px[1]) / ratio;
      if (!board.contains(at)) continue;
      await tester.tapAt(at);
      await settle();
      if (engine.selection().contains(front['id'])) break;
    }
    expect(engine.selection(), [front['id']]);
    final keeps = find.byKey(const Key('keeps-width'));
    await tester.ensureVisible(keeps);
    await settle();
    await tester.tap(keeps);
    await settle();
    expect(piece()['keeps_width'], isTrue);
  });
}
