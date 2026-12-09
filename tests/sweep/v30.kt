fun main() { val xs = listOf("a", "b", "c"); xs.forEachIndexed { i, s -> print("$i$s") }; println(""); println(xs.lastIndex); println(xs.getOrNull(5) ?: "none") }
