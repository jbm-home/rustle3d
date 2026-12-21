// An image on a piece (spec 66): a logo on a T-shirt's front is picked on
// the board, dragged, resized and turned by its frame, one undo step each;
// its settings are typed in the piece's Fabric tab; Delete removes it.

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

/// A 64 × 32 PNG: a red disc on a transparent ground.
Uint8List _logo() {
  int crc(List<int> bytes) {
    var c = 0xFFFFFFFF;
    for (final b in bytes) {
      c ^= b;
      for (var k = 0; k < 8; k++) {
        c = c & 1 != 0 ? 0xEDB88320 ^ (c >> 1) : c >> 1;
      }
    }
    return c ^ 0xFFFFFFFF;
  }

  List<int> u32(int v) => [v >> 24 & 255, v >> 16 & 255, v >> 8 & 255, v & 255];
  List<int> chunk(String name, List<int> data) {
    final body = [...ascii.encode(name), ...data];
    return [...u32(data.length), ...body, ...u32(crc(body))];
  }

  final rows = <int>[];
  for (var y = 0; y < 32; y++) {
    rows.add(0);
    for (var x = 0; x < 64; x++) {
      final (dx, dy) = ((x - 31.5) / 32, (y - 15.5) / 16);
      rows.addAll(dx * dx + dy * dy < 1 ? [220, 30, 30, 255] : [0, 0, 0, 0]);
    }
  }
  return Uint8List.fromList([
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, //
    ...chunk('IHDR', [...u32(64), ...u32(32), 8, 6, 0, 0, 0]),
    ...chunk('IDAT', zlib.encode(rows)),
    ...chunk('IEND', const []),
  ]);
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('a logo moved, resized, turned and removed', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final file = File('$dir/logo.png')..writeAsBytesSync(_logo());
    final engine = Engine.open(
      path: await store.create(name: 'Shirt', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    run({'type': 'template.apply', 'template': 't_shirt'});
    final front = (run({'type': 'project.summary'})['panels'] as List)
        .firstWhere((p) => (p['name'] as String).startsWith('Front'))['id'];
    final path = await engine.adoptTexture(path: file.path);
    expect(engine.imageAspect(path: path), 0.5);
    expect(engine.imageThumbnail(path: path), isNotEmpty);
    expect(engine.imageThumbnail(path: 'textures/none.png'), isEmpty);
    final id =
        run({
              'type': 'image.add',
              'panel': front,
              'file': path,
              'width_mm': 160,
            })['created'][0]
            as String;
    Map image() =>
        (run({'type': 'detail.list'})['images'] as List).single as Map;
    int steps() => (run({'type': 'history.list'})['steps'] as List).length;

    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    for (var i = 0; i < 600; i++) {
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

    Future<void> drag(Offset from, Offset by) async {
      final g = await tester.startGesture(from);
      await frames(1);
      for (var i = 1; i <= 6; i++) {
        await g.moveTo(from + by * (i / 6));
        await frames(1);
      }
      await g.up();
      await frames(3);
    }

    (double, double) at() => (
      (image()['at'][0] as num).toDouble(),
      (image()['at'][1] as num).toDouble(),
    );

    // The piece selected, a click on the logo picks it: its settings show.
    final (x, y) = at();
    await tester.tapAt(onBoard(x, y - 150));
    await frames(3);
    expect(engine.selection(), [front]);
    expect(find.byKey(const ValueKey('image-width')), findsNothing);
    await tester.tapAt(onBoard(x, y));
    await frames();
    expect(find.byKey(const ValueKey('image-width')), findsOneWidget);
    expect(at(), (x, y));

    // Dragged: one step, the piece stays.
    final before = steps();
    await drag(onBoard(x, y), const Offset(20, -15));
    final (mx, my) = at();
    expect(mx, greaterThan(x + 5));
    expect(my, greaterThan(y + 5));
    expect(steps(), before + 1);
    expect(engine.selection(), [front]);

    // A corner, from the opposite one: smaller, the proportions kept.
    final corner = onBoard(mx + 80, my + 40);
    await drag(corner, onBoard(mx + 40, my + 20) - corner);
    expect(image()['width_mm'], closeTo(120, 2));
    expect(image()['height_mm'], isNull);
    expect(at().$1, closeTo(mx - 20, 1));
    expect(steps(), before + 2);

    // The round handle: a quarter turn anticlockwise.
    final middle = onBoard(at().$1, at().$2);
    final top = onBoard(at().$1, at().$2 + 30);
    final handle = top - const Offset(0, 28);
    await drag(handle, Offset(-(middle - handle).dy, (middle - handle).dy));
    expect(image()['angle_deg'], closeTo(90, 1));

    // The width typed in the panel.
    final width = find.byKey(const ValueKey('image-width'));
    await tester.ensureVisible(width);
    await frames();
    await tester.enterText(width, '9');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await frames();
    expect(image()['width_mm'], 90.0);

    // Esc leaves it, its line picks it again, Delete removes it only.
    FocusManager.instance.primaryFocus?.unfocus();
    await tester.tapAt(onBoard(at().$1, at().$2));
    await frames();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await frames(3);
    expect(find.byKey(const ValueKey('image-width')), findsNothing);
    final line = find.byKey(ValueKey('image-$id'));
    await tester.ensureVisible(line);
    await frames();
    await tester.tap(line);
    await frames();
    expect(find.byKey(const ValueKey('image-width')), findsOneWidget);
    await tester.tapAt(onBoard(at().$1, at().$2));
    await frames();
    await tester.sendKeyEvent(LogicalKeyboardKey.delete);
    await frames();
    expect(run({'type': 'detail.list'})['images'], isEmpty);
    expect(run({'type': 'panel.get', 'panel': front})['id'], front);
  });
}
