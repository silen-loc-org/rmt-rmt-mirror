class Counter {
    var n: Int = 0

    fun f() {
        run { n = 3 }
    }
}

class Holder(val v: Int)

var Holder.total: Int
    get() = v
    set(value) {
        println(value)
    }

fun main() {
    val c = Counter()
    c.f()
    with(c) { n = 4 }
    val h = Holder(1)
    with(h) { total = 5 }
    val a = IntArray(2)
    run { a[0] = 6 }
    run { a.set(1, 7) }
    var x = 0
    run { x = 8 }
    c.apply { n = 9 }
    c.also { it.n = 10 }
    println(c.n)
    println(a[0] + a[1])
    println(x)
}
