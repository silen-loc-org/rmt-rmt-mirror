fun main() { var i = 0; val xs = IntArray(5); while (true) { if (i >= xs.size) break; xs[i] = i * i; i++ }; println(xs.joinToString()); println(xs.maxOrNull()); println(xs.reversedArray().toList()) }
