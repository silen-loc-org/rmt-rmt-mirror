fun main() { val xs = listOf(1, 2, 3); println(xs.fold(0) { a, b -> a + b }); println(xs.reduce { a, b -> a * b }); println(xs.zip(listOf("a", "b"))) }
