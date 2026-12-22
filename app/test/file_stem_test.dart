import 'package:flutter_test/flutter_test.dart';
import 'package:rustle3d/src/file_stem.dart';

void main() {
  test('a name from someone else stays a file name', () {
    expect(fileStem('Robe d’été 2'), 'Robe d’été 2');
    expect(fileStem(r'..\..\Startup\a'), r'_.._Startup_a');
    expect(fileStem('../../.zshrc'), '_.._.zshrc');
    expect(fileStem('a\nb: c'), 'a_b_ c');
    expect(fileStem('...'), 'Rustle3D');
  });
}
