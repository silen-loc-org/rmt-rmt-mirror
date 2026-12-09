fun main() { var total = 0; val xs = listOf(1, 2, 3); for ((i, x) in xs.withIndex()) total += i * x; println(total); val m = mutableListOf<String>(); m += "a"; m += listOf("b", "c"); println(m) }
