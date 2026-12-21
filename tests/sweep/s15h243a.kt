inline fun guarded(crossinline action: () -> Unit): Runnable = Runnable { action() }

fun show(k: Int, name: String): Runnable = guarded { println("$name=$k") }

fun main() {
    val k = 3
    guarded { println(k) }.run()
    val s = "ab"
    val n = 2
    val r = guarded { println("$s$n") }
    r.run()
    r.run()
    show(4, "a").run()
    val d = 1.5
    guarded { println(d * 2) }.run()
}
