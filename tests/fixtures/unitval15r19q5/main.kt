fun u(): Unit = Unit

fun u2(): Unit {
    return Unit
}

fun side() {}

fun cond(): Boolean = true

fun takeUnit(g: () -> Unit) {
    g()
}

fun main() {
    val f = { Unit }
    f()
    val g = { x: Int -> Unit }
    g(1)
    val h = { side(); Unit }
    h()
    val k = { side() }
    k()
    val v = Unit
    println(v)
    val list = listOf(Unit)
    println(list)
    run { Unit }
    val c = cond()
    if (c) Unit else Unit
    takeUnit { Unit }
    u()
    u2()
}
