// Picking from a tool's dialog (spec 71): edges and pieces clicked on the
// board and in 3D while the dialog is open.

import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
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

  testWidgets('a tool picks from its dialog', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final engine = Engine.open(
      path: await store.create(name: 'Two', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    final pieces = <String>[];
    for (final (name, x, angle) in [('Front', 0, 0), ('Back', 600, 180)]) {
      final made = run({
        'type': 'panel.create_rect',
        'name': name,
        'origin': [x, 0],
        'width': 500,
        'height': 500,
      })['created'];
      pieces.add(made[0] as String);
      run({
        'type': 'panel.place',
        'panel': made[0],
        'angle_deg': angle,
        'top_cm': 128,
      });
    }
    // The front's right edge is sewn to the back's left one.
    String edgeAt(int piece, double x, double y) =>
        (run({'type': 'panel.get', 'panel': pieces[piece]})['edges'] as List)
                .firstWhere((e) {
                  final [ax, ay] = (e['start']['pos'] as List).cast<num>();
                  final [bx, by] = (e['end']['pos'] as List).cast<num>();
                  return (ax + bx) / 2 == x && (ay + by) / 2 == y;
                })['id']
            as String;
    run({
      'type': 'seam.add',
      'a': {'edge': edgeAt(0, 500, 250)},
      'b': {'edge': edgeAt(1, 600, 250)},
    });

    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 5]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    for (var i = 0; i < 400; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames();
    Rect rectOf(ViewKind kind) => tester.getRect(
      find.byWidgetPredicate((w) => w is RustView && w.kind == kind),
    );
    final ratio = RustView.pixelRatio(tester.view.devicePixelRatio);
    Offset onBoard(double x, double y) {
      final board = rectOf(ViewKind.board);
      for (var view = 0; view < 8; view++) {
        final px = engine.toView(view: view, xMm: x, yMm: y);
        if (px == null) continue;
        final p = board.topLeft + Offset(px[0], px[1]) / ratio;
        if (board.contains(p)) return p;
      }
      throw StateError('($x, $y) is not on the board');
    }

    Future<void> click(double x, double y) async {
      await tester.tapAt(onBoard(x, y));
      await frames();
    }

    Future<void> open(String tool) async {
      final button = find.byKey(ValueKey('bar_$tool'));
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
    }

    Future<void> escape() async {
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await frames();
    }

    bool can(Finder button) =>
        tester.widget<FilledButton>(button).onPressed != null;
    int steps() => run({'type': 'history.list'})['at'] as int;
    final problem = find.byKey(const Key('pick-problem'));
    final add = find.byKey(const Key('binding-add'));
    final create = find.widgetWithText(FilledButton, 'Create');
    final before = run({'type': 'panel.get', 'panel': pieces[0]});
    final done = steps();

    // Nothing picked: the bar shows the tools, which start empty.
    await open('binding');
    expect(find.text('Click edges on the pattern'), findsOneWidget);
    expect(can(add), isFalse);
    await click(0, 250);
    await click(250, 500);
    expect(find.text('2 selected'), findsOneWidget);
    expect(can(add), isTrue);
    await click(250, 500);
    expect(find.text('1 selected'), findsOneWidget);
    // Beside everything.
    await click(550, 480);
    expect(find.text('1 selected'), findsOneWidget);
    await tester.tap(find.byKey(const Key('pick-empty-0')));
    await frames();
    expect(can(add), isFalse);

    // Sewn: refused at the click, the others stay, until the next click.
    await click(0, 250);
    await click(500, 250);
    expect(problem, findsOneWidget);
    expect(find.text('1 selected'), findsOneWidget);
    expect(can(add), isTrue);

    // Good one by one, not together, until the edge between them is in.
    await click(1100, 250);
    await tester.tap(find.byKey(const Key('binding-follow')));
    await frames();
    expect(find.text('2 selected'), findsOneWidget);
    expect(problem, findsOneWidget);
    expect(can(add), isFalse);
    await click(1100, 250);
    await click(250, 500);
    expect(problem, findsNothing);
    expect(can(add), isTrue);

    // A press on a corner pans; nothing moves, nothing is done.
    await tester.dragFrom(onBoard(0, 500), const Offset(12, 9));
    await frames();
    await escape();
    expect(add, findsNothing);
    expect(engine.selectedEdges(), isEmpty);
    expect(engine.selection(), isEmpty);
    expect(run({'type': 'panel.get', 'panel': pieces[0]}), before);
    expect(steps(), done);

    // What was picked is in the dialog, and picked again on Cancel.
    await click(250, 500);
    final top = engine.selectedEdges();
    expect(top, [edgeAt(0, 250, 500)]);
    await open('elastic');
    expect(find.text('1 selected'), findsOneWidget);
    await click(0, 250);
    await escape();
    expect(engine.selectedEdges(), top);

    // Three elastics, one step.
    List elastics() => run({'type': 'detail.list'})['elastics'] as List;
    await open('elastic');
    await click(0, 250);
    await click(250, 0);
    expect(find.text('3 selected'), findsOneWidget);
    await tester.tap(create);
    await frames();
    expect(elastics(), hasLength(3));
    expect(steps(), done + 1);
    run({'type': 'history.undo'});
    expect(elastics(), isEmpty);
    engine.select(panels: []);

    // Bands: the edges that follow each other in one, on each piece.
    await click(550, 480);
    await open('interfacing_band');
    await click(0, 250);
    await click(250, 500);
    await click(850, 500);
    await tester.tap(create);
    await frames();
    final bands = run({'type': 'detail.list'})['interfacings'] as List;
    expect(
      [for (final b in bands) (b['area']['edges'] as List).length],
      [2, 1],
    );
    run({'type': 'history.undo'});
    expect(steps(), done);

    // An edge clicked in 3D counts too.
    await click(550, 480);
    await open('topstitch');
    Offset? cloth;
    final garment = rectOf(ViewKind.garment);
    for (var view = 0; view < 8 && cloth == null; view++) {
      if (engine.toView(view: view, xMm: 0, yMm: 0) != null) continue;
      for (var y = 0.0; y < garment.height && cloth == null; y += 4) {
        for (var x = 0.0; x < garment.width / 2; x += 4) {
          try {
            final pick = engine.pickAt(
              view: view,
              x: x * ratio,
              y: y * ratio,
              what: PickKind.edge,
            );
            if (pick != null) {
              cloth = garment.topLeft + Offset(x, y);
              break;
            }
          } on ApiError {
            break; // no such view
          }
        }
      }
    }
    expect(cloth, isNotNull);
    await tester.tapAt(cloth!);
    await frames();
    expect(find.text('1 selected'), findsOneWidget);
    await escape();

    // Pieces: two quilted in one step.
    await open('quilting');
    expect(find.text('Click pieces on the pattern'), findsOneWidget);
    await click(250, 250);
    await click(850, 250);
    expect(find.text('2 selected'), findsOneWidget);
    await tester.tap(create);
    await frames();
    expect(run({'type': 'detail.list'})['quiltings'], hasLength(2));
    expect(steps(), done + 1);
    run({'type': 'history.undo'});
    engine.select(panels: []);

    // Cut out: the piece kept, then the other.
    await click(550, 480);
    await open('join');
    await click(250, 250);
    expect(find.text('Click a piece on the pattern'), findsOneWidget);
    await click(850, 250);
    expect(find.text('Click a piece on the pattern'), findsNothing);
    expect(tester.takeException(), isNull);
  });
}
