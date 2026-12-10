// Local classes declared in top-level functions: a property with a getter, a `var` with a method that
// returns the class, an overridden `toString`, an `init` block, the same local name in two functions,
// a local class used by a lambda and by a list.
fun run(seed: Int): String {
    class Acc(val base: Int) {
        var total: Int = base * 2
        val label: String get() = "acc" + total
        fun add(s: String): Acc {
            total += s.length
            return this
        }
        override fun toString(): String = "Acc(" + total + ")"
        init { total += 1 }
    }
    val a = Acc(seed)
    val f = { x: Int -> a.add("ab" + x).label }
    return f(3) + " " + a
}

fun twice(x: Int): Int {
    class Tick(val n: Int) {
        fun twice(): Tick = Tick(n * 2)
    }
    return Tick(x).twice().n
}

fun thrice(x: Int): Int {
    class Tick(val n: Int) {
        fun thrice(): Tick = Tick(n * 3)
    }
    return Tick(x).thrice().n
}

fun collect(k: Int): List<Int> {
    class Item(val n: Int)
    val out = mutableListOf<Item>()
    for (i in 0 until k) out.add(Item(i))
    return out.map { it.n * 2 }
}

fun Int.squareLocal(): Int {
    class Box(val v: Int)
    return Box(this).v * Box(this).v
}

fun main() {
    println(run(4))
    println(twice(2))
    println(thrice(2))
    println(collect(3))
    println(5.squareLocal())
}
