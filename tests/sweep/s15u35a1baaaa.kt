import kotlin.properties.Delegates

class Counter {
    companion object {
        fun bump(n: Int): Int {
            var total by Delegates.vetoable(0) { _, old, new -> new >= old }
            total = n
            total += 2
            return total
        }

        fun name(): String {
            var label by Delegates.observable("a") { _, old, new -> println("label $old -> $new") }
            label = "b"
            return label
        }
    }

    var size by Delegates.observable(0) { _, old, new -> println("size $old -> $new") }

    fun run(k: Int): Int {
        var seen by Delegates.observable(0) { _, old, new -> println("seen $old -> $new") }
        for (i in 0 until k) seen += i
        size = seen
        return seen
    }
}

fun main() {
    val c = Counter()
    println(c.run(4))
    println(Counter.bump(5))
    println(Counter.name())
    println(c.size)
}
