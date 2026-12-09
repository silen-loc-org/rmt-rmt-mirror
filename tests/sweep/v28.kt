fun main() { var x = 0; val r = (1..5).sumOf { x += it; it * 2 }; println("$r $x") }
