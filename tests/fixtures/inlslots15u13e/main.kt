fun main() { val xs = listOf(1, 2, 3); val s: Double = xs.fold(0.0) { acc, x -> acc + x }; println(s) }
