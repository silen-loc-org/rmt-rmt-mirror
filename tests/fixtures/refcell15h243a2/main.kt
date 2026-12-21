inline fun guarded(crossinline action: () -> Unit): Runnable = Runnable { action() }

fun main() {
    var hits = 0
    val f = { hits++ }
    f()
    val r = guarded { println(hits) }
    r.run()
    f()
    r.run()
}
