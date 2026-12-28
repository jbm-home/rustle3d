// Trims (spec 26): the Button tool adds a button and its buttonhole with
// two clicks; the piece's card unbuttons it and opens a zipper. The Zipper
// tool runs one over the seams between pieces (spec 76).

import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/design/dialog.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';
import 'package:rustle3d/src/views/rust_view.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('a button in two clicks, unbuttoned, a zipper opened', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final engine = Engine.open(
      path: await store.create(name: 'Fronts', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    final left = run({
      'type': 'panel.create_rect',
      'name': 'Left',
      'origin': [0, 0],
      'width': 200,
      'height': 400,
    })['created'];
    final right = run({
      'type': 'panel.create_rect',
      'name': 'Right',
      'origin': [300, 0],
      'width': 200,
      'height': 400,
    })['created'];
    // A zipper between the left piece's right side and the right one's
    // left side, closed.
    run({
      'type': 'zipper.add',
      'a': {'edge': left[6]},
      'b': {'edge': right[8]},
    });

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
    final board = tester.getRect(
      find.byWidgetPredicate((w) => w is RustView && w.kind == ViewKind.board),
    );
    final ratio = RustView.pixelRatio(tester.view.devicePixelRatio);
    Offset onBoard(num x, num y) {
      for (var view = 0; view < 8; view++) {
        final px = engine.toView(
          view: view,
          xMm: x.toDouble(),
          yMm: y.toDouble(),
        );
        if (px == null) continue;
        final p = board.topLeft + Offset(px[0], px[1]) / ratio;
        if (board.contains(p)) return p;
      }
      throw StateError('($x, $y) is not on the board');
    }

    Map trims() => run({'type': 'trim.list'}) as Map;

    // The Button tool, from the rail's Trims menu: where the button goes,
    // then where it buttons.
    final trimsGroup = find.byIcon(Icons.radio_button_checked_rounded).first;
    await tester.ensureVisible(trimsGroup);
    await frames(3);
    await tester.tap(trimsGroup);
    await frames(5);
    await tester.tap(find.text('Button').last);
    await frames(5);
    await tester.tapAt(onBoard(150, 200));
    await frames(3);
    await tester.tapAt(onBoard(350, 200));
    await frames(5);
    final buttons = trims()['buttons'] as List;
    expect(buttons, hasLength(1));
    final button = buttons.single as Map;
    expect(button['panel'], left[0]);
    expect(button['hole_panel'], right[0]);
    expect(button['closed'], true);

    // The right piece is selected: its card unbuttons the button.
    await tester.tap(find.byKey(const ValueKey('tab_details')));
    await frames();
    final buttoned = find.byKey(ValueKey('buttoned-${button['id']}'));
    await tester.ensureVisible(buttoned);
    await frames();
    await tester.tap(buttoned);
    await frames();
    expect((trims()['buttons'] as List).single['closed'], false);

    // And opens the zipper 5 cm from the top.
    final zipper = (trims()['zippers'] as List).single as Map;
    final open = find.byKey(ValueKey('zipper-open-${zipper['id']}'));
    await tester.ensureVisible(open);
    await frames();
    await tester.enterText(open, '5');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await frames();
    expect((trims()['zippers'] as List).single['open_mm'], 50.0);
  });

  testWidgets('one zipper over the seams across both backs', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final engine = Engine.open(
      path: await store.create(name: 'Backs', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    List piece(String name, num x, num y, num height) =>
        run({
              'type': 'panel.create_rect',
              'name': name,
              'origin': [x, y],
              'width': 200,
              'height': height,
            })['created']
            as List;
    // Two halves, each a skirt and a bodice sewn at the waist, 6 mm
    // higher on the right.
    final skirts = [piece('SL', 0, 0, 300), piece('SR', 300, 0, 306)];
    final bodices = [piece('BL', 0, 350, 200), piece('BR', 300, 350, 200)];
    for (final i in [0, 1]) {
      run({
        'type': 'seam.add',
        'a': {'edge': skirts[i][7]},
        'b': {'edge': bodices[i][5]},
      });
    }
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

    List zippers() => (run({'type': 'trim.list'}) as Map)['zippers'] as List;

    final group = find.byIcon(Icons.radio_button_checked_rounded).first;
    await tester.ensureVisible(group);
    await frames(3);
    await tester.tap(group);
    await frames(5);
    await tester.tap(find.text('Zipper').last);
    await frames(5);
    // Off the pattern, by its title.
    final title = find.descendant(
      of: find.byType(AppDialog),
      matching: find.byType(Text),
    );
    await tester.drag(title.first, const Offset(2000, 2000));
    await frames(3);
    final add = find.widgetWithText(FilledButton, 'Add');
    bool canAdd() => tester.widget<FilledButton>(add).onPressed != null;
    Future<void> click(double x, double y) async {
      await tester.tapAt(onBoard(x, y));
      await frames(5);
    }

    // The left side, its upper edge first; then the right one's bodice
    // alone, and its skirt.
    await click(200, 450);
    await click(200, 150);
    await tester.tap(find.byKey(const Key('pick-1')));
    await frames(3);
    expect(canAdd(), isFalse);
    await click(300, 450);
    await click(300, 150);
    expect(canAdd(), isTrue);
    await tester.tap(add);
    await frames();
    final zipper = zippers().single as Map;
    expect(zipper['length_mm'], 500.0);
    expect((zipper['a'] as List).first['edges'], [skirts[0][6]]);
    expect((zipper['b'] as List).first['edges'], [skirts[1][8]]);
    expect(zipper['panels'], hasLength(4));
    expect(find.textContaining('6 mm apart'), findsWidgets);

    // Two zippers end to end, joined from the skirt's card.
    run({'type': 'zipper.remove', 'zipper': zipper['id']});
    for (final (i, halves) in [skirts, bodices].indexed) {
      run({
        'type': 'zipper.add',
        'a': {'edge': halves[0][6]},
        'b': {'edge': halves[1][8], 'reversed': true},
        'open_mm': i * 40,
      });
    }
    expect(zippers(), hasLength(2));
    engine.select(panels: [skirts[0][0] as String]);
    await click(100, 100);
    await tester.tap(find.byKey(const ValueKey('tab_details')));
    await frames();
    final join = find.byIcon(Icons.link_rounded).last;
    await tester.ensureVisible(join);
    await frames();
    await tester.tap(join);
    await frames();
    expect(zippers().single['length_mm'], 500.0);
    expect(zippers().single['open_mm'], 40.0);
  });
}
