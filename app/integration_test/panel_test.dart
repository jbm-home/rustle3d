// The right panel (spec 63): the garments listed with their pieces, folded
// one by one or all at once, their menus, and the settings of what is
// picked.

import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart' show listEquals;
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

/// An outfit of a skirt and a garment of one piece, opened in the app.
class Outfit {
  Outfit(this.tester);

  final WidgetTester tester;
  late final String dir;
  late final Engine engine;

  dynamic run(Map<String, Object?> step) =>
      jsonDecode(engine.run(stepJson: jsonEncode(step)));

  List<Map> get garments =>
      (run({'type': 'project.summary'})['garments'] as List).cast<Map>();
  List<Map> get panels =>
      (run({'type': 'project.summary'})['panels'] as List).cast<Map>();
  List<String> piecesOf(String garment) => [
    for (final p in panels)
      if (p['garment'] == garment) p['id'] as String,
  ];

  Future<void> frames([int n = 12]) async {
    for (var i = 0; i < n; i++) {
      await tester.pump(const Duration(milliseconds: 40));
    }
  }

  Future<void> tap(String key, {int buttons = kPrimaryButton}) async {
    final target = find.byKey(ValueKey(key));
    await tester.ensureVisible(target);
    await frames(2);
    await tester.tap(target, buttons: buttons);
    await frames();
  }

  /// Click the board at a point of the pattern (mm), on [piece]; the
  /// view's id is found by trying the few there are.
  Future<void> clickBoard(double x, double y, String piece) async {
    final board = tester.getRect(
      find.byWidgetPredicate((w) => w is RustView && w.kind == ViewKind.board),
    );
    final ratio = RustView.pixelRatio(tester.view.devicePixelRatio);
    for (var view = 0; view < 8; view++) {
      final px = engine.toView(view: view, xMm: x, yMm: y);
      if (px == null) continue;
      final at = board.topLeft + Offset(px[0], px[1]) / ratio;
      if (!board.contains(at)) continue;
      await tester.tapAt(at);
      await frames();
      if (engine.selection().contains(piece)) return;
    }
  }

