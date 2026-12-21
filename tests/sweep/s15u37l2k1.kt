class Counter {
    var n: Int = 0
}

fun main() {
    val c = Counter()
    val u = with(c) { n = 3 }
    println(u)
    var x = 0
    val v = run { x = 3 }
    println(v)
    println(x)
    val a = IntArray(2)
    val w = run { a[0] = 3 }
    println(w)
    println(a[0])
}
