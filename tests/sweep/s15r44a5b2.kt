// Row 15r44a5b2: `@JvmStatic` on companion properties with type arguments. The outer class's forwarders
// carry the generic `Signature` of their getter and setter. Each access goes through the forwarders.
class Bag {
    companion object {
        @JvmStatic
        var items: List<String> = listOf("a")

        @JvmStatic
        val index: Map<String, Int> = mapOf("k" to 1)

        @JvmStatic
        var maybe: List<String>? = null

        @JvmStatic
        var counts: MutableMap<String, Int> = mutableMapOf()

        fun total(): Int = index.size + items.size
    }
}

fun main() {
    Bag.items = listOf("b", "c")
    println(Bag.items)
    println(Bag.index)
    Bag.maybe = listOf("x")
    println(Bag.maybe)
    Bag.counts["z"] = 3
    println(Bag.counts)
    println(Bag.total())
}