  Future<void> open() async {
    dir = Directory.systemTemp.createTempSync('r3d').path;
    File('$dir/tour-seen').createSync();
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    engine = Engine.open(
      path: await store.create(
        name: 'Outfit',
        body: store.standardBody(),
        template: 'a_line_skirt',
      ),
    );
    run({'type': 'garment.add', 'name': 'Cape'});
    final cape = garments.last['id'];
    final piece = run({
      'type': 'panel.create_rect',
      'name': 'Yoke',
      'origin': [3000, 0],
      'width': 300,
      'height': 200,
    })['created'][0];
    run({'type': 'panel.set_garment', 'panel': piece, 'garment': cape});
    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    for (var i = 0; i < 400; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames(5);
    // The cape is beside what the board shows.
    await tap('fitBoard');
  }
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('the garments fold, and their pieces are picked there', (
    tester,
  ) async {
    final o = Outfit(tester);
    await o.open();
    final [skirt, cape] = [for (final g in o.garments) g['id'] as String];
    final piece = o.piecesOf(skirt).first;
    final yoke = o.piecesOf(cape).single;
    Finder line(String id) => find.byKey(ValueKey('pieceLine:$id'));

    // They come folded; all unfold, then fold, at once.
    expect(line(piece), findsNothing);
    await o.tap('foldAll');
    expect(line(piece), findsOneWidget);
    expect(line(yoke), findsOneWidget);
    // The skirt's mirror copy has its sign.
    expect(find.byIcon(Icons.flip_rounded), findsWidgets);
    await o.tap('foldAll');
    expect(line(piece), findsNothing);
    expect(line(yoke), findsNothing);

    // A piece selected elsewhere shows: its garment alone unfolds.
    await o.clickBoard(3150, 100, yoke);
    expect(o.engine.selection(), [yoke]);
    expect(line(yoke), findsOneWidget);
    if (line(piece).evaluate().isEmpty) await o.tap('garmentFold:$skirt');
    expect(line(piece), findsOneWidget);

    // A click selects a piece alone; Ctrl (⌘) adds one; again, it goes.
    await o.tap('pieceLine:$piece');
    expect(o.engine.selection(), [piece]);
    expect(find.byKey(const Key('seam-allowance')), findsOneWidget);
    final other = o.piecesOf(skirt)[1];
    final key = Platform.isMacOS
        ? LogicalKeyboardKey.metaLeft
        : LogicalKeyboardKey.controlLeft;
    await tester.sendKeyDownEvent(key);
    await o.tap('pieceLine:$other');
    expect(o.engine.selection(), [piece, other]);
    await o.tap('pieceLine:$other');
    await tester.sendKeyUpEvent(key);
    expect(o.engine.selection(), [piece]);
    await o.tap('pieceLine:$piece');
    expect(o.engine.selection(), isEmpty);
  });

  testWidgets('a garment picked, its menu, and the Delete key', (tester) async {
    final o = Outfit(tester);
    await o.open();
    final [skirt, cape] = [for (final g in o.garments) g['id'] as String];

    // The project's settings, then the garment's, and back.
    expect(find.text('Add a size range'), findsOneWidget);
    await o.tap('garmentLine:$cape');
    expect(find.text('Add a size range'), findsNothing);
    expect(find.byKey(const Key('fabric')), findsOneWidget);

    // Delete never deletes a garment.
    await tester.sendKeyEvent(LogicalKeyboardKey.delete);
    await o.frames();
    expect(o.garments, hasLength(2));
    await o.tap('garmentLine:$cape');
    expect(find.text('Add a size range'), findsOneWidget);

    // The layers, from ⋯; one step to undo.
    await o.tap('garmentMenu:$cape');
    await o.tap('wearUnder:$cape');
    expect([for (final g in o.garments) g['id']], [cape, skirt]);
    o.run({'type': 'history.undo'});
    expect([for (final g in o.garments) g['id']], [skirt, cape]);

    // Renamed from a right click.
    await o.tap('garmentLine:$cape', buttons: kSecondaryButton);
    await o.tap('renameGarment:$cape');
    await tester.enterText(find.byKey(const Key('piece-name-field')), 'Shawl');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await o.frames();
    expect(o.garments.last['name'], 'Shawl');

    // Its piece moved to the skirt.
    final yoke = o.piecesOf(cape).single;
    await o.tap('garmentFold:$cape');
    await o.tap('pieceMenu:$yoke');
    await o.tap('moveTo:$skirt');
    expect(o.piecesOf(skirt), contains(yoke));

    // A blank garment is picked once added.
    await o.tap('addGarment');
    await o.tap('blankGarment');
    expect(o.garments, hasLength(3));
    expect(find.byKey(const Key('fabric')), findsOneWidget);
    expect(find.text('Garment 3'), findsNWidgets(2));
  });

  testWidgets('the tabs of what is picked, one row open at a time', (
    tester,
  ) async {
    final o = Outfit(tester);
    await o.open();
    final [skirt, cape] = [for (final g in o.garments) g['id'] as String];
    final piece = o.piecesOf(skirt).first;
    final yoke = o.piecesOf(cape).single;
    Finder tab(String id) => find.byKey(ValueKey('tab_$id'));

    // The project's tabs, and the tab found again after a garment.
    await o.tap('tab_variables');
    expect(find.byKey(const Key('add-variable')), findsOneWidget);
    await o.tap('garmentLine:$skirt');
    expect(tab('variables'), findsNothing);
    await o.tap('tab_buying');
    expect(find.byKey(const Key('fabric')), findsNothing);
    await o.tap('garmentLine:$cape');
    expect(find.byKey(const Key('fabric')), findsNothing);
    await o.tap('garmentLine:$cape');
    expect(find.byKey(const Key('add-variable')), findsOneWidget);

    // A piece without buttons, zippers or details has no tab for them.
    await o.tap('garmentFold:$skirt');
    await o.tap('pieceLine:$piece');
    expect(tab('details'), findsNothing);
    expect(tab('placement'), findsOneWidget);

    // A row's slider shows under it alone, and moves its value.
    expect(find.byType(Slider), findsNothing);
    await tester.tap(find.text('Seam allowance'));
    await o.frames();
    expect(find.byType(Slider), findsOneWidget);
    await tester.tap(find.text('Grainline'));
    await o.frames();
    expect(find.byType(Slider), findsOneWidget);
    double allowance(String id) =>
        (o.run({'type': 'panel.get', 'panel': id})['seam_allowance_mm'] as num)
            .toDouble();
    Finder field() => find.descendant(
      of: find.byKey(const Key('seam-allowance')),
      matching: find.byType(TextField),
    );
    await tester.enterText(field(), '15');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await o.frames();
    expect(allowance(piece), 15);

    // Two pieces with two seam allowances: none shown; one typed is set on
    // both, in one step to undo.
    final before = allowance(yoke);
    final key = Platform.isMacOS
        ? LogicalKeyboardKey.metaLeft
        : LogicalKeyboardKey.controlLeft;
    await o.tap('garmentFold:$cape');
    await tester.sendKeyDownEvent(key);
    await o.tap('pieceLine:$yoke');
    await tester.sendKeyUpEvent(key);
    expect(find.text('2 pieces'), findsOneWidget);
    expect(tester.widget<TextField>(field()).controller!.text, isEmpty);
    await tester.enterText(field(), '12');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await o.frames();
    expect([allowance(piece), allowance(yoke)], [12, 12]);
    o.run({'type': 'history.undo'});
    expect([allowance(piece), allowance(yoke)], [15, before]);

    // The garment over the piece's name leads to its settings.
    await o.tap('pieceLine:$yoke');
    await o.tap('piece-garment');
    expect(o.engine.selection(), isEmpty);
    expect(tab('buying'), findsOneWidget);
  });

  testWidgets('a size typed for the body waits for Apply', (tester) async {
    final o = Outfit(tester);
    await o.open();
    final skirt = o.garments.first['id'] as String;
    double height() =>
        (o.run({'type': 'avatar.get'})['body']['height_cm'] as num).toDouble();
    final before = height();
    final field = find.byKey(const Key('body_height_cm'));
    String shown() => tester.widget<TextField>(field).controller!.text;
    final apply = find.byKey(const Key('bodyApply'));

    // The body's line, first in the list; Delete deletes nothing.
    await o.tap('bodyLine');
    expect(find.byKey(const Key('bodyImport')), findsOneWidget);
    expect(field, findsOneWidget);
    expect(apply, findsNothing);
    await tester.sendKeyEvent(LogicalKeyboardKey.delete);
    await o.frames();
    expect(o.garments, hasLength(2));
    expect(height(), before);

    // Typed, it waits: kept while a garment is looked at, given up on
    // Cancel.
    await tester.ensureVisible(field);
    await tester.enterText(field, '181');
    await o.frames();
    expect(apply, findsOneWidget);
    expect(height(), before);
    await o.tap('garmentLine:$skirt');
    await o.tap('bodyLine');
    expect(shown(), '181');
    await o.tap('bodyCancel');
    expect(shown(), before.toStringAsFixed(0));
    expect(apply, findsNothing);

    // Applied, then undone: the field follows.
    await tester.ensureVisible(field);
    await tester.enterText(field, '181');
    await o.frames();
    await tester.tap(apply);
    for (var i = 0; i < 400; i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 20)),
      );
      await o.frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await o.frames();
    expect(height(), 181);
    expect(apply, findsNothing);
    await tester.tap(find.byIcon(Icons.undo_rounded));
    await o.frames();
    expect(height(), before);
    expect(shown(), before.toStringAsFixed(0));
  });

  testWidgets('an object instead of a body, then worn again', (tester) async {
    final o = Outfit(tester);
    await o.open();
    await o.tap('bodyMenu');
    await o.tap('body_object');
    expect(o.run({'type': 'project.summary'})['object'], isNotNull);
    await o.tap('bodyLine');
    expect(find.byKey(const Key('stuffing')), findsOneWidget);
    await o.tap('bodyMenu');
    await tester.tap(find.byKey(const ValueKey('body_wear')));
    for (var i = 0; i < 400; i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 20)),
      );
      await o.frames(1);
      if (o.run({'type': 'project.summary'})['object'] == null &&
          find.byType(ModalBarrier).evaluate().isEmpty) {
        break;
      }
    }
    await o.frames();
    expect(find.byKey(const Key('body_height_cm')), findsOneWidget);
  });

  testWidgets('one eye shows or hides every garment', (tester) async {
    final o = Outfit(tester);
    await o.open();
    final ids = [for (final g in o.garments) g['id'] as String];
    List<bool> hidden() => [
      for (final id in ids) o.engine.garmentHidden(garment: id),
    ];
    // One hidden: they all come back, then all go.
    await o.tap('garmentHide:${ids.first}');
    expect(hidden(), [true, false]);
    await o.tap('hideAll');
    expect(hidden(), [false, false]);
    await o.tap('hideAll');
    expect(hidden(), [true, true]);
    await o.tap('hideAll');
    expect(hidden(), [false, false]);
  });

  testWidgets('the body\'s head on its line follows its look', (tester) async {
    final o = Outfit(tester);
    await o.open();
    final picture = find.descendant(
      of: find.byKey(const ValueKey('bodyPortrait')),
      matching: find.byType(Image),
    );
    List<int>? shown() => picture.evaluate().isEmpty
        ? null
        : (tester.widget<Image>(picture).image as MemoryImage).bytes;
    Future<void> until(bool Function() done) async {
      for (var i = 0; i < 200 && !done(); i++) {
        await o.frames(1);
      }
      expect(done(), isTrue);
    }

    await until(() => shown() != null);
    final grey = shown();
    await o.tap('bodyLine');
    await o.tap('tab_look');
    await tester.tap(find.byKey(const Key('skin_tan')));
    await until(() => !listEquals(shown(), grey));
  });

  testWidgets('keys typed in a field stay in it', (tester) async {
    final o = Outfit(tester);
    await o.open();
    final [_, cape] = [for (final g in o.garments) g['id'] as String];
    final pieces = o.panels.length;

    /// Backspace, Delete, a tool's letter and Undo, in [field]: they edit
    /// its text, and leave the pattern alone.
    Future<void> typeIn(Finder field) async {
      await tester.ensureVisible(field);
      await o.frames();
      await tester.tap(field);
      await o.frames();
      await tester.enterText(field, '123');
      final text = tester.widget<TextField>(field).controller!;
      await tester.sendKeyEvent(LogicalKeyboardKey.backspace);
      await o.frames();
      expect(text.text, '12');
      text.selection = const TextSelection.collapsed(offset: 0);
      await tester.sendKeyEvent(LogicalKeyboardKey.delete);
      await o.frames();
      expect(text.text, '2');
      await tester.sendKeyEvent(LogicalKeyboardKey.keyR);
      await tester.sendKeyDownEvent(LogicalKeyboardKey.control);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyZ);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.control);
      await o.frames();
      expect(o.panels.length, pieces);
    }

    Finder inside(Finder of) =>
        find.descendant(of: of, matching: find.byType(TextField));

    // The body's: a size, a measurement, a preset's name.
    await o.tap('bodyLine');
    await typeIn(find.byKey(const Key('body_height_cm')));
    await tester.tap(find.byKey(const Key('bodyCancel')));
    await o.frames();
    final save = find.byIcon(Icons.bookmark_add_outlined);
    await tester.ensureVisible(save);
    await o.frames();
    await tester.tap(save);
    await o.frames();
    await typeIn(find.byKey(const Key('presetName')));
    await o.tap('tab_measures');
    await typeIn(find.byKey(const Key('measure_neck')));

    // A garment's, a piece's name: the piece selected stays.
    await o.tap('garmentLine:$cape');
    await o.tap('tab_buying');
    await typeIn(find.byKey(const Key('garment-notes')));
    await typeIn(inside(find.byKey(const Key('fabric-weight'))));
    await o.tap('garmentFold:$cape');
    await o.tap('pieceLine:${o.piecesOf(cape).single}');
    await tester.tap(find.byIcon(Icons.edit_outlined).first);
    await o.frames();
    await typeIn(find.byKey(const Key('piece-name-field')));
  });

  testWidgets('lines dragged: a layer, a piece moved', (tester) async {
    final o = Outfit(tester);
    await o.open();
    final [skirt, cape] = [for (final g in o.garments) g['id'] as String];
    Rect line(String key) => tester.getRect(find.byKey(ValueKey(key)));
    Future<void> drag(Offset from, Offset to) async {
      final mouse = await tester.startGesture(
        from,
        kind: PointerDeviceKind.mouse,
      );
      for (var i = 1; i <= 10; i++) {
        await mouse.moveTo(Offset.lerp(from, to, i / 10)!);
        await o.frames(1);
      }
      await mouse.up();
      await o.frames();
    }

    // The skirt let go under the cape's middle: worn over it, one step.
    final under = line('garmentLine:$cape');
    await drag(
      line('garmentLine:$skirt').center,
      under.center + const Offset(0, 10),
    );
    expect([for (final g in o.garments) g['id']], [cape, skirt]);
    o.run({'type': 'history.undo'});
    expect([for (final g in o.garments) g['id']], [skirt, cape]);
    await o.tap('garmentLine:$cape');

    // Let go where it was, nothing changes; nor over the body.
    await drag(
      line('garmentLine:$cape').center,
      line('garmentLine:$skirt').center + const Offset(0, 10),
    );
    await drag(line('garmentLine:$cape').center, line('bodyLine').center);
    expect([for (final g in o.garments) g['id']], [skirt, cape]);

    // The cape's piece let go on the skirt.
    final yoke = o.piecesOf(cape).single;
    await o.tap('garmentFold:$cape');
    await drag(
      line('pieceLine:$yoke').center,
      line('garmentLine:$skirt').center,
    );
    expect(o.piecesOf(skirt), contains(yoke));
    expect(o.piecesOf(cape), isEmpty);
  });

  testWidgets('its width, divider and folding are found again', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    File('$dir/tour-seen').createSync();
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    await store.create(
      name: 'Kept',
      body: store.standardBody(),
      template: 'a_line_skirt',
    );
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    final list = find.byKey(const Key('garment-list'));
    Future<void> open() async {
      await tester.pumpWidget(const SizedBox());
      await tester.pumpWidget(Rustle3dApp(store: store));
      for (var i = 0; i < 100 && find.text('Kept').evaluate().isEmpty; i++) {
        await frames(1);
      }
      await tester.tap(find.text('Kept').first);
      for (var i = 0; i < 400; i++) {
        await frames(1);
        if (list.evaluate().isNotEmpty &&
            find.byType(ModalBarrier).evaluate().length <= 1) {
          break;
        }
      }
      await frames(20);
    }

    Future<void> drag(String key, Offset by) async {
      final edge = find.byKey(ValueKey(key));
      final mouse = await tester.startGesture(
        tester.getCenter(edge),
        kind: PointerDeviceKind.mouse,
      );
      for (var i = 0; i < 10; i++) {
        await mouse.moveBy(by / 10);
        await frames(1);
      }
      await mouse.up();
      await frames();
    }

    await open();
    final width = tester.getSize(list).width;
    final piece = find.byWidgetPredicate(
      (w) => switch (w.key) {
        ValueKey(:final String value) => value.startsWith('pieceLine:'),
        _ => false,
      },
    );
    expect(piece, findsNothing);
    await tester.tap(find.byKey(const ValueKey('foldAll')));
    await frames();
    expect(piece, findsWidgets);
    await drag('panelEdge', const Offset(-60, 0));
    expect(tester.getSize(list).width, closeTo(width + 60, 1));
    // No wider than 420, whatever the pointer does.
    await drag('panelEdge', const Offset(-300, 0));
    expect(tester.getSize(list).width, closeTo(width + 120, 1));
    final edge = tester.getCenter(find.byKey(const ValueKey('listEdge'))).dy;
    await drag('listEdge', const Offset(0, 60));
    final lower = tester.getCenter(find.byKey(const ValueKey('listEdge'))).dy;
    expect(lower, closeTo(edge + 60, 1));

    await open();
    expect(piece, findsWidgets);
    expect(tester.getSize(list).width, closeTo(width + 120, 1));
    expect(
      tester.getCenter(find.byKey(const ValueKey('listEdge'))).dy,
      closeTo(lower, 1),
    );
  });
}
