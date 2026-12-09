fun main() { val m = mapOf("a" to listOf(1, 2), "b" to listOf(3)); for ((k, v) in m) println("$k -> ${v.sum()}"); println(m.flatMap { it.value }); println(m.values.flatten().size) }
