// Exports from the app: the pattern, and the garment as the 3D view shows
// it (the running drape).

import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('the pattern and the draped garment export', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    final engine = Engine.open(
      path: await store.create(
        name: 'Skirt',
        body: store.standardBody(),
        template: 'a_line_skirt',
      ),
    );
    await engine.resetSimulation();
    await engine.runSimulation(running: true);
    while (engine.simulationStatus().timeS < 0.2) {
      await tester.pump(const Duration(milliseconds: 50));
    }

    await engine.exportFile(
      format: ExportFormat.glb,
      path: '$dir/a.glb',
      avatar: true,
    );
    final glb = File('$dir/a.glb').readAsBytesSync();
    expect(String.fromCharCodes(glb.sublist(0, 4)), 'glTF');
    // The avatar makes it much larger than the garment alone.
    await engine.exportFile(
      format: ExportFormat.glb,
      path: '$dir/b.glb',
      avatar: false,
    );
    expect(glb.length, greaterThan(File('$dir/b.glb').lengthSync() * 2));

    await engine.exportFile(
      format: ExportFormat.obj,
      path: '$dir/a.obj',
      avatar: false,
    );
    expect(File('$dir/a.obj').readAsStringSync(), contains('o Front'));
    for (final name in ['a.usdz', 'a.usda']) {
      await engine.exportFile(
        format: ExportFormat.usd,
        path: '$dir/$name',
        avatar: true,
      );
    }
    final usdz = File('$dir/a.usdz').readAsBytesSync();
    expect(String.fromCharCodes(usdz.sublist(0, 2)), 'PK');
    expect(File('$dir/a.usda').readAsStringSync(), startsWith('#usda 1.0'));
    for (final (name, avatar) in [('body', true), ('alone', false)]) {
      await engine.exportFile(
        format: ExportFormat.stl,
        path: '$dir/$name.stl',
        avatar: avatar,
      );
    }
    expect(
      File('$dir/body.stl').lengthSync(),
      greaterThan(File('$dir/alone.stl').lengthSync()),
    );
    // Moving: the cloth goes on from the running drape, which is left as
    // it is.
    const raise = Movement(motion: 'raise_arms', seconds: 0.5, fps: 24);
    final watch = Stopwatch()..start();
    await engine.exportFile(
      format: ExportFormat.usd,
      path: '$dir/move.usdc',
      avatar: true,
      movement: raise,
    );
    debugPrint('0.5 s of movement exported in ${watch.elapsedMilliseconds} ms');
    final move = File('$dir/move.usdc').readAsBytesSync();
    expect(String.fromCharCodes(move.sublist(0, 8)), 'PXR-USDC');
    expect(move.length, greaterThan(usdz.length));
    expect(engine.simulationStatus().motion, isNull);
    await expectLater(
      () => engine.exportFile(
        format: ExportFormat.usd,
        path: '$dir/none.usdz',
        avatar: true,
        movement: const Movement(motion: 'walk', seconds: 90, fps: 24),
      ),
      throwsA(isA<ApiError>().having((e) => e.code, 'code', 'invalid.range')),
    );
    await engine.exportFile(
      format: ExportFormat.svg,
      path: '$dir/a.svg',
      avatar: false,
    );
    expect(File('$dir/a.svg').readAsStringSync(), contains('<svg'));

    await expectLater(
      () => engine.exportFile(
        format: ExportFormat.svg,
        path: '$dir/missing/folder/a.svg',
        avatar: false,
      ),
      throwsA(isA<ApiError>().having((e) => e.code, 'code', 'write_failed')),
    );
    await engine.runSimulation(running: false);
  });

  testWidgets('a pattern exported as DXF imports into another project', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    final skirt = Engine.open(
      path: await store.create(
        name: 'Skirt',
        body: store.standardBody(),
        template: 'a_line_skirt',
      ),
    );
    await skirt.exportFile(
      format: ExportFormat.dxf,
      path: '$dir/skirt.dxf',
      avatar: false,
    );
    expect(
      File('$dir/skirt.dxf').readAsStringSync(),
      contains('Piece Name: Front'),
    );

    final path = await store.create(name: 'Other', body: store.standardBody());
    final other = Engine.open(path: path);
    final result =
        jsonDecode(await other.importPattern(path: '$dir/skirt.dxf')) as Map;
    expect(result['scale'], 'file');
    expect((result['panels'] as List).length, greaterThanOrEqualTo(2));
    // The project keeps the file it was made from.
    expect(File('$path/imports/skirt.dxf').existsSync(), isTrue);

    // Units chosen by the user win over the file's.
    final inches = jsonDecode(
      await other.importPattern(path: '$dir/skirt.dxf', units: 'in'),
    ) as Map;
    expect(inches['scale'], 'given');

    await expectLater(
      () => other.importPattern(path: '$dir/missing.svg'),
      throwsA(isA<ApiError>().having((e) => e.code, 'code', 'read_failed')),
    );
  });

  testWidgets('a pattern with sizes goes out and in with its rule table', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    final engine = Engine.open(
      path: await store.create(
        name: 'Skirt',
        body: store.standardBody(),
        template: 'a_line_skirt',
      ),
    );
    Future<void> export() => engine.exportFile(
      format: ExportFormat.dxfRules,
      path: '$dir/skirt.dxf',
      avatar: false,
    );
    await expectLater(
      export,
      throwsA(
        isA<ApiError>().having((e) => e.code, 'code', 'invalid.no_sizes'),
      ),
    );
    engine.run(
      stepJson: jsonEncode({
        'type': 'grading.use_chart',
        'chart': 'women',
        'from': '36',
        'to': '44',
        'base': '40',
      }),
    );
    await export();

    Future<Map<dynamic, dynamic>> import(String name, {String? rules}) async {
      final other = Engine.open(
        path: await store.create(name: name, body: store.standardBody()),
      );
      return jsonDecode(
        await other.importPattern(path: '$dir/skirt.dxf', rules: rules),
      ) as Map;
    }

    // Next to it, it comes along; elsewhere, it is given.
    const sizes = ['36', '38', '40', '42', '44'];
    expect((await import('Beside'))['sizes'], sizes);
    File('$dir/skirt.rul').renameSync('$dir/moved.rul');
    expect((await import('Alone'))['sizes'], isNull);
    final given = await import('Given', rules: '$dir/moved.rul');
    expect(given['sizes'], sizes);
    expect(given['ungraded'], 0);
  });
}
