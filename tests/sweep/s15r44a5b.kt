// Row 15r44a5b: `@JvmStatic` on companion properties and functions. The outer class has static
// forwarders for each (a getter and a setter for a `var`), declared in the order of the companion's members.
class Registry {
    companion object {
        @JvmStatic
        var total: Int = 2

        @JvmStatic
        val label: String = "reg"

        @JvmStatic
        var note: String? = null

        @JvmStatic
        fun add(n: Int): Int {
            total = total + n
            return total
        }

        @JvmStatic
        val limit = 10

        fun grow(): Int {
            total += 3
            return total + limit
        }
    }
}

fun main() {
    println(Registry.total)
    Registry.total = 5
    println(Registry.add(4))
    println(Registry.label + Registry.limit)
    Registry.note = "n"
    println(Registry.note)
    println(Registry.grow())
}
