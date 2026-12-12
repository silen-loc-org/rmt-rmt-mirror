object Registry {
    val first: () -> Int = { 1 }
    val second: () -> Int = { 2 }
    init {
        val h = { 3 }
        println(h())
    }

    fun run(): Int {
        val q = { 4 }
        return q()
    }
}

class Holder(val n: Int) {
    val a: () -> Int = { n }
    init {
        val k = { n + 1 }
        println(k())
    }
    init {
        val k2 = { n + 2 }
        println(k2())
    }
}

val top: () -> Int = { 5 }

fun main() {
    println(Registry.first())
    println(Registry.run())
    println(Holder(7).a())
    println(top())
}
