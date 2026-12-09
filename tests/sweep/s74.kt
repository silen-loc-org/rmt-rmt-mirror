fun main() { val xs = listOf(listOf(1, 2), listOf(3)); println(xs.flatten()); println(xs.flatMap { it.map { x -> x * 10 } }); println(listOf("a", "bb").associateWith { it.length }) }
