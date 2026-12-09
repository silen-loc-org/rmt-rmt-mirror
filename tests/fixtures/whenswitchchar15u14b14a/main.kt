fun g(c: Char): Int = when { c == 'a' -> 1; c == 'b' -> 2; else -> 3 }
fun main() { println(g('a')); println(g('z')) }
